use std::path::PathBuf;

use anyhow::{Context, Result};
use chrono::Utc;
use directories::ProjectDirs;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::models::{
    embedded_cover, Chapter, FitMode, HistoryEntry, LibraryEntry, MangaDetail, MangaSummary,
    ProgressEntry, ReaderSettings, ReadingDirection, ReadingMode, ReadingStatus, SourceConfig,
    SourceId,
};

pub struct Database {
    conn: Connection,
    pub data_dir: PathBuf,
}

impl Database {
    pub fn open() -> Result<Self> {
        let data_dir = ProjectDirs::from("io", "KomaDesk", "KomaDesk")
            .map(|dirs| dirs.data_dir().to_path_buf())
            .unwrap_or_else(|| {
                std::env::current_dir()
                    .unwrap_or_else(|_| PathBuf::from("."))
                    .join("komadesk-data")
            });
        std::fs::create_dir_all(&data_dir).ok();
        let db_path = data_dir.join("komadesk.db");
        let conn = Connection::open(&db_path)
            .with_context(|| format!("open SQLite database at {}", db_path.display()))?;
        conn.pragma_update(None, "journal_mode", "WAL").ok();
        conn.pragma_update(None, "foreign_keys", "ON").ok();
        let mut db = Self { conn, data_dir };
        db.init_schema()?;
        db.seed_if_needed()?;
        Ok(db)
    }

    fn init_schema(&mut self) -> Result<()> {
        self.conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS sources (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                base_url TEXT NOT NULL,
                api_url TEXT NOT NULL DEFAULT '',
                referer_url TEXT NOT NULL,
                auth_token TEXT NOT NULL DEFAULT '',
                enabled INTEGER NOT NULL DEFAULT 1,
                status TEXT NOT NULL DEFAULT 'online',
                status_note TEXT NOT NULL DEFAULT '',
                latency_ms INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS manga (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                source TEXT NOT NULL,
                slug TEXT NOT NULL,
                url TEXT NOT NULL,
                title TEXT NOT NULL,
                cover_url TEXT NOT NULL,
                fallback_cover TEXT NOT NULL,
                author TEXT NOT NULL DEFAULT '',
                status TEXT NOT NULL DEFAULT 'Ongoing',
                format TEXT NOT NULL DEFAULT 'Manga',
                genres TEXT NOT NULL DEFAULT '[]',
                rating REAL NOT NULL DEFAULT 4.7,
                latest_chapter_text TEXT NOT NULL DEFAULT '',
                latest_chapter_num REAL NOT NULL DEFAULT 0,
                description TEXT NOT NULL DEFAULT '',
                is_showcase INTEGER NOT NULL DEFAULT 0,
                in_library INTEGER NOT NULL DEFAULT 0,
                reading_status TEXT NOT NULL DEFAULT 'reading',
                category TEXT NOT NULL DEFAULT 'Default',
                favorite INTEGER NOT NULL DEFAULT 0,
                unread_count INTEGER NOT NULL DEFAULT 0,
                updated_at TEXT NOT NULL DEFAULT '',
                UNIQUE(source, slug)
            );
            CREATE TABLE IF NOT EXISTS chapters (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                manga_id INTEGER NOT NULL REFERENCES manga(id) ON DELETE CASCADE,
                external_id TEXT NOT NULL,
                source_url TEXT NOT NULL DEFAULT '',
                number REAL NOT NULL DEFAULT 0,
                label TEXT NOT NULL DEFAULT '',
                title TEXT NOT NULL DEFAULT '',
                scanlator TEXT NOT NULL DEFAULT '',
                published_text TEXT NOT NULL DEFAULT '',
                page_count INTEGER NOT NULL DEFAULT 0,
                is_read INTEGER NOT NULL DEFAULT 0,
                pages_json TEXT NOT NULL DEFAULT '[]',
                UNIQUE(manga_id, external_id)
            );
            CREATE INDEX IF NOT EXISTS idx_manga_source ON manga(source);
            CREATE INDEX IF NOT EXISTS idx_chapters_manga ON chapters(manga_id, number DESC);
            CREATE TABLE IF NOT EXISTS progress (
                chapter_id INTEGER PRIMARY KEY REFERENCES chapters(id) ON DELETE CASCADE,
                manga_id INTEGER NOT NULL REFERENCES manga(id) ON DELETE CASCADE,
                page_index INTEGER NOT NULL DEFAULT 0,
                total_pages INTEGER NOT NULL DEFAULT 1,
                completed INTEGER NOT NULL DEFAULT 0,
                updated_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_progress_manga ON progress(manga_id, updated_at DESC);
            CREATE TABLE IF NOT EXISTS history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                manga_id INTEGER NOT NULL REFERENCES manga(id) ON DELETE CASCADE,
                chapter_id INTEGER NOT NULL REFERENCES chapters(id) ON DELETE CASCADE,
                chapter_external_id TEXT NOT NULL,
                chapter_label TEXT NOT NULL,
                chapter_title TEXT NOT NULL DEFAULT '',
                page_index INTEGER NOT NULL DEFAULT 0,
                total_pages INTEGER NOT NULL DEFAULT 1,
                read_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_history_read_at ON history(read_at DESC);
            CREATE TABLE IF NOT EXISTS reader_settings (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                reading_mode TEXT NOT NULL,
                reading_direction TEXT NOT NULL,
                fit_mode TEXT NOT NULL,
                max_width_px INTEGER NOT NULL,
                zoom_percent INTEGER NOT NULL,
                page_gap_px INTEGER NOT NULL,
                double_page_offset INTEGER NOT NULL,
                preload_count INTEGER NOT NULL,
                brightness INTEGER NOT NULL,
                warm_tint INTEGER NOT NULL,
                auto_hide_hud INTEGER NOT NULL,
                show_page_badge INTEGER NOT NULL
            );
            "#,
        )?;

        // Repair databases created by an earlier development build that swapped
        // the is_read and pages_json bindings in the seed insert.
        let swapped: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM chapters WHERE typeof(is_read)='text'",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if swapped > 0 {
            self.conn.execute_batch(
                r#"
                UPDATE chapters
                   SET pages_json = is_read,
                       is_read = CASE WHEN pages_json = '1' THEN 1 ELSE 0 END
                 WHERE typeof(is_read) = 'text';
                UPDATE manga
                   SET unread_count = (
                     SELECT COUNT(*) FROM chapters
                      WHERE chapters.manga_id = manga.id AND chapters.is_read = 0
                   )
                 WHERE in_library = 1;
                "#,
            )?;
        }
        Ok(())
    }

