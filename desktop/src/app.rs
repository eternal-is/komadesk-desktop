use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Align2, Color32, Context, Frame, Key, Layout, Margin, Pos2, Rect, RichText,
    Rounding, ScrollArea, Sense, Slider, Stroke, TextureHandle, TextureOptions, Vec2,
    ViewportCommand,
};

use crate::db::Database;
use crate::models::{
    Chapter, FitMode, HistoryEntry, LibraryEntry, MangaDetail, MangaSummary, ProgressEntry,
    ReaderSettings, ReadingDirection, ReadingMode, ReadingStatus, SourceConfig, SourceFeedStatus,
    SourceId,
};
use crate::suggest::{self, TrendingTimeframe};
use crate::worker::{self, Event, Job, WorkerHandle};

const BG: Color32 = Color32::from_rgb(11, 13, 16);
const SIDEBAR: Color32 = Color32::from_rgb(16, 18, 22);
const SURFACE: Color32 = Color32::from_rgb(20, 23, 28);
const ELEVATED: Color32 = Color32::from_rgb(27, 31, 39);
const BORDER: Color32 = Color32::from_rgb(38, 43, 52);
const TEXT: Color32 = Color32::from_rgb(226, 232, 240);
const MUTED: Color32 = Color32::from_rgb(148, 163, 184);
const DIM: Color32 = Color32::from_rgb(100, 116, 139);
const ACCENT: Color32 = Color32::from_rgb(255, 87, 34);
const ACCENT_HOVER: Color32 = Color32::from_rgb(255, 110, 64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Discover,
    Trending,
    Library,
    Browse,
    Updates,
    History,
    Settings,
    Detail,
    Reader,
}

#[derive(Debug, Clone)]
struct ReaderState {
    manga: MangaSummary,
    chapters: Vec<Chapter>,
    chapter_index: usize,
    pages: Vec<String>,
    loading: bool,
    current_page: usize,
    note: String,
    hud_visible: bool,
    hud_pinned: bool,
    last_activity: Instant,
    last_save_at: Instant,
    settings_open: bool,
    help_open: bool,
    progress_dirty: bool,
}

impl ReaderState {
    fn chapter(&self) -> Option<&Chapter> {
        self.chapters.get(self.chapter_index)
    }
}

pub struct KomaDeskApp {
    db: Database,
    worker: WorkerHandle,
    view: View,
    previous_view: View,
    sidebar_collapsed: bool,
    trending_timeframe: TrendingTimeframe,
    trending_source: Option<SourceId>,
    trending_popular: Vec<MangaSummary>,
    trending_latest: Vec<MangaSummary>,
    trending_statuses: Vec<SourceFeedStatus>,
    trending_loading: bool,
    brand_icon: Option<TextureHandle>,
    source_configs: Vec<SourceConfig>,
    settings: ReaderSettings,

    search_input: String,
    search_focus: bool,
    browse_query: String,
    browse_source: Option<SourceId>,
    browse_mode: String,
    browse_page: u32,
    browse_items: Vec<MangaSummary>,
    browse_statuses: Vec<SourceFeedStatus>,
    browse_loading: bool,
    browse_request_id: u64,

    library_entries: Vec<LibraryEntry>,
    library_tab: Option<ReadingStatus>,
    library_query: String,

    detail: Option<MangaDetail>,
    detail_source: SourceId,
    detail_slug: String,
    detail_loading: bool,
    detail_error: Option<String>,
    detail_chapter_filter: String,
    detail_sort_asc: bool,

    reader: Option<ReaderState>,

    progress_entries: Vec<ProgressEntry>,
    history_entries: Vec<HistoryEntry>,

    textures: HashMap<String, TextureHandle>,
    texture_order: VecDeque<String>,
    image_pending: HashSet<String>,
    image_failed: HashSet<String>,

    toasts: Vec<(String, Instant)>,
    hero_index: usize,
    last_hero_tick: Instant,
}

