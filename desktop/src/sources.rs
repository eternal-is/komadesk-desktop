use std::net::IpAddr;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use scraper::{Html, Selector};
use serde_json::Value;

use crate::models::{
    clean_text, extract_chapter_number, format_chapter_label, normalize_url, slug_from_href,
    Chapter, MangaDetail, MangaSummary, SourceConfig, SourceId,
};

const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const MAX_IMAGE_BYTES: usize = 20 * 1024 * 1024;

fn is_disallowed_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
        }
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (v6.segments()[0] & 0xfe00) == 0xfc00 // unique local fc00::/7
                || (v6.segments()[0] & 0xffc0) == 0xfe80 // link-local fe80::/10
        }
    }
}

/// Validates that an outbound URL uses http/https and does not target
/// loopback, link-local, or private network hosts (SSRF protection).
pub fn validate_external_url(raw: &str) -> Result<reqwest::Url> {
    let parsed = reqwest::Url::parse(raw.trim()).map_err(|e| anyhow!("invalid URL: {e}"))?;
    match parsed.scheme() {
        "http" | "https" => {}
        other => return Err(anyhow!("disallowed URL scheme: {other}")),
    }
    let host = parsed
        .host_str()
        .ok_or_else(|| anyhow!("URL missing host"))?
        .to_ascii_lowercase();
    if host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
    {
        return Err(anyhow!("disallowed local host: {host}"));
    }
    if let Ok(ip) = host.trim_matches(|c| c == '[' || c == ']').parse::<IpAddr>() {
        if is_disallowed_ip(ip) {
            return Err(anyhow!("disallowed private/loopback IP: {ip}"));
        }
    }
    Ok(parsed)
}

pub fn build_http_client() -> reqwest::Client {
    let redirect_policy = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= 6 {
            return attempt.error("too many redirects");
        }
        if let Err(err) = validate_external_url(attempt.url().as_str()) {
            return attempt.error(err);
        }
        attempt.follow()
    });

    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(16))
        .connect_timeout(Duration::from_secs(8))
        .redirect(redirect_policy)
        .gzip(true)
        .brotli(true)
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

async fn fetch_text(
    client: &reqwest::Client,
    url: &str,
    referer: &str,
) -> Result<(String, u16, u128)> {
    let validated = validate_external_url(url)?;
    let start = Instant::now();
    let response = client
        .get(validated)
        .header("Referer", referer)
        .header(
            "Accept",
            "text/html,application/xhtml+xml,application/xml;q=0.9,image/avif,image/webp,*/*;q=0.8",
        )
        .header("Accept-Language", "en-US,en;q=0.9")
        .send()
        .await?;
    let status = response.status().as_u16();
    let text = response.text().await?;
    Ok((text, status, start.elapsed().as_millis()))
}

pub async fn fetch_image_bytes(
    client: &reqwest::Client,
    url: &str,
    referer: &str,
) -> Result<Vec<u8>> {
    let validated = validate_external_url(url)?;
    let response = client
        .get(validated)
        .header("Referer", referer)
        .header(
            "Accept",
            "image/avif,image/webp,image/apng,image/*,*/*;q=0.8",
        )
        .send()
        .await?;
    if !response.status().is_success() {
        return Err(anyhow!("image HTTP {}", response.status()));
    }
    if let Some(len) = response.content_length() {
        if len > MAX_IMAGE_BYTES as u64 {
            return Err(anyhow!("image exceeds 20MB safety limit"));
        }
    }
    let bytes = response.bytes().await?;
    if bytes.is_empty() {
        return Err(anyhow!("empty image response"));
    }
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(anyhow!("image exceeds 20MB safety limit"));
    }
    Ok(bytes.to_vec())
}

// ---------------------------------------------------------------------------
// MangaKatana
// ---------------------------------------------------------------------------

