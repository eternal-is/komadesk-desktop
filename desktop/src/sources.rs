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
            .or_else(|| img.value().attr("data-lazy-src"))
            .or_else(|| img.value().attr("data-original"))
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
// MangaDex (Official Public JSON REST API — api.mangadex.org)
// ---------------------------------------------------------------------------

fn mangadex_pick_localized(val: &Value) -> String {
    if let Some(s) = val.get("en").and_then(|v| v.as_str()) {
        return clean_text(s);
    }
    if let Some(s) = val.get("ja-ro").and_then(|v| v.as_str()) {
        return clean_text(s);
    }
    if let Some(obj) = val.as_object() {
        if let Some(first) = obj.values().find_map(|v| v.as_str()) {
            return clean_text(first);
        }
    }
    String::new()
}

fn mangadex_parse_item(item: &Value) -> Option<MangaSummary> {
    let id = item.get("id")?.as_str()?.to_string();
    let attrs = item.get("attributes")?;
    let title = mangadex_pick_localized(attrs.get("title")?);
    if title.is_empty() {
        return None;
    }

    let mut cover_file = String::new();
    let mut author = String::new();
    if let Some(rels) = item.get("relationships").and_then(|v| v.as_array()) {
        for rel in rels {
            let rtype = rel.get("type").and_then(|v| v.as_str()).unwrap_or("");
            if rtype == "cover_art" && cover_file.is_empty() {
                if let Some(fname) = rel
                    .get("attributes")
                    .and_then(|a| a.get("fileName"))
                    .and_then(|v| v.as_str())
                {
                    cover_file = fname.to_string();
                }
            } else if rtype == "author" && author.is_empty() {
                if let Some(name) = rel
                    .get("attributes")
                    .and_then(|a| a.get("name"))
                    .and_then(|v| v.as_str())
                {
                    author = name.to_string();
                }
            }
        }
    }

    let cover_url = if cover_file.is_empty() {
        MangaSummary::fallback_asset(&id).to_string()
    } else {
        format!("https://uploads.mangadex.org/covers/{id}/{cover_file}.256.jpg")
    };

    let genres: Vec<String> = attrs
        .get("tags")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|t| t.pointer("/attributes/name/en").and_then(|v| v.as_str()))
                .map(|s| s.to_string())
                .take(8)
                .collect()
        })
        .unwrap_or_default();

    let status_raw = attrs
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("ongoing");
    let status = match status_raw {
        "completed" => "Completed",
        "hiatus" => "Hiatus",
        "cancelled" => "Cancelled",
        _ => "Ongoing",
    }
    .to_string();

    let orig_lang = attrs
        .get("originalLanguage")
        .and_then(|v| v.as_str())
        .unwrap_or("ja");
    let format = match orig_lang {
        "ko" => "Manhwa",
        "zh" | "zh-hk" => "Manhua",
        _ => "Manga",
    }
    .to_string();

    let last_ch_str = attrs
        .get("lastChapter")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let last_ch_num = last_ch_str.parse::<f32>().unwrap_or(0.0);
    let latest_text = if last_ch_num > 0.0 {
        format_chapter_label(last_ch_num, "")
    } else {
        "Latest".to_string()
    };

    let updated_at = attrs
        .get("updatedAt")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .chars()
        .take(10)
        .collect::<String>();

    let description = attrs
        .get("description")
        .map(mangadex_pick_localized)
        .unwrap_or_default();

    Some(MangaSummary {
        id: 0,
        source: SourceId::MangaDex,
        slug: id.clone(),
        source_url: format!("https://mangadex.org/title/{id}"),
        title,
        cover_url,
        fallback_cover: MangaSummary::fallback_asset(&id).to_string(),
        author: if author.is_empty() {
            "Unknown".into()
        } else {
            author
        },
        status,
        format,
        genres,
        rating: 4.8,
        latest_chapter_text: latest_text,
        latest_chapter_num: last_ch_num,
        description,
        in_library: false,
        reading_status: crate::models::ReadingStatus::Reading,
        unread_count: 0,
        is_live: true,
        updated_text: updated_at,
    })
}