impl KomaDeskApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_style(&cc.egui_ctx);
        let db = Database::open().expect("KomaDesk could not open its SQLite database");
        let settings = db.load_reader_settings();
        let source_configs = db.source_configs();
        let library_entries = db.all_library_entries();
        let progress_entries = db.recent_progress(10);
        let history_entries = db.history(150);
        let worker = worker::spawn(cc.egui_ctx.clone());

        let mut app = Self {
            db,
            worker,
            view: View::Discover,
            previous_view: View::Discover,
            sidebar_collapsed: false,
            trending_timeframe: TrendingTimeframe::Today,
            trending_source: None,
            trending_popular: Vec::new(),
            trending_latest: Vec::new(),
            trending_statuses: Vec::new(),
            trending_loading: true,
            brand_icon: load_brand_texture(&cc.egui_ctx),
            source_configs,
            settings,
            search_input: String::new(),
            search_focus: false,
            browse_query: String::new(),
            browse_source: None,
            browse_mode: "popular".into(),
            browse_page: 1,
            browse_items: Vec::new(),
            browse_statuses: Vec::new(),
            browse_loading: true,
            browse_request_id: 0,
            library_entries,
            library_tab: None,
            library_query: String::new(),
            detail: None,
            detail_source: SourceId::MangaDex,
            detail_slug: String::new(),
            detail_loading: false,
            detail_error: None,
            detail_chapter_filter: String::new(),
            detail_sort_asc: false,
            reader: None,
            progress_entries,
            history_entries,
            textures: HashMap::new(),
            texture_order: VecDeque::new(),
            image_pending: HashSet::new(),
            image_failed: HashSet::new(),
            toasts: Vec::new(),
            hero_index: 0,
            last_hero_tick: Instant::now(),
        };
        app.reload_browse();
        app.reload_trending();
        let _ = app.worker.jobs.send(Job::Ping {
            configs: app.source_configs.clone(),
        });
        app
    }

    fn toast(&mut self, message: impl Into<String>) {
        self.toasts.push((message.into(), Instant::now()));
        if self.toasts.len() > 5 {
            self.toasts.remove(0);
        }
    }

    fn refresh_library(&mut self) {
        self.library_entries = self.db.all_library_entries();
        self.progress_entries = self.db.recent_progress(10);
        self.history_entries = self.db.history(150);
    }

    fn source_config(&self, id: SourceId) -> SourceConfig {
        self.source_configs
            .iter()
            .find(|c| c.id == id)
            .cloned()
            .unwrap_or_else(|| SourceConfig::defaults(id))
    }

    fn reload_trending(&mut self) {
        self.trending_loading = true;
        let _ = self.worker.jobs.send(Job::LoadTrending {
            configs: self.source_configs.clone(),
        });
    }

    fn reload_browse(&mut self) {
        self.browse_request_id = self.browse_request_id.wrapping_add(1);
        self.browse_loading = true;
        let _ = self.worker.jobs.send(Job::Browse {
            request_id: self.browse_request_id,
            source: self.browse_source,
            mode: self.browse_mode.clone(),
            query: self.browse_query.clone(),
            page: self.browse_page,
            configs: self.source_configs.clone(),
        });
    }

    fn decorate_summaries(&mut self, items: &mut [MangaSummary]) {
        for item in items {
            if let Some(saved) = self.db.get_manga(item.source, &item.slug) {
                item.in_library = saved.in_library;
                item.reading_status = saved.reading_status;
                item.unread_count = saved.unread_count;
                if item.id == 0 {
                    item.id = saved.id;
                }
            }
        }
    }

    fn ensure_image(&mut self, url: &str, source: SourceId) {
        if url.is_empty()
            || self.textures.contains_key(url)
            || self.image_pending.contains(url)
            || self.image_failed.contains(url)
        {
            return;
        }
        self.image_pending.insert(url.to_string());
        let config = self.source_config(source);
        let _ = self.worker.jobs.send(Job::LoadImage {
            url: url.to_string(),
            source,
            referer: config.referer_url,
        });
    }

    fn texture_for(
        &mut self,
        url: &str,
        fallback: &str,
        source: SourceId,
    ) -> Option<TextureHandle> {
        self.ensure_image(url, source);
        if let Some(tex) = self.textures.get(url) {
            return Some(tex.clone());
        }
        if self.image_failed.contains(url) && !fallback.is_empty() && fallback != url {
            self.ensure_image(fallback, source);
            return self.textures.get(fallback).cloned();
        }
        None
    }

    fn process_events(&mut self, ctx: &Context) {
        for _ in 0..120 {
            let Ok(event) = self.worker.events.try_recv() else {
                break;
            };
            match event {
                Event::ImageDone {
                    url,
                    width,
                    height,
                    rgba,
                } => {
                    self.image_pending.remove(&url);
                    if width == 0 || height == 0 {
                        continue;
                    }
                    let image = egui::ColorImage::from_rgba_unmultiplied([width, height], &rgba);
                    let texture =
                        ctx.load_texture(format!("img:{url}"), image, TextureOptions::LINEAR);
                    if !self.textures.contains_key(&url) {
                        self.texture_order.push_back(url.clone());
                    }
                    self.textures.insert(url, texture);
                    while self.texture_order.len() > 600 {
                        if let Some(old) = self.texture_order.pop_front() {
                            self.textures.remove(&old);
                        }
                    }
                }
                Event::ImageFailed { url, error } => {
                    self.image_pending.remove(&url);
                    self.image_failed.insert(url.clone());
                    if !url.starts_with("asset:") {
                        eprintln!("image load failed: {url} ({error})");
                    }
                }
                Event::TrendingDone {
                    mut popular,
                    mut latest,
                    statuses,
                } => {
                    for item in &popular {
                        let _ = self.db.upsert_manga_summary(item, false);
                    }
                    for item in &latest {
                        let _ = self.db.upsert_manga_summary(item, false);
                    }
                    self.decorate_summaries(&mut popular);
                    self.decorate_summaries(&mut latest);
                    self.trending_popular = popular;
                    self.trending_latest = latest;
                    self.trending_statuses = statuses;
                    self.trending_loading = false;
                }
                Event::BrowseDone {
                    request_id,
                    mut items,
                    statuses,
                } => {
                    if request_id != self.browse_request_id {
                        continue;
                    }
                    for status in &statuses {
                        if !status.live {
                            let mut cached = self.db.cached_for_source(
                                status.source,
                                &self.browse_query,
                                if self.browse_source.is_some() { 60 } else { 24 },
                            );
                            items.append(&mut cached);
                        }
                    }
                    self.decorate_summaries(&mut items);
                    self.browse_items = items;
                    self.browse_statuses = statuses;
                    self.browse_loading = false;
                }
                Event::DetailDone {
                    source,
                    slug,
                    result,
                } => match result {
                    Ok(mut detail) => {
                        if let Ok(id) = self.db.upsert_manga_summary(&detail.summary, false) {
                            detail.summary.id = id;
                            if let Ok(chapters) = self.db.upsert_chapters(id, &detail.chapters) {
                                detail.chapters = chapters;
                            }
                            if let Some(saved) = self.db.get_manga(source, &slug) {
                                detail.summary = saved;
                            }
                        }
                        if self.detail_source == source && self.detail_slug == slug {
                            self.detail = Some(detail);
                            self.detail_error = None;
                            self.detail_loading = false;
                        }
                        self.refresh_library();
                    }
                    Err(err) => {
                        if self.detail_source == source && self.detail_slug == slug {
                            if self.detail.is_none() {
                                self.detail = self.db.load_detail_from_db(source, &slug);
                            }
                            self.detail_loading = false;
                            if self.detail.is_none() {
                                self.detail_error = Some(err);
                            } else {
                                self.toast(format!("Live sync: {err}"));
                            }
                        }
                    }
                },
                Event::PagesDone {
                    source,
                    slug,
                    chapter_id,
                    result,
                } => {
                    let Some(reader) = self.reader.as_mut() else {
                        continue;
                    };
                    let matches = reader.manga.source == source
                        && reader.manga.slug == slug
                        && reader
                            .chapter()
                            .map(|c| c.external_id == chapter_id)
                            .unwrap_or(false);
                    if !matches {
                        continue;
                    }
                    match result {
                        Ok(pages) if !pages.is_empty() => {
                            let _ = self.db.update_chapter_pages(
                                reader.manga.id,
                                &chapter_id,
                                &pages,
                                source != SourceId::MangaKatana,
                            );
                            reader.pages = pages;
                            reader.loading = false;
                            reader.note.clear();
                            let max_page = reader.pages.len().saturating_sub(1);
                            reader.current_page = reader.current_page.min(max_page);
                        }
                        Ok(_) | Err(_) => {
                            let err = match result {
                                Err(err) => err,
                                _ => "no images found".to_string(),
                            };
                            if let Some(chapter) = reader.chapter() {
                                if !chapter.pages_cache.is_empty() {
                                    reader.pages = chapter.pages_cache.clone();
                                    reader.note = format!("Using cached pages ({err})");
                                }
                            }
                            if reader.pages.is_empty() {
                                reader.pages = vec![
                                    "asset:page01".into(),
                                    "asset:page02".into(),
                                    "asset:page03".into(),
                                    "asset:page04".into(),
                                ];
                                reader.note =
                                    format!("Live pages unavailable ({err}) — showing ink preview");
                            }
                            reader.loading = false;
                        }
                    }
                }
                Event::PingDone { configs } => {
                    for config in &configs {
                        let _ = self.db.update_source_runtime(config);
                    }
                    self.source_configs = self.db.source_configs();
                    self.toast("Source health check completed");
                }
            }
        }
    }

    fn submit_search(&mut self) {
        let query = self.search_input.trim().to_string();
        if let Some((source, slug)) = crate::sources::parse_direct_url(&query) {
            self.open_detail_key(source, &slug, None);
            return;
        }
        self.browse_query = query;
        self.browse_page = 1;
        self.view = View::Browse;
        self.reload_browse();
    }

    fn open_detail_key(&mut self, source: SourceId, slug: &str, summary: Option<MangaSummary>) {
        if self.view != View::Detail && self.view != View::Reader {
            self.previous_view = self.view;
        }
        self.view = View::Detail;
        self.detail_source = source;
        self.detail_slug = slug.to_string();
        self.detail_loading = true;
        self.detail_error = None;
        self.detail_chapter_filter.clear();

        if let Some(summary) = &summary {
            let _ = self.db.upsert_manga_summary(summary, false);
        }
        if let Some(mut cached) = self.db.load_detail_from_db(source, slug) {
            if cached.summary.title.is_empty() {
                if let Some(s) = &summary {
                    cached.summary = s.clone();
                }
            }
            self.detail = Some(cached);
        } else if let Some(summary) = summary {
            self.detail = Some(MangaDetail {
                summary,
                alt_titles: String::new(),
                artist: String::new(),
                year: None,
                chapters: Vec::new(),
                live_mode: "loading".into(),
                live_message: String::new(),
            });
        } else {
            self.detail = None;
        }

        let config = self.source_config(source);
        let should_fetch = true;
        if should_fetch {
            let _ = self.worker.jobs.send(Job::LoadDetail {
                config,
                slug: slug.to_string(),
            });
        } else {
            self.detail_loading = false;
        }
    }

    fn open_detail(&mut self, summary: MangaSummary) {
        self.open_detail_key(summary.source, &summary.slug.clone(), Some(summary));
    }

    fn resume_target(detail: &MangaDetail, progress: Option<&ProgressEntry>) -> Option<usize> {
        if detail.chapters.is_empty() {
            return None;
        }
        if let Some(prog) = progress {
            if let Some(idx) = detail
                .chapters
                .iter()
                .position(|c| c.external_id == prog.chapter_external_id && !c.is_read)
            {
                return Some(idx);
            }
        }
        if let Some(idx) = detail.chapters.iter().rposition(|c| !c.is_read) {
            return Some(idx);
        }
        Some(0)
    }

    fn open_reader(&mut self, detail: MangaDetail, chapter_index: usize) {
        if chapter_index >= detail.chapters.len() {
            return;
        }
        let chapter = detail.chapters[chapter_index].clone();
        let mut current_page = 0;
        if let Ok(Some(prog)) = self.db.last_progress_for_manga(detail.summary.id) {
            if prog.chapter_external_id == chapter.external_id {
                current_page = prog.page_index;
            }
        }
        let mut pages = Vec::new();
        let source = detail.summary.source;
        let cached_usable = !chapter.pages_cache.is_empty()
            && (source != SourceId::MangaKatana
                || chapter.pages_cache.iter().all(|p| p.starts_with("asset:")));
        if cached_usable {
            pages = chapter.pages_cache.clone();
        }
        let should_fetch = true;
        let loading = pages.is_empty() && should_fetch;
        if current_page >= pages.len().max(1) {
            current_page = 0;
        }

        self.reader = Some(ReaderState {
            manga: detail.summary.clone(),
            chapters: detail.chapters,
            chapter_index,
            pages,
            loading,
            current_page,
            note: String::new(),
            hud_visible: true,
            hud_pinned: false,
            last_activity: Instant::now(),
            last_save_at: Instant::now(),
            settings_open: false,
            help_open: false,
            progress_dirty: false,
        });
        self.view = View::Reader;

        if should_fetch {
            let config = self.source_config(source);
            let _ = self.worker.jobs.send(Job::LoadPages {
                config,
                slug: detail.summary.slug,
                chapter_id: chapter.external_id,
            });
        } else if self
            .reader
            .as_ref()
            .map(|r| r.pages.is_empty())
            .unwrap_or(false)
        {
            if let Some(reader) = self.reader.as_mut() {
                reader.pages = chapter.pages_cache;
                reader.loading = false;
            }
        }
    }

    fn save_reader_progress(&mut self) {
        let Some(reader) = self.reader.as_mut() else {
            return;
        };
        if reader.pages.is_empty() {
            return;
        }
        let total = reader.pages.len();
        let completed = reader.current_page + 1 >= total;
        let chapter_id = reader.chapter().map(|c| c.external_id.clone());
        if let Some(chapter_id) = chapter_id {
            let _ = self.db.save_progress(
                reader.manga.id,
                &chapter_id,
                reader.current_page,
                total,
                completed,
            );
            reader.progress_dirty = false;
            reader.last_save_at = Instant::now();
        }
    }

    fn switch_reader_chapter(&mut self, delta: isize) {
        self.save_reader_progress();
        let Some(reader) = self.reader.as_ref() else {
            return;
        };
        let new_index = reader.chapter_index as isize + delta;
        if new_index < 0 || new_index as usize >= reader.chapters.len() {
            self.toast("No more chapters in this series");
            return;
        }
        let detail = MangaDetail {
            summary: reader.manga.clone(),
            alt_titles: String::new(),
            artist: String::new(),
            year: None,
            chapters: reader.chapters.clone(),
            live_mode: String::new(),
            live_message: String::new(),
        };
        self.open_reader(detail, new_index as usize);
    }

    fn close_reader(&mut self) {
        self.save_reader_progress();
        self.reader = None;
        self.view = View::Detail;
        self.refresh_library();
    }
}
impl eframe::App for KomaDeskApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.process_events(ctx);
        self.toasts
            .retain(|(_, created)| created.elapsed() < Duration::from_secs(4));

        let mut save_settings = false;
        ctx.input(|input| {
            if input.modifiers.command && input.key_pressed(Key::K) {
                self.search_focus = true;
            }
            if input.modifiers.command && input.key_pressed(Key::B) {
                self.sidebar_collapsed = !self.sidebar_collapsed;
            }
        });

        // Reader keyboard shortcuts
        if self.view == View::Reader && !ctx.wants_keyboard_input() {
            if let Some(reader) = self.reader.as_mut() {
                reader.last_activity = Instant::now();
                let mut exit = false;
                ctx.input(|input| {
                    if input.key_pressed(Key::Escape) {
                        exit = true;
                    }
                    if input.key_pressed(Key::F11) {
                        let fullscreen = input.viewport().fullscreen.unwrap_or(false);
                        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(!fullscreen));
                    }
                    if input.key_pressed(Key::H) {
                        reader.hud_visible = !reader.hud_visible;
                    }
                    if input.key_pressed(Key::O) {
                        reader.settings_open = !reader.settings_open;
                        reader.hud_visible = true;
                    }
                    if input.key_pressed(Key::Questionmark) {
                        reader.help_open = !reader.help_open;
                    }
                    if input.key_pressed(Key::M) {
                        self.settings.reading_mode = match self.settings.reading_mode {
                            ReadingMode::LongStrip => ReadingMode::SinglePage,
                            ReadingMode::SinglePage => ReadingMode::DoublePage,
                            ReadingMode::DoublePage => ReadingMode::LongStrip,
                        };
                        save_settings = true;
                    }
                    if input.key_pressed(Key::R) {
                        self.settings.reading_direction = match self.settings.reading_direction {
                            ReadingDirection::Rtl => ReadingDirection::Ltr,
                            ReadingDirection::Ltr => ReadingDirection::Rtl,
                        };
                        save_settings = true;
                    }
                    if input.key_pressed(Key::V) {
                        self.settings.fit_mode = match self.settings.fit_mode {
                            FitMode::FitWidth => FitMode::FitHeight,
                            FitMode::FitHeight => FitMode::Original,
                            FitMode::Original => FitMode::FitWidth,
                        };
                        save_settings = true;
                    }
                    let next_key = input.key_pressed(Key::ArrowRight)
                        || input.key_pressed(Key::D)
                        || (input.key_pressed(Key::Space) && !input.modifiers.shift);
                    let prev_key = input.key_pressed(Key::ArrowLeft)
                        || input.key_pressed(Key::A)
                        || (input.key_pressed(Key::Space) && input.modifiers.shift);
                    let forward = if self.settings.reading_mode == ReadingMode::LongStrip {
                        next_key
                    } else if self.settings.reading_direction == ReadingDirection::Rtl {
                        prev_key
                    } else {
                        next_key
                    };
                    let backward = if self.settings.reading_mode == ReadingMode::LongStrip {
                        prev_key
                    } else if self.settings.reading_direction == ReadingDirection::Rtl {
                        next_key
                    } else {
                        prev_key
                    };
                    if forward {
                        reader.current_page =
                            (reader.current_page + 1).min(reader.pages.len().saturating_sub(1));
                        reader.progress_dirty = true;
                    }
                    if backward {
                        reader.current_page = reader.current_page.saturating_sub(1);
                        reader.progress_dirty = true;
                    }
                });
                if ctx.input(|i| i.key_pressed(Key::CloseBracket)) {
                    self.switch_reader_chapter(-1);
                }
                if ctx.input(|i| i.key_pressed(Key::OpenBracket)) {
                    self.switch_reader_chapter(1);
                }
                if exit {
                    self.close_reader();
                }
            }
        }
        if save_settings {
            let _ = self.db.save_reader_settings(&self.settings);
            self.toast(format!(
                "Reader setting: {}",
                self.settings.reading_mode.label()
            ));
        }

        if self.view == View::Reader {
            let mut reader = self.reader.take();
            if let Some(reader_state) = reader.as_mut() {
                self.draw_reader(ctx, reader_state);
            }
            self.reader = reader;
            if let Some(reader_state) = self.reader.as_ref() {
                if reader_state.progress_dirty
                    && reader_state.last_save_at.elapsed() > Duration::from_millis(800)
                {
                    self.save_reader_progress();
                }
            }
            self.draw_toasts(ctx);
            ctx.request_repaint_after(Duration::from_millis(150));
            return;
        }

        self.draw_sidebar(ctx);
        self.draw_topbar(ctx);

        egui::CentralPanel::default()
            .frame(Frame::default().fill(BG).inner_margin(Margin::same(18)))
            .show(ctx, |ui| {
                ScrollArea::vertical()
                    .id_salt("main-vertical-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.view {
                        View::Discover => self.draw_discover(ui),
                        View::Trending => self.draw_trending(ui),
                        View::Library => self.draw_library(ui),
                        View::Browse => self.draw_browse(ui),
                        View::Updates => self.draw_updates(ui),
                        View::History => self.draw_history(ui),
                        View::Settings => self.draw_settings(ui),
                        View::Detail => self.draw_detail(ui),
                        View::Reader => {}
                    });
            });

        self.draw_statusbar(ctx);
        self.draw_toasts(ctx);
        ctx.request_repaint_after(Duration::from_millis(250));
    }
}
impl KomaDeskApp {
    fn draw_sidebar(&mut self, ctx: &Context) {
        let width = if self.sidebar_collapsed { 58.0 } else { 218.0 };
        egui::SidePanel::left("sidebar")
            .resizable(false)
            .exact_width(width)
            .frame(
                Frame::default()
                    .fill(SIDEBAR)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .inner_margin(Margin::same(8)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
                    if let Some(tex) = &self.brand_icon {
                        ui.painter().image(
                            tex.id(),
                            rect,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        ui.painter().rect_filled(rect, Rounding::same(8), Color32::from_rgb(11, 13, 16));
                        ui.painter().text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            ",,",
                            egui::FontId::proportional(20.0),
                            ACCENT,
                        );
                    }
                    if !self.sidebar_collapsed {
                        ui.label(
                            RichText::new("KomaDesk")
                                .size(18.0)
                                .strong()
                                .color(Color32::WHITE),
                        );
                    }
                });
                ui.add_space(10.0);

                if !self.sidebar_collapsed {
                    ui.label(RichText::new("WORKSPACE").size(10.0).color(DIM).strong());
                }
                let nav = [
                    (View::Discover, "Discover"),
                    (View::Trending, "Trending Charts"),
                    (View::Library, "Library"),
                    (View::Browse, "Browse Sources"),
                    (View::Updates, "Updates"),
                    (View::History, "History"),
                    (View::Settings, "Sources & Settings"),
                ];
                for (view, label) in nav {
                    let selected = self.view == view;
                    let (rect, response) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 36.0),
                        Sense::click(),
                    );
                    let hovered = response.hovered();
                    let bg = if selected {
                        ELEVATED
                    } else if hovered {
                        Color32::from_rgb(24, 28, 35)
                    } else {
                        Color32::TRANSPARENT
                    };
                    ui.painter().rect_filled(rect, Rounding::same(8), bg);
                    if selected {
                        ui.painter().rect_filled(
                            Rect::from_min_max(
                                Pos2::new(rect.left() + 2.0, rect.top() + 8.0),
                                Pos2::new(rect.left() + 5.0, rect.bottom() - 8.0),
                            ),
                            Rounding::same(2),
                            ACCENT,
                        );
                    }
                    let icon_center = if self.sidebar_collapsed {
                        rect.center()
                    } else {
                        Pos2::new(rect.left() + 22.0, rect.center().y)
                    };
                    let icon_color = if selected {
                        ACCENT_HOVER
                    } else if hovered {
                        Color32::WHITE
                    } else {
                        MUTED
                    };
                    paint_nav_icon(ui.painter(), view, icon_center, icon_color);
                    if !self.sidebar_collapsed {
                        ui.painter().text(
                            Pos2::new(rect.left() + 40.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            label,
                            egui::FontId::proportional(13.0),
                            if selected {
                                Color32::WHITE
                            } else if hovered {
                                TEXT
                            } else {
                                MUTED
                            },
                        );
                    }
                    if response.clicked() {
                        self.view = view;
                        if view == View::Trending
                            && self.trending_popular.is_empty()
                            && self.trending_latest.is_empty()
                            && !self.trending_loading
                        {
                            self.reload_trending();
                        }
                        if view == View::Library || view == View::Updates {
                            self.refresh_library();
                        }
                        if view == View::History {
                            self.history_entries = self.db.history(150);
                        }
                    }
                }