    fn seed_if_needed(&mut self) -> Result<()> {
        for id in SourceId::all() {
            let cfg = SourceConfig::defaults(id);
            self.conn.execute(
                "INSERT OR IGNORE INTO sources (id,name,base_url,api_url,referer_url,auth_token,enabled,status,status_note,latency_ms)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
                params![
                    id.as_str(),
                    cfg.name,
                    cfg.base_url,
                    cfg.api_url,
                    cfg.referer_url,
                    cfg.auth_token,
                    cfg.enabled as i64,
                    cfg.status,
                    cfg.status_note,
                    cfg.latency_ms
                ],
            )?;
        }
        self.conn.execute(
            "INSERT OR IGNORE INTO reader_settings (id,reading_mode,reading_direction,fit_mode,max_width_px,zoom_percent,page_gap_px,double_page_offset,preload_count,brightness,warm_tint,auto_hide_hud,show_page_badge)
             VALUES (1,'long_strip','rtl','fit_width',980,100,6,1,4,100,0,1,1)",
            [],
        )?;

        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM manga", [], |r| r.get(0))?;
        if count > 0 {
            return Ok(());
        }

        let now = Utc::now().to_rfc3339();
        for seed in seed_catalog() {
            let manga_id = self.upsert_manga_summary(&seed.summary, seed.is_showcase)?;
            for ch in &seed.chapters {
                self.upsert_chapter(manga_id, ch)?;
            }
            if let Some(library) = seed.library {
                self.conn.execute(
                    "UPDATE manga SET in_library=1, reading_status=?2, category=?3, favorite=?4 WHERE id=?1",
                    params![
                        manga_id,
                        library.reading_status.as_str(),
                        library.category,
                        library.favorite as i64
                    ],
                )?;
                if let Some((chap_idx, page_idx, total)) = library.resume {
                    let chapters = self.get_chapters(manga_id)?;
                    if let Some(ch) = chapters
                        .iter()
                        .find(|c| (c.number - chap_idx).abs() < 0.01)
                        .or_else(|| chapters.first())
                    {
                        self.save_progress(manga_id, &ch.external_id, page_idx, total, false)?;
                    }
                }
            }
            self.refresh_library_unread(manga_id)?;
        }
        let _ = now;
        Ok(())
    }