fn parse_mangakatana_list(html: &str, base_url: &str) -> Vec<MangaSummary> {
    let document = Html::parse_document(html);
    let item_sel = Selector::parse("#book_list > .item").unwrap();
    let fallback_item_sel = Selector::parse("div.item").unwrap();
    let link_sel = Selector::parse("h3.title a, .title a").unwrap();
    let img_sel = Selector::parse(".wrap_img img, .wrap_img source").unwrap();
    let status_sel = Selector::parse(".status").unwrap();
    let genre_sel = Selector::parse(".genres a").unwrap();
    let chap_sel = Selector::parse(".chapters .chapter a, .chapter a").unwrap();
    let date_sel = Selector::parse(".chapters .update_time, .date").unwrap();
    let summary_sel = Selector::parse(".summary").unwrap();

    let mut items: Vec<MangaSummary> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();

    let mut elements: Vec<_> = document.select(&item_sel).collect();
    if elements.is_empty() {
        elements = document.select(&fallback_item_sel).collect();
    }

    for el in elements {
        let href = el
            .select(&link_sel)
            .next()
            .and_then(|a| a.value().attr("href"))
            .unwrap_or_default();
        let slug = slug_from_href(href);
        if slug.is_empty() || slug.contains('\'') || slug.contains('+') || seen.contains(&slug) {
            continue;
        }
        let title = clean_text(
            &el.select(&link_sel)
                .next()
                .map(|a| a.text().collect::<String>())
                .unwrap_or_default(),
        );
        if title.is_empty() || title == "[Cover]" || title.contains("'+title+'") {
            continue;
        }
        seen.insert(slug.clone());

        let mut cover = String::new();
        for img in el.select(&img_sel) {
            let candidate = img
                .value()
                .attr("data-src")
                .or_else(|| img.value().attr("src"))
                .or_else(|| img.value().attr("srcset"))
                .unwrap_or_default();
            let first = candidate.split_whitespace().next().unwrap_or_default();
            if !first.is_empty() && !first.contains("loading") {
                cover = normalize_url(first, base_url);
                break;
            }
        }
        if cover.is_empty() {
            cover = MangaSummary::fallback_asset(&slug).to_string();
        }

        let status_raw = clean_text(
            &el.select(&status_sel)
                .next()
                .map(|s| s.text().collect::<String>())
                .unwrap_or_default(),
        );
        let status = if status_raw.to_ascii_lowercase().contains("complete") {
            "Completed"
        } else if status_raw.to_ascii_lowercase().contains("hiatus") {
            "Hiatus"
        } else {
            "Ongoing"
        };

        let genres: Vec<String> = el
            .select(&genre_sel)
            .map(|g| clean_text(&g.text().collect::<String>()))
            .filter(|g| !g.is_empty())
            .take(8)
            .collect();

        let raw_latest = clean_text(
            &el.select(&chap_sel)
                .next()
                .map(|c| c.text().collect::<String>())
                .unwrap_or_default(),
        );
        let latest_num = extract_chapter_number(&raw_latest);
        let latest_text = if latest_num > 0.0 {
            format_chapter_label(latest_num, &raw_latest)
        } else if raw_latest.is_empty() {
            "Latest".to_string()
        } else {
            raw_latest.clone()
        };
        let updated = clean_text(
            &el.select(&date_sel)
                .next()
                .map(|d| d.text().collect::<String>())
                .unwrap_or_default(),
        );
        let description = clean_text(
            &el.select(&summary_sel)
                .next()
                .map(|s| s.text().collect::<String>())
                .unwrap_or_default(),
        );
        let format = if genres
            .iter()
            .any(|g| g.to_ascii_lowercase().contains("manhwa"))
        {
            "Manhwa"
        } else if genres
            .iter()
            .any(|g| g.to_ascii_lowercase().contains("manhua"))
        {
            "Manhua"
        } else {
            "Manga"
        };

        items.push(MangaSummary {
            id: 0,
            source: SourceId::MangaKatana,
            slug: slug.clone(),
            source_url: normalize_url(href, base_url),
            title,
            cover_url: cover,
            fallback_cover: MangaSummary::fallback_asset(&slug).to_string(),
            author: String::new(),
            status: status.to_string(),
            format: format.to_string(),
            genres,
            rating: 4.7,
            latest_chapter_text: latest_text,
            latest_chapter_num: latest_num,
            description: if description.is_empty() {
                format!("Live manga · updated {updated}")
            } else {
                description
            },
            in_library: false,
            reading_status: crate::models::ReadingStatus::Reading,
            unread_count: 0,
            is_live: true,
            updated_text: updated,
        });
    }
    items
}

async fn mangakatana_browse(
    client: &reqwest::Client,
    config: &SourceConfig,
    mode: &str,
    page: u32,
) -> Result<Vec<MangaSummary>> {
    let base = config.base_url.trim_end_matches('/');
    let url = if mode == "latest" {
        format!("{base}/latest/page/{page}")
    } else if page > 1 {
        format!("{base}/manga/page/{page}?filter=1&order=numc")
    } else {
        format!("{base}/manga?filter=1&order=numc")
    };
    let (html, status, _) = fetch_text(client, &url, &config.referer_url).await?;
    if status >= 400 {
        return Err(anyhow!("MangaKatana HTTP {status}"));
    }
    let items = parse_mangakatana_list(&html, base);
    if items.is_empty() {
        let fallback_url = format!("{base}/manga");
        let (html2, _, _) = fetch_text(client, &fallback_url, &config.referer_url).await?;
        Ok(parse_mangakatana_list(&html2, base))
    } else {
        Ok(items)
    }
}

async fn mangakatana_search(
    client: &reqwest::Client,
    config: &SourceConfig,
    query: &str,
) -> Result<Vec<MangaSummary>> {
    let base = config.base_url.trim_end_matches('/');
    let url = format!("{base}/?search={}&search_by=book_name", urlencoding(query));
    let (html, status, _) = fetch_text(client, &url, &config.referer_url).await?;
    if status >= 400 {
        return Err(anyhow!("MangaKatana HTTP {status}"));
    }
    Ok(parse_mangakatana_list(&html, base))
}