                if !self.sidebar_collapsed {
                    ui.add_space(16.0);
                    ui.label(
                        RichText::new("ACTIVE SOURCES")
                            .size(10.0)
                            .color(DIM)
                            .strong(),
                    );
                    ui.add_space(4.0);
                    for id in SourceId::all() {
                        let cfg = self.source_config(id);
                        let selected = self.view == View::Browse && self.browse_source == Some(id);
                        if ui
                            .selectable_label(
                                selected,
                                RichText::new(format!("●  {}", id.name())).color(
                                    Color32::from_rgb(
                                        id.accent_rgb()[0],
                                        id.accent_rgb()[1],
                                        id.accent_rgb()[2],
                                    ),
                                ),
                            )
                            .clicked()
                        {
                            self.browse_source = Some(id);
                            self.view = View::Browse;
                            self.browse_page = 1;
                            self.reload_browse();
                        }
                        ui.label(
                            RichText::new(format!(
                                "  {} · {}",
                                cfg.status.to_uppercase(),
                                if cfg.latency_ms > 0 {
                                    format!("{}ms", cfg.latency_ms)
                                } else {
                                    id.alias().to_string()
                                }
                            ))
                            .size(10.0)
                            .color(DIM),
                        );
                    }

                    ui.add_space(14.0);
                    let unread = self.db.total_unread();
                    ui.label(
                        RichText::new(format!("{unread} unread chapters"))
                            .size(11.0)
                            .color(MUTED),
                    );
                }

                ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                    if ui
                        .small_button(if self.sidebar_collapsed { "»" } else { "«" })
                        .on_hover_text("Collapse sidebar (Ctrl+B)")
                        .clicked()
                    {
                        self.sidebar_collapsed = !self.sidebar_collapsed;
                    }
                });
            });
    }

    fn draw_topbar(&mut self, ctx: &Context) {
        egui::TopBottomPanel::top("topbar")
            .exact_height(56.0)
            .frame(
                Frame::default()
                    .fill(BG)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .inner_margin(Margin::symmetric(14, 10)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let search = egui::TextEdit::singleline(&mut self.search_input)
                        .hint_text("Search MH, MG, MK — or paste a manga URL (Ctrl+K)")
                        .desired_width(440.0)
                        .margin(Margin::symmetric(10, 7));
                    let response = ui.add(search);
                    if self.search_focus {
                        response.request_focus();
                        self.search_focus = false;
                    }
                    if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        self.submit_search();
                    }
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Search").color(Color32::WHITE))
                                .fill(ACCENT)
                                .min_size(Vec2::new(76.0, 32.0)),
                        )
                        .clicked()
                    {
                        self.submit_search();
                    }
                    if ui
                        .button("Open URL")
                        .on_hover_text("Paste a mangadex.org, mangakatana.com, mgeko.cc, mangahere.cc, mangafreak.me, or fanfox.net URL")
                        .clicked()
                    {
                        self.submit_search();
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let unread = self.db.total_unread();
                        ui.label(
                            RichText::new(format!("▤ {unread} unread"))
                                .size(12.0)
                                .color(MUTED),
                        );
                        for id in SourceId::all().iter().rev() {
                            let cfg = self.source_config(*id);
                            let color = match cfg.status.as_str() {
                                "online" => Color32::from_rgb(
                                    id.accent_rgb()[0],
                                    id.accent_rgb()[1],
                                    id.accent_rgb()[2],
                                ),
                                "degraded" | "offline" => Color32::from_rgb(244, 63, 94),
                                _ => Color32::from_rgb(251, 191, 36),
                            };
                            ui.label(
                                RichText::new(format!("● {}", id.badge()))
                                    .size(11.0)
                                    .monospace()
                                    .color(color),
                            )
                            .on_hover_text(format!(
                                "{} · {} · {}",
                                id.name(),
                                cfg.status,
                                if cfg.status_note.is_empty() {
                                    id.alias().to_string()
                                } else {
                                    cfg.status_note.clone()
                                }
                            ));
                        }
                    });
                });
            });
    }

    fn draw_statusbar(&mut self, ctx: &Context) {
        egui::TopBottomPanel::bottom("statusbar")
            .exact_height(24.0)
            .frame(
                Frame::default()
                    .fill(SIDEBAR)
                    .inner_margin(Margin::symmetric(12, 4)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "Native Rust · SQLite: {}",
                            self.db.data_dir.join("komadesk.db").display()
                        ))
                        .size(10.0)
                        .color(DIM),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new("Ctrl+K search · Ctrl+B sidebar · F11 fullscreen")
                                .size(10.0)
                                .color(DIM),
                        );
                    });
                });
            });
    }

    fn draw_toasts(&mut self, ctx: &Context) {
        if self.toasts.is_empty() {
            return;
        }
        let mut y = -16.0;
        for (message, _) in self.toasts.iter().rev().take(4) {
            egui::Area::new(egui::Id::new(format!("toast:{message}:{y}")))
                .order(egui::Order::Foreground)
                .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-16.0, y))
                .show(ctx, |ui| {
                    Frame::default()
                        .fill(ELEVATED)
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .corner_radius(Rounding::same(10))
                        .inner_margin(Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.set_max_width(360.0);
                            ui.label(RichText::new(message).size(12.5).color(TEXT));
                        });
                });
            y -= 48.0;
        }
    }

    fn draw_manga_grid(&mut self, ui: &mut egui::Ui, items: &[MangaSummary], id: &str) {
        if items.is_empty() {
            return;
        }
        let available = ui.available_width();
        let card_w = 158.0;
        let gap = 16.0;
        let cols = (((available + gap) / (card_w + gap)).floor() as usize).max(1);
        for (row, chunk) in items.chunks(cols).enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for item in chunk {
                    self.draw_manga_card(ui, item, card_w);
                }
            });
            if row < items.len().div_ceil(cols) {
                ui.add_space(18.0);
            }
        }
        let _ = id;
    }

    fn draw_manga_card(&mut self, ui: &mut egui::Ui, item: &MangaSummary, width: f32) {
        let cover_h = width * 1.5;
        ui.allocate_ui_with_layout(
            Vec2::new(width, cover_h + 64.0),
            Layout::top_down(Align::LEFT),
            |ui| {
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(width, cover_h), Sense::click());
                let painter = ui.painter();
                painter.rect_filled(rect, Rounding::same(10), SURFACE);
                if let Some(texture) =
                    self.texture_for(&item.cover_url, &item.fallback_cover, item.source)
                {
                    painter.image(
                        texture.id(),
                        rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                } else {
                    painter.text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        if self.image_pending.contains(&item.cover_url) {
                            "Loading…"
                        } else {
                            "No cover"
                        },
                        egui::FontId::proportional(12.0),
                        DIM,
                    );
                }
                if response.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                painter.rect_stroke(
                    rect,
                    Rounding::same(10),
                    Stroke::new(
                        if response.hovered() { 1.6_f32 } else { 1.0_f32 },
                        if response.hovered() { ACCENT_HOVER } else { BORDER },
                    ),
                    egui::StrokeKind::Outside,
                );
                let badge_rect = Rect::from_min_size(
                    Pos2::new(rect.left() + 7.0, rect.top() + 7.0),
                    Vec2::new(34.0, 20.0),
                );
                painter.rect_filled(
                    badge_rect,
                    Rounding::same(5),
                    Color32::from_rgba_unmultiplied(11, 13, 16, 225),
                );
                painter.text(
                    badge_rect.center(),
                    Align2::CENTER_CENTER,
                    item.source.badge(),
                    egui::FontId::monospace(10.0),
                    Color32::from_rgb(
                        item.source.accent_rgb()[0],
                        item.source.accent_rgb()[1],
                        item.source.accent_rgb()[2],
                    ),
                );
                if item.in_library && item.unread_count > 0 {
                    let unread_rect = Rect::from_min_size(
                        Pos2::new(rect.right() - 38.0, rect.top() + 7.0),
                        Vec2::new(31.0, 20.0),
                    );
                    painter.rect_filled(unread_rect, Rounding::same(5), ACCENT);
                    painter.text(
                        unread_rect.center(),
                        Align2::CENTER_CENTER,
                        format!("{}", item.unread_count),
                        egui::FontId::monospace(10.0),
                        Color32::WHITE,
                    );
                }
                if response.clicked() {
                    self.open_detail(item.clone());
                }
                response.on_hover_text(format!(
                    "{}\n{} · {}\n{}",
                    item.title,
                    item.source.name(),
                    item.format,
                    item.latest_chapter_text
                ));

                ui.add_space(5.0);
                let title = truncate_chars(&item.title, 42);
                ui.add(
                    egui::Label::new(RichText::new(title).size(12.5).strong().color(TEXT)).wrap(),
                );
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&item.latest_chapter_text)
                            .size(10.5)
                            .monospace()
                            .color(if item.in_library { ACCENT_HOVER } else { MUTED }),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(&item.format).size(9.5).color(DIM));
                    });
                });
                let lib_label = if item.in_library {
                    "✓ In Library"
                } else {
                    "+ Library"
                };
                if ui
                    .add(
                        egui::Button::new(RichText::new(lib_label).size(10.5).color(
                            if item.in_library {
                                Color32::from_rgb(52, 211, 153)
                            } else {
                                MUTED
                            },
                        ))
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE),
                    )
                    .clicked()
                {
                    if item.in_library {
                        if item.id > 0 {
                            let _ = self.db.remove_from_library(item.id);
                            self.toast("Removed from library");
                        }
                    } else {
                        let category = if item.format == "Manhwa" || item.format == "Manhua" {
                            "Manhwa / Manhua"
                        } else {
                            "Default"
                        };
                        let _ = self
                            .db
                            .add_to_library(item, ReadingStatus::Reading, category);
                        self.toast("Added to library");
                    }
                    self.refresh_library();
                }
            },
        );
    }

    fn draw_discover(&mut self, ui: &mut egui::Ui) {
        let cached_pool = self.db.cached_all_summaries(180);
        let live_today = suggest::rank_trending_feeds(
            &self.trending_popular,
            &self.trending_latest,
            &cached_pool,
            TrendingTimeframe::Today,
            None,
        );

        let featured: Vec<(SourceId, String, String, String, String, String, String, String)> = live_today
            .iter()
            .filter(|r| r.manga.is_live)
            .take(5)
            .map(|r| {
                let m = &r.manga;
                let subtitle = format!(
                    "{} · {} · {}",
                    m.source.name(),
                    r.reason,
                    m.latest_chapter_text
                );
                let desc = if m.description.trim().is_empty() {
                    format!("Live on {} · {}", m.source.name(), m.latest_chapter_text)
                } else {
                    truncate_chars(&m.description, 220)
                };
                (
                    m.source,
                    m.slug.clone(),
                    m.title.clone(),
                    m.cover_url.clone(),
                    m.fallback_cover.clone(),
                    subtitle,
                    desc,
                    m.latest_chapter_text.clone(),
                )
            })
            .collect();

        if featured.is_empty() {
            Frame::default()
                .fill(SURFACE)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .corner_radius(Rounding::same(16))
                .inner_margin(Margin::same(22))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if self.trending_loading {
                            ui.spinner();
                            ui.label(
                                RichText::new("Fetching live trending spotlight from sources…")
                                    .size(13.5)
                                    .color(MUTED),
                            );
                        } else {
                            ui.label(
                                RichText::new("No live spotlight loaded yet.")
                                    .size(13.5)
                                    .color(MUTED),
                            );
                            if ui.button("⟳ Fetch Live").clicked() {
                                self.reload_trending();
                            }
                        }
                    });
                });
        } else {
            if self.hero_index >= featured.len() {
                self.hero_index = 0;
            }
            if self.last_hero_tick.elapsed() > Duration::from_secs(11) {
                self.last_hero_tick = Instant::now();
                self.hero_index = (self.hero_index + 1) % featured.len();
            }
            let hero = featured[self.hero_index].clone();

            Frame::default()
                .fill(SURFACE)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .corner_radius(Rounding::same(16))
                .inner_margin(Margin::same(22))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_max_width((ui.available_width() - 210.0).max(320.0));
                            ui.horizontal(|ui| {
                                source_badge(ui, hero.0);
                                ui.label(
                                    RichText::new("LIVE SPOTLIGHT")
                                        .size(10.5)
                                        .strong()
                                        .color(ACCENT_HOVER),
                                );
                            });
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(&hero.2)
                                    .size(26.0)
                                    .strong()
                                    .color(Color32::WHITE),
                            );
                            ui.add_space(4.0);
                            ui.label(RichText::new(&hero.5).size(12.0).color(MUTED));
                            ui.add_space(10.0);
                            ui.add(
                                egui::Label::new(RichText::new(&hero.6).size(13.0).color(TEXT)).wrap(),
                            );
                            ui.add_space(16.0);
                            ui.horizontal(|ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(format!("▶  Open {}", hero.7))
                                                .strong()
                                                .color(Color32::WHITE),
                                        )
                                        .fill(ACCENT)
                                        .min_size(Vec2::new(150.0, 36.0)),
                                    )
                                    .clicked()
                                {
                                    self.open_detail_key(hero.0, &hero.1, None);
                                }
                                if ui
                                    .add(
                                        egui::Button::new("Series Details")
                                            .min_size(Vec2::new(120.0, 36.0)),
                                    )
                                    .clicked()
                                {
                                    self.open_detail_key(hero.0, &hero.1, None);
                                }
                                for i in 0..featured.len() {
                                    let active = i == self.hero_index;
                                    let (rect, response) = ui.allocate_exact_size(
                                        Vec2::new(if active { 24.0 } else { 8.0 }, 8.0),
                                        Sense::click(),
                                    );
                                    ui.painter().rect_filled(
                                        rect,
                                        Rounding::same(4),
                                        if active { ACCENT } else { DIM },
                                    );
                                    if response.clicked() {
                                        self.hero_index = i;
                                        self.last_hero_tick = Instant::now();
                                    }
                                }
                            });
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::new(150.0, 225.0), Sense::hover());
                            if let Some(tex) = self.texture_for(&hero.3, &hero.4, hero.0) {
                                ui.painter().image(
                                    tex.id(),
                                    rect,
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            } else {
                                ui.painter().rect_filled(rect, Rounding::same(10), ELEVATED);
                            }
                            ui.painter().rect_stroke(
                                rect,
                                Rounding::same(10),
                                Stroke::new(1.0_f32, BORDER),
                                egui::StrokeKind::Outside,
                            );
                        });
                    });
                });
        }

        ui.add_space(22.0);
        if !self.progress_entries.is_empty() {
            section_header(ui, "Continue Reading", "Jump back to your exact page");
            let entries = self.progress_entries.clone();
            ui.horizontal_wrapped(|ui| {
                for entry in entries.iter().take(4) {
                    self.draw_progress_card(ui, entry);
                }
            });
            ui.add_space(22.0);
        }

        ui.horizontal(|ui| {
            section_header(
                ui,
                "Trending Today",
                "Live popularity & fresh chapter drops across sources",
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Full Charts →").clicked() {
                    self.view = View::Trending;
                }
                if ui.button("Refresh").clicked() {
                    self.reload_trending();
                }
            });
        });
        ui.add_space(8.0);
        if self.trending_loading && live_today.is_empty() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Loading live trending feeds…");
            });
        } else {
            ScrollArea::horizontal()
                .id_salt("discover-trending-today-scroll")
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                .show(ui, |ui| {
                    ui.set_min_height(310.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 14.0;
                        for entry in live_today.iter().take(14) {
                            ui.vertical(|ui| {
                                ui.set_width(176.0);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("#{}", entry.rank))
                                            .size(11.5)
                                            .strong()
                                            .monospace()
                                            .color(ACCENT_HOVER),
                                    );
                                    ui.label(
                                        RichText::new(truncate_chars(&entry.reason, 22))
                                            .size(10.5)
                                            .color(MUTED),
                                    );
                                });
                                self.draw_manga_card(ui, &entry.manga, 176.0);
                            });
                        }
                    });
                });
        }
        ui.add_space(22.0);

        ui.horizontal(|ui| {
            section_header(
                ui,
                "Browse Catalog",
                "Live MangaDex, MangaKatana, MangaGeko, MangaHere, MangaFreak & MangaFox",
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Explore all →").clicked() {
                    self.browse_source = None;
                    self.view = View::Browse;
                    self.reload_browse();
                }
                if ui.button("Refresh").clicked() {
                    self.reload_browse();
                }
            });
        });
        ui.add_space(8.0);
        if self.browse_loading && self.browse_items.is_empty() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Loading live catalogs…");
            });
        } else {
            let items = self.browse_items.clone();
            self.draw_manga_grid(ui, &items, "discover-grid");
        }

        // Personalized "Suggested For You" section (genre, author & synopsis scoring)
        let mut pool = self.trending_popular.clone();
        pool.extend(self.trending_latest.clone());
        pool.extend(self.browse_items.clone());
        pool.extend(cached_pool);
        let suggestions = suggest::compute_suggestions(&pool, &self.library_entries, None, 12);
        if !suggestions.is_empty() {
            ui.add_space(22.0);
            section_header(
                ui,
                "Suggested For You",
                "Personalized picks scored from your library's genres, authors & themes",
            );
            ScrollArea::horizontal()
                .id_salt("discover-suggested-scroll")
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                .show(ui, |ui| {
                    ui.set_min_height(310.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 14.0;
                        for s in &suggestions {
                            ui.vertical(|ui| {
                                ui.set_width(176.0);
                                self.draw_manga_card(ui, &s.manga, 176.0);
                                ui.label(
                                    RichText::new(truncate_chars(&s.reason, 26))
                                        .size(10.5)
                                        .color(ACCENT_HOVER),
                                );
                            });
                        }
                    });
                });
        }
    }

    fn draw_trending(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            section_header(
                ui,
                "Trending & Popularity Charts",
                "Live popular + latest rankings across all 6 sources",
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("⟳ Refresh Live").clicked() {
                    self.reload_trending();
                }
            });
        });
        ui.add_space(8.0);

        ui.horizontal_wrapped(|ui| {
            for tf in TrendingTimeframe::all() {
                let active = self.trending_timeframe == tf;
                let btn = egui::Button::new(
                    RichText::new(tf.label())
                        .size(12.0)
                        .color(if active { Color32::WHITE } else { MUTED }),
                )
                .fill(if active { ACCENT } else { SURFACE })
                .stroke(Stroke::new(1.0_f32, BORDER));
                if ui.add(btn).clicked() {
                    self.trending_timeframe = tf;
                }
            }
            ui.separator();
            let all_active = self.trending_source.is_none();
            if ui
                .add(
                    egui::Button::new(RichText::new("All Sources").size(12.0))
                        .fill(if all_active { ELEVATED } else { SURFACE }),
                )
                .clicked()
            {
                self.trending_source = None;
            }
            for src in SourceId::all() {
                let active = self.trending_source == Some(src);
                if ui
                    .add(
                        egui::Button::new(RichText::new(src.name()).size(12.0))
                            .fill(if active { ELEVATED } else { SURFACE }),
                    )
                    .clicked()
                {
                    self.trending_source = Some(src);
                }
            }
        });
        ui.add_space(14.0);

        if self.trending_loading && self.trending_popular.is_empty() && self.trending_latest.is_empty()
        {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Fetching live popular & latest feeds from sources…");
            });
            return;
        }

        let cached_pool = self.db.cached_all_summaries(200);
        let ranked = suggest::rank_trending_feeds(
            &self.trending_popular,
            &self.trending_latest,
            &cached_pool,
            self.trending_timeframe,
            self.trending_source,
        );

        if ranked.is_empty() {
            empty_state(
                ui,
                "No trending titles yet",
                "Press Refresh Live to fetch live rankings.",
            );
            return;
        }

        let live_sources_label: Vec<&str> = self
            .trending_statuses
            .iter()
            .filter(|s| s.live)
            .map(|s| s.source.name())
            .collect();
        let blurb = match self.trending_timeframe {
            TrendingTimeframe::Today => "Fresh chapters dropped in the last 24h, ranked by update velocity.",
            TrendingTimeframe::ThisMonth => "Hottest active titles over the last 31 days across live sources.",
            TrendingTimeframe::ThisYear => "Highest-rated and deepest live series across the year.",
            TrendingTimeframe::AllTime => "Lifetime popularity, rating & chapter depth across sources.",
        };
        ui.label(
            RichText::new(format!(
                "{} · {} ranked · Live sources: {}",
                blurb,
                ranked.len(),
                if live_sources_label.is_empty() {
                    "None".to_string()
                } else {
                    live_sources_label.join(", ")
                },
            ))
            .size(11.5)
            .color(MUTED),
        );
        ui.add_space(12.0);

        // Top 3 Spotlight Podium
        if ranked.len() >= 3 {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(14.0, 14.0);
                for entry in ranked.iter().take(3) {
                    let (medal_color, medal_label) = match entry.rank {
                        1 => (Color32::from_rgb(251, 191, 36), "#1 GOLD"),
                        2 => (Color32::from_rgb(203, 213, 225), "#2 SILVER"),
                        _ => (Color32::from_rgb(251, 146, 60), "#3 BRONZE"),
                    };
                    Frame::default()
                        .fill(SURFACE)
                        .stroke(Stroke::new(1.2_f32, medal_color.linear_multiply(0.55)))
                        .corner_radius(Rounding::same(14))
                        .inner_margin(Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_width(310.0);
                            ui.horizontal(|ui| {
                                let (rect, resp) =
                                    ui.allocate_exact_size(Vec2::new(82.0, 122.0), Sense::click());
                                if let Some(tex) = self.texture_for(
                                    &entry.manga.cover_url,
                                    &entry.manga.fallback_cover,
                                    entry.manga.source,
                                ) {
                                    ui.painter().image(
                                        tex.id(),
                                        rect,
                                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                        Color32::WHITE,
                                    );
                                } else {
                                    ui.painter().rect_filled(rect, Rounding::same(8), ELEVATED);
                                }
                                if resp.clicked() {
                                    self.open_detail(entry.manga.clone());
                                }
                                ui.vertical(|ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(medal_label)
                                                .size(11.0)
                                                .strong()
                                                .monospace()
                                                .color(medal_color),
                                        );
                                        source_badge(ui, entry.manga.source);
                                    });
                                    ui.add_space(4.0);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(truncate_chars(&entry.manga.title, 34))
                                                .size(14.0)
                                                .strong()
                                                .color(Color32::WHITE),
                                        )
                                        .wrap(),
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "{}% · {}",
                                            entry.score_pct, entry.reason
                                        ))
                                        .size(11.0)
                                        .color(ACCENT_HOVER),
                                    );
                                    ui.add_space(6.0);
                                    if ui.button("Open Series →").clicked() {
                                        self.open_detail(entry.manga.clone());
                                    }
                                });
                            });
                        });
                }
            });
            ui.add_space(18.0);
        }

        let rest_start = if ranked.len() >= 3 { 3 } else { 0 };
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(14.0, 16.0);
            for entry in ranked.iter().skip(rest_start).take(24) {
                Frame::default()
                    .fill(SURFACE)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .corner_radius(Rounding::same(12))
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("#{}", entry.rank))
                                        .size(12.0)
                                        .strong()
                                        .monospace()
                                        .color(ACCENT_HOVER),
                                );
                                ui.label(
                                    RichText::new(format!("{}% · {}", entry.score_pct, entry.age_label))
                                        .size(10.5)
                                        .color(MUTED),
                                );
                            });
                            self.draw_manga_card(ui, &entry.manga, 164.0);
                        });
                    });
            }
        });
    }

    fn draw_progress_card(&mut self, ui: &mut egui::Ui, entry: &ProgressEntry) {
        Frame::default()
            .fill(SURFACE)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .corner_radius(Rounding::same(12))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(300.0);
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(62.0, 90.0), Sense::hover());
                    if let Some(tex) = self.texture_for(
                        &entry.manga.cover_url,
                        &entry.manga.fallback_cover,
                        entry.manga.source,
                    ) {
                        ui.painter().image(
                            tex.id(),
                            rect,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                    ui.vertical(|ui| {
                        ui.set_min_width(210.0);
                        source_badge(ui, entry.manga.source);
                        ui.add(
                            egui::Label::new(
                                RichText::new(truncate_chars(&entry.manga.title, 32))
                                    .strong()
                                    .color(TEXT),
                            )
                            .wrap(),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{} · page {}/{}",
                                entry.chapter_label,
                                entry.page_index + 1,
                                entry.total_pages
                            ))
                            .size(11.0)
                            .color(ACCENT_HOVER),
                        );
                        let pct = ((entry.page_index + 1) as f32 / entry.total_pages.max(1) as f32)
                            .clamp(0.0, 1.0);
                        ui.add(
                            egui::ProgressBar::new(pct)
                                .desired_width(200.0)
                                .fill(ACCENT),
                        );
                        if ui.button("▶ Resume").clicked() {
                            let summary = entry.manga.clone();
                            if let Some(detail) =
                                self.db.load_detail_from_db(summary.source, &summary.slug)
                            {
                                let idx = detail
                                    .chapters
                                    .iter()
                                    .position(|c| c.external_id == entry.chapter_external_id)
                                    .unwrap_or(0);
                                self.open_reader(detail, idx);
                            }
                        }
                    });
                });
            });
    }

    fn draw_browse(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("Browse Sources")
                    .size(22.0)
                    .strong()
                    .color(TEXT),
            );
            ui.add_space(12.0);
            if ui
                .selectable_label(self.browse_source.is_none(), "All Sources")
                .clicked()
            {
                self.browse_source = None;
                self.browse_page = 1;
                self.reload_browse();
            }
            for id in SourceId::all() {
                if ui
                    .selectable_label(
                        self.browse_source == Some(id),
                        RichText::new(id.name()).color(Color32::from_rgb(
                            id.accent_rgb()[0],
                            id.accent_rgb()[1],
                            id.accent_rgb()[2],
                        )),
                    )
                    .clicked()
                {
                    self.browse_source = Some(id);
                    self.browse_page = 1;
                    self.reload_browse();
                }
            }
            ui.add_space(12.0);
            if ui
                .selectable_label(self.browse_mode == "popular", "🔥 Popular")
                .clicked()
            {
                self.browse_mode = "popular".into();
                self.browse_page = 1;
                self.reload_browse();
            }
            if ui
                .selectable_label(self.browse_mode == "latest", "🕒 Latest")
                .clicked()
            {
                self.browse_mode = "latest".into();
                self.browse_page = 1;
                self.reload_browse();
            }
            if ui.button("⟳ Refresh").clicked() {
                self.reload_browse();
            }
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            for status in &self.browse_statuses {
                ui.label(
                    RichText::new(format!(
                        "● {} {} · {} titles",
                        status.source.badge(),
                        if status.live {
                            format!("LIVE {}ms", status.latency_ms)
                        } else {
                            "CACHED".to_string()
                        },
                        status.count
                    ))
                    .size(10.5)
                    .monospace()
                    .color(if status.live { MUTED } else { DIM }),
                )
                .on_hover_text(&status.note);
            }
        });
        if !self.browse_query.is_empty() {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "Results for \"{}\" ({})",
                        self.browse_query,
                        self.browse_items.len()
                    ))
                    .color(MUTED),
                );
                if ui.button("✕ Clear").clicked() {
                    self.browse_query.clear();
                    self.search_input.clear();
                    self.browse_page = 1;
                    self.reload_browse();
                }
            });
        }
        ui.add_space(10.0);
        if self.browse_loading {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Loading live source pages…");
            });
        }
        if self.browse_items.is_empty() && !self.browse_loading {
            empty_state(
                ui,
                "No titles found",
                "Try another source, search term or page.",
            );
            return;
        }
        let items = self.browse_items.clone();
        self.draw_manga_grid(ui, &items, "browse-grid");
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(self.browse_page > 1, egui::Button::new("← Previous"))
                .clicked()
            {
                self.browse_page = self.browse_page.saturating_sub(1).max(1);
                self.reload_browse();
            }
            ui.label(format!("Page {}", self.browse_page).as_str());
            if ui.button("Next →").clicked() {
                self.browse_page += 1;
                self.reload_browse();
            }
        });
    }

    fn draw_library(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("My Library").size(22.0).strong().color(TEXT));
            ui.label(
                RichText::new(format!(
                    "{} series · {} unread",
                    self.library_entries.len(),
                    self.db.total_unread()
                ))
                .color(MUTED),
            );
            ui.add_space(12.0);
            if ui.button("⟳ Check Updates").clicked() {
                let entries = self.library_entries.clone();
                let mut count = 0;
                for entry in entries.iter().take(12) {
                    let config = self.source_config(entry.summary.source);
                    let _ = self.worker.jobs.send(Job::LoadDetail {
                        config,
                        slug: entry.summary.slug.clone(),
                    });
                    count += 1;
                }
                self.toast(format!("Checking {count} library series live…"));
            }
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if ui
                .selectable_label(self.library_tab.is_none(), "All")
                .clicked()
            {
                self.library_tab = None;
            }
            for status in ReadingStatus::all() {
                let count = self
                    .library_entries
                    .iter()
                    .filter(|e| e.summary.reading_status == status)
                    .count();
                if ui
                    .selectable_label(
                        self.library_tab == Some(status),
                        format!("{} ({count})", status.label()),
                    )
                    .clicked()
                {
                    self.library_tab = Some(status);
                }
            }
            ui.add_space(12.0);
            ui.label("Filter:");
            ui.add(
                egui::TextEdit::singleline(&mut self.library_query)
                    .desired_width(180.0)
                    .hint_text("title or author"),
            );
        });
        ui.add_space(12.0);
        let query = self.library_query.to_ascii_lowercase();
        let entries: Vec<LibraryEntry> = self
            .library_entries
            .iter()
            .filter(|e| {
                self.library_tab
                    .map(|tab| e.summary.reading_status == tab)
                    .unwrap_or(true)
            })
            .filter(|e| {
                query.is_empty()
                    || e.summary.title.to_ascii_lowercase().contains(&query)
                    || e.summary.author.to_ascii_lowercase().contains(&query)
            })
            .cloned()
            .collect();
        if entries.is_empty() {
            empty_state(
                ui,
                "No series in this view",
                "Browse sources and add titles to your native library.",
            );
            return;
        }
        let summaries: Vec<MangaSummary> = entries.iter().map(|e| e.summary.clone()).collect();
        self.draw_manga_grid(ui, &summaries, "library-grid");
    }

    fn draw_updates(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Chapter Updates")
                    .size(22.0)
                    .strong()
                    .color(TEXT),
            );
            if ui.button("⟳ Check Library Updates").clicked() {
                let entries = self.library_entries.clone();
                let mut count = 0;
                for entry in entries.iter().take(15) {
                    let config = self.source_config(entry.summary.source);
                    let _ = self.worker.jobs.send(Job::LoadDetail {
                        config,
                        slug: entry.summary.slug.clone(),
                    });
                    count += 1;
                }
                self.toast(format!("Checking {count} library series live…"));
            }
        });
        ui.add_space(12.0);
        let mut rows: Vec<(MangaSummary, Chapter)> = Vec::new();
        for entry in &self.library_entries {
            if let Ok(chapters) = self.db.get_chapters(entry.summary.id) {
                for chapter in chapters.into_iter().take(6) {
                    rows.push((entry.summary.clone(), chapter));
                }
            }
        }
        rows.sort_by(|a, b| {
            b.1.number
                .partial_cmp(&a.1.number)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        if rows.is_empty() {
            empty_state(
                ui,
                "No updates yet",
                "Add series and sync their chapter lists.",
            );
            return;
        }
        for (manga, chapter) in rows.into_iter().take(80) {
            Frame::default()
                .fill(SURFACE)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::new(40.0, 56.0), Sense::hover());
                        if let Some(tex) =
                            self.texture_for(&manga.cover_url, &manga.fallback_cover, manga.source)
                        {
                            ui.painter().image(
                                tex.id(),
                                rect,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        }
                        ui.vertical(|ui| {
                            ui.set_min_width(420.0);
                            ui.label(
                                RichText::new(truncate_chars(&manga.title, 52))
                                    .strong()
                                    .color(if chapter.is_read { DIM } else { TEXT }),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "{} · {} · {}",
                                    chapter.label,
                                    manga.source.name(),
                                    chapter.published_text
                                ))
                                .size(11.0)
                                .color(MUTED),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button("Read").clicked() {
                                if let Some(detail) =
                                    self.db.load_detail_from_db(manga.source, &manga.slug)
                                {
                                    let idx = detail
                                        .chapters
                                        .iter()
                                        .position(|c| c.external_id == chapter.external_id)
                                        .unwrap_or(0);
                                    self.open_reader(detail, idx);
                                }
                            }
                            let label = if chapter.is_read {
                                "✓ Read"
                            } else {
                                "Mark Read"
                            };
                            if ui.button(label).clicked() {
                                let _ = self.db.set_chapter_read(
                                    manga.id,
                                    &chapter.external_id,
                                    !chapter.is_read,
                                );
                                self.refresh_library();
                            }
                        });
                    });
                });
            ui.add_space(6.0);
        }
    }

    fn draw_history(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Reading History")
                    .size(22.0)
                    .strong()
                    .color(TEXT),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Clear History").clicked() {
                    let _ = self.db.clear_history();
                    self.history_entries.clear();
                    self.toast("Reading history cleared");
                }
            });
        });
        ui.add_space(12.0);
        if self.history_entries.is_empty() {
            empty_state(
                ui,
                "No reading history yet",
                "Open any chapter — progress and history save automatically.",
            );
            return;
        }
        let entries = self.history_entries.clone();
        for entry in entries {
            Frame::default()
                .fill(SURFACE)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .inner_margin(Margin::symmetric(12, 9))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::new(46.0, 66.0), Sense::hover());
                        if let Some(tex) = self.texture_for(
                            &entry.manga.cover_url,
                            &entry.manga.fallback_cover,
                            entry.manga.source,
                        ) {
                            ui.painter().image(
                                tex.id(),
                                rect,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        }
                        ui.vertical(|ui| {
                            ui.set_min_width(380.0);
                            ui.label(
                                RichText::new(truncate_chars(&entry.manga.title, 52))
                                    .strong()
                                    .color(TEXT),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "{} · page {}/{} · {}",
                                    entry.chapter_label,
                                    entry.page_index + 1,
                                    entry.total_pages,
                                    format_timestamp(&entry.read_at)
                                ))
                                .size(11.0)
                                .color(MUTED),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button("▶ Resume").clicked() {
                                if let Some(detail) = self
                                    .db
                                    .load_detail_from_db(entry.manga.source, &entry.manga.slug)
                                {
                                    let idx = detail
                                        .chapters
                                        .iter()
                                        .position(|c| c.external_id == entry.chapter_external_id)
                                        .unwrap_or(0);
                                    self.open_reader(detail, idx);
                                }
                            }
                            if ui.small_button("🗑").clicked() {
                                let _ = self.db.delete_history(entry.id);
                                self.history_entries.retain(|h| h.id != entry.id);
                            }
                        });
                    });
                });
            ui.add_space(6.0);
        }
    }

    fn draw_settings(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new("Sources & Settings")
                .size(22.0)
                .strong()
                .color(TEXT),
        );
        ui.label(
            RichText::new(
                "Native Rust connector · SQLite persistence · direct CDN requests with per-source Referer headers",
            )
            .size(11.5)
            .color(MUTED),
        );
        ui.add_space(8.0);
        if ui.button("⟳ Test All Live Sources").clicked() {
            let _ = self.worker.jobs.send(Job::Ping {
                configs: self.source_configs.clone(),
            });
            self.toast("Testing all 6 live sources…");
        }
        ui.add_space(12.0);

        let mut save_config: Option<SourceConfig> = None;
        for config in self.source_configs.iter_mut() {
            Frame::default()
                .fill(SURFACE)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .corner_radius(Rounding::same(12))
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                        ui.painter().rect_filled(
                            rect,
                            Rounding::same(8),
                            Color32::from_rgba_unmultiplied(
                                config.id.accent_rgb()[0],
                                config.id.accent_rgb()[1],
                                config.id.accent_rgb()[2],
                                45,
                            ),
                        );
                        ui.painter().text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            config.id.badge(),
                            egui::FontId::monospace(13.0),
                            Color32::from_rgb(
                                config.id.accent_rgb()[0],
                                config.id.accent_rgb()[1],
                                config.id.accent_rgb()[2],
                            ),
                        );
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{} · {} · {}ms",
                                    config.id.name(),
                                    config.status.to_uppercase(),
                                    config.latency_ms
                                ))
                                .strong()
                                .color(TEXT),
                            );
                            ui.label(
                                RichText::new(if config.status_note.is_empty() {
                                    config.id.alias().to_string()
                                } else {
                                    config.status_note.clone()
                                })
                                .size(10.5)
                                .color(DIM),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.checkbox(&mut config.enabled, "Enabled");
                        });
                    });
                    ui.add_space(8.0);
                    egui::Grid::new(format!("source-config-{}", config.id.as_str()))
                        .num_columns(2)
                        .spacing([12.0, 8.0])
                        .show(ui, |ui| {
                            ui.label("Base / mirror URL");
                            ui.add(
                                egui::TextEdit::singleline(&mut config.base_url)
                                    .desired_width(440.0)
                                    .font(egui::TextStyle::Monospace),
                            );
                            ui.end_row();
                            ui.label("Image Referer header");
                            ui.add(
                                egui::TextEdit::singleline(&mut config.referer_url)
                                    .desired_width(440.0)
                                    .font(egui::TextStyle::Monospace),
                            );
                            ui.end_row();
                            if config.id == SourceId::MangaDex {
                                ui.label("API URL");
                                ui.add(
                                    egui::TextEdit::singleline(&mut config.api_url)
                                        .desired_width(440.0)
                                        .font(egui::TextStyle::Monospace),
                                );
                                ui.end_row();
                            }
                        });
                    if ui.button("Save Source").clicked() {
                        save_config = Some(config.clone());
                    }
                });
            ui.add_space(10.0);
        }
        if let Some(config) = save_config {
            let name = config.name.clone();
            let _ = self.db.save_source_config(&config);
            self.source_configs = self.db.source_configs();
            self.toast(format!("{name} configuration saved"));
        }

        ui.add_space(14.0);
        ui.label(
            RichText::new("Default Reader Preferences")
                .size(17.0)
                .strong()
                .color(TEXT),
        );
        Frame::default()
            .fill(SURFACE)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                draw_reader_settings_controls(ui, &mut self.settings);
                if ui.button("Save Reader Preferences").clicked() {
                    let _ = self.db.save_reader_settings(&self.settings);
                    self.toast("Reader preferences saved");
                }
            });

        ui.add_space(14.0);
        ui.label(
            RichText::new("Native Backup")
                .size(17.0)
                .strong()
                .color(TEXT),
        );
        Frame::default()
            .fill(SURFACE)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.label(
                    RichText::new(format!(
                        "Backup file: {}",
                        self.db.data_dir.join("komadesk-backup.json").display()
                    ))
                    .size(11.0)
                    .monospace()
                    .color(MUTED),
                );
                ui.horizontal(|ui| {
                    if ui.button("Export JSON Backup").clicked() {
                        match self.db.export_backup(&self.settings) {
                            Ok(path) => self.toast(format!("Exported to {}", path.display())),
                            Err(err) => self.toast(format!("Export failed: {err}")),
                        }
                    }
                    if ui.button("Import JSON Backup").clicked() {
                        match self.db.import_backup() {
                            Ok(count) => {
                                self.refresh_library();
                                self.toast(format!("Imported {count} series"));
                            }
                            Err(err) => self.toast(format!("Import failed: {err}")),
                        }
                    }
                });
            });
    }

    fn draw_detail(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button("← Back").clicked() {
                self.view = self.previous_view;
            }
            if let Some(detail) = &self.detail {
                ui.label(
                    RichText::new(format!(
                        "{} · {}",
                        detail.summary.source.alias(),
                        detail.live_mode.to_uppercase()
                    ))
                    .size(11.0)
                    .monospace()
                    .color(DIM),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("⟳ Refresh Chapters").clicked() {
                    let source = self.detail_source;
                    let slug = self.detail_slug.clone();
                    self.detail_loading = true;
                    let config = self.source_config(source);
                    let _ = self.worker.jobs.send(Job::LoadDetail { config, slug });
                }
            });
        });
        ui.add_space(10.0);

        if self.detail.is_none() {
            if self.detail_loading {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Loading series from source…");
                });
            } else {
                empty_state(
                    ui,
                    "Unable to load series",
                    self.detail_error
                        .as_deref()
                        .unwrap_or("The source returned an error."),
                );
            }
            return;
        }
        let detail = self.detail.clone().unwrap();
        let last_progress = self
            .db
            .last_progress_for_manga(detail.summary.id)
            .ok()
            .flatten();
        let resume_idx = Self::resume_target(&detail, last_progress.as_ref());

        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(180.0, 270.0), Sense::hover());
            if let Some(tex) = self.texture_for(
                &detail.summary.cover_url,
                &detail.summary.fallback_cover,
                detail.summary.source,
            ) {
                ui.painter().image(
                    tex.id(),
                    rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            ui.painter().rect_stroke(
                rect,
                Rounding::same(12),
                Stroke::new(1.0_f32, BORDER),
                egui::StrokeKind::Outside,
            );

            ui.vertical(|ui| {
                ui.set_max_width((ui.available_width() - 210.0).max(340.0));
                ui.horizontal(|ui| {
                    source_badge(ui, detail.summary.source);
                    ui.label(
                        RichText::new(&detail.summary.status)
                            .size(11.0)
                            .color(Color32::from_rgb(52, 211, 153)),
                    );
                    ui.label(
                        RichText::new(&detail.summary.format)
                            .size(11.0)
                            .color(MUTED),
                    );
                    ui.label(
                        RichText::new(format!("★ {:.1}", detail.summary.rating))
                            .size(11.0)
                            .color(Color32::from_rgb(251, 191, 36)),
                    );
                });
                ui.add_space(6.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(&detail.summary.title)
                            .size(26.0)
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .wrap(),
                );
                if !detail.alt_titles.is_empty() {
                    ui.label(
                        RichText::new(truncate_chars(&detail.alt_titles, 110))
                            .size(11.0)
                            .color(DIM),
                    );
                }
                ui.label(
                    RichText::new(format!(
                        "Author: {} · {} chapters · {}{}",
                        detail.summary.author,
                        detail.chapters.len(),
                        detail.live_mode,
                        if detail.summary.in_library {
                            " · In Library"
                        } else {
                            ""
                        }
                    ))
                    .size(11.5)
                    .color(MUTED),
                );
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    if let Some(idx) = resume_idx {
                        let label = last_progress
                            .as_ref()
                            .filter(|p| {
                                detail
                                    .chapters
                                    .get(idx)
                                    .map(|c| c.external_id == p.chapter_external_id)
                                    .unwrap_or(false)
                            })
                            .map(|p| {
                                format!("▶ Continue {} (p.{})", p.chapter_label, p.page_index + 1)
                            })
                            .unwrap_or_else(|| {
                                format!(
                                    "▶ Read {}",
                                    detail
                                        .chapters
                                        .get(idx)
                                        .map(|c| c.label.clone())
                                        .unwrap_or_else(|| "Now".into())
                                )
                            });
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(label).strong().color(Color32::WHITE),
                                )
                                .fill(ACCENT)
                                .min_size(Vec2::new(190.0, 36.0)),
                            )
                            .clicked()
                        {
                            self.open_reader(detail.clone(), idx);
                        }
                    }
                    if detail.summary.in_library {
                        egui::ComboBox::from_id_salt("detail-status")
                            .selected_text(detail.summary.reading_status.label())
                            .width(130.0)
                            .show_ui(ui, |ui| {
                                for status in ReadingStatus::all() {
                                    if ui
                                        .selectable_label(
                                            detail.summary.reading_status == status,
                                            status.label(),
                                        )
                                        .clicked()
                                    {
                                        let _ =
                                            self.db.set_reading_status(detail.summary.id, status);
                                        if let Some(d) = self.detail.as_mut() {
                                            d.summary.reading_status = status;
                                        }
                                        self.refresh_library();
                                    }
                                }
                            });
                        if ui.button("Remove").clicked() {
                            let _ = self.db.remove_from_library(detail.summary.id);
                            if let Some(d) = self.detail.as_mut() {
                                d.summary.in_library = false;
                            }
                            self.refresh_library();
                        }
                    } else if ui.button("＋ Add to Library").clicked() {
                        let cat = if detail.summary.format == "Manhwa"
                            || detail.summary.format == "Manhua"
                        {
                            "Manhwa / Manhua"
                        } else {
                            detail
                                .summary
                                .genres
                                .first()
                                .map(|s| s.as_str())
                                .unwrap_or("Default")
                        };
                        let _ =
                            self.db
                                .add_to_library(&detail.summary, ReadingStatus::Reading, cat);
                        if let Some(d) = self.detail.as_mut() {
                            d.summary.in_library = true;
                            d.summary.reading_status = ReadingStatus::Reading;
                        }
                        self.refresh_library();
                        self.toast("Added to native library");
                    }
                });
                ui.add_space(10.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(truncate_chars(&detail.summary.description, 620))
                            .size(12.0)
                            .color(TEXT),
                    )
                    .wrap(),
                );
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    for genre in detail.summary.genres.iter().take(10) {
                        let _ = ui.small_button(genre);
                    }
                });
            });
        });

        let mut similar_pool = self.trending_popular.clone();
        similar_pool.extend(self.trending_latest.clone());
        similar_pool.extend(self.browse_items.clone());
        similar_pool.extend(self.db.cached_all_summaries(160));
        let similar =
            suggest::compute_suggestions(&similar_pool, &self.library_entries, Some(&detail), 12);
        if !similar.is_empty() {
            ui.add_space(18.0);
            section_header(
                ui,
                "Suggested Like This",
                "Recommendations matched by genres, author & synopsis",
            );
            ScrollArea::horizontal()
                .id_salt("detail-suggested-scroll")
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                .show(ui, |ui| {
                    ui.set_min_height(286.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 14.0;
                        for s in &similar {
                            ui.vertical(|ui| {
                                ui.set_width(160.0);
                                self.draw_manga_card(ui, &s.manga, 160.0);
                                ui.label(
                                    RichText::new(truncate_chars(&s.reason, 24))
                                        .size(10.5)
                                        .color(ACCENT_HOVER),
                                );
                            });
                        }
                    });
                });
        }

        ui.add_space(18.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Chapters").size(17.0).strong().color(TEXT));
            ui.add(
                egui::TextEdit::singleline(&mut self.detail_chapter_filter)
                    .desired_width(170.0)
                    .hint_text("Filter # or title"),
            );
            if ui
                .button(if self.detail_sort_asc {
                    "Oldest first"
                } else {
                    "Newest first"
                })
                .clicked()
            {
                self.detail_sort_asc = !self.detail_sort_asc;
            }
            if ui.button("Mark All Read").clicked() {
                let _ = self.db.mark_all_read(detail.summary.id, true);
                if let Some(d) = self.detail.as_mut() {
                    for ch in &mut d.chapters {
                        ch.is_read = true;
                    }
                }
                self.refresh_library();
            }
            if self.detail_loading {
                ui.spinner();
            }
        });
        ui.add_space(6.0);

        let filter = self.detail_chapter_filter.to_ascii_lowercase();
        let mut chapters = detail.chapters.clone();
        if !filter.is_empty() {
            chapters.retain(|c| {
                c.label.to_ascii_lowercase().contains(&filter)
                    || c.title.to_ascii_lowercase().contains(&filter)
            });
        }
        if self.detail_sort_asc {
            chapters.reverse();
        }
        let total = chapters.len();
        for chapter in chapters {
            Frame::default()
                .fill(if chapter.is_read {
                    Color32::from_rgb(15, 18, 23)
                } else {
                    SURFACE
                })
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let mut read = chapter.is_read;
                        if ui.checkbox(&mut read, "").changed() {
                            let _ = self.db.set_chapter_read(
                                detail.summary.id,
                                &chapter.external_id,
                                read,
                            );
                            if let Some(d) = self.detail.as_mut() {
                                if let Some(ch) = d
                                    .chapters
                                    .iter_mut()
                                    .find(|c| c.external_id == chapter.external_id)
                                {
                                    ch.is_read = read;
                                }
                            }
                            self.refresh_library();
                        }
                        ui.label(
                            RichText::new(format!("{:<9}", chapter.label))
                                .monospace()
                                .size(12.0)
                                .color(if chapter.is_read { DIM } else { ACCENT_HOVER }),
                        );
                        ui.label(
                            RichText::new(truncate_chars(&chapter.title, 60))
                                .color(if chapter.is_read { DIM } else { TEXT }),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button("Open").clicked() {
                                if let Some(idx) = detail
                                    .chapters
                                    .iter()
                                    .position(|c| c.external_id == chapter.external_id)
                                {
                                    self.open_reader(detail.clone(), idx);
                                }
                            }
                            ui.label(RichText::new(&chapter.published_text).size(10.5).color(DIM));
                            if ui.small_button("≤ Read").clicked() {
                                let _ = self.db.mark_up_to_read(detail.summary.id, chapter.number);
                                if let Some(d) = self.detail.as_mut() {
                                    for ch in &mut d.chapters {
                                        if ch.number <= chapter.number {
                                            ch.is_read = true;
                                        }
                                    }
                                }
                                self.refresh_library();
                            }
                        });
                    });
                });
            ui.add_space(2.0);
        }
        if total == 0 {
            empty_state(ui, "No chapters found", "Try Refresh Chapters.");
        }
    }

    fn draw_reader(&mut self, ctx: &Context, reader: &mut ReaderState) {
        if self.settings.auto_hide_hud
            && !reader.hud_pinned
            && !reader.settings_open
            && !reader.help_open
            && reader.last_activity.elapsed() > Duration::from_secs(3)
        {
            reader.hud_visible = false;
        }

        let show_chrome = reader.hud_visible || reader.hud_pinned || reader.settings_open;
        if show_chrome {
            self.draw_reader_topbar(ctx, reader);
            self.draw_reader_bottombar(ctx, reader);
        }
        if reader.settings_open {
            self.draw_reader_settings(ctx, reader);
        }
        if reader.help_open {
            self.draw_reader_help(ctx, reader);
        }

        egui::CentralPanel::default()
            .frame(
                Frame::default()
                    .fill(Color32::from_rgb(5, 6, 8))
                    .inner_margin(0.0),
            )
            .show(ctx, |ui| {
                if reader.loading {
                    ui.centered_and_justified(|ui| {
                        ui.vertical_centered(|ui| {
                            ui.spinner();
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(format!(
                                    "Loading {} · {}…",
                                    reader.manga.source.name(),
                                    reader
                                        .chapter()
                                        .map(|c| c.label.as_str())
                                        .unwrap_or("chapter")
                                ))
                                .color(MUTED),
                            );
                        });
                    });
                    return;
                }
                if reader.pages.is_empty() {
                    ui.centered_and_justified(|ui| {
                        ui.label("No pages available. Press R to reload.");
                    });
                    return;
                }

                if !reader.note.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new(&reader.note)
                                .size(10.5)
                                .monospace()
                                .color(DIM),
                        );
                    });
                }

                let page_count = reader.pages.len();
                let zoom = self.settings.zoom_percent as f32 / 100.0;
                let base_width = (self.settings.max_width_px as f32 * zoom).clamp(360.0, 2200.0);
                let preload = self.settings.preload_count as usize;

                match self.settings.reading_mode {
                    ReadingMode::LongStrip => {
                        let row_height = (base_width * 1.46 + self.settings.page_gap_px as f32)
                            .clamp(420.0, 3200.0);
                        let source = reader.manga.source;
                        let pages = reader.pages.clone();
                        let output = ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show_rows(ui, row_height, page_count, |ui, row_range| {
                                for idx in row_range {
                                    let url = pages[idx].clone();
                                    self.ensure_image(&url, source);
                                    for ahead in 1..=preload {
                                        if let Some(next) = pages.get(idx + ahead) {
                                            self.ensure_image(next, source);
                                        }
                                    }
                                    let width = base_width.min(ui.available_width());
                                    let height =
                                        (row_height - self.settings.page_gap_px as f32).max(120.0);
                                    ui.vertical_centered(|ui| {
                                        let (rect, _) = ui.allocate_exact_size(
                                            Vec2::new(width, height),
                                            Sense::hover(),
                                        );
                                        if let Some(tex) = self.textures.get(&url) {
                                            paint_contain(ui, tex, rect);
                                        } else {
                                            ui.painter().rect_filled(
                                                rect,
                                                Rounding::same(2),
                                                Color32::from_rgb(16, 19, 24),
                                            );
                                            ui.painter().text(
                                                rect.center(),
                                                Align2::CENTER_CENTER,
                                                format!("Page {} loading…", idx + 1),
                                                egui::FontId::proportional(12.0),
                                                DIM,
                                            );
                                        }
                                    });
                                }
                            });
                        let approx = (output.state.offset.y / row_height).floor() as usize;
                        let approx = approx.min(page_count.saturating_sub(1));
                        if approx != reader.current_page {
                            reader.current_page = approx;
                            reader.progress_dirty = true;
                        }
                    }
                    ReadingMode::SinglePage => {
                        let idx = reader.current_page.min(page_count - 1);
                        let url = reader.pages[idx].clone();
                        let source = reader.manga.source;
                        self.ensure_image(&url, source);
                        for ahead in 1..=preload {
                            if let Some(next) = reader.pages.get(idx + ahead) {
                                self.ensure_image(next, source);
                            }
                        }
                        ScrollArea::both()
                            .id_salt("reader-single-scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.centered_and_justified(|ui| {
                                    if let Some(tex) = self.textures.get(&url) {
                                        paint_scaled_image(ui, tex, &self.settings);
                                    } else {
                                        ui.spinner();
                                    }
                                });
                            });
                    }
                    ReadingMode::DoublePage => {
                        let idx = reader.current_page.min(page_count - 1);
                        let mut indices = vec![idx];
                        if !(self.settings.double_page_offset && idx == 0) && idx + 1 < page_count {
                            indices.push(idx + 1);
                        }
                        let source = reader.manga.source;
                        for i in &indices {
                            self.ensure_image(&reader.pages[*i], source);
                        }
                        let rtl = self.settings.reading_direction == ReadingDirection::Rtl;
                        let ordered: Vec<usize> = if rtl && indices.len() == 2 {
                            vec![indices[1], indices[0]]
                        } else {
                            indices.clone()
                        };
                        ScrollArea::both()
                            .id_salt("reader-double-scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.horizontal_centered(|ui| {
                                    for i in ordered {
                                        let url = &reader.pages[i];
                                        if let Some(tex) = self.textures.get(url) {
                                            let max_w = ui.available_width()
                                                / if indices.len() == 2 { 2.05 } else { 1.0 };
                                            let size =
                                                scaled_size(tex.size_vec2(), &self.settings, Some(max_w));
                                            ui.add(egui::Image::new(tex).fit_to_exact_size(size));
                                        } else {
                                            ui.spinner();
                                        }
                                    }
                                });
                            });
                    }
                }
            });

        if !show_chrome && self.settings.show_page_badge {
            egui::Area::new(egui::Id::new("reader-page-pill"))
                .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -14.0))
                .show(ctx, |ui| {
                    Frame::default()
                        .fill(Color32::from_rgba_unmultiplied(0, 0, 0, 190))
                        .corner_radius(Rounding::same(20))
                        .inner_margin(Margin::symmetric(12, 5))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{} / {}",
                                    reader.current_page + 1,
                                    reader.pages.len()
                                ))
                                .monospace()
                                .size(11.0)
                                .color(Color32::WHITE),
                            );
                        });
                });
        }

        ctx.input(|input| {
            if input.pointer.delta() != Vec2::ZERO || input.pointer.any_click() {
                reader.last_activity = Instant::now();
                if !self.settings.auto_hide_hud {
                    reader.hud_visible = true;
                }
            }
        });
    }

    fn draw_reader_topbar(&mut self, ctx: &Context, reader: &mut ReaderState) {
        egui::Area::new(egui::Id::new("reader-topbar"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::ZERO)
            .show(ctx, |ui| {
                let width = ctx.screen_rect().width();
                Frame::default()
                    .fill(Color32::from_rgba_unmultiplied(11, 13, 16, 235))
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .inner_margin(Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_width(width - 24.0);
                        ui.horizontal(|ui| {
                            if ui.button("←").on_hover_text("Back (Esc)").clicked() {
                                self.close_reader();
                            }
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(truncate_chars(&reader.manga.title, 44))
                                        .strong()
                                        .color(Color32::WHITE),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "{} · {} · {}",
                                        reader.manga.source.name(),
                                        reader.chapter().map(|c| c.label.as_str()).unwrap_or(""),
                                        reader.manga.format
                                    ))
                                    .size(10.5)
                                    .color(MUTED),
                                );
                            });
                            ui.add_space(12.0);
                            if ui.button("Older Ch.").clicked() {
                                self.switch_reader_chapter(1);
                            }
                            if ui.button("Newer Ch.").clicked() {
                                self.switch_reader_chapter(-1);
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.button("⚙ Settings").clicked() {
                                    reader.settings_open = !reader.settings_open;
                                }
                                if ui.button("?").clicked() {
                                    reader.help_open = !reader.help_open;
                                }
                                if ui
                                    .button(if reader.hud_pinned {
                                        "📌 Pinned"
                                    } else {
                                        "📌 Pin"
                                    })
                                    .clicked()
                                {
                                    reader.hud_pinned = !reader.hud_pinned;
                                }
                                if ui.button("⛶").on_hover_text("Fullscreen (F11)").clicked() {
                                    let fs =
                                        ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                                    ctx.send_viewport_cmd(ViewportCommand::Fullscreen(!fs));
                                }
                                ui.label(
                                    RichText::new(format!(
                                        "{} / {}",
                                        reader.current_page + 1,
                                        reader.pages.len()
                                    ))
                                    .monospace()
                                    .color(TEXT),
                                );
                            });
                        });
                    });
            });
    }

    fn draw_reader_bottombar(&mut self, ctx: &Context, reader: &mut ReaderState) {
        egui::Area::new(egui::Id::new("reader-bottombar"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -10.0))
            .show(ctx, |ui| {
                let width = (ctx.screen_rect().width() - 80.0).clamp(320.0, 980.0);
                Frame::default()
                    .fill(Color32::from_rgba_unmultiplied(11, 13, 16, 238))
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .corner_radius(Rounding::same(12))
                    .inner_margin(Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        ui.set_width(width);
                        ui.horizontal(|ui| {
                            if ui.button("◀").clicked() {
                                reader.current_page = reader.current_page.saturating_sub(1);
                                reader.progress_dirty = true;
                            }
                            let max_page = reader.pages.len().saturating_sub(1);
                            let mut page = reader.current_page as u32;
                            let slider = Slider::new(&mut page, 0..=max_page as u32)
                                .show_value(false)
                                .text("Page");
                            if ui.add(slider).changed() {
                                reader.current_page = (page as usize).min(max_page);
                                reader.progress_dirty = true;
                            }
                            if ui.button("▶").clicked() {
                                reader.current_page = (reader.current_page + 1).min(max_page);
                                reader.progress_dirty = true;
                            }
                            ui.separator();
                            ui.label(
                                RichText::new(format!(
                                    "{} · {} · {}%",
                                    self.settings.reading_mode.label(),
                                    self.settings.reading_direction.label(),
                                    self.settings.zoom_percent
                                ))
                                .size(10.5)
                                .color(MUTED),
                            );
                        });
                    });
            });
    }

    fn draw_reader_settings(&mut self, ctx: &Context, reader: &mut ReaderState) {
        egui::SidePanel::right("reader-settings")
            .resizable(false)
            .exact_width(310.0)
            .frame(
                Frame::default()
                    .fill(SIDEBAR)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .inner_margin(Margin::same(16)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Reader Settings").strong().color(TEXT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("✕").clicked() {
                            reader.settings_open = false;
                        }
                    });
                });
                ui.separator();
                draw_reader_settings_controls(ui, &mut self.settings);
                if ui.button("Save Preferences").clicked() {
                    let _ = self.db.save_reader_settings(&self.settings);
                    self.toast("Reader preferences saved");
                }
                if ui.button("Reload Chapter Pages").clicked() {
                    if let Some(chapter) = reader.chapter() {
                        let config = self.source_config(reader.manga.source);
                        let _ = self.worker.jobs.send(Job::LoadPages {
                            config,
                            slug: reader.manga.slug.clone(),
                            chapter_id: chapter.external_id.clone(),
                        });
                        reader.loading = true;
                    }
                }
            });
    }

    fn draw_reader_help(&mut self, ctx: &Context, reader: &mut ReaderState) {
        egui::Window::new("Desktop Keyboard Shortcuts")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                let rows = [
                    ("← / →  or  A / D", "Page turn (honors RTL / LTR)"),
                    ("Space / Shift+Space", "Next / previous page"),
                    ("[ / ]", "Older / newer chapter"),
                    ("M", "Cycle Long Strip / Single / Spread"),
                    ("R", "Toggle RTL ↔ LTR"),
                    ("V", "Cycle Fit Width / Height / Original"),
                    ("H", "Show / hide floating HUD"),
                    ("O", "Open settings drawer"),
                    ("F11", "Toggle fullscreen"),
                    ("?", "Show / close this guide"),
                    ("Esc", "Save and return to series"),
                ];
                for (key, desc) in rows {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("{key:<22}"))
                                .monospace()
                                .color(ACCENT_HOVER),
                        );
                        ui.label(desc);
                    });
                }
                if ui.button("Close").clicked() {
                    reader.help_open = false;
                }
            });
    }
}
fn setup_style(ctx: &Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals.dark_mode = true;
    style.visuals.panel_fill = BG;
    style.visuals.window_fill = SURFACE;
    style.visuals.extreme_bg_color = Color32::from_rgb(10, 12, 15);
    style.visuals.faint_bg_color = ELEVATED;
    style.visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(255, 87, 34, 95);
    style.visuals.hyperlink_color = ACCENT_HOVER;
    style.visuals.widgets.noninteractive.bg_fill = SURFACE;
    style.visuals.widgets.inactive.bg_fill = ELEVATED;
    style.visuals.widgets.inactive.weak_bg_fill = ELEVATED;
    style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(42, 48, 60);
    style.visuals.widgets.active.bg_fill = Color32::from_rgb(54, 61, 74);
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    style.visuals.widgets.inactive.corner_radius = Rounding::same(8);
    style.visuals.widgets.hovered.corner_radius = Rounding::same(8);
    style.visuals.widgets.active.corner_radius = Rounding::same(8);
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(12.0, 7.0);
    ctx.set_style(style);
}

