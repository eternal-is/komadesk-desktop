use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Instant;

use eframe::egui;

use crate::models::{
    embedded_cover, MangaDetail, MangaSummary, SourceConfig, SourceFeedStatus, SourceId,
};
use crate::sources;

#[derive(Debug)]
pub enum Job {
    Browse {
        request_id: u64,
        source: Option<SourceId>,
        mode: String,
        query: String,
        page: u32,
        configs: Vec<SourceConfig>,
    },
    LoadTrending {
        configs: Vec<SourceConfig>,
    },
    LoadDetail {
        config: SourceConfig,
        slug: String,
    },
    LoadPages {
        config: SourceConfig,
        slug: String,
        chapter_id: String,
    },
    Ping {
        configs: Vec<SourceConfig>,
    },
    LoadImage {
        url: String,
        source: SourceId,
        referer: String,
    },
}

#[allow(dead_code)]
#[derive(Debug)]
pub enum Event {
    BrowseDone {
        request_id: u64,
        items: Vec<MangaSummary>,
        statuses: Vec<SourceFeedStatus>,
    },
    TrendingDone {
        popular: Vec<MangaSummary>,
        latest: Vec<MangaSummary>,
        statuses: Vec<SourceFeedStatus>,
    },
    DetailDone {
        source: SourceId,
        slug: String,
        result: Result<MangaDetail, String>,
    },
    PagesDone {
        source: SourceId,
        slug: String,
        chapter_id: String,
        result: Result<Vec<String>, String>,
    },
    PingDone {
        configs: Vec<SourceConfig>,
    },
    ImageDone {
        url: String,
        width: usize,
        height: usize,
        rgba: Vec<u8>,
    },
    ImageFailed {
        url: String,
        error: String,
    },
}

pub struct WorkerHandle {
    pub jobs: Sender<Job>,
    pub events: Receiver<Event>,
}