    // ------------------------------------------------------------------ manga
    pub fn upsert_manga_summary(
        &mut self,
        summary: &MangaSummary,
        is_showcase: bool,
    ) -> Result<i64> {
        let genres = serde_json::to_string(&summary.genres).unwrap_or_else(|_| "[]".into());
        self.conn.execute(
            r#"INSERT INTO manga (source,slug,url,title,cover_url,fallback_cover,author,status,format,genres,rating,latest_chapter_text,latest_chapter_num,description,is_showcase,in_library,reading_status,unread_count,updated_at)
               VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19)
               ON CONFLICT(source,slug) DO UPDATE SET
                 url=excluded.url,
                 title=excluded.title,
                 cover_url=excluded.cover_url,
                 fallback_cover=excluded.fallback_cover,
                 author=CASE WHEN excluded.author='' THEN manga.author ELSE excluded.author END,
                 status=excluded.status,
                 format=excluded.format,
                 genres=CASE WHEN excluded.genres='[]' THEN manga.genres ELSE excluded.genres END,
                 rating=excluded.rating,
                 latest_chapter_text=excluded.latest_chapter_text,
                 latest_chapter_num=MAX(manga.latest_chapter_num, excluded.latest_chapter_num),
                 description=CASE WHEN excluded.description='' THEN manga.description ELSE excluded.description END,
                 is_showcase=MAX(manga.is_showcase, excluded.is_showcase),
                 updated_at=excluded.updated_at"#,
            params![
                summary.source.as_str(),
                summary.slug,
                summary.source_url,
                summary.title,
                summary.cover_url,
                summary.fallback_cover,
                summary.author,
                summary.status,
                summary.format,
                genres,
                summary.rating,
                summary.latest_chapter_text,
                summary.latest_chapter_num,
                summary.description,
                is_showcase as i64,
                summary.in_library as i64,
                summary.reading_status.as_str(),
                summary.unread_count,
                Utc::now().to_rfc3339(),
            ],
        )?;
        self.manga_id(summary.source, &summary.slug)
    }

    pub fn manga_id(&self, source: SourceId, slug: &str) -> Result<i64> {
        self.conn
            .query_row(
                "SELECT id FROM manga WHERE source=?1 AND slug=?2",
                params![source.as_str(), slug],
                |r| r.get(0),
            )
            .context("manga not found")
    }

    pub fn get_manga(&self, source: SourceId, slug: &str) -> Option<MangaSummary> {
        self.conn
            .query_row(
                "SELECT * FROM manga WHERE source=?1 AND slug=?2",
                params![source.as_str(), slug],
                row_to_summary,
            )
            .optional()
            .ok()
            .flatten()
    }

    pub fn cached_for_source(
        &self,
        source: SourceId,
        query: &str,
        limit: usize,
    ) -> Vec<MangaSummary> {
        let q = query.trim().to_ascii_lowercase();
        let mut stmt = match self.conn.prepare(
            "SELECT * FROM manga WHERE source=?1 ORDER BY is_showcase DESC, rating DESC, updated_at DESC LIMIT ?2",
        ) {
            Ok(stmt) => stmt,
            Err(_) => return Vec::new(),
        };
        let rows = match stmt.query_map(params![source.as_str(), limit as i64], row_to_summary) {
            Ok(rows) => rows,
            Err(_) => return Vec::new(),
        };
        rows.filter_map(|r| r.ok())
            .filter(|m| {
                q.is_empty()
                    || m.title.to_ascii_lowercase().contains(&q)
                    || m.author.to_ascii_lowercase().contains(&q)
            })
            .collect()
    }

    pub fn cached_all_summaries(&self, limit: usize) -> Vec<MangaSummary> {
        let mut stmt = match self.conn.prepare(
            "SELECT * FROM manga ORDER BY is_showcase DESC, rating DESC, updated_at DESC LIMIT ?1",
        ) {
            Ok(stmt) => stmt,
            Err(_) => return Vec::new(),
        };
        let rows = match stmt.query_map(params![limit as i64], row_to_summary) {
            Ok(rows) => rows,
            Err(_) => return Vec::new(),
        };
        rows.filter_map(|r| r.ok()).collect()
    }

    pub fn all_library_entries(&self) -> Vec<LibraryEntry> {
        let mut stmt = match self.conn.prepare(
            "SELECT * FROM manga WHERE in_library=1 ORDER BY favorite DESC, updated_at DESC",
        ) {
            Ok(stmt) => stmt,
            Err(_) => return Vec::new(),
        };
        let rows = match stmt.query_map([], row_to_summary) {
            Ok(rows) => rows,
            Err(_) => return Vec::new(),
        };
        rows.filter_map(|r| r.ok())
            .map(|summary| {
                let last_progress = self.last_progress_for_manga(summary.id).ok().flatten();
                let total_chapters = self
                    .conn
                    .query_row(
                        "SELECT COUNT(*) FROM chapters WHERE manga_id=?1",
                        params![summary.id],
                        |r| r.get::<_, i64>(0),
                    )
                    .unwrap_or(0);
                let (category, favorite, last_read_at) = self
                    .conn
                    .query_row(
                        "SELECT category, favorite, updated_at FROM manga WHERE id=?1",
                        params![summary.id],
                        |r| {
                            Ok((
                                r.get::<_, String>(0)?,
                                r.get::<_, i64>(1)? != 0,
                                r.get::<_, String>(2)?,
                            ))
                        },
                    )
                    .unwrap_or_else(|_| ("Default".into(), false, String::new()));
                LibraryEntry {
                    summary: summary.clone(),
                    category,
                    favorite,
                    total_chapters,
                    last_read_at: if last_read_at.is_empty() {
                        None
                    } else {
                        Some(last_read_at)
                    },
                    last_progress,
                }
            })
            .collect()
    }

    pub fn add_to_library(
        &mut self,
        summary: &MangaSummary,
        status: ReadingStatus,
        category: &str,
    ) -> Result<()> {
        let id = self.upsert_manga_summary(summary, false)?;
        self.conn.execute(
            "UPDATE manga SET in_library=1, reading_status=?2, category=?3 WHERE id=?1",
            params![id, status.as_str(), category],
        )?;
        self.refresh_library_unread(id)?;
        Ok(())
    }

    pub fn remove_from_library(&mut self, manga_id: i64) -> Result<()> {
        self.conn.execute(
            "UPDATE manga SET in_library=0 WHERE id=?1",
            params![manga_id],
        )?;
        Ok(())
    }

    pub fn set_reading_status(&mut self, manga_id: i64, status: ReadingStatus) -> Result<()> {
        self.conn.execute(
            "UPDATE manga SET reading_status=?2 WHERE id=?1",
            params![manga_id, status.as_str()],
        )?;
        Ok(())
    }

    pub fn set_favorite(&mut self, manga_id: i64, favorite: bool) -> Result<()> {
        self.conn.execute(
            "UPDATE manga SET favorite=?2 WHERE id=?1",
            params![manga_id, favorite as i64],
        )?;
        Ok(())
    }

    pub fn refresh_library_unread(&mut self, manga_id: i64) -> Result<()> {
        let unread: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM chapters WHERE manga_id=?1 AND is_read=0",
                params![manga_id],
                |r| r.get(0),
            )
            .unwrap_or(0);
        self.conn.execute(
            "UPDATE manga SET unread_count=?2 WHERE id=?1",
            params![manga_id, unread],
        )?;
        Ok(())
    }

    pub fn total_unread(&self) -> i64 {
        self.conn
            .query_row(
                "SELECT COALESCE(SUM(unread_count),0) FROM manga WHERE in_library=1",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0)
    }

    // --------------------------------------------------------------- chapters
    pub fn upsert_chapter(&mut self, manga_id: i64, chapter: &Chapter) -> Result<()> {
        let pages_json =
            serde_json::to_string(&chapter.pages_cache).unwrap_or_else(|_| "[]".into());
        self.conn.execute(
            r#"INSERT INTO chapters (manga_id,external_id,source_url,number,label,title,scanlator,published_text,page_count,is_read,pages_json)
               VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)
               ON CONFLICT(manga_id,external_id) DO UPDATE SET
                 source_url=excluded.source_url,
                 number=excluded.number,
                 label=excluded.label,
                 title=excluded.title,
                 scanlator=excluded.scanlator,
                 published_text=excluded.published_text,
                 page_count=MAX(chapters.page_count, excluded.page_count),
                 pages_json=CASE WHEN excluded.pages_json='[]' THEN chapters.pages_json ELSE excluded.pages_json END"#,
            params![
                manga_id,
                chapter.external_id,
                chapter.source_url,
                chapter.number,
                chapter.label,
                chapter.title,
                chapter.scanlator,
                chapter.published_text,
                chapter.page_count as i64,
                chapter.is_read as i64,
                pages_json,
            ],
        )?;
        Ok(())
    }

    pub fn upsert_chapters(&mut self, manga_id: i64, chapters: &[Chapter]) -> Result<Vec<Chapter>> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                r#"INSERT INTO chapters (manga_id,external_id,source_url,number,label,title,scanlator,published_text,page_count,is_read,pages_json)
                   VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)
                   ON CONFLICT(manga_id,external_id) DO UPDATE SET
                     source_url=excluded.source_url,
                     number=excluded.number,
                     label=excluded.label,
                     title=excluded.title,
                     scanlator=excluded.scanlator,
                     published_text=excluded.published_text,
                     page_count=MAX(chapters.page_count, excluded.page_count)"#,
            )?;
            for ch in chapters {
                let pages_json =
                    serde_json::to_string(&ch.pages_cache).unwrap_or_else(|_| "[]".into());
                stmt.execute(params![
                    manga_id,
                    ch.external_id,
                    ch.source_url,
                    ch.number,
                    ch.label,
                    ch.title,
                    ch.scanlator,
                    ch.published_text,
                    ch.page_count as i64,
                    ch.is_read as i64,
                    pages_json
                ])?;
            }
        }
        tx.commit()?;
        self.refresh_library_unread(manga_id)?;
        self.get_chapters(manga_id)
    }

    pub fn get_chapters(&self, manga_id: i64) -> Result<Vec<Chapter>> {
        let mut stmt = self
            .conn
            .prepare("SELECT * FROM chapters WHERE manga_id=?1 ORDER BY number DESC, id DESC")?;
        let rows = stmt.query_map(params![manga_id], row_to_chapter)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn get_chapter(&self, manga_id: i64, external_id: &str) -> Option<Chapter> {
        self.conn
            .query_row(
                "SELECT * FROM chapters WHERE manga_id=?1 AND external_id=?2",
                params![manga_id, external_id],
                row_to_chapter,
            )
            .optional()
            .ok()
            .flatten()
    }

    pub fn set_chapter_read(
        &mut self,
        manga_id: i64,
        external_id: &str,
        is_read: bool,
    ) -> Result<()> {
        self.conn.execute(
            "UPDATE chapters SET is_read=?3 WHERE manga_id=?1 AND external_id=?2",
            params![manga_id, external_id, is_read as i64],
        )?;
        self.refresh_library_unread(manga_id)
    }

    pub fn mark_all_read(&mut self, manga_id: i64, is_read: bool) -> Result<()> {
        self.conn.execute(
            "UPDATE chapters SET is_read=?2 WHERE manga_id=?1",
            params![manga_id, is_read as i64],
        )?;
        self.refresh_library_unread(manga_id)
    }

    pub fn mark_up_to_read(&mut self, manga_id: i64, number: f32) -> Result<()> {
        self.conn.execute(
            "UPDATE chapters SET is_read=1 WHERE manga_id=?1 AND number<=?2",
            params![manga_id, number],
        )?;
        self.refresh_library_unread(manga_id)
    }

    pub fn update_chapter_pages(
        &mut self,
        manga_id: i64,
        external_id: &str,
        pages: &[String],
        cache: bool,
    ) -> Result<()> {
        let json = if cache {
            serde_json::to_string(pages).unwrap_or_else(|_| "[]".into())
        } else {
            "[]".into()
        };
        self.conn.execute(
            "UPDATE chapters SET page_count=?3, pages_json=CASE WHEN ?4='[]' THEN pages_json ELSE ?4 END
             WHERE manga_id=?1 AND external_id=?2",
            params![manga_id, external_id, pages.len() as i64, json],
        )?;
        Ok(())
    }

    // -------------------------------------------------------------- progress
    pub fn save_progress(
        &mut self,
        manga_id: i64,
        chapter_external_id: &str,
        page_index: usize,
        total_pages: usize,
        completed: bool,
    ) -> Result<()> {
        let now = Utc::now().to_rfc3339();
        let Some(chapter) = self.get_chapter(manga_id, chapter_external_id) else {
            return Ok(());
        };
        let is_completed = completed || (total_pages > 0 && page_index + 1 >= total_pages);
        self.conn.execute(
            r#"INSERT INTO progress (chapter_id,manga_id,page_index,total_pages,completed,updated_at)
               VALUES (?1,?2,?3,?4,?5,?6)
               ON CONFLICT(chapter_id) DO UPDATE SET
                 page_index=excluded.page_index,
                 total_pages=excluded.total_pages,
                 completed=excluded.completed,
                 updated_at=excluded.updated_at"#,
            params![
                chapter.id,
                manga_id,
                page_index as i64,
                total_pages as i64,
                is_completed as i64,
                now
            ],
        )?;
        if is_completed {
            self.conn.execute(
                "UPDATE chapters SET is_read=1 WHERE id=?1",
                params![chapter.id],
            )?;
            self.refresh_library_unread(manga_id)?;
        }
        self.conn.execute(
            "UPDATE manga SET updated_at=?2 WHERE id=?1",
            params![manga_id, now],
        )?;

        let recent: Option<i64> = self
            .conn
            .query_row(
                "SELECT id FROM history WHERE chapter_id=?1 AND read_at > ?2 ORDER BY read_at DESC LIMIT 1",
                params![chapter.id, (Utc::now() - chrono::Duration::minutes(15)).to_rfc3339()],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(history_id) = recent {
            self.conn.execute(
                "UPDATE history SET page_index=?2,total_pages=?3,read_at=?4 WHERE id=?1",
                params![history_id, page_index as i64, total_pages as i64, now],
            )?;
        } else {
            self.conn.execute(
                "INSERT INTO history (manga_id,chapter_id,chapter_external_id,chapter_label,chapter_title,page_index,total_pages,read_at)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
                params![
                    manga_id,
                    chapter.id,
                    chapter.external_id,
                    chapter.label,
                    chapter.title,
                    page_index as i64,
                    total_pages as i64,
                    now
                ],
            )?;
        }
        Ok(())
    }

    pub fn last_progress_for_manga(&self, manga_id: i64) -> Result<Option<ProgressEntry>> {
        let row = self
            .conn
            .query_row(
                r#"SELECT m.*, c.external_id,c.label,c.title,p.page_index,p.total_pages,p.completed,p.updated_at
                   FROM progress p
                   JOIN manga m ON m.id=p.manga_id
                   JOIN chapters c ON c.id=p.chapter_id
                   WHERE p.manga_id=?1
                   ORDER BY p.updated_at DESC LIMIT 1"#,
                params![manga_id],
                |r| {
                    let summary = row_to_summary(r)?;
                    Ok(ProgressEntry {
                        manga: summary,
                        chapter_external_id: r.get(19)?,
                        chapter_label: r.get(20)?,
                        chapter_title: r.get(21)?,
                        page_index: r.get::<_, i64>(22)? as usize,
                        total_pages: r.get::<_, i64>(23)? as usize,
                        completed: r.get::<_, i64>(24)? != 0,
                        updated_at: r.get(25)?,
                    })
                },
            )
            .optional()?;
        Ok(row)
    }

    pub fn recent_progress(&self, limit: usize) -> Vec<ProgressEntry> {
        let mut stmt = match self.conn.prepare(
            r#"SELECT p.manga_id, c.external_id,c.label,c.title,p.page_index,p.total_pages,p.completed,p.updated_at
               FROM progress p JOIN chapters c ON c.id=p.chapter_id
               ORDER BY p.updated_at DESC LIMIT ?1"#,
        ) {
            Ok(stmt) => stmt,
            Err(_) => return Vec::new(),
        };
        let rows = match stmt.query_map(params![limit as i64], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)? as usize,
                r.get::<_, i64>(5)? as usize,
                r.get::<_, i64>(6)? != 0,
                r.get::<_, String>(7)?,
            ))
        }) {
            Ok(rows) => rows,
            Err(_) => return Vec::new(),
        };
        let mut seen = std::collections::HashSet::new();
        let mut result = Vec::new();
        for row in rows.filter_map(|r| r.ok()) {
            if !seen.insert(row.0) {
                continue;
            }
            if let Some(manga) = self
                .conn
                .query_row(
                    "SELECT * FROM manga WHERE id=?1",
                    params![row.0],
                    row_to_summary,
                )
                .optional()
                .ok()
                .flatten()
            {
                result.push(ProgressEntry {
                    manga,
                    chapter_external_id: row.1,
                    chapter_label: row.2,
                    chapter_title: row.3,
                    page_index: row.4,
                    total_pages: row.5,
                    completed: row.6,
                    updated_at: row.7,
                });
            }
        }
        result
    }

    pub fn history(&self, limit: usize) -> Vec<HistoryEntry> {
        let mut stmt = match self.conn.prepare(
            r#"SELECT h.id, h.manga_id, h.chapter_external_id, h.chapter_label, h.chapter_title,
                      h.page_index, h.total_pages, h.read_at
               FROM history h ORDER BY h.read_at DESC LIMIT ?1"#,
        ) {
            Ok(stmt) => stmt,
            Err(_) => return Vec::new(),
        };
        let rows = match stmt.query_map(params![limit as i64], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, i64>(5)? as usize,
                r.get::<_, i64>(6)? as usize,
                r.get::<_, String>(7)?,
            ))
        }) {
            Ok(rows) => rows,
            Err(_) => return Vec::new(),
        };
        let mut result = Vec::new();
        for row in rows.filter_map(|r| r.ok()) {
            let manga = self
                .conn
                .query_row(
                    "SELECT * FROM manga WHERE id=?1",
                    params![row.1],
                    row_to_summary,
                )
                .optional()
                .ok()
                .flatten();
            if let Some(manga) = manga {
                result.push(HistoryEntry {
                    id: row.0,
                    manga,
                    chapter_external_id: row.2,
                    chapter_label: row.3,
                    chapter_title: row.4,
                    page_index: row.5,
                    total_pages: row.6,
                    read_at: row.7,
                });
            }
        }
        result
    }

    pub fn delete_history(&mut self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM history WHERE id=?1", params![id])?;
        Ok(())
    }

    pub fn clear_history(&mut self) -> Result<()> {
        self.conn.execute("DELETE FROM history", [])?;
        Ok(())
    }

    // -------------------------------------------------------------- settings
    pub fn load_reader_settings(&self) -> ReaderSettings {
        self.conn
            .query_row("SELECT * FROM reader_settings WHERE id=1", [], |r| {
                Ok(ReaderSettings {
                    reading_mode: ReadingMode::from_str(&r.get::<_, String>(1)?),
                    reading_direction: ReadingDirection::from_str(&r.get::<_, String>(2)?),
                    fit_mode: FitMode::from_str(&r.get::<_, String>(3)?),
                    max_width_px: r.get::<_, i64>(4)? as u32,
                    zoom_percent: r.get::<_, i64>(5)? as u32,
                    page_gap_px: r.get::<_, i64>(6)? as u32,
                    double_page_offset: r.get::<_, i64>(7)? != 0,
                    preload_count: r.get::<_, i64>(8)? as u32,
                    brightness: r.get::<_, i64>(9)? as u32,
                    warm_tint: r.get::<_, i64>(10)? != 0,
                    auto_hide_hud: r.get::<_, i64>(11)? != 0,
                    show_page_badge: r.get::<_, i64>(12)? != 0,
                })
            })
            .unwrap_or_default()
    }

    pub fn save_reader_settings(&mut self, s: &ReaderSettings) -> Result<()> {
        self.conn.execute(
            r#"INSERT INTO reader_settings (id,reading_mode,reading_direction,fit_mode,max_width_px,zoom_percent,page_gap_px,double_page_offset,preload_count,brightness,warm_tint,auto_hide_hud,show_page_badge)
               VALUES (1,?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)
               ON CONFLICT(id) DO UPDATE SET
                 reading_mode=excluded.reading_mode,
                 reading_direction=excluded.reading_direction,
                 fit_mode=excluded.fit_mode,
                 max_width_px=excluded.max_width_px,
                 zoom_percent=excluded.zoom_percent,
                 page_gap_px=excluded.page_gap_px,
                 double_page_offset=excluded.double_page_offset,
                 preload_count=excluded.preload_count,
                 brightness=excluded.brightness,
                 warm_tint=excluded.warm_tint,
                 auto_hide_hud=excluded.auto_hide_hud,
                 show_page_badge=excluded.show_page_badge"#,
            params![
                s.reading_mode.as_str(),
                s.reading_direction.as_str(),
                s.fit_mode.as_str(),
                s.max_width_px,
                s.zoom_percent,
                s.page_gap_px,
                s.double_page_offset as i64,
                s.preload_count,
                s.brightness,
                s.warm_tint as i64,
                s.auto_hide_hud as i64,
                s.show_page_badge as i64
            ],
        )?;
        Ok(())
    }

    // ---------------------------------------------------------------- sources
    pub fn source_configs(&self) -> Vec<SourceConfig> {
        let mut stmt = match self.conn.prepare("SELECT * FROM sources") {
            Ok(stmt) => stmt,
            Err(_) => {
                return SourceId::all()
                    .iter()
                    .map(|id| SourceConfig::defaults(*id))
                    .collect()
            }
        };
        let rows = match stmt.query_map([], |r| {
            let id_raw: String = r.get(0)?;
            Ok(SourceConfig {
                id: SourceId::from_str(&id_raw).unwrap_or(SourceId::MangaKatana),
                name: r.get(1)?,
                base_url: r.get(2)?,
                api_url: r.get(3)?,
                referer_url: r.get(4)?,
                auth_token: r.get(5)?,
                enabled: r.get::<_, i64>(6)? != 0,
                status: r.get(7)?,
                status_note: r.get(8)?,
                latency_ms: r.get(9)?,
            })
        }) {
            Ok(rows) => rows,
            Err(_) => return Vec::new(),
        };
        let mut configs: Vec<_> = rows.filter_map(|r| r.ok()).collect();
        configs.sort_by_key(|c| match c.id {
            SourceId::MangaHub => 0,
            SourceId::MangaGeko => 1,
            SourceId::MangaKatana => 2,
        });
        configs
    }

    pub fn save_source_config(&mut self, config: &SourceConfig) -> Result<()> {
        self.conn.execute(
            r#"INSERT INTO sources (id,name,base_url,api_url,referer_url,auth_token,enabled,status,status_note,latency_ms)
               VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
               ON CONFLICT(id) DO UPDATE SET
                 name=excluded.name,
                 base_url=excluded.base_url,
                 api_url=excluded.api_url,
                 referer_url=excluded.referer_url,
                 auth_token=excluded.auth_token,
                 enabled=excluded.enabled"#,
            params![
                config.id.as_str(),
                config.name,
                config.base_url,
                config.api_url,
                config.referer_url,
                config.auth_token,
                config.enabled as i64,
                config.status,
                config.status_note,
                config.latency_ms
            ],
        )?;
        Ok(())
    }

    pub fn update_source_runtime(&mut self, config: &SourceConfig) -> Result<()> {
        self.conn.execute(
            "UPDATE sources SET status=?2,status_note=?3,latency_ms=?4 WHERE id=?1",
            params![
                config.id.as_str(),
                config.status,
                config.status_note,
                config.latency_ms
            ],
        )?;
        Ok(())
    }

    // ---------------------------------------------------------------- backup
    pub fn export_backup(&self, settings: &ReaderSettings) -> Result<PathBuf> {
        #[derive(Serialize)]
        struct Entry {
            source: String,
            slug: String,
            url: String,
            title: String,
            cover_url: String,
            author: String,
            status: String,
            format: String,
            genres: Vec<String>,
            reading_status: String,
            category: String,
            favorite: bool,
            read_chapters: Vec<String>,
        }
        #[derive(Serialize)]
        struct Backup {
            app: String,
            version: u32,
            exported_at: String,
            settings: ReaderSettings,
            library: Vec<Entry>,
        }

        let mut library = Vec::new();
        for entry in self.all_library_entries() {
            let read_chapters: Vec<String> = self
                .get_chapters(entry.summary.id)
                .unwrap_or_default()
                .into_iter()
                .filter(|c| c.is_read)
                .map(|c| c.external_id)
                .collect();
            library.push(Entry {
                source: entry.summary.source.as_str().into(),
                slug: entry.summary.slug,
                url: entry.summary.source_url,
                title: entry.summary.title,
                cover_url: entry.summary.cover_url,
                author: entry.summary.author,
                status: entry.summary.status,
                format: entry.summary.format,
                genres: entry.summary.genres,
                reading_status: entry.summary.reading_status.as_str().into(),
                category: entry.category,
                favorite: entry.favorite,
                read_chapters,
            });
        }
        let backup = Backup {
            app: "KomaDesk".into(),
            version: 1,
            exported_at: Utc::now().to_rfc3339(),
            settings: settings.clone(),
            library,
        };
        let path = self.data_dir.join("komadesk-backup.json");
        std::fs::write(&path, serde_json::to_string_pretty(&backup)?)?;
        Ok(path)
    }

    pub fn import_backup(&mut self) -> Result<usize> {
        #[derive(Deserialize)]
        struct Entry {
            source: String,
            slug: String,
            #[serde(default)]
            url: String,
            title: String,
            #[serde(default)]
            cover_url: String,
            #[serde(default)]
            author: String,
            #[serde(default)]
            status: String,
            #[serde(default)]
            format: String,
            #[serde(default)]
            genres: Vec<String>,
            #[serde(default)]
            reading_status: String,
            #[serde(default)]
            category: String,
            #[serde(default)]
            favorite: bool,
            #[serde(default)]
            read_chapters: Vec<String>,
        }
        #[derive(Deserialize)]
        struct Backup {
            #[serde(default)]
            library: Vec<Entry>,
        }
        let path = self.data_dir.join("komadesk-backup.json");
        if !path.exists() {
            anyhow::bail!("No backup found at {}", path.display());
        }
        let text = std::fs::read_to_string(&path)?;
        let backup: Backup = serde_json::from_str(&text)?;
        let mut imported = 0;
        for entry in backup.library {
            let Some(source) = SourceId::from_str(&entry.source) else {
                continue;
            };
            let fallback = MangaSummary::fallback_asset(&entry.slug).to_string();
            let summary = MangaSummary {
                id: 0,
                source,
                slug: entry.slug.clone(),
                source_url: entry.url,
                title: entry.title,
                cover_url: if entry.cover_url.is_empty() {
                    fallback.clone()
                } else {
                    entry.cover_url
                },
                fallback_cover: fallback,
                author: entry.author,
                status: if entry.status.is_empty() {
                    "Ongoing".into()
                } else {
                    entry.status
                },
                format: if entry.format.is_empty() {
                    "Manga".into()
                } else {
                    entry.format
                },
                genres: entry.genres,
                rating: 4.7,
                latest_chapter_text: String::new(),
                latest_chapter_num: 0.0,
                description: String::new(),
                in_library: true,
                reading_status: ReadingStatus::from_str(&entry.reading_status),
                unread_count: 0,
                is_live: false,
                updated_text: String::new(),
            };
            let status = summary.reading_status;
            self.add_to_library(&summary, status, &entry.category)?;
            let id = self.manga_id(source, &entry.slug)?;
            self.set_favorite(id, entry.favorite)?;
            for ext in entry.read_chapters {
                self.set_chapter_read(id, &ext, true)?;
            }
            imported += 1;
        }
        Ok(imported)
    }

    pub fn load_detail_from_db(&self, source: SourceId, slug: &str) -> Option<MangaDetail> {
        let summary = self.get_manga(source, slug)?;
        let chapters = self.get_chapters(summary.id).ok()?;
        Some(MangaDetail {
            summary,
            alt_titles: String::new(),
            artist: String::new(),
            year: None,
            chapters,
            live_mode: "cached".into(),
            live_message: "Loaded from local KomaDesk library cache".into(),
        })
    }
}