fn paint_nav_icon(painter: &egui::Painter, view: View, c: Pos2, color: Color32) {
    let s = Stroke::new(1.6, color);
    match view {
        View::Discover => {
            painter.circle_stroke(c, 6.5, s);
            painter.line_segment([Pos2::new(c.x - 2.5, c.y + 2.5), Pos2::new(c.x + 2.5, c.y - 2.5)], s);
            painter.circle_filled(Pos2::new(c.x + 2.0, c.y - 2.0), 1.4, color);
        }
        View::Trending => {
            painter.rect_filled(Rect::from_min_max(Pos2::new(c.x - 6.0, c.y), Pos2::new(c.x - 3.0, c.y + 6.0)), Rounding::same(1), color);
            painter.rect_filled(Rect::from_min_max(Pos2::new(c.x - 1.5, c.y - 5.5), Pos2::new(c.x + 1.5, c.y + 6.0)), Rounding::same(1), color);
            painter.rect_filled(Rect::from_min_max(Pos2::new(c.x + 3.0, c.y - 2.5), Pos2::new(c.x + 6.0, c.y + 6.0)), Rounding::same(1), color);
        }
        View::Library => {
            painter.rect_stroke(Rect::from_center_size(c, Vec2::new(11.0, 12.5)), Rounding::same(2), s, egui::StrokeKind::Inside);
            painter.line_segment([Pos2::new(c.x - 2.5, c.y - 2.5), Pos2::new(c.x + 2.5, c.y - 2.5)], s);
            painter.line_segment([Pos2::new(c.x - 2.5, c.y + 1.5), Pos2::new(c.x + 2.5, c.y + 1.5)], s);
        }
        View::Browse => {
            let d = 3.2;
            painter.rect_stroke(Rect::from_center_size(Pos2::new(c.x - d, c.y - d), Vec2::splat(4.5)), Rounding::same(1), s, egui::StrokeKind::Inside);
            painter.rect_stroke(Rect::from_center_size(Pos2::new(c.x + d, c.y - d), Vec2::splat(4.5)), Rounding::same(1), s, egui::StrokeKind::Inside);
            painter.rect_stroke(Rect::from_center_size(Pos2::new(c.x - d, c.y + d), Vec2::splat(4.5)), Rounding::same(1), s, egui::StrokeKind::Inside);
            painter.rect_stroke(Rect::from_center_size(Pos2::new(c.x + d, c.y + d), Vec2::splat(4.5)), Rounding::same(1), s, egui::StrokeKind::Inside);
        }
        View::Updates => {
            painter.circle_stroke(c, 5.5, s);
            painter.line_segment([Pos2::new(c.x + 3.5, c.y - 4.5), Pos2::new(c.x + 6.5, c.y - 4.5)], s);
            painter.line_segment([Pos2::new(c.x + 6.5, c.y - 4.5), Pos2::new(c.x + 6.5, c.y - 1.5)], s);
        }
        View::History => {
            painter.circle_stroke(c, 6.2, s);
            painter.line_segment([c, Pos2::new(c.x, c.y - 3.5)], s);
            painter.line_segment([c, Pos2::new(c.x + 3.0, c.y + 1.5)], s);
        }
        View::Settings => {
            for (dy, knob_x) in [(-4.0, -2.5), (0.0, 2.5), (4.0, -1.0)] {
                painter.line_segment([Pos2::new(c.x - 6.0, c.y + dy), Pos2::new(c.x + 6.0, c.y + dy)], s);
                painter.circle_filled(Pos2::new(c.x + knob_x, c.y + dy), 2.0, color);
            }
        }
        _ => {}
    }
}