pub fn spawn(ctx: egui::Context) -> WorkerHandle {
    let (job_tx, job_rx) = mpsc::channel::<Job>();
    let (event_tx, event_rx) = mpsc::channel::<Event>();

    std::thread::spawn(move || {
        let runtime = match tokio::runtime::Builder::new_multi_thread()
            .worker_threads(4)
            .enable_all()
            .build()
        {
            Ok(rt) => rt,
            Err(err) => {
                eprintln!("failed to start Tokio runtime: {err}");
                return;
            }
        };
        let client = sources::build_http_client();

        while let Ok(job) = job_rx.recv() {
            let client = client.clone();
            let tx = event_tx.clone();
            let ctx = ctx.clone();
            runtime.spawn(async move {
                match job {
                    Job::Browse {
                        request_id,
                        source,
                        mode,
                        query,
                        page,
                        configs,
                    } => {
                        let targets: Vec<SourceConfig> = configs
                            .into_iter()
                            .filter(|c| c.enabled)
                            .filter(|c| source.map(|s| s == c.id).unwrap_or(true))
                            .collect();
                        let mut handles = Vec::new();
                        for config in targets {
                            let client = client.clone();
                            let mode = mode.clone();
                            let query = query.clone();
                            handles.push(tokio::spawn(async move {
                                let start = Instant::now();
                                let result = if query.trim().is_empty() {
                                    sources::browse(&client, &config, &mode, page).await
                                } else {
                                    sources::search(&client, &config, &query).await
                                };
                                let latency = start.elapsed().as_millis();
                                (config.id, result, latency)
                            }));
                        }

                        let mut all_items = Vec::new();
                        let mut statuses = Vec::new();
                        for handle in handles {
                            if let Ok((source_id, result, latency)) = handle.await {
                                match result {
                                    Ok(items) if !items.is_empty() => {
                                        statuses.push(SourceFeedStatus {
                                            source: source_id,
                                            live: true,
                                            latency_ms: latency,
                                            count: items.len(),
                                            note: format!("LIVE · {latency}ms"),
                                        });
                                        all_items.push(items);
                                    }
                                    Ok(_) | Err(_) => {
                                        let err = match result {
                                            Ok(_) => "no results".to_string(),
                                            Err(err) => err.to_string(),
                                        };
                                        statuses.push(SourceFeedStatus {
                                            source: source_id,
                                            live: false,
                                            latency_ms: latency,
                                            count: 0,
                                            note: err,
                                        });
                                    }
                                }
                            }
                        }

                        let mut merged = Vec::new();
                        let bucket_count = all_items.len();
                        if bucket_count > 1 {
                            let max_len = all_items.iter().map(|b| b.len()).max().unwrap_or(0);
                            for i in 0..max_len {
                                for bucket in &all_items {
                                    if let Some(item) = bucket.get(i) {
                                        merged.push(item.clone());
                                    }
                                }
                            }
                        } else if let Some(bucket) = all_items.into_iter().next() {
                            merged = bucket;
                        }

                        let _ = tx.send(Event::BrowseDone {
                            request_id,
                            items: merged,
                            statuses,
                        });
                    }
                    Job::LoadTrending { configs } => {
                        let targets: Vec<SourceConfig> =
                            configs.into_iter().filter(|c| c.enabled).collect();
                        let mut handles = Vec::new();
                        for config in targets {
                            for mode in ["popular", "latest"] {
                                let client = client.clone();
                                let config = config.clone();
                                handles.push(tokio::spawn(async move {
                                    let start = Instant::now();
                                    let result = sources::browse(&client, &config, mode, 1).await;
                                    let latency = start.elapsed().as_millis();
                                    (config.id, mode, result, latency)
                                }));
                            }
                        }

                        let mut popular = Vec::new();
                        let mut latest = Vec::new();
                        let mut statuses = Vec::new();
                        for handle in handles {
                            if let Ok((source_id, mode, result, latency)) = handle.await {
                                match result {
                                    Ok(items) if !items.is_empty() => {
                                        if mode == "popular" {
                                            statuses.push(SourceFeedStatus {
                                                source: source_id,
                                                live: true,
                                                latency_ms: latency,
                                                count: items.len(),
                                                note: format!("LIVE · {latency}ms"),
                                            });
                                            popular.extend(items);
                                        } else {
                                            latest.extend(items);
                                        }
                                    }
                                    Ok(_) | Err(_) => {
                                        if mode == "popular" {
                                            let err = match result {
                                                Ok(_) => "no results".to_string(),
                                                Err(err) => err.to_string(),
                                            };
                                            statuses.push(SourceFeedStatus {
                                                source: source_id,
                                                live: false,
                                                latency_ms: latency,
                                                count: 0,
                                                note: err,
                                            });
                                        }
                                    }
                                }
                            }
                        }

                        let _ = tx.send(Event::TrendingDone {
                            popular,
                            latest,
                            statuses,
                        });
                    }
                    Job::LoadDetail { config, slug } => {
                        let source = config.id;
                        let result = sources::detail(&client, &config, &slug)
                            .await
                            .map_err(|e| e.to_string());
                        let _ = tx.send(Event::DetailDone {
                            source,
                            slug,
                            result,
                        });
                    }
                    Job::LoadPages {
                        config,
                        slug,
                        chapter_id,
                    } => {
                        let source = config.id;
                        let result = sources::pages(&client, &config, &slug, &chapter_id)
                            .await
                            .map_err(|e| e.to_string());
                        let _ = tx.send(Event::PagesDone {
                            source,
                            slug,
                            chapter_id,
                            result,
                        });
                    }
                    Job::Ping { configs } => {
                        let mut updated = Vec::new();
                        let mut handles = Vec::new();
                        for config in configs {
                            let client = client.clone();
                            handles.push(tokio::spawn(async move {
                                sources::ping(&client, config).await
                            }));
                        }
                        for handle in handles {
                            if let Ok(config) = handle.await {
                                updated.push(config);
                            }
                        }
                        let _ = tx.send(Event::PingDone { configs: updated });
                    }
                    Job::LoadImage {
                        url,
                        source,
                        referer,
                    } => {
                        let result = if let Some(bytes) = embedded_cover(&url) {
                            Ok(bytes.to_vec())
                        } else {
                            sources::fetch_image_bytes(&client, &url, &referer).await
                        };
                        match result {
                            Ok(bytes) => {
                                if bytes.len() > 30 * 1024 * 1024 {
                                    let _ = tx.send(Event::ImageFailed {
                                        url,
                                        error: "image exceeds 30MB limit".into(),
                                    });
                                } else {
                                    match tokio::task::spawn_blocking(move || decode_image(bytes))
                                        .await
                                    {
                                        Ok(Ok((width, height, rgba))) => {
                                            let _ = tx.send(Event::ImageDone {
                                                url,
                                                width,
                                                height,
                                                rgba,
                                            });
                                        }
                                        Ok(Err(err)) => {
                                            let _ = tx.send(Event::ImageFailed { url, error: err });
                                        }
                                        Err(err) => {
                                            let _ = tx.send(Event::ImageFailed {
                                                url,
                                                error: err.to_string(),
                                            });
                                        }
                                    }
                                }
                            }
                            Err(err) => {
                                let _ = tx.send(Event::ImageFailed {
                                    url,
                                    error: err.to_string(),
                                });
                            }
                        }
                        let _ = source;
                    }
                }
                ctx.request_repaint();
            });
        }
    });

    WorkerHandle {
        jobs: job_tx,
        events: event_rx,
    }
}

fn decode_image(bytes: Vec<u8>) -> Result<(usize, usize, Vec<u8>), String> {
    let mut image = image::load_from_memory(&bytes).map_err(|e| e.to_string())?;
    let (mut w, mut h) = (image.width(), image.height());
    if w == 0 || h == 0 {
        return Err("invalid image dimensions".into());
    }
    let max_dim = w.max(h);
    if max_dim > 4096 || w > 2000 {
        let scale = (4096.0 / max_dim as f32).min(2000.0 / w as f32).min(1.0);
        let nw = ((w as f32 * scale).round() as u32).max(1);
        let nh = ((h as f32 * scale).round() as u32).max(1);
        image = image.resize(nw, nh, image::imageops::FilterType::Triangle);
        w = nw;
        h = nh;
    }
    let rgba = image.to_rgba8();
    Ok((w as usize, h as usize, rgba.into_raw()))
}