fn row_to_summary(r: &rusqlite::Row<'_>) -> rusqlite::Result<MangaSummary> {
    let source_raw: String = r.get("source")?;
    let genres_raw: String = r.get("genres")?;
    let id: i64 = r.get("id")?;
    Ok(MangaSummary {
        id,
        source: SourceId::from_str(&source_raw).unwrap_or(SourceId::MangaKatana),
        slug: r.get("slug")?,
        source_url: r.get("url")?,
        title: r.get("title")?,
        cover_url: r.get("cover_url")?,
        fallback_cover: r.get("fallback_cover")?,
        author: r.get("author")?,
        status: r.get("status")?,
        format: r.get("format")?,
        genres: serde_json::from_str(&genres_raw).unwrap_or_default(),
        rating: r.get::<_, f64>("rating")? as f32,
        latest_chapter_text: r.get("latest_chapter_text")?,
        latest_chapter_num: r.get::<_, f64>("latest_chapter_num")? as f32,
        description: r.get("description")?,
        in_library: r.get::<_, i64>("in_library")? != 0,
        reading_status: ReadingStatus::from_str(&r.get::<_, String>("reading_status")?),
        unread_count: r.get("unread_count")?,
        is_live: false,
        updated_text: row.get::<_, String>("updated_at").unwrap_or_default(),
    })
}

