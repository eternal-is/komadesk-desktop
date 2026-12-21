use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Result};
use eframe::egui;

use crate::db::Database;
use crate::models::{embedded_cover, SourceId};
use crate::worker::{self, Event, Job, WorkerHandle};

const TIMEOUT: Duration = Duration::from_secs(45);

pub fn run() -> Result<()> {
    println!("KomaDesk native backend smoke test");
    println!("=================================");

    let mut db = Database::open()?;
    let configs = db.source_configs();
    let library = db.all_library_entries();
    println!(
        "  library ids: {:?}",
        library
            .iter()
            .map(|e| (e.summary.id, e.summary.title.clone()))
            .collect::<Vec<_>>()
    );
    let chapter_count: i64 = library
        .iter()
        .map(|entry| match db.get_chapters(entry.summary.id) {
            Ok(c) => c.len() as i64,
            Err(err) => {
                println!("  chapter read error for id {}: {err}", entry.summary.id);
                0
            }
        })
        .sum();
    println!(
        "SQLite: {} library series, {} cached chapters, {} source configs",
        library.len(),
        chapter_count,
        configs.len()
    );
    if library.is_empty() {
        bail!("seeded library is empty");
    }
    if embedded_cover("asset:kurogane").is_none() {
        bail!("embedded cover assets missing");
    }

    let ctx = egui::Context::default();
    let worker = worker::spawn(ctx);

    // 1. MangaKatana live popular feed
    worker.jobs.send(Job::Browse {
        request_id: 1,
        source: Some(SourceId::MangaKatana),
        mode: "popular".into(),
        query: String::new(),
        page: 1,
        configs: configs.clone(),
    })?;
    let mk_items = wait_browse(&worker, 1)?;
    if mk_items.is_empty() {
        bail!("MangaKatana popular feed returned 0 items");
    }
    println!("MangaKatana popular: {} titles", mk_items.len());
    for item in mk_items.iter().take(3) {
        println!("  - {} [{}]", item.title, item.latest_chapter_text);
    }

    // 2. MangaGeko live search
    worker.jobs.send(Job::Browse {
        request_id: 2,
        source: Some(SourceId::MangaGeko),
        mode: "popular".into(),
        query: "solo".into(),
        page: 1,
        configs: configs.clone(),
    })?;
    let mg_items = wait_browse(&worker, 2)?;
    if mg_items.is_empty() {
        bail!("MangaGeko search returned 0 items");
    }
    println!("MangaGeko search 'solo': {} titles", mg_items.len());
    println!("  first: {}", mg_items[0].title);

    // 3. MangaKatana detail + full chapter list
    let mk_slug = "the-witch-and-the-mercenary.27439";
    worker.jobs.send(Job::LoadDetail {
        config: config_for(&configs, SourceId::MangaKatana),
        slug: mk_slug.into(),
    })?;
    let mk_detail = wait_detail(&worker, SourceId::MangaKatana, mk_slug)?;
    if mk_detail.chapters.len() < 10 {
        bail!(
            "MangaKatana detail returned only {} chapters",
            mk_detail.chapters.len()
        );
    }
    println!(
        "MangaKatana detail: {} · {} chapters · cover {}",
        mk_detail.summary.title,
        mk_detail.chapters.len(),
        mk_detail.summary.cover_url
    );

    // 4. MangaKatana tokenized chapter image extraction
    worker.jobs.send(Job::LoadPages {
        config: config_for(&configs, SourceId::MangaKatana),
        slug: mk_slug.into(),
        chapter_id: "c1".into(),
    })?;
    let mk_pages = wait_pages(&worker, SourceId::MangaKatana, mk_slug, "c1")?;
    if mk_pages.len() < 5 {
        bail!("MangaKatana chapter returned only {} pages", mk_pages.len());
    }
    println!(
        "MangaKatana chapter pages: {} (tokenized CDN)",
        mk_pages.len()
    );

    // 5. Native image download + decode through the real CDN path
    worker.jobs.send(Job::LoadImage {
        url: mk_pages[0].clone(),
        source: SourceId::MangaKatana,
        referer: "https://mangakatana.com/".into(),
    })?;
    let (width, height) = wait_image(&worker, &mk_pages[0])?;
    println!("Native image decode: {width}x{height} px ({})", mk_pages[0]);

    // 6. MangaGeko detail + reader pages
    let mg_slug = "magic-emperor-mg1";
    worker.jobs.send(Job::LoadDetail {
        config: config_for(&configs, SourceId::MangaGeko),
        slug: mg_slug.into(),
    })?;
    let mg_detail = wait_detail(&worker, SourceId::MangaGeko, mg_slug)?;
    println!(
        "MangaGeko detail: {} · {} chapters",
        mg_detail.summary.title,
        mg_detail.chapters.len()
    );
    let first_chapter = mg_detail
        .chapters
        .first()
        .map(|c| c.external_id.clone())
        .unwrap_or_else(|| "magic-emperor-mg1-chapter-945-eng-li".into());
    worker.jobs.send(Job::LoadPages {
        config: config_for(&configs, SourceId::MangaGeko),
        slug: mg_slug.into(),
        chapter_id: first_chapter.clone(),
    })?;
    let mg_pages = wait_pages(&worker, SourceId::MangaGeko, mg_slug, &first_chapter)?;
    println!(
        "MangaGeko chapter pages: {} ({first_chapter})",
        mg_pages.len()
    );

    // 7. Persist detail/chapters and progress into the real SQLite store
    let manga_id = db.upsert_manga_summary(&mk_detail.summary, false)?;
    let stored_chapters = db.upsert_chapters(manga_id, &mk_detail.chapters)?;
    let target_chapter = stored_chapters
        .iter()
        .find(|c| c.external_id == "c1")
        .or_else(|| stored_chapters.first())
        .ok_or_else(|| anyhow!("no stored chapter to test progress"))?;
    db.save_progress(manga_id, &target_chapter.external_id, 3, 28, false)?;
    let recent = db.recent_progress(5);
    if !recent
        .iter()
        .any(|p| p.manga.id == manga_id && p.page_index == 3)
    {
        bail!("SQLite progress round-trip failed");
    }
    println!(
        "SQLite persistence: {} chapters, progress saved at page 4",
        stored_chapters.len()
    );

    // 8. Embedded asset decode (works offline)
    worker.jobs.send(Job::LoadImage {
        url: "asset:kurogane".into(),
        source: SourceId::MangaDex,
        referer: "https://mangadex.org/".into(),
    })?;
    let (aw, ah) = wait_image(&worker, "asset:kurogane")?;
    println!("Embedded MangaHub cover decode: {aw}x{ah} px");

    println!("=================================");
    println!("ALL NATIVE SMOKE TESTS PASSED");
    Ok(())
}