fn source_badge(ui: &mut egui::Ui, source: SourceId) {
    let color = Color32::from_rgb(
        source.accent_rgb()[0],
        source.accent_rgb()[1],
        source.accent_rgb()[2],
    );
    Frame::default()
        .fill(Color32::from_rgba_unmultiplied(
            source.accent_rgb()[0],
            source.accent_rgb()[1],
            source.accent_rgb()[2],
            28,
        ))
        .stroke(Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(
                source.accent_rgb()[0],
                source.accent_rgb()[1],
                source.accent_rgb()[2],
                80,
            ),
        ))
        .corner_radius(Rounding::same(5))
        .inner_margin(Margin::symmetric(7, 3))
        .show(ui, |ui| {
            ui.label(
                RichText::new(format!("● {} · {}", source.badge(), source.name()))
                    .size(10.0)
                    .monospace()
                    .color(color),
            );
        });
}

fn section_header(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.vertical(|ui| {
        ui.label(RichText::new(title).size(17.0).strong().color(TEXT));
        ui.label(RichText::new(subtitle).size(10.5).color(DIM));
    });
}

fn empty_state(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    Frame::default()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .inner_margin(Margin::same(36))
        .show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("◎").size(28.0).color(DIM));
                ui.label(RichText::new(title).size(16.0).strong().color(TEXT));
                ui.label(RichText::new(subtitle).size(12.0).color(MUTED));
            });
        });
}