fn row_to_chapter(r: &rusqlite::Row<'_>) -> rusqlite::Result<Chapter> {
    let pages_raw: String = r.get("pages_json")?;
    Ok(Chapter {
        id: r.get("id")?,
        manga_id: r.get("manga_id")?,
        external_id: r.get("external_id")?,
        source_url: r.get("source_url")?,
        number: r.get::<_, f64>("number")? as f32,
        label: r.get("label")?,
        title: r.get("title")?,
        scanlator: r.get("scanlator")?,
        published_text: r.get("published_text")?,
        page_count: r.get::<_, i64>("page_count")? as usize,
        is_read: r.get::<_, i64>("is_read")? != 0,
        pages_cache: serde_json::from_str(&pages_raw).unwrap_or_default(),
    })
}

// ---------------------------------------------------------------------------
// Starter catalog: offline-ready MangaHub archive + real live source examples
// ---------------------------------------------------------------------------

struct SeedLibrary {
    reading_status: ReadingStatus,
    category: &'static str,
    favorite: bool,
    resume: Option<(f32, usize, usize)>,
}

struct SeedManga {
    summary: MangaSummary,
    is_showcase: bool,
    library: Option<SeedLibrary>,
    chapters: Vec<Chapter>,
}

fn showcase_pages(offset: usize) -> Vec<String> {
    let pages = [
        "asset:page01",
        "asset:page02",
        "asset:page03",
        "asset:page04",
    ];
    vec![
        pages[offset % 4].into(),
        pages[(offset + 1) % 4].into(),
        pages[(offset + 2) % 4].into(),
        pages[(offset + 3) % 4].into(),
        "asset:page02".into(),
        "asset:page03".into(),
    ]
}