async fn mangadex_get_json(client: &reqwest::Client, url: &str) -> Result<Value> {
    let validated = validate_external_url(url)?;
    let resp = client
        .get(validated)
        .header(
            "User-Agent",
            "KomaDesk/1.0 (https://github.com/eternal-is/komadesk-desktop)",
        )
        .header("Accept", "application/json")
        .send()
        .await?;
    let status = resp.status();
    let text = resp.text().await?;
    if !status.is_success() {
        return Err(anyhow!("MangaDex HTTP {status}"));
    }
    Ok(serde_json::from_str(&text)?)
}

async fn mangadex_browse(
    client: &reqwest::Client,
    config: &SourceConfig,
    mode: &str,
    page: u32,
) -> Result<Vec<MangaSummary>> {
    let api = if config.api_url.trim().is_empty() {
        "https://api.mangadex.org"
    } else {
        config.api_url.trim().trim_end_matches('/')
    };
    let offset = page.saturating_sub(1) * 24;
    let order = if mode == "latest" {
        "order[latestUploadedChapter]=desc"
    } else {
        "order[followedCount]=desc"
    };
    let url = format!(
        "{api}/manga?limit=24&offset={offset}&{order}&includes[]=cover_art&includes[]=author&availableTranslatedLanguage[]=en&contentRating[]=safe&contentRating[]=suggestive"
    );
    let data = mangadex_get_json(client, &url).await?;
    let items = data
        .get("data")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(mangadex_parse_item).collect())
        .unwrap_or_default();
    Ok(items)
}

async fn mangadex_search(
    client: &reqwest::Client,
    config: &SourceConfig,
    query: &str,
) -> Result<Vec<MangaSummary>> {
    let api = if config.api_url.trim().is_empty() {
        "https://api.mangadex.org"
    } else {
        config.api_url.trim().trim_end_matches('/')
    };
    let url = format!(
        "{api}/manga?limit=24&title={}&includes[]=cover_art&includes[]=author&availableTranslatedLanguage[]=en&order[relevance]=desc",
        urlencoding(query.trim())
    );
    let data = mangadex_get_json(client, &url).await?;
    let items = data
        .get("data")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(mangadex_parse_item).collect())
        .unwrap_or_default();
    Ok(items)
}