fn config_for(
    configs: &[crate::models::SourceConfig],
    id: SourceId,
) -> crate::models::SourceConfig {
    configs
        .iter()
        .find(|c| c.id == id)
        .cloned()
        .unwrap_or_else(|| crate::models::SourceConfig::defaults(id))
}

fn wait_browse(worker: &WorkerHandle, request_id: u64) -> Result<Vec<crate::models::MangaSummary>> {
    let deadline = Instant::now() + TIMEOUT;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            bail!("timed out waiting for browse request {request_id}");
        }
        match worker.events.recv_timeout(remaining) {
            Ok(Event::BrowseDone {
                request_id: rid,
                items,
                statuses,
            }) if rid == request_id => {
                for status in statuses {
                    println!(
                        "  [{}] {} · {} titles{}",
                        status.source.badge(),
                        if status.live { "LIVE" } else { "CACHED" },
                        status.count,
                        if status.note.is_empty() {
                            String::new()
                        } else {
                            format!(" · {}", status.note)
                        }
                    );
                }
                return Ok(items);
            }
            Ok(_) => {}
            Err(RecvTimeoutError::Timeout) => {
                bail!("timed out waiting for browse request {request_id}")
            }
            Err(RecvTimeoutError::Disconnected) => bail!("worker channel disconnected"),
        }
    }
}

fn wait_detail(
    worker: &WorkerHandle,
    source: SourceId,
    slug: &str,
) -> Result<crate::models::MangaDetail> {
    let deadline = Instant::now() + TIMEOUT;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            bail!("timed out waiting for detail {slug}");
        }
        match worker.events.recv_timeout(remaining) {
            Ok(Event::DetailDone {
                source: s,
                slug: sl,
                result,
            }) if s == source && sl == slug => {
                return result.map_err(|e| anyhow!("{e}"));
            }
            Ok(_) => {}
            Err(RecvTimeoutError::Timeout) => bail!("timed out waiting for detail {slug}"),
            Err(RecvTimeoutError::Disconnected) => bail!("worker channel disconnected"),
        }
    }
}

fn wait_pages(
    worker: &WorkerHandle,
    source: SourceId,
    slug: &str,
    chapter_id: &str,
) -> Result<Vec<String>> {
    let deadline = Instant::now() + TIMEOUT;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            bail!("timed out waiting for pages {chapter_id}");
        }
        match worker.events.recv_timeout(remaining) {
            Ok(Event::PagesDone {
                source: s,
                slug: sl,
                chapter_id: cid,
                result,
            }) if s == source && sl == slug && cid == chapter_id => {
                return result.map_err(|e| anyhow!("{e}"));
            }
            Ok(_) => {}
            Err(RecvTimeoutError::Timeout) => bail!("timed out waiting for pages {chapter_id}"),
            Err(RecvTimeoutError::Disconnected) => bail!("worker channel disconnected"),
        }
    }
}

fn wait_image(worker: &WorkerHandle, url: &str) -> Result<(usize, usize)> {
    let deadline = Instant::now() + TIMEOUT;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            bail!("timed out waiting for image {url}");
        }
        match worker.events.recv_timeout(remaining) {
            Ok(Event::ImageDone {
                url: u,
                width,
                height,
                ..
            }) if u == url => return Ok((width, height)),
            Ok(Event::ImageFailed { url: u, error }) if u == url => {
                bail!("image failed: {error}")
            }
            Ok(_) => {}
            Err(RecvTimeoutError::Timeout) => bail!("timed out waiting for image {url}"),
            Err(RecvTimeoutError::Disconnected) => bail!("worker channel disconnected"),
        }
    }
}