fn showcase_chapters(slug: &str, count: i64, titles: &[&str], scanlator: &str) -> Vec<Chapter> {
    let mut chapters = Vec::new();
    for num in (1..=count).rev() {
        let idx = (num - 1) as usize;
        let title = titles.get(idx % titles.len()).copied().unwrap_or("Chapter");
        let days = ((count - num) * 4 + 1) as i64;
        let published = if days <= 1 {
            "Today".into()
        } else if days < 7 {
            format!("{days}d ago")
        } else if days < 30 {
            format!("{}w ago", days / 7)
        } else {
            format!("{}mo ago", days / 30)
        };
        chapters.push(Chapter {
            id: 0,
            manga_id: 0,
            external_id: format!("chapter-{num}"),
            source_url: format!("https://mangahub.io/chapter/{slug}/chapter-{num}"),
            number: num as f32,
            label: format!("Ch. {num}"),
            title: title.into(),
            scanlator: scanlator.into(),
            published_text: published,
            page_count: 6,
            is_read: false,
            pages_cache: showcase_pages(idx),
        });
    }
    chapters
}

fn make_showcase(
    slug: &str,
    title: &str,
    cover: &str,
    author: &str,
    format: &str,
    genres: &[&str],
    rating: f32,
    description: &str,
    chapter_count: i64,
    chapter_titles: &[&str],
) -> SeedManga {
    SeedManga {
        summary: MangaSummary {
            id: 0,
            source: SourceId::MangaHub,
            slug: slug.into(),
            source_url: format!("https://mangahub.io/manga/{slug}"),
            title: title.into(),
            cover_url: cover.into(),
            fallback_cover: cover.into(),
            author: author.into(),
            status: "Ongoing".into(),
            format: format.into(),
            genres: genres.iter().map(|g| g.to_string()).collect(),
            rating,
            latest_chapter_text: format!("Ch. {chapter_count}"),
            latest_chapter_num: chapter_count as f32,
            description: description.into(),
            in_library: false,
            reading_status: ReadingStatus::Reading,
            unread_count: 0,
            is_live: false,
            updated_text: String::new(),
        },
        is_showcase: true,
        library: None,
        chapters: showcase_chapters(slug, chapter_count, chapter_titles, "KomaHub Scans"),
    }
}