async fn mangakatana_detail(
    client: &reqwest::Client,
    config: &SourceConfig,
    slug: &str,
) -> Result<MangaDetail> {
    let base = config.base_url.trim_end_matches('/');
    let url = format!("{base}/manga/{slug}");
    let (html, status, _) = fetch_text(client, &url, &config.referer_url).await?;
    if status >= 400 {
        return Err(anyhow!("MangaKatana HTTP {status}"));
    }
    let document = Html::parse_document(&html);
    let title_sel = Selector::parse("h1.heading").unwrap();
    let title = clean_text(
        &document
            .select(&title_sel)
            .next()
            .map(|t| t.text().collect::<String>())
            .unwrap_or_default(),
    );
    if title.is_empty() {
        return Err(anyhow!("MangaKatana detail has no title"));
    }
    let alt_titles = first_text(&document, ".alt_name");
    let authors = all_text(&document, ".authors a, .author");

    // Genres MUST come from the meta row labelled "Genres:". An unscoped
    // `.genres a` selector also matches MangaKatana's site-wide genre nav
    // and pollutes every series with unrelated tags.
    let mut genres: Vec<String> = Vec::new();
    let row_meta_sel = Selector::parse(".meta li.d-row-small, li.d-row-small").unwrap();
    let label_meta_sel = Selector::parse(".d-cell-small.label").unwrap();
    let value_meta_sel = Selector::parse(".d-cell-small.value").unwrap();
    let value_a_sel = Selector::parse(".d-cell-small.value a").unwrap();
    let mut meta_status = String::new();
    for row in document.select(&row_meta_sel) {
        let label = row
            .select(&label_meta_sel)
            .next()
            .map(|e| clean_text(&e.text().collect::<String>()))
            .unwrap_or_default()
            .to_ascii_lowercase();
        if label.contains("genre") {
            for g in row.select(&value_a_sel) {
                let t = clean_text(&g.text().collect::<String>());
                if !t.is_empty() && !genres.contains(&t) {
                    genres.push(t);
                }
            }
        } else if label.starts_with("status") && meta_status.is_empty() {
            if let Some(v) = row.select(&value_meta_sel).next() {
                meta_status = clean_text(&v.text().collect::<String>());
            }
        }
    }
    if genres.is_empty() {
        genres = all_text(&document, ".meta .genres a");
    }

    let status_raw = {
        let s = first_text(&document, ".meta .status, .value.status");
        if s.is_empty() { meta_status } else { s }
    }
    .to_ascii_lowercase();
    let status = if status_raw.contains("complete") {
        "Completed"
    } else if status_raw.contains("hiatus") {
        "Hiatus"
    } else {
        "Ongoing"
    };
    let cover_raw = first_attr(&document, ".cover img, #single_book img", "src");
    let mut cover = normalize_url(&cover_raw, base);
    if cover.is_empty() {
        cover = MangaSummary::fallback_asset(slug).to_string();
    }
    let description = clean_text(&first_text(&document, ".summary p"))
        .trim_start_matches("Description")
        .trim()
        .to_string();
    let format = if genres
        .iter()
        .any(|g| g.to_ascii_lowercase().contains("manhwa"))
    {
        "Manhwa"
    } else if genres
        .iter()
        .any(|g| g.to_ascii_lowercase().contains("manhua"))
    {
        "Manhua"
    } else {
        "Manga"
    };

    let row_sel = Selector::parse(".chapters tr").unwrap();
    let a_sel = Selector::parse(".chapter a").unwrap();
    let time_sel = Selector::parse(".update_time").unwrap();
    let mut chapters = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for row in document.select(&row_sel) {
        let Some(a) = row.select(&a_sel).next() else {
            continue;
        };
        let href = a.value().attr("href").unwrap_or_default();
        let full = normalize_url(href, base);
        let Some(ext_id) = full.split('/').filter(|s| !s.is_empty()).next_back() else {
            continue;
        };
        let ext_id = ext_id.split('?').next().unwrap_or(ext_id).to_string();
        if ext_id.is_empty() || !seen.insert(ext_id.clone()) {
            continue;
        }
        let full_label = clean_text(&a.text().collect::<String>());
        let number = extract_chapter_number(&full_label);
        let title_part = full_label
            .split_once(':')
            .map(|(_, rest)| clean_text(rest))
            .unwrap_or_else(|| full_label.clone());
        let published = clean_text(
            &row.select(&time_sel)
                .next()
                .map(|t| t.text().collect::<String>())
                .unwrap_or_default(),
        );
        chapters.push(Chapter {
            id: 0,
            manga_id: 0,
            external_id: ext_id,
            source_url: full,
            number,
            label: format_chapter_label(number, &full_label),
            title: if title_part.is_empty() {
                full_label.clone()
            } else {
                title_part
            },
            scanlator: "MangaKatana".to_string(),
            published_text: published,
            page_count: 0,
            is_read: false,
            pages_cache: Vec::new(),
        });
    }
    chapters.sort_by(|a, b| {
        b.number
            .partial_cmp(&a.number)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let latest = chapters.first();

    Ok(MangaDetail {
        summary: MangaSummary {
            id: 0,
            source: SourceId::MangaKatana,
            slug: slug.to_string(),
            source_url: url,
            title,
            cover_url: cover,
            fallback_cover: MangaSummary::fallback_asset(slug).to_string(),
            author: authors.first().cloned().unwrap_or_else(|| "Unknown".into()),
            status: status.to_string(),
            format: format.to_string(),
            genres: genres.into_iter().take(12).collect(),
            rating: 4.75,
            latest_chapter_text: latest
                .map(|c| c.label.clone())
                .unwrap_or_else(|| "—".into()),
            latest_chapter_num: latest.map(|c| c.number).unwrap_or(0.0),
            description: if description.is_empty() {
                "Live manga synced from MangaKatana.".into()
            } else {
                description
            },
            in_library: false,
            reading_status: crate::models::ReadingStatus::Reading,
            unread_count: 0,
            is_live: true,
            updated_text: String::new(),
        },
        alt_titles,
        artist: authors.get(1).cloned().unwrap_or_default(),
        year: None,
        chapters,
        live_mode: "live".into(),
        live_message: String::new(),
    })
}

async fn mangakatana_pages(
    client: &reqwest::Client,
    config: &SourceConfig,
    slug: &str,
    chapter_id: &str,
) -> Result<Vec<String>> {
    let base = config.base_url.trim_end_matches('/');
    let url = format!("{base}/manga/{slug}/{chapter_id}");
    let referer = format!("{base}/manga/{slug}");
    let (html, status, _) = fetch_text(client, &url, &referer).await?;
    if status >= 400 {
        return Err(anyhow!("MangaKatana HTTP {status}"));
    }

    let mut best: Vec<String> = Vec::new();
    for name in ["thzq", "ytaw", "htnc", "btps", "data_src"] {
        let pattern = format!(r"(?s)var\s+{name}\s*=\s*\[(.*?)\]\s*;");
        let Ok(re) = regex::Regex::new(&pattern) else {
            continue;
        };
        let Some(caps) = re.captures(&html) else {
            continue;
        };
        let Some(body) = caps.get(1) else { continue };
        let str_re = regex::Regex::new(r#"['"](https?://[^'"]+)['"]"#).unwrap();
        let pages: Vec<String> = str_re
            .captures_iter(body.as_str())
            .filter_map(|c| c.get(1).map(|m| m.as_str().to_string()))
            .collect();
        if pages.len() > best.len() {
            best = pages;
        }
    }
    if best.is_empty() {
        let re = regex::Regex::new(r#"https?://i\d+\.mangakatana\.com/token/[^'\"\s)]+"#).unwrap();
        let mut seen = std::collections::HashSet::new();
        best = re
            .find_iter(&html)
            .map(|m| m.as_str().to_string())
            .filter(|u| seen.insert(u.clone()))
            .collect();
    }
    if best.is_empty() {
        Err(anyhow!("no chapter images in MangaKatana page"))
    } else {
        Ok(best)
    }
}

// ---------------------------------------------------------------------------
// MangaGeko
// ---------------------------------------------------------------------------

fn parse_mangageko_list(html: &str, base_url: &str) -> Vec<MangaSummary> {
    let document = Html::parse_document(html);
    let item_sel = Selector::parse("li.novel-item").unwrap();
    let link_sel = Selector::parse("a[href*='/manga/']").unwrap();
    let title_sel = Selector::parse(".novel-title").unwrap();
    let img_sel = Selector::parse("figure img, img.lazy").unwrap();
    let ch_sel = Selector::parse(".chapter-title, .novel-stats strong").unwrap();
    let author_sel = Selector::parse("h6").unwrap();
    let score_sel = Selector::parse(".score").unwrap();
    let stats_span_sel = Selector::parse(".novel-stats span").unwrap();
    let summary_sel = Selector::parse(".summary").unwrap();

    let mut items = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for el in document.select(&item_sel) {
        let Some(link) = el.select(&link_sel).next() else {
            continue;
        };
        let href = link.value().attr("href").unwrap_or_default();
        let slug = slug_from_href(href);
        if slug.is_empty() || !seen.insert(slug.clone()) {
            continue;
        }
        let title = {
            let t = clean_text(
                &el.select(&title_sel)
                    .next()
                    .map(|t| t.text().collect::<String>())
                    .unwrap_or_default(),
            );
            if !t.is_empty() {
                t
            } else {
                link.value().attr("title").unwrap_or_default().to_string()
            }
        };
        if title.is_empty() {
            continue;
        }
        let mut cover = String::new();
        for img in el.select(&img_sel) {
            let raw = img
                .value()
                .attr("data-src")
                .or_else(|| img.value().attr("src"))
                .unwrap_or_default();
            if raw.is_empty() || raw.contains("loading.gif") || raw.contains("default-placeholder")
            {
                continue;
            }
            cover = normalize_url(raw, base_url);
            break;
        }
        if cover.is_empty() {
            cover = MangaSummary::fallback_asset(&slug).to_string();
        }
        let ch_raw = clean_text(
            &el.select(&ch_sel)
                .next()
                .map(|c| c.text().collect::<String>())
                .unwrap_or_default(),
        );
        let ch_num = extract_chapter_number(&ch_raw);
        let latest_text = if ch_num > 0.0 {
            format_chapter_label(ch_num, &ch_raw)
        } else {
            let cleaned = ch_raw.replace("-eng-li", "").trim().to_string();
            if cleaned.is_empty() {
                "Latest".into()
            } else {
                cleaned
            }
        };
        let author = clean_text(
            &el.select(&author_sel)
                .next()
                .map(|a| a.text().collect::<String>())
                .unwrap_or_default(),
        )
        .replace("Author(S):", "")
        .trim()
        .to_string();
        let rating = clean_text(
            &el.select(&score_sel)
                .next()
                .map(|s| s.text().collect::<String>())
                .unwrap_or_default(),
        )
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.')
        .collect::<String>()
        .parse::<f32>()
        .ok()
        .filter(|r| *r > 0.0 && *r <= 5.0)
        .unwrap_or(4.6);
        let updated = clean_text(
            &el.select(&stats_span_sel)
                .next()
                .map(|s| s.text().collect::<String>())
                .unwrap_or_default(),
        )
        .replacen("update", "", 1)
        .replacen("Added", "", 1)
        .trim()
        .to_string();
        let description = clean_text(
            &el.select(&summary_sel)
                .next()
                .map(|s| s.text().collect::<String>())
                .unwrap_or_default(),
        );

        items.push(MangaSummary {
            id: 0,
            source: SourceId::MangaGeko,
            slug: slug.clone(),
            source_url: normalize_url(href, base_url),
            title,
            cover_url: cover,
            fallback_cover: MangaSummary::fallback_asset(&slug).to_string(),
            author,
            status: "Ongoing".into(),
            format: "Manhwa".into(),
            genres: Vec::new(),
            rating,
            latest_chapter_text: latest_text,
            latest_chapter_num: ch_num,
            description,
            in_library: false,
            reading_status: crate::models::ReadingStatus::Reading,
            unread_count: 0,
            is_live: true,
            updated_text: updated,
        });
    }

    // Prefer entries with parsed chapter numbers first when scraping the jumbo feed
    let with_ch: Vec<_> = items
        .iter()
        .filter(|i| i.latest_chapter_num > 0.0)
        .cloned()
        .collect();
    if with_ch.len() >= 12 {
        let without: Vec<_> = items
            .into_iter()
            .filter(|i| i.latest_chapter_num == 0.0)
            .collect();
        return with_ch.into_iter().chain(without).collect();
    }
    items
}

async fn mangageko_browse(
    client: &reqwest::Client,
    config: &SourceConfig,
    mode: &str,
    page: u32,
) -> Result<Vec<MangaSummary>> {
    let base = config.base_url.trim_end_matches('/');
    let order = if mode == "latest" {
        ""
    } else {
        "&order=popular"
    };
    let url = format!("{base}/jumbo/manga/?page={page}{order}");
    let (html, status, _) = fetch_text(client, &url, &config.referer_url).await?;
    if status >= 400 {
        return Err(anyhow!("MangaGeko HTTP {status}"));
    }
    let mut items = parse_mangageko_list(&html, base);
    let with_ch: Vec<_> = items
        .iter()
        .filter(|i| i.latest_chapter_num > 0.0)
        .cloned()
        .collect();
    if with_ch.len() >= 8 {
        let mut rest: Vec<_> = items
            .into_iter()
            .filter(|i| i.latest_chapter_num <= 0.0)
            .collect();
        let mut out = with_ch;
        out.append(&mut rest);
        items = out;
    }
    Ok(items)
}

async fn mangageko_search(
    client: &reqwest::Client,
    config: &SourceConfig,
    query: &str,
) -> Result<Vec<MangaSummary>> {
    let base = config.base_url.trim_end_matches('/');
    let url = format!("{base}/search/?search={}", urlencoding(query));
    let (html, status, _) = fetch_text(client, &url, &config.referer_url).await?;
    if status >= 400 {
        return Err(anyhow!("MangaGeko HTTP {status}"));
    }
    Ok(parse_mangageko_list(&html, base))
}

async fn mangageko_detail(
    client: &reqwest::Client,
    config: &SourceConfig,
    slug: &str,
) -> Result<MangaDetail> {
    let base = config.base_url.trim_end_matches('/');
    let detail_url = format!("{base}/manga/{slug}/");
    let chapters_url = format!("{base}/manga/{slug}/all-chapters/");
    let (html, status, _) = fetch_text(client, &detail_url, &config.referer_url).await?;
    if status >= 400 {
        return Err(anyhow!("MangaGeko HTTP {status}"));
    }
    let (chapter_html, _, _) = fetch_text(client, &chapters_url, &detail_url).await?;

    let document = Html::parse_document(&html);
    let title = first_text(&document, "h1.novel-title, h1[itemprop='name']");
    if title.is_empty() {
        return Err(anyhow!("MangaGeko detail has no title"));
    }
    let author = first_text(&document, "[itemprop='author'], .author a")
        .trim_end_matches(',')
        .trim()
        .to_string();
    let cover_raw = first_attr(
        &document,
        ".fixed-img .cover img, .novel-header img, figure.cover img",
        "src",
    );
    let cover = {
        let c = normalize_url(&cover_raw, base);
        if c.is_empty() || c.contains("placeholder") {
            MangaSummary::fallback_asset(slug).to_string()
        } else {
            c
        }
    };
    let genres = all_text(&document, ".categories a");
    let status_raw =
        first_text(&document, ".header-stats strong, .header-stats .ongoing").to_ascii_lowercase();
    let status = if status_raw.contains("completed") {
        "Completed"
    } else {
        "Ongoing"
    };
    let mut description = first_text(&document, ".description");
    if let Some(idx) = description.to_ascii_lowercase().find("the summary is") {
        let rest = &description[idx + "the summary is".len()..];
        if rest.trim().len() > 20 {
            description = rest.trim().to_string();
        }
    }
    let format = if genres
        .iter()
        .any(|g| g.to_ascii_lowercase().contains("manhua"))
    {
        "Manhua"
    } else if genres
        .iter()
        .any(|g| g.to_ascii_lowercase().contains("manga"))
    {
        "Manga"
    } else {
        "Manhwa"
    };

    let chapter_doc = Html::parse_document(&chapter_html);
    let a_sel = Selector::parse("ul.chapter-list li a, a[href*='/reader/']").unwrap();
    let title_sel = Selector::parse(".chapter-title").unwrap();
    let time_sel = Selector::parse("time.chapter-update, time").unwrap();
    let mut chapters = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let re = regex::Regex::new(r"/reader/[^/]+/([^/?#]+)").unwrap();
    for a in chapter_doc.select(&a_sel) {
        let href = a.value().attr("href").unwrap_or_default();
        let Some(caps) = re.captures(href) else {
            continue;
        };
        let ext_id = caps
            .get(1)
            .unwrap()
            .as_str()
            .trim_end_matches('/')
            .to_string();
        if ext_id.is_empty() || !seen.insert(ext_id.clone()) {
            continue;
        }
        let raw_title = {
            let t = clean_text(
                &a.select(&title_sel)
                    .next()
                    .map(|t| t.text().collect::<String>())
                    .unwrap_or_default(),
            );
            if t.is_empty() {
                ext_id.clone()
            } else {
                t
            }
        };
        let cleaned = raw_title
            .replace("-eng-li", "")
            .replace("-raw", "")
            .trim()
            .to_string();
        let number = extract_chapter_number(&cleaned);
        let published = clean_text(
            &a.select(&time_sel)
                .next()
                .map(|t| t.text().collect::<String>())
                .unwrap_or_default(),
        );
        chapters.push(Chapter {
            id: 0,
            manga_id: 0,
            external_id: ext_id,
            source_url: normalize_url(href, base),
            number,
            label: format_chapter_label(number, &cleaned),
            title: if number > 0.0 {
                format!("Chapter {number}")
            } else {
                cleaned.clone()
            },
            scanlator: "MangaGeko".into(),
            published_text: published,
            page_count: 0,
            is_read: false,
            pages_cache: Vec::new(),
        });
    }
    chapters.sort_by(|a, b| {
        b.number
            .partial_cmp(&a.number)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let latest = chapters.first();

    Ok(MangaDetail {
        summary: MangaSummary {
            id: 0,
            source: SourceId::MangaGeko,
            slug: slug.to_string(),
            source_url: detail_url,
            title,
            cover_url: cover,
            fallback_cover: MangaSummary::fallback_asset(slug).to_string(),
            author: if author.is_empty() {
                "Unknown".into()
            } else {
                author
            },
            status: status.into(),
            format: format.into(),
            genres: genres.into_iter().take(12).collect(),
            rating: 4.7,
            latest_chapter_text: latest
                .map(|c| c.label.clone())
                .unwrap_or_else(|| "—".into()),
            latest_chapter_num: latest.map(|c| c.number).unwrap_or(0.0),
            description: if description.is_empty() {
                "Live series synced from MangaGeko.".into()
            } else {
                description
            },
            in_library: false,
            reading_status: crate::models::ReadingStatus::Reading,
            unread_count: 0,
            is_live: true,
            updated_text: String::new(),
        },
        alt_titles: String::new(),
        artist: String::new(),
        year: None,
        chapters,
        live_mode: "live".into(),
        live_message: String::new(),
    })
}

async fn mangageko_pages(
    client: &reqwest::Client,
    config: &SourceConfig,
    chapter_id: &str,
) -> Result<Vec<String>> {
    let base = config.base_url.trim_end_matches('/');
    let url = format!("{base}/reader/en/{chapter_id}/");
    let (html, status, _) = fetch_text(client, &url, &config.referer_url).await?;
    if status >= 400 {
        return Err(anyhow!("MangaGeko HTTP {status}"));
    }
    let document = Html::parse_document(&html);
    let img_sel = Selector::parse("#chapter-reader img, .page-in img").unwrap();
    let mut pages = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for img in document.select(&img_sel) {
        let raw = img
            .value()
            .attr("src")
            .or_else(|| img.value().attr("data-src"))
            .unwrap_or_default();
        if raw.is_empty() {
            continue;
        }
        let url = normalize_url(raw, base);
        let lower = url.to_ascii_lowercase();
        if lower.contains("loading.gif")
            || lower.contains("placeholder")
            || lower.contains("/static/")
            || lower.ends_with(".svg")
            || lower.contains("credits-mgeko")
        {
            continue;
        }
        if seen.insert(url.clone()) {
            pages.push(url);
        }
    }
    if pages.is_empty() {
        Err(anyhow!("no images in MangaGeko chapter"))
    } else {
        Ok(pages)
    }
}

// ---------------------------------------------------------------------------
// MangaHub (GraphQL when token configured, otherwise caller uses local cache)
// ---------------------------------------------------------------------------

async fn mangahub_graphql(
    client: &reqwest::Client,
    config: &SourceConfig,
    query: &str,
) -> Result<Value> {
    let endpoint = if config.api_url.trim().is_empty() {
        "https://api.mghcdn.com/graphql"
    } else {
        config.api_url.trim()
    };
    let validated_endpoint = validate_external_url(endpoint)?;
    let mut request = client
        .post(validated_endpoint)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .header("Origin", config.base_url.trim_end_matches('/'))
        .header("Referer", &config.referer_url)
        .json(&serde_json::json!({ "query": query }));
    if !config.auth_token.trim().is_empty() {
        request = request.header("x-mhub-access", config.auth_token.trim());
    }
    let response = request.send().await?;
    let status = response.status();
    let text = response.text().await?;
    if !status.is_success() {
        return Err(anyhow!("MangaHub HTTP {status}"));
    }
    let value: Value = serde_json::from_str(&text)?;
    if let Some(data) = value.get("data") {
        Ok(data.clone())
    } else {
        Err(anyhow!(
            "MangaHub requires x-mhub-access token (Cloudflare/API gate)"
        ))
    }
}

fn map_mangahub_rows(data: &Value, config: &SourceConfig) -> Vec<MangaSummary> {
    let rows = data
        .get("search")
        .and_then(|s| s.get("rows"))
        .and_then(|r| r.as_array())
        .cloned()
        .unwrap_or_default();
    let mut items = Vec::new();
    for row in rows {
        let slug = row.get("slug").and_then(|v| v.as_str()).unwrap_or_default();
        let title = row
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        if slug.is_empty() || title.is_empty() {
            continue;
        }
        let image = row
            .get("image")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        let cover = if image.starts_with("http") {
            image.to_string()
        } else if image.is_empty() {
            MangaSummary::fallback_asset(slug).to_string()
        } else {
            format!("https://thumb.mghcdn.com/{}", image.trim_start_matches('/'))
        };
        let genres: Vec<String> = row
            .get("genres")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .split(',')
            .map(|g| g.trim().to_string())
            .filter(|g| !g.is_empty())
            .collect();
        let latest_num = row
            .get("latestChapter")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0) as f32;
        items.push(MangaSummary {
            id: 0,
            source: SourceId::MangaHub,
            slug: slug.to_string(),
            source_url: format!("{}/manga/{slug}", config.base_url.trim_end_matches('/')),
            title: title.to_string(),
            cover_url: cover,
            fallback_cover: MangaSummary::fallback_asset(slug).to_string(),
            author: row
                .get("author")
                .and_then(|v| v.as_str())
                .unwrap_or("Unknown")
                .to_string(),
            status: if row.get("status").and_then(|v| v.as_str()) == Some("completed") {
                "Completed".into()
            } else {
                "Ongoing".into()
            },
            format: if genres
                .iter()
                .any(|g| g.to_ascii_lowercase().contains("manhwa"))
            {
                "Manhwa".into()
            } else {
                "Manga".into()
            },
            genres,
            rating: 4.8,
            latest_chapter_text: format_chapter_label(latest_num, ""),
            latest_chapter_num: latest_num,
            description: String::new(),
            in_library: false,
            reading_status: crate::models::ReadingStatus::Reading,
            unread_count: 0,
            is_live: true,
            updated_text: String::new(),
        });
    }
    items
}

async fn mangahub_browse(
    client: &reqwest::Client,
    config: &SourceConfig,
    mode: &str,
    page: u32,
) -> Result<Vec<MangaSummary>> {
    if config.auth_token.trim().is_empty() {
        return Err(anyhow!(
            "MangaHub token not configured — using indexed catalog"
        ));
    }
    let order = if mode == "latest" {
        "LATEST"
    } else {
        "POPULAR"
    };
    let offset = (page.saturating_sub(1)) * 24;
    let gql = format!(
        r#"{{ search(x:m01,q:"",genre:"all",mod:{order},limit:24,offset:{offset}){{ rows{{ id title slug image author status genres latestChapter }} }} }}"#
    );
    let data = mangahub_graphql(client, config, &gql).await?;
    Ok(map_mangahub_rows(&data, config))
}

async fn mangahub_search(
    client: &reqwest::Client,
    config: &SourceConfig,
    query: &str,
) -> Result<Vec<MangaSummary>> {
    if config.auth_token.trim().is_empty() {
        return Err(anyhow!(
            "MangaHub token not configured — using indexed catalog"
        ));
    }
    let safe_q = query.replace(['"', '\\'], "");
    let gql = format!(
        r#"{{ search(x:m01,q:"{safe_q}",genre:"all",mod:POPULAR,limit:24,offset:0){{ rows{{ id title slug image author status genres latestChapter }} }} }}"#
    );
    let data = mangahub_graphql(client, config, &gql).await?;
    Ok(map_mangahub_rows(&data, config))
}

async fn mangahub_detail(
    client: &reqwest::Client,
    config: &SourceConfig,
    slug: &str,
) -> Result<MangaDetail> {
    if config.auth_token.trim().is_empty() {
        return Err(anyhow!("indexed cache active"));
    }
    let safe_slug = slug.replace(['"', '\\'], "");
    let gql = format!(
        r#"{{ manga(x:m01,slug:"{safe_slug}"){{ title alternativeTitle slug image author artist status genres description latestChapter chapters{{ id number title slug date }} }} }}"#
    );
    let data = mangahub_graphql(client, config, &gql).await?;
    let m = data.get("manga").ok_or_else(|| anyhow!("not found"))?;
    let title = m
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or(slug)
        .to_string();
    let image = m.get("image").and_then(|v| v.as_str()).unwrap_or_default();
    let cover = if image.starts_with("http") {
        image.to_string()
    } else if image.is_empty() {
        MangaSummary::fallback_asset(slug).to_string()
    } else {
        format!("https://thumb.mghcdn.com/{}", image.trim_start_matches('/'))
    };
    let genres: Vec<String> = m
        .get("genres")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .split(',')
        .map(|g| g.trim().to_string())
        .filter(|g| !g.is_empty())
        .collect();
    let mut chapters = Vec::new();
    if let Some(arr) = m.get("chapters").and_then(|v| v.as_array()) {
        for c in arr {
            let num = c.get("number").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let ext_id = c
                .get("slug")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("chapter-{num}"));
            let title_raw = c
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            chapters.push(Chapter {
                id: 0,
                manga_id: 0,
                external_id: ext_id.clone(),
                source_url: format!(
                    "{}/chapter/{slug}/{ext_id}",
                    config.base_url.trim_end_matches('/')
                ),
                number: num,
                label: format_chapter_label(num, ""),
                title: if title_raw.is_empty() {
                    format!("Chapter {num}")
                } else {
                    title_raw
                },
                scanlator: "MangaHub".into(),
                published_text: c
                    .get("date")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .chars()
                    .take(10)
                    .collect(),
                page_count: 0,
                is_read: false,
                pages_cache: Vec::new(),
            });
        }
    }
    chapters.sort_by(|a, b| {
        b.number
            .partial_cmp(&a.number)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let latest_num = m
        .get("latestChapter")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0) as f32;

    Ok(MangaDetail {
        summary: MangaSummary {
            id: 0,
            source: SourceId::MangaHub,
            slug: slug.to_string(),
            source_url: format!("{}/manga/{slug}", config.base_url.trim_end_matches('/')),
            title,
            cover_url: cover,
            fallback_cover: MangaSummary::fallback_asset(slug).to_string(),
            author: m
                .get("author")
                .and_then(|v| v.as_str())
                .unwrap_or("Unknown")
                .into(),
            status: if m.get("status").and_then(|v| v.as_str()) == Some("completed") {
                "Completed".into()
            } else {
                "Ongoing".into()
            },
            format: if genres
                .iter()
                .any(|g| g.to_ascii_lowercase().contains("manhwa"))
            {
                "Manhwa".into()
            } else {
                "Manga".into()
            },
            genres: genres.clone(),
            rating: 4.8,
            latest_chapter_text: format_chapter_label(latest_num, ""),
            latest_chapter_num: latest_num,
            description: m
                .get("description")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            in_library: false,
            reading_status: crate::models::ReadingStatus::Reading,
            unread_count: 0,
            is_live: true,
            updated_text: String::new(),
        },
        alt_titles: m
            .get("alternativeTitle")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        artist: m
            .get("artist")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        year: None,
        chapters,
        live_mode: "live".into(),
        live_message: String::new(),
    })
}

async fn mangahub_pages(
    client: &reqwest::Client,
    config: &SourceConfig,
    slug: &str,
    chapter_id: &str,
) -> Result<Vec<String>> {
    let num = extract_chapter_number(chapter_id);
    let safe_slug = slug.replace(['"', '\\'], "");
    let gql = format!(r#"{{ chapter(x:m01,slug:"{safe_slug}",number:{num}){{ pages }} }}"#);
    let data = mangahub_graphql(client, config, &gql).await?;
    let raw = data
        .get("chapter")
        .and_then(|c| c.get("pages"))
        .and_then(|p| p.as_str())
        .ok_or_else(|| anyhow!("no pages field"))?;
    let parsed: Value = serde_json::from_str(raw)?;
    let mut pages = Vec::new();
    if let Some(arr) = parsed.get("i").and_then(|v| v.as_array()) {
        let prefix = parsed.get("p").and_then(|v| v.as_str()).unwrap_or("");
        for img in arr.iter().filter_map(|v| v.as_str()) {
            pages.push(format!("https://imgx.mghcdn.com/{prefix}{img}"));
        }
    } else if let Some(obj) = parsed.as_object() {
        let mut keys: Vec<_> = obj.keys().collect();
        keys.sort_by_key(|k| k.parse::<u32>().unwrap_or(0));
        for key in keys {
            if let Some(v) = obj.get(key).and_then(|v| v.as_str()) {
                if v.starts_with("http") {
                    pages.push(v.to_string());
                } else {
                    pages.push(format!(
                        "https://imgx.mghcdn.com/{}",
                        v.trim_start_matches('/')
                    ));
                }
            }
        }
    }
    if pages.is_empty() {
        Err(anyhow!("empty MangaHub pages payload"))
    } else {
        Ok(pages)
    }
}

// ---------------------------------------------------------------------------
// Public API used by the worker
// ---------------------------------------------------------------------------

pub async fn browse(
    client: &reqwest::Client,
    config: &SourceConfig,
    mode: &str,
    page: u32,
) -> Result<Vec<MangaSummary>> {
    match config.id {
        SourceId::MangaKatana => mangakatana_browse(client, config, mode, page).await,
        SourceId::MangaGeko => mangageko_browse(client, config, mode, page).await,
        SourceId::MangaHub => mangahub_browse(client, config, mode, page).await,
    }
}

pub async fn search(
    client: &reqwest::Client,
    config: &SourceConfig,
    query: &str,
) -> Result<Vec<MangaSummary>> {
    match config.id {
        SourceId::MangaKatana => mangakatana_search(client, config, query).await,
        SourceId::MangaGeko => mangageko_search(client, config, query).await,
        SourceId::MangaHub => mangahub_search(client, config, query).await,
    }
}

pub async fn detail(
    client: &reqwest::Client,
    config: &SourceConfig,
    slug: &str,
) -> Result<MangaDetail> {
    match config.id {
        SourceId::MangaKatana => mangakatana_detail(client, config, slug).await,
        SourceId::MangaGeko => mangageko_detail(client, config, slug).await,
        SourceId::MangaHub => mangahub_detail(client, config, slug).await,
    }
}

pub async fn pages(
    client: &reqwest::Client,
    config: &SourceConfig,
    slug: &str,
    chapter_id: &str,
) -> Result<Vec<String>> {
    match config.id {
        SourceId::MangaKatana => mangakatana_pages(client, config, slug, chapter_id).await,
        SourceId::MangaGeko => mangageko_pages(client, config, chapter_id).await,
        SourceId::MangaHub => mangahub_pages(client, config, slug, chapter_id).await,
    }
}

pub async fn ping(client: &reqwest::Client, mut config: SourceConfig) -> SourceConfig {
    let start = Instant::now();
    if config.id == SourceId::MangaHub && config.auth_token.trim().is_empty() {
        config.latency_ms = 45;
        config.status = "cached".into();
        config.status_note =
            "Cloudflare/API gate active — built-in indexed catalog ready (add x-mhub-access token for live GraphQL)"
                .into();
        return config;
    }
    let test_url = match config.id {
        SourceId::MangaHub => config
            .api_url
            .clone()
            .if_empty_then("https://api.mghcdn.com/graphql".into()),
        SourceId::MangaGeko => format!("{}/jumbo/manga/", config.base_url.trim_end_matches('/')),
        SourceId::MangaKatana => config.base_url.clone(),
    };
    match fetch_text(client, &test_url, &config.referer_url).await {
        Ok((_, status, latency)) => {
            config.latency_ms = latency as i64;
            if (200..400).contains(&status) {
                config.status = "online".into();
                config.status_note = format!("HTTP {status} — live connector verified");
            } else {
                config.status = "degraded".into();
                config.status_note = format!("HTTP {status} — rate-limited or challenge active");
            }
        }
        Err(err) => {
            config.latency_ms = start.elapsed().as_millis() as i64;
            config.status = if config.id == SourceId::MangaHub {
                "cached".into()
            } else {
                "offline".into()
            };
            config.status_note = err.to_string();
        }
    }
    config
}

pub fn parse_direct_url(input: &str) -> Option<(SourceId, String)> {
    let trimmed = input.trim();
    if !trimmed.contains("://") && !trimmed.starts_with("www.") {
        return None;
    }
    let url = reqwest::Url::parse(trimmed).ok()?;
    let host = url.host_str()?.to_ascii_lowercase();
    let slug = slug_from_href(url.path());
    if slug.is_empty() {
        return None;
    }
    let source = if host.contains("mangakatana") {
        SourceId::MangaKatana
    } else if host.contains("mgeko") || host.contains("mangageko") {
        SourceId::MangaGeko
    } else if host.contains("mangahub") {
        SourceId::MangaHub
    } else {
        return None;
    };
    Some((source, slug))
}

fn first_text(document: &Html, selector: &str) -> String {
    let sel = Selector::parse(selector).unwrap();
    clean_text(
        &document
            .select(&sel)
            .next()
            .map(|el| el.text().collect::<String>())
            .unwrap_or_default(),
    )
}

fn all_text(document: &Html, selector: &str) -> Vec<String> {
    let sel = Selector::parse(selector).unwrap();
    document
        .select(&sel)
        .map(|el| clean_text(&el.text().collect::<String>()))
        .filter(|t| !t.is_empty())
        .collect()
}

fn first_attr(document: &Html, selector: &str, attr: &str) -> String {
    let sel = Selector::parse(selector).unwrap();
    document
        .select(&sel)
        .next()
        .and_then(|el| {
            el.value()
                .attr(if attr == "src" { "data-src" } else { attr })
                .or_else(|| el.value().attr(attr))
        })
        .unwrap_or_default()
        .to_string()
}

fn urlencoding(value: &str) -> String {
    value
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            b' ' => "+".to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

trait IfEmpty {
    fn if_empty_then(self, fallback: String) -> String;
}
impl IfEmpty for String {
    fn if_empty_then(self, fallback: String) -> String {
        if self.trim().is_empty() {
            fallback
        } else {
            self
        }
    }
}