async fn mangadex_detail(
    client: &reqwest::Client,
    config: &SourceConfig,
    slug: &str,
) -> Result<MangaDetail> {
    let api = if config.api_url.trim().is_empty() {
        "https://api.mangadex.org"
    } else {
        config.api_url.trim().trim_end_matches('/')
    };
    let detail_url = format!("{api}/manga/{slug}?includes[]=cover_art&includes[]=author&includes[]=artist");
    let feed_url = format!(
        "{api}/manga/{slug}/feed?translatedLanguage[]=en&order[chapter]=desc&limit=200&includes[]=scanlation_group"
    );
    let (detail_res, feed_res) = tokio::join!(
        mangadex_get_json(client, &detail_url),
        mangadex_get_json(client, &feed_url)
    );
    let detail_json = detail_res?;
    let item = detail_json
        .get("data")
        .ok_or_else(|| anyhow!("MangaDex manga not found"))?;
    let mut summary = mangadex_parse_item(item).ok_or_else(|| anyhow!("invalid MangaDex item"))?;
    let mut artist = String::new();
    if let Some(rels) = item.get("relationships").and_then(|v| v.as_array()) {
        for rel in rels {
            if rel.get("type").and_then(|v| v.as_str()) == Some("artist") {
                if let Some(name) = rel.pointer("/attributes/name").and_then(|v| v.as_str()) {
                    artist = name.to_string();
                    break;
                }
            }
        }
    }

    let mut chapters = Vec::new();
    let mut seen_nums = std::collections::HashSet::new();
    if let Ok(feed_json) = feed_res {
        if let Some(arr) = feed_json.get("data").and_then(|v| v.as_array()) {
            for ch in arr {
                let ch_id = ch.get("id").and_then(|v| v.as_str()).unwrap_or_default();
                let attrs = match ch.get("attributes") {
                    Some(a) => a,
                    None => continue,
                };
                let pages_count = attrs.get("pages").and_then(|v| v.as_i64()).unwrap_or(0);
                if ch_id.is_empty() || pages_count == 0 {
                    continue;
                }
                let ch_str = attrs.get("chapter").and_then(|v| v.as_str()).unwrap_or("0");
                let num = ch_str.parse::<f32>().unwrap_or(0.0);
                let dedup_key = format!("{ch_str}");
                if !ch_str.is_empty() && !seen_nums.insert(dedup_key) {
                    continue;
                }
                let ch_title = attrs
                    .get("title")
                    .and_then(|v| v.as_str())
                    .map(clean_text)
                    .unwrap_or_default();
                let scanlator = ch
                    .get("relationships")
                    .and_then(|v| v.as_array())
                    .and_then(|rels| {
                        rels.iter()
                            .find(|r| r.get("type").and_then(|t| t.as_str()) == Some("scanlation_group"))
                            .and_then(|r| r.pointer("/attributes/name").and_then(|n| n.as_str()))
                    })
                    .unwrap_or("MangaDex")
                    .to_string();
                let published = attrs
                    .get("publishAt")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .chars()
                    .take(10)
                    .collect();

                chapters.push(Chapter {
                    id: 0,
                    manga_id: 0,
                    external_id: ch_id.to_string(),
                    source_url: format!("https://mangadex.org/chapter/{ch_id}"),
                    number: num,
                    label: format_chapter_label(num, ch_str),
                    title: if ch_title.is_empty() {
                        format!("Chapter {ch_str}")
                    } else {
                        ch_title
                    },
                    scanlator,
                    published_text: published,
                    page_count: pages_count as usize,
                    is_read: false,
                    pages_cache: Vec::new(),
                });
            }
        }
    }
    chapters.sort_by(|a, b| {
        b.number
            .partial_cmp(&a.number)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    if let Some(first) = chapters.first() {
        summary.latest_chapter_num = first.number;
        summary.latest_chapter_text = first.label.clone();
    }

    Ok(MangaDetail {
        summary,
        alt_titles: String::new(),
        artist,
        year: item
            .pointer("/attributes/year")
            .and_then(|v| v.as_i64())
            .map(|y| y as i32),
        chapters,
        live_mode: "live".into(),
        live_message: String::new(),
    })
}

async fn mangadex_pages(
    client: &reqwest::Client,
    config: &SourceConfig,
    chapter_id: &str,
) -> Result<Vec<String>> {
    let api = if config.api_url.trim().is_empty() {
        "https://api.mangadex.org"
    } else {
        config.api_url.trim().trim_end_matches('/')
    };
    let url = format!("{api}/at-home/server/{chapter_id}");
    let data = mangadex_get_json(client, &url).await?;
    let base_url = data
        .get("baseUrl")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow!("MangaDex at-home missing baseUrl"))?
        .trim_end_matches('/');
    let hash = data
        .pointer("/chapter/hash")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow!("MangaDex at-home missing hash"))?;
    let files = data
        .pointer("/chapter/data")
        .and_then(|v| v.as_array())
        .ok_or_else(|| anyhow!("MangaDex at-home missing data"))?;
    let pages: Vec<String> = files
        .iter()
        .filter_map(|v| v.as_str())
        .map(|f| format!("{base_url}/data/{hash}/{f}"))
        .collect();
    if pages.is_empty() {
        Err(anyhow!("MangaDex returned 0 pages"))
    } else {
        Ok(pages)
    }
}

// ---------------------------------------------------------------------------
// MangaHere (www.mangahere.cc + m.mangahere.cc/roll_manga/)
// ---------------------------------------------------------------------------

async fn fetch_text_with_cookie(
    client: &reqwest::Client,
    url: &str,
    referer: &str,
    cookie: &str,
) -> Result<(String, u16, u128)> {
    let validated = validate_external_url(url)?;
    let start = Instant::now();
    let response = client
        .get(validated)
        .header("Referer", referer)
        .header("Cookie", cookie)
        .header(
            "Accept",
            "text/html,application/xhtml+xml,application/xml;q=0.9,image/webp,*/*;q=0.8",
        )
        .send()
        .await?;
    let status = response.status().as_u16();
    let text = response.text().await?;
    Ok((text, status, start.elapsed().as_millis()))
}