fn seed_catalog() -> Vec<SeedManga> {
    let mut list = vec![
        make_showcase(
            "kurogane-rain-protocol",
            "Kurogane: Rain Protocol",
            "asset:kurogane",
            "Renji Takahashi",
            "Manga",
            &["Seinen", "Action", "Cyberpunk", "Samurai", "Thriller"],
            4.9,
            "In the drowned wards of Neo-Edo 2094, rogue shrine courier Kenji Kurogane carries the last vermilion-forged blade capable of severing neural contracts. Hunted across perpetual monsoon skies, every unsheathing costs a year of memory.",
            18,
            &[
                "Lanterns Under Ward Nine",
                "Echoes on Wet Slate",
                "The Neural Seal",
                "Vermilion Edge",
                "Bridge of Three Shadows",
                "Split Raindrop",
                "Ash in the Shrine",
                "Contract 04: Night Courier",
                "Silent Torii",
                "Steel Against Static",
                "Red Tide Rooftops",
                "Memory Debt",
                "Broken Scabbard",
                "Monsoon Duel (Part 1)",
                "Monsoon Duel (Part 2)",
                "Full Moon Reckoning",
                "The Seventh Smith",
                "Dawn Over the Spires",
            ],
        ),
        make_showcase(
            "abyss-gate-sovereign",
            "Abyss Gate Sovereign",
            "asset:abyss",
            "Han Seojun",
            "Manhwa",
            &["Action", "Fantasy", "Adventure", "Supernatural"],
            4.8,
            "Ten years after fractured cerulean gates shattered Seoul's skyline, F-rank cartographer Jin-Woo Baek falls into an unmapped ruin beneath the Han River and awakens with the sight to read dying dimensions.",
            14,
            &[
                "Uncharted Fracture",
                "Marble Pillars of Zero",
                "The Cartographer's Compass",
                "Cerulean Ember",
                "Shadow Wisps of Floor 3",
                "First Sovereign Echo",
                "Guild Audit",
                "Gate Collapse",
                "Borrowed Dominion",
                "Riftwalker's Trial",
                "Ashen Citadel",
                "Oath of the Hollow King",
                "Twin Portals",
                "The Sleeping Warden",
            ],
        ),
        make_showcase(
            "vermilion-forge-chronicles",
            "The Vermilion Forge",
            "asset:vermilion",
            "Aoi Mizuhara",
            "Manga",
            &["Historical", "Drama", "Seinen", "Fantasy"],
            4.9,
            "Exiled from the imperial capital, master swordsmith Kazuha sets up an open-air forge inside a maple valley. Warriors, ghosts, and disgraced generals climb the mountain seeking blades forged from iron sand and unspoken regret.",
            12,
            &[
                "First Maple Spark",
                "The General's Chipped Wakizashi",
                "Iron Sand of the Riverbed",
                "Bellows at Dusk",
                "Crimson Quench",
                "A Blade Without an Owner",
                "Ghost of the Northern Gate",
                "Autumn Furnace",
                "Folded Seven Times",
                "Winter Envoy",
                "Ember and Snow",
                "The Imperial Commission",
            ],
        ),
        make_showcase(
            "starlight-terminus",
            "Starlight Terminus",
            "asset:starlight",
            "Haruka Fujimoto",
            "Manga",
            &["Sci-Fi", "Adventure", "Mystery", "Slice of Life"],
            4.85,
            "Once every eclipse, an elevated brass railway stretches across the flooded midnight ocean toward a ringed horizon. Young astronomer Sera boards the final carriage with twelve glass lanterns to recover her sister's lost star chart.",
            10,
            &[
                "Platform Nine at Low Tide",
                "Ticket Punched in Silver",
                "The Lantern Keeper",
                "Reflections of Saturn",
                "Submerged Observatory",
                "Static on the Telegraph",
                "Aurora Dining Car",
                "The Missing Constellation",
                "Final Whistle",
                "Epilogue: Morning Pier",
            ],
        ),
        make_showcase(
            "ashen-vanguard-courier",
            "Ashen Vanguard",
            "asset:ashen",
            "Daichi Morita",
            "Manga",
            &["Mecha", "Sci-Fi", "Drama", "Seinen"],
            4.75,
            "Centuries after the machine crusade froze into silence, a red-scarfed mountain courier reactivates a kneeling iron colossus by delivering an undelivered peace letter sealed three hundred winters ago.",
            9,
            &[
                "Postmark 1794",
                "Amber Visor",
                "Footprints in Permafrost",
                "The Rusted Vow",
                "Avalanche Pass",
                "Steam and Oil",
                "Listening Post Four",
                "Old Orders",
                "Iron Kneeling",
            ],
        ),
        make_showcase(
            "jade-lotus-ascension",
            "Jade Lotus Sword Sect",
            "asset:lotus",
            "Kang Minho",
            "Manhwa",
            &["Martial Arts", "Action", "Adventure", "Fantasy"],
            4.8,
            "After eighty years tending the bamboo courtyard as an outer-gate sweeper, fallen elder Baek Woon opens his meridian gates one final time when the Nine Blood Banners encircle Mount Qing.",
            11,
            &[
                "Sweeping the White Clouds",
                "Bamboo Leaf Edge",
                "Arrival of the Blood Banner",
                "Third Form: Drifting Petal",
                "Tea Before the Duel",
                "Shattered Meridian",
                "Echoes of the Elder",
                "Jade Mist Canyon",
                "Nine Swords of Mount Qing",
                "Heavenly Step",
                "Lotus Blooming at Dawn",
            ],
        ),
    ];

    list[0].library = Some(SeedLibrary {
        reading_status: ReadingStatus::Reading,
        category: "Seinen",
        favorite: true,
        resume: Some((14.0, 2, 6)),
    });
    list[1].library = Some(SeedLibrary {
        reading_status: ReadingStatus::Reading,
        category: "Action",
        favorite: true,
        resume: Some((10.0, 3, 6)),
    });
    list[2].library = Some(SeedLibrary {
        reading_status: ReadingStatus::PlanToRead,
        category: "Historical",
        favorite: false,
        resume: None,
    });
    list[3].library = Some(SeedLibrary {
        reading_status: ReadingStatus::Completed,
        category: "Sci-Fi",
        favorite: false,
        resume: None,
    });

    // Mark prior chapters read for seeded library progress
    if let Some(seed) = list.get_mut(0) {
        for ch in &mut seed.chapters {
            ch.is_read = ch.number <= 13.0;
        }
    }
    if let Some(seed) = list.get_mut(1) {
        for ch in &mut seed.chapters {
            ch.is_read = ch.number <= 9.0;
        }
    }
    if let Some(seed) = list.get_mut(3) {
        for ch in &mut seed.chapters {
            ch.is_read = true;
        }
    }

    list.push(SeedManga {
        summary: MangaSummary {
            id: 0,
            source: SourceId::MangaGeko,
            slug: "magic-emperor-mg1".into(),
            source_url: "https://www.mgeko.cc/manga/magic-emperor-mg1/".into(),
            title: "Magic Emperor".into(),
            cover_url: "https://imgsrv5.com/avatar/288x412/media/manga_covers/2026-05-16-01-38-06-1778938686956.jpg".into(),
            fallback_cover: "asset:lotus".into(),
            author: "Nightingale + No Two Comics".into(),
            status: "Ongoing".into(),
            format: "Manhua".into(),
            genres: vec!["Action".into(), "Adventure".into(), "Fantasy".into()],
            rating: 4.8,
            latest_chapter_text: "Ch. 945".into(),
            latest_chapter_num: 945.0,
            description: "Betrayed and slain by seven emperors, demonic mastermind Zhuo Yifan awakens inside the body of a humble steward, wielding the ancient Book of Nine Secrets to claw back his throne.".into(),
            in_library: true,
            reading_status: ReadingStatus::Reading,
            unread_count: 2,
            is_live: false,
            updated_text: String::new(),
        },
        is_showcase: false,
        library: Some(SeedLibrary {
            reading_status: ReadingStatus::Reading,
            category: "Manhwa / Manhua",
            favorite: true,
            resume: Some((943.0, 4, 14)),
        }),
        chapters: vec![
            live_chapter("magic-emperor-mg1-chapter-945-eng-li", 945.0, "Today"),
            live_chapter("magic-emperor-mg1-chapter-944-eng-li", 944.0, "1d ago"),
            live_chapter("magic-emperor-mg1-chapter-943-eng-li", 943.0, "3d ago"),
            live_chapter("magic-emperor-mg1-chapter-942-eng-li", 942.0, "5d ago"),
        ],
    });

    list.push(SeedManga {
        summary: MangaSummary {
            id: 0,
            source: SourceId::MangaGeko,
            slug: "healing-life-through-camping-in-another-world".into(),
            source_url: "https://www.mgeko.cc/manga/healing-life-through-camping-in-another-world/".into(),
            title: "Healing Life Through Camping in Another World".into(),
            cover_url: "https://imgsrv5.com/avatar/288x412/media/manga_covers/healing-life-through-camping-in-another-world.webp".into(),
            fallback_cover: "asset:starlight".into(),
            author: "GomGuk".into(),
            status: "Ongoing".into(),
            format: "Manhwa".into(),
            genres: vec!["Slice of Life".into(), "Fantasy".into(), "Cooking".into()],
            rating: 4.5,
            latest_chapter_text: "Ch. 124".into(),
            latest_chapter_num: 124.0,
            description: "After losing his sense of taste, star chef Kang Hyun discovers a hidden doorway to a lush fantasy wilderness ideal for cast-iron cooking and peaceful camping.".into(),
            in_library: false,
            reading_status: ReadingStatus::PlanToRead,
            unread_count: 0,
            is_live: false,
            updated_text: String::new(),
        },
        is_showcase: false,
        library: Some(SeedLibrary {
            reading_status: ReadingStatus::PlanToRead,
            category: "Manhwa / Manhua",
            favorite: false,
            resume: None,
        }),
        chapters: vec![live_chapter(
            "healing-life-through-camping-in-another-world-chapter-124-eng-li",
            124.0,
            "Today",
        )],
    });

    list.push(SeedManga {
        summary: MangaSummary {
            id: 0,
            source: SourceId::MangaKatana,
            slug: "the-witch-and-the-mercenary.27439".into(),
            source_url: "https://mangakatana.com/manga/the-witch-and-the-mercenary.27439".into(),
            title: "The Witch and the Mercenary".into(),
            cover_url: "https://mangakatana.com/imgs/cover/09c/26/7f26f.jpg".into(),
            fallback_cover: "asset:vermilion".into(),
            author: "Kaeru Chouhoukikan".into(),
            status: "Ongoing".into(),
            format: "Manga".into(),
            genres: vec!["Action".into(), "Adventure".into(), "Fantasy".into(), "Seinen".into()],
            rating: 4.85,
            latest_chapter_text: "Live Sync".into(),
            latest_chapter_num: 30.0,
            description: "When the era of witch hunts draws to a close, veteran mercenary Zig accepts one final contract: escort the feared witch Shasha across the perilous sea to a continent where magic still breathes.".into(),
            in_library: true,
            reading_status: ReadingStatus::Reading,
            unread_count: 1,
            is_live: false,
            updated_text: String::new(),
        },
        is_showcase: false,
        library: Some(SeedLibrary {
            reading_status: ReadingStatus::Reading,
            category: "Seinen",
            favorite: true,
            resume: Some((1.0, 5, 28)),
        }),
        chapters: vec![Chapter {
            id: 0,
            manga_id: 0,
            external_id: "c1".into(),
            source_url: "https://mangakatana.com/manga/the-witch-and-the-mercenary.27439/c1".into(),
            number: 1.0,
            label: "Ch. 1".into(),
            title: "Chapter 1".into(),
            scanlator: "MangaKatana".into(),
            published_text: "Synced on open".into(),
            page_count: 28,
            is_read: false,
            pages_cache: Vec::new(),
        }],
    });

    list.push(SeedManga {
        summary: MangaSummary {
            id: 0,
            source: SourceId::MangaKatana,
            slug: "alya-sometimes-hides-her-feelings-in-russian.26566".into(),
            source_url: "https://mangakatana.com/manga/alya-sometimes-hides-her-feelings-in-russian.26566".into(),
            title: "Alya Sometimes Hides Her Feelings in Russian".into(),
            cover_url: "asset:starlight".into(),
            fallback_cover: "asset:starlight".into(),
            author: "Sunsunsun".into(),
            status: "Ongoing".into(),
            format: "Manga".into(),
            genres: vec!["Comedy".into(), "Romance".into(), "School Life".into()],
            rating: 4.7,
            latest_chapter_text: "Ch. 62".into(),
            latest_chapter_num: 62.0,
            description: "Alisa Mikhailovna Kujou frequently mutters sweet teasing remarks in Russian — unaware that her desk neighbor Masachika Kuze understands every word fluently.".into(),
            in_library: false,
            reading_status: ReadingStatus::OnHold,
            unread_count: 0,
            is_live: false,
            updated_text: String::new(),
        },
        is_showcase: false,
        library: Some(SeedLibrary {
            reading_status: ReadingStatus::OnHold,
            category: "Romance",
            favorite: false,
            resume: None,
        }),
        chapters: Vec::new(),
    });

    let _ = embedded_cover; // ensure asset helpers stay compiled
    list
}

fn live_chapter(external_id: &str, number: f32, published: &str) -> Chapter {
    Chapter {
        id: 0,
        manga_id: 0,
        external_id: external_id.into(),
        source_url: String::new(),
        number,
        label: if number > 0.0 {
            format!("Ch. {}", number as i64)
        } else {
            external_id.into()
        },
        title: format!("Chapter {}", number as i64),
        scanlator: "Live".into(),
        published_text: published.into(),
        page_count: 0,
        is_read: false,
        pages_cache: Vec::new(),
    }
}