fn truncate_chars(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn format_timestamp(raw: &str) -> String {
    if let Ok(parsed) = chrono::DateTime::parse_from_rfc3339(raw) {
        let diff = format_time_ago(
            (chrono::Utc::now() - parsed.with_timezone(&chrono::Utc))
                .num_seconds()
                .max(0),
        );
        diff
    } else {
        raw.chars().take(16).collect()
    }
}

fn format_time_ago(seconds: i64) -> String {
    if seconds < 60 {
        "just now".into()
    } else if seconds < 3600 {
        format!("{}m ago", seconds / 60)
    } else if seconds < 86400 {
        format!("{}h ago", seconds / 3600)
    } else {
        format!("{}d ago", seconds / 86400)
    }
}

fn paint_contain(ui: &egui::Ui, texture: &TextureHandle, rect: Rect) {
    let tex_size = texture.size_vec2();
    let scale = (rect.width() / tex_size.x).min(rect.height() / tex_size.y);
    let size = Vec2::new(tex_size.x * scale, tex_size.y * scale);
    let target = Rect::from_center_size(rect.center(), size);
    ui.painter().image(
        texture.id(),
        target,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
}

fn scaled_size(texture: Vec2, settings: &ReaderSettings, max_width: Option<f32>) -> Vec2 {
    let zoom = settings.zoom_percent as f32 / 100.0;
    let mut width = settings.max_width_px as f32 * zoom;
    if let Some(max_w) = max_width {
        width = width.min(max_w);
    }
    match settings.fit_mode {
        FitMode::FitHeight => {
            let h = 900.0 * zoom;
            let scale = h / texture.y;
            Vec2::new(texture.x * scale, h)
        }
        FitMode::Original => texture * zoom,
        FitMode::FitWidth => {
            let scale = width / texture.x;
            Vec2::new(width, texture.y * scale)
        }
    }
}

fn paint_scaled_image(ui: &mut egui::Ui, texture: &TextureHandle, settings: &ReaderSettings) {
    let max_w = ui.available_width();
    let size = scaled_size(texture.size_vec2(), settings, Some(max_w));
    ui.add(egui::Image::new(texture).fit_to_exact_size(size));
}

fn draw_reader_settings_controls(ui: &mut egui::Ui, settings: &mut ReaderSettings) {
    egui::Grid::new("reader-settings-grid")
        .num_columns(2)
        .spacing([14.0, 10.0])
        .show(ui, |ui| {
            ui.label("Reading mode");
            egui::ComboBox::from_id_salt("settings-mode")
                .selected_text(settings.reading_mode.label())
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut settings.reading_mode,
                        ReadingMode::LongStrip,
                        "Long Strip",
                    );
                    ui.selectable_value(
                        &mut settings.reading_mode,
                        ReadingMode::SinglePage,
                        "Single Page",
                    );
                    ui.selectable_value(
                        &mut settings.reading_mode,
                        ReadingMode::DoublePage,
                        "Double Spread",
                    );
                });
            ui.end_row();

            ui.label("Direction");
            egui::ComboBox::from_id_salt("settings-direction")
                .selected_text(settings.reading_direction.label())
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut settings.reading_direction,
                        ReadingDirection::Rtl,
                        "Right → Left (Manga)",
                    );
                    ui.selectable_value(
                        &mut settings.reading_direction,
                        ReadingDirection::Ltr,
                        "Left → Right (Webtoon)",
                    );
                });
            ui.end_row();

            ui.label("Page scaling");
            egui::ComboBox::from_id_salt("settings-fit")
                .selected_text(settings.fit_mode.label())
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut settings.fit_mode, FitMode::FitWidth, "Fit Width");
                    ui.selectable_value(&mut settings.fit_mode, FitMode::FitHeight, "Fit Height");
                    ui.selectable_value(&mut settings.fit_mode, FitMode::Original, "Original");
                });
            ui.end_row();

            ui.label("Container width");
            ui.add(Slider::new(&mut settings.max_width_px, 640..=1800).suffix(" px"));
            ui.end_row();

            ui.label("Zoom");
            ui.add(Slider::new(&mut settings.zoom_percent, 60..=160).suffix("%"));
            ui.end_row();

            ui.label("Page gap");
            ui.add(Slider::new(&mut settings.page_gap_px, 0..=32).suffix(" px"));
            ui.end_row();

            ui.label("Preload ahead");
            ui.add(Slider::new(&mut settings.preload_count, 1..=10).suffix(" pages"));
            ui.end_row();

            ui.label("Brightness");
            ui.add(Slider::new(&mut settings.brightness, 40..=120).suffix("%"));
            ui.end_row();

            ui.label("Cover offset in spread");
            ui.checkbox(&mut settings.double_page_offset, "Enabled");
            ui.end_row();

            ui.label("Warm paper tint");
            ui.checkbox(&mut settings.warm_tint, "Enabled");
            ui.end_row();

            ui.label("Auto-hide HUD");
            ui.checkbox(&mut settings.auto_hide_hud, "Enabled");
            ui.end_row();

            ui.label("Corner page badge");
            ui.checkbox(&mut settings.show_page_badge, "Enabled");
            ui.end_row();
        });
}

fn load_brand_texture(ctx: &Context) -> Option<TextureHandle> {
    let bytes = include_bytes!("../assets/icon.png");
    let img = image::load_from_memory(bytes).ok()?.into_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color_image = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture("brand-koma-icon", color_image, TextureOptions::LINEAR))
}