fn parse_dm5_list(html: &str, base_url: &str, source: SourceId) -> Vec<MangaSummary> {
    let document = Html::parse_document(html);
    let item_sel = Selector::parse("ul.manga-list-1-list li, ul.manga-list-4-list li").unwrap();
    let link_sel = Selector::parse("p.manga-list-1-item-title a, p.manga-list-4-item-title a, a[href*='/manga/']").unwrap();
    let img_sel = Selector::parse("img.manga-list-1-cover, img.manga-list-4-cover, img").unwrap();
    let ch_sel = Selector::parse("p.manga-list-1-item-subtitle a, p.manga-list-4-item-part a").unwrap();
    let score_sel = Selector::parse("span.item-score").unwrap();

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
        let title = clean_text(link.value().attr("title").unwrap_or_default())
            .if_empty_then(clean_text(&link.text().collect::<String>()));
        if title.is_empty() {
            continue;
        }
        let cover_raw = el
            .select(&img_sel)
            .next()
            .and_then(|i| i.value().attr("src").or_else(|| i.value().attr("data-src")))
            .unwrap_or_default();
        let cover = normalize_url(cover_raw, base_url)
            .if_empty_then(MangaSummary::fallback_asset(&slug).to_string());

        let ch_raw = clean_text(
            &el.select(&ch_sel)
                .next()
                .map(|c| c.text().collect::<String>())
                .unwrap_or_default(),
        );
        let ch_num = extract_chapter_number(&ch_raw);
        let latest_text = if ch_num > 0.0 {
            format_chapter_label(ch_num, &ch_raw)
        } else if ch_raw.is_empty() {
            "Latest".into()
        } else {
            ch_raw
        };
        let rating = clean_text(
            &el.select(&score_sel)
                .next()
                .map(|s| s.text().collect::<String>())
                .unwrap_or_default(),
        )
        .parse::<f32>()
        .ok()
        .filter(|r| *r > 0.0 && *r <= 5.0)
        .unwrap_or(4.7);

        items.push(MangaSummary {
            id: 0,
            source,
            slug: slug.clone(),
            source_url: normalize_url(href, base_url),
            title,
            cover_url: cover,
            fallback_cover: MangaSummary::fallback_asset(&slug).to_string(),
            author: String::new(),
            status: "Ongoing".into(),
            format: "Manga".into(),
            genres: Vec::new(),
            rating,
            latest_chapter_text: latest_text,
            latest_chapter_num: ch_num,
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

async fn dm5_browse(
    client: &reqwest::Client,
    config: &SourceConfig,
    mode: &str,
    page: u32,
) -> Result<Vec<MangaSummary>> {
    let base = config.base_url.trim_end_matches('/');
    let suffix = if mode == "latest" {
        "?last_chapter_time.za"
    } else {
        "?views.za"
    };
    let url = if page <= 1 {
        format!("{base}/directory/{suffix}")
    } else {
        format!("{base}/directory/{page}.htm{suffix}")
    };
    let (html, status, _) = fetch_text_with_cookie(client, &url, &config.referer_url, "isAdult=1").await?;
    if status >= 400 {
        return Err(anyhow!("{} HTTP {status}", config.id.name()));
    }
    Ok(parse_dm5_list(&html, base, config.id))
}

async fn dm5_search(
    client: &reqwest::Client,
    config: &SourceConfig,
    query: &str,
) -> Result<Vec<MangaSummary>> {
    let base = config.base_url.trim_end_matches('/');
    let url = format!("{base}/search?title={}", urlencoding(query.trim()));
    let (html, status, _) = fetch_text_with_cookie(client, &url, &config.referer_url, "isAdult=1").await?;
    if status >= 400 {
        return Err(anyhow!("{} HTTP {status}", config.id.name()));
    }
    Ok(parse_dm5_list(&html, base, config.id))
}

async fn dm5_detail(
    client: &reqwest::Client,
    config: &SourceConfig,
    slug: &str,
) -> Result<MangaDetail> {
    let base = config.base_url.trim_end_matches('/');
    let url = format!("{base}/manga/{slug}/");
    let (html, status, _) = fetch_text_with_cookie(client, &url, &config.referer_url, "isAdult=1").await?;
    if status >= 400 {
        return Err(anyhow!("{} HTTP {status}", config.id.name()));
    }
    let document = Html::parse_document(&html);
    let title = first_text(&document, "span.detail-info-right-title-font, h1");
    if title.is_empty() {
        return Err(anyhow!("{} detail has no title", config.id.name()));
    }
    let status_raw = first_text(&document, "span.detail-info-right-title-tip").to_ascii_lowercase();
    let status = if status_raw.contains("complete") {
        "Completed"
    } else {
        "Ongoing"
    }
    .to_string();
    let author = first_text(&document, "p.detail-info-right-say a").if_empty_then("Unknown".into());
    let genres = all_text(&document, "p.detail-info-right-tag-list a");
    let cover = normalize_url(
        &first_attr(&document, "img.detail-info-cover-img", "src"),
        base,
    )
    .if_empty_then(MangaSummary::fallback_asset(slug).to_string());
    let description = first_text(&document, "p.fullcontent");

    let ch_sel = Selector::parse("ul.detail-main-list li a").unwrap();
    let title_sel = Selector::parse("p.title3").unwrap();
    let time_sel = Selector::parse("p.title2").unwrap();
    let mut chapters = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for a in document.select(&ch_sel) {
        let href = a.value().attr("href").unwrap_or_default();
        let trimmed = href
            .trim_start_matches('/')
            .trim_start_matches("manga/")
            .trim_start_matches(slug)
            .trim_start_matches('/');
        let ext_id = trimmed.trim_end_matches("/1.html").trim_end_matches('/').to_string();
        if ext_id.is_empty() || !seen.insert(ext_id.clone()) {
            continue;
        }
        let ch_label_raw = clean_text(
            &a.select(&title_sel)
                .next()
                .map(|t| t.text().collect::<String>())
                .unwrap_or_else(|| a.text().collect::<String>()),
        );
        let num = extract_chapter_number(&ch_label_raw);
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
            number: num,
            label: format_chapter_label(num, &ch_label_raw),
            title: ch_label_raw,
            scanlator: config.id.name().into(),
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
    let latest_num = chapters.first().map(|c| c.number).unwrap_or(0.0);
    let latest_text = chapters
        .first()
        .map(|c| c.label.clone())
        .unwrap_or_else(|| "Latest".into());

    Ok(MangaDetail {
        summary: MangaSummary {
            id: 0,
            source: config.id,
            slug: slug.to_string(),
            source_url: url,
            title,
            cover_url: cover,
            fallback_cover: MangaSummary::fallback_asset(slug).to_string(),
            author,
            status,
            format: "Manga".into(),
            genres,
            rating: 4.7,
            latest_chapter_text: latest_text,
            latest_chapter_num: latest_num,
            description,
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

async fn dm5_pages(
    client: &reqwest::Client,
    config: &SourceConfig,
    slug: &str,
    chapter_id: &str,
) -> Result<Vec<String>> {
    let mobile_base = match config.id {
        SourceId::MangaFox => "https://m.fanfox.net",
        _ => "https://m.mangahere.cc",
    };
    let url = format!("{mobile_base}/roll_manga/{slug}/{chapter_id}/1.html");
    let (html, status, _) =
        fetch_text_with_cookie(client, &url, &format!("{mobile_base}/"), "isAdult=1").await?;
    if status >= 400 {
        return Err(anyhow!("{} mobile HTTP {status}", config.id.name()));
    }
    let document = Html::parse_document(&html);
    let img_sel = Selector::parse("img[data-original], #viewer img").unwrap();
    let mut pages = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for img in document.select(&img_sel) {
        let raw = img
            .value()
            .attr("data-original")
            .or_else(|| img.value().attr("src"))
            .unwrap_or_default();
        if raw.is_empty() || raw.contains("nopicture") || raw.contains("loading") {
            continue;
        }
        let full = normalize_url(raw, mobile_base);
        if seen.insert(full.clone()) {
            pages.push(full);
        }
    }
    if pages.is_empty() {
        Err(anyhow!("{} returned no pages (chapter may be licensed)", config.id.name()))
    } else {
        Ok(pages)
    }
}

// ---------------------------------------------------------------------------
// MangaFreak (ww3.mangafreak.me)
// ---------------------------------------------------------------------------

fn parse_mangafreak_list(html: &str, base_url: &str) -> Vec<MangaSummary> {
    let document = Html::parse_document(html);
    let item_sel = Selector::parse(".list_item, .latest_item, .ranking_item, .manga_search_item").unwrap();
    let link_sel = Selector::parse("a[href*='/Manga/']").unwrap();
    let img_sel = Selector::parse("img").unwrap();
    let ch_sel = Selector::parse(".list_item_info a[href*='/Read1_'], .latest_item a[href*='/Read1_']").unwrap();

    let mut items = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for el in document.select(&item_sel) {
        let Some(link) = el.select(&link_sel).next() else {
            continue;
        };
        let href = link.value().attr("href").unwrap_or_default();
        let slug = href
            .split("/Manga/")
            .nth(1)
            .unwrap_or("")
            .trim_end_matches('/')
            .split(['?', '#'])
            .next()
            .unwrap_or("")
            .to_string();
        if slug.is_empty() || !seen.insert(slug.clone()) {
            continue;
        }
        let title = el
            .select(&link_sel)
            .filter_map(|a| {
                let t = clean_text(&a.text().collect::<String>());
                if t.is_empty() { None } else { Some(t) }
            })
            .next()
            .unwrap_or_else(|| slug.replace('_', " "));
        let cover_raw = el
            .select(&img_sel)
            .next()
            .and_then(|i| i.value().attr("src").or_else(|| i.value().attr("data-src")))
            .unwrap_or_default();
        let cover = normalize_url(cover_raw, base_url).if_empty_then(format!(
            "https://images.mangafreak.me/mangas/{0}/{0}_1.jpg",
            slug.to_ascii_lowercase()
        ));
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
            "Latest".into()
        };

        items.push(MangaSummary {
            id: 0,
            source: SourceId::MangaFreak,
            slug: slug.clone(),
            source_url: normalize_url(href, base_url),
            title,
            cover_url: cover,
            fallback_cover: MangaSummary::fallback_asset(&slug).to_string(),
            author: String::new(),
            status: "Ongoing".into(),
            format: "Manga".into(),
            genres: Vec::new(),
            rating: 4.6,
            latest_chapter_text: latest_text,
            latest_chapter_num: ch_num,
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

async fn mangafreak_browse(
    client: &reqwest::Client,
    config: &SourceConfig,
    mode: &str,
    page: u32,
) -> Result<Vec<MangaSummary>> {
    let base = config.base_url.trim_end_matches('/');
    let url = if mode == "latest" {
        format!("{base}/Latest_Releases/{page}")
    } else {
        format!("{base}/Mangalist/All/{page}")
    };
    let (html, status, _) = fetch_text(client, &url, &config.referer_url).await?;
    if status >= 400 {
        return Err(anyhow!("MangaFreak HTTP {status}"));
    }
    Ok(parse_mangafreak_list(&html, base))
}

async fn mangafreak_search(
    client: &reqwest::Client,
    config: &SourceConfig,
    query: &str,
) -> Result<Vec<MangaSummary>> {
    let base = config.base_url.trim_end_matches('/');
    let url = format!("{base}/Find/{}", urlencoding(query.trim()));
    let (html, status, _) = fetch_text(client, &url, &config.referer_url).await?;
    if status >= 400 {
        return Err(anyhow!("MangaFreak HTTP {status}"));
    }
    Ok(parse_mangafreak_list(&html, base))
}

async fn mangafreak_detail(
    client: &reqwest::Client,
    config: &SourceConfig,
    slug: &str,
) -> Result<MangaDetail> {
    let base = config.base_url.trim_end_matches('/');
    let url = format!("{base}/Manga/{slug}");
    let (html, status, _) = fetch_text(client, &url, &config.referer_url).await?;
    if status >= 400 {
        return Err(anyhow!("MangaFreak HTTP {status}"));
    }
    let document = Html::parse_document(&html);
    let title = first_text(&document, ".manga_series_data h1, h1");
    if title.is_empty() {
        return Err(anyhow!("MangaFreak detail has no title"));
    }
    let cover = normalize_url(
        &first_attr(&document, ".manga_series_image img", "src"),
        base,
    )
    .if_empty_then(MangaSummary::fallback_asset(slug).to_string());
    let description = first_text(&document, ".manga_series_description p");
    let genres = all_text(&document, ".series_sub_genre_list a");

    let row_sel = Selector::parse(".manga_series_list tr, a[href*='/Read1_']").unwrap();
    let a_sel = Selector::parse("a[href*='/Read1_']").unwrap();
    let mut chapters = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for el in document.select(&row_sel) {
        let a = if el.value().name() == "a" {
            el
        } else if let Some(found) = el.select(&a_sel).next() {
            found
        } else {
            continue;
        };
        let href = a.value().attr("href").unwrap_or_default();
        let ext_id = href.trim_start_matches('/').to_string();
        if !ext_id.starts_with("Read1_") || !seen.insert(ext_id.clone()) {
            continue;
        }
        let ch_text = clean_text(&a.text().collect::<String>());
        let num = extract_chapter_number(&ch_text);
        chapters.push(Chapter {
            id: 0,
            manga_id: 0,
            external_id: ext_id,
            source_url: normalize_url(href, base),
            number: num,
            label: format_chapter_label(num, &ch_text),
            title: ch_text,
            scanlator: "MangaFreak".into(),
            published_text: String::new(),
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
    let latest_num = chapters.first().map(|c| c.number).unwrap_or(0.0);
    let latest_text = chapters
        .first()
        .map(|c| c.label.clone())
        .unwrap_or_else(|| "Latest".into());

    Ok(MangaDetail {
        summary: MangaSummary {
            id: 0,
            source: SourceId::MangaFreak,
            slug: slug.to_string(),
            source_url: url,
            title,
            cover_url: cover,
            fallback_cover: MangaSummary::fallback_asset(slug).to_string(),
            author: String::new(),
            status: "Ongoing".into(),
            format: "Manga".into(),
            genres,
            rating: 4.6,
            latest_chapter_text: latest_text,
            latest_chapter_num: latest_num,
            description,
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

async fn mangafreak_pages(
    client: &reqwest::Client,
    config: &SourceConfig,
    chapter_id: &str,
) -> Result<Vec<String>> {
    let base = config.base_url.trim_end_matches('/');
    let url = format!("{base}/{}", chapter_id.trim_start_matches('/'));
    let (html, status, _) = fetch_text(client, &url, &config.referer_url).await?;
    if status >= 400 {
        return Err(anyhow!("MangaFreak HTTP {status}"));
    }
    let document = Html::parse_document(&html);
    let img_sel = Selector::parse("img#gohere, .read_image img, img[src*='images.mangafreak']").unwrap();
    let mut pages = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for img in document.select(&img_sel) {
        let raw = img
            .value()
            .attr("src")
            .or_else(|| img.value().attr("data-src"))
            .unwrap_or_default();
        if raw.is_empty() || raw.contains("logo") || raw.contains("banner") {
            continue;
        }
        let full = normalize_url(raw, base);
        if seen.insert(full.clone()) {
            pages.push(full);
        }
    }
    if pages.is_empty() {
        Err(anyhow!("no images in MangaFreak chapter"))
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
        SourceId::MangaDex => mangadex_browse(client, config, mode, page).await,
        SourceId::MangaKatana => mangakatana_browse(client, config, mode, page).await,
        SourceId::MangaGeko => mangageko_browse(client, config, mode, page).await,
        SourceId::MangaHere | SourceId::MangaFox => dm5_browse(client, config, mode, page).await,
        SourceId::MangaFreak => mangafreak_browse(client, config, mode, page).await,
    }
}

pub async fn search(
    client: &reqwest::Client,
    config: &SourceConfig,
    query: &str,
) -> Result<Vec<MangaSummary>> {
    match config.id {
        SourceId::MangaDex => mangadex_search(client, config, query).await,
        SourceId::MangaKatana => mangakatana_search(client, config, query).await,
        SourceId::MangaGeko => mangageko_search(client, config, query).await,
        SourceId::MangaHere | SourceId::MangaFox => dm5_search(client, config, query).await,
        SourceId::MangaFreak => mangafreak_search(client, config, query).await,
    }
}

pub async fn detail(
    client: &reqwest::Client,
    config: &SourceConfig,
    slug: &str,
) -> Result<MangaDetail> {
    match config.id {
        SourceId::MangaDex => mangadex_detail(client, config, slug).await,
        SourceId::MangaKatana => mangakatana_detail(client, config, slug).await,
        SourceId::MangaGeko => mangageko_detail(client, config, slug).await,
        SourceId::MangaHere | SourceId::MangaFox => dm5_detail(client, config, slug).await,
        SourceId::MangaFreak => mangafreak_detail(client, config, slug).await,
    }
}

pub async fn pages(
    client: &reqwest::Client,
    config: &SourceConfig,
    slug: &str,
    chapter_id: &str,
) -> Result<Vec<String>> {
    match config.id {
        SourceId::MangaDex => mangadex_pages(client, config, chapter_id).await,
        SourceId::MangaKatana => mangakatana_pages(client, config, slug, chapter_id).await,
        SourceId::MangaGeko => mangageko_pages(client, config, chapter_id).await,
        SourceId::MangaHere | SourceId::MangaFox => {
            dm5_pages(client, config, slug, chapter_id).await
        }
        SourceId::MangaFreak => mangafreak_pages(client, config, chapter_id).await,
    }
}

pub async fn ping(client: &reqwest::Client, mut config: SourceConfig) -> SourceConfig {
    let start = Instant::now();
    if config.id == SourceId::MangaDex {
        match mangadex_get_json(client, "https://api.mangadex.org/manga?limit=1").await {
            Ok(_) => {
                config.latency_ms = start.elapsed().as_millis() as i64;
                config.status = "online".into();
                config.status_note = "HTTP 200 — MangaDex API verified".into();
            }
            Err(err) => {
                config.latency_ms = start.elapsed().as_millis() as i64;
                config.status = "offline".into();
                config.status_note = err.to_string();
            }
        }
        return config;
    }
    let test_url = match config.id {
        SourceId::MangaHere | SourceId::MangaFox => {
            format!("{}/directory/", config.base_url.trim_end_matches('/'))
        }
        SourceId::MangaGeko => format!("{}/jumbo/manga/", config.base_url.trim_end_matches('/')),
        SourceId::MangaFreak => format!("{}/Mangalist/All/1", config.base_url.trim_end_matches('/')),
        SourceId::MangaKatana | SourceId::MangaDex => config.base_url.clone(),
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
            config.status = "offline".into();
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
    let path_parts: Vec<&str> = url.path().split('/').filter(|s| !s.is_empty()).collect();
    if host.contains("mangadex") {
        let idx = path_parts.iter().position(|&p| p == "title")?;
        let uuid = path_parts.get(idx + 1)?.to_string();
        return Some((SourceId::MangaDex, uuid));
    }
    if host.contains("mangafreak") {
        let slug = url
            .path()
            .split("/Manga/")
            .nth(1)
            .unwrap_or("")
            .trim_end_matches('/')
            .to_string();
        if !slug.is_empty() {
            return Some((SourceId::MangaFreak, slug));
        }
    }
    let slug = slug_from_href(url.path());
    if slug.is_empty() {
        return None;
    }
    let source = if host.contains("mangakatana") {
        SourceId::MangaKatana
    } else if host.contains("mgeko") || host.contains("mangageko") {
        SourceId::MangaGeko
    } else if host.contains("mangahere") {
        SourceId::MangaHere
    } else if host.contains("fanfox") || host.contains("mangafox") {
        SourceId::MangaFox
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
