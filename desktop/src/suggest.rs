use std::collections::{HashMap, HashSet};

use crate::models::{LibraryEntry, MangaDetail, MangaSummary, ReadingStatus, SourceId};

#[derive(Debug, Clone)]
pub struct SuggestedManga {
    pub score: f32,
    pub reason: String,
    pub matched_genres: Vec<String>,
    pub manga: MangaSummary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrendingTimeframe {
    Today,
    ThisMonth,
    ThisYear,
    AllTime,
}

impl TrendingTimeframe {
    pub fn all() -> [TrendingTimeframe; 4] {
        [
            TrendingTimeframe::Today,
            TrendingTimeframe::ThisMonth,
            TrendingTimeframe::ThisYear,
            TrendingTimeframe::AllTime,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            TrendingTimeframe::Today => "Trending Today",
            TrendingTimeframe::ThisMonth => "This Month",
            TrendingTimeframe::ThisYear => "This Year",
            TrendingTimeframe::AllTime => "All Time",
        }
    }
}

#[derive(Debug, Clone)]
pub struct RankedManga {
    pub rank: usize,
    pub score: f32,
    pub score_pct: u32,
    pub age_label: String,
    pub reason: String,
    pub manga: MangaSummary,
}

const STOPWORDS: &[&str] = &[
    "the", "and", "for", "with", "from", "that", "this", "his", "her", "she", "him", "into",
    "over", "under", "after", "before", "when", "while", "their", "they", "manga", "manhwa",
    "manhua", "chapter", "series", "story", "comic", "world", "live", "updated",
];

fn extract_keywords(text: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    for raw in text
        .to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
    {
        let w = raw.trim();
        if w.len() > 3 && !STOPWORDS.contains(&w) && !w.chars().all(|c| c.is_ascii_digit()) {
            out.insert(w.to_string());
        }
    }
    out
}

/// Scores candidate manga against the user's library (genres, authors, and synopsis keywords)
/// or a specific anchor manga (for "Suggested Like This" on detail pages).
pub fn compute_suggestions(
    catalog: &[MangaSummary],
    library: &[LibraryEntry],
    anchor: Option<&MangaDetail>,
    limit: usize,
) -> Vec<SuggestedManga> {
    let library_keys: HashSet<(SourceId, String)> = library
        .iter()
        .map(|l| (l.summary.source, l.summary.slug.clone()))
        .collect();

    let mut genre_weights: HashMap<String, f32> = HashMap::new();
    let mut author_weights: HashMap<String, f32> = HashMap::new();
    let mut keyword_weights: HashMap<String, f32> = HashMap::new();

    if let Some(a) = anchor {
        for g in &a.summary.genres {
            genre_weights.insert(g.to_ascii_lowercase(), 3.0);
        }
        if !a.summary.author.is_empty() && a.summary.author != "Unknown" {
            author_weights.insert(a.summary.author.to_ascii_lowercase(), 4.0);
        }
        for kw in extract_keywords(&a.summary.description) {
            keyword_weights.insert(kw, 1.0);
        }
    } else {
        for entry in library {
            let status_w = match entry.summary.reading_status {
                ReadingStatus::Reading => 1.5,
                ReadingStatus::Completed => 1.2,
                ReadingStatus::PlanToRead => 0.8,
                ReadingStatus::OnHold => 0.4,
                ReadingStatus::Dropped => 0.25,
            };
            let weight = status_w * if entry.favorite { 1.6 } else { 1.0 };
            for g in &entry.summary.genres {
                let key = g.to_ascii_lowercase();
                *genre_weights.entry(key).or_insert(0.0) += weight;
            }
            if !entry.summary.author.is_empty() && entry.summary.author != "Unknown" {
                let a_key = entry.summary.author.to_ascii_lowercase();
                *author_weights.entry(a_key).or_insert(0.0) += weight * 1.5;
            }
            for kw in extract_keywords(&entry.summary.description) {
                *keyword_weights.entry(kw).or_insert(0.0) += 0.5;
            }
        }
    }

    let mut scored: Vec<SuggestedManga> = Vec::new();
    let mut fallback: Vec<SuggestedManga> = Vec::new();
    let mut seen: HashSet<(SourceId, String)> = HashSet::new();

    for m in catalog {
        let key = (m.source, m.slug.clone());
        if !seen.insert(key.clone()) {
            continue;
        }
        if let Some(a) = anchor {
            if m.source == a.summary.source && m.slug == a.summary.slug {
                continue;
            }
        } else if library_keys.contains(&key) {
            continue;
        }

        let mut score: f32 = 0.0;
        let mut matched_genres = Vec::new();
        for g in &m.genres {
            if let Some(&w) = genre_weights.get(&g.to_ascii_lowercase()) {
                score += w * 2.0;
                matched_genres.push(g.clone());
            }
        }

        let mut author_matched = false;
        if !m.author.is_empty() && m.author != "Unknown" {
            if let Some(&w) = author_weights.get(&m.author.to_ascii_lowercase()) {
                score += w * 2.0;
                author_matched = true;
            }
        }

        let mut kw_matches = 0usize;
        for kw in extract_keywords(&m.description) {
            if let Some(&w) = keyword_weights.get(&kw) {
                score += w;
                kw_matches += 1;
            }
        }

        if let Some(a) = anchor {
            if !a.summary.format.is_empty() && m.format == a.summary.format {
                score += 1.0;
            }
            if m.source == a.summary.source {
                score += 0.4;
            }
        }

        // Small rating tie-breaker
        score += m.rating * 0.15;

        let reason = if !matched_genres.is_empty() {
            let preview: Vec<&str> = matched_genres.iter().take(2).map(|s| s.as_str()).collect();
            format!("Matches {}", preview.join(" & "))
        } else if author_matched {
            format!("By {}", m.author)
        } else if kw_matches > 0 {
            "Similar themes".to_string()
        } else if let Some(a) = anchor {
            if m.format == a.summary.format {
                format!("Popular {} · {:.1}★", m.format, m.rating)
            } else {
                format!("Top rated ({:.1}★)", m.rating)
            }
        } else {
            format!("Top rated ({:.1}★)", m.rating)
        };

        let entry = SuggestedManga {
            score,
            reason,
            matched_genres,
            manga: m.clone(),
        };

        if score > 1.2 || genre_weights.is_empty() {
            scored.push(entry);
        } else {
            fallback.push(entry);
        }
    }

    scored.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    if scored.len() < limit {
        fallback.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for item in fallback {
            if scored.len() >= limit {
                break;
            }
            scored.push(item);
        }
    }
    scored.truncate(limit);
    scored
}

/// Parses human-readable relative time strings (e.g. "6 minutes", "2 hours", "3d ago", "Today")
/// into approximate minutes ago, matching test_build_2's featured.ts.
pub fn parse_age_minutes(raw: &str) -> Option<f32> {
    let t = raw.to_ascii_lowercase();
    if t.trim().is_empty() {
        return None;
    }
    if t.contains("just now") || t.contains("right now") {
        return Some(1.0);
    }
    if t.contains("today") {
        return Some(30.0);
    }

    let mut total = 0.0_f32;
    let mut matched = false;
    let tokens: Vec<&str> = t
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();

    for i in 0..tokens.len() {
        if let Ok(n) = tokens[i].parse::<f32>() {
            if let Some(unit) = tokens.get(i + 1) {
                let mult = if unit.starts_with("min") || *unit == "m" {
                    Some(1.0)
                } else if unit.starts_with("hour") || *unit == "h" || *unit == "hr" {
                    Some(60.0)
                } else if unit.starts_with("day") || *unit == "d" {
                    Some(1440.0)
                } else if unit.starts_with("week") || *unit == "w" {
                    Some(10080.0)
                } else if unit.starts_with("month") || *unit == "mo" {
                    Some(43200.0)
                } else if unit.starts_with("year") || *unit == "y" {
                    Some(525600.0)
                } else {
                    None
                };
                if let Some(m) = mult {
                    total += n * m;
                    matched = true;
                }
            }
        }
    }

    if matched {
        Some(total)
    } else {
        None
    }
}

fn format_age(minutes: Option<f32>) -> String {
    let Some(m) = minutes else {
        return "Live".to_string();
    };
    if m < 1.0 {
        "Just now".to_string()
    } else if m < 60.0 {
        format!("{}m ago", m.round() as i64)
    } else if m < 1440.0 {
        format!("{}h ago", (m / 60.0).round() as i64)
    } else if m < 44640.0 {
        format!("{}d ago", (m / 1440.0).round() as i64)
    } else {
        format!("{}mo ago", (m / 43800.0).round() as i64)
    }
}

struct Candidate {
    manga: MangaSummary,
    popular_rank: usize,
    latest_rank: usize,
    age_minutes: Option<f32>,
}

fn ingest_feed(
    map: &mut HashMap<(SourceId, String), Candidate>,
    items: &[MangaSummary],
    is_popular: bool,
    source_filter: Option<SourceId>,
) {
    let mut per_source: HashMap<SourceId, usize> = HashMap::new();
    for item in items {
        if let Some(sf) = source_filter {
            if item.source != sf {
                continue;
            }
        }
        let rank = per_source.entry(item.source).or_insert(0);
        *rank += 1;
        let current_rank = *rank;
        let key = (item.source, item.slug.clone());
        let age = parse_age_minutes(&item.updated_text)
            .or_else(|| parse_age_minutes(&item.description))
            .or_else(|| parse_age_minutes(&item.latest_chapter_text));

        if let Some(existing) = map.get_mut(&key) {
            if is_popular && existing.popular_rank == 0 {
                existing.popular_rank = current_rank;
            } else if !is_popular && existing.latest_rank == 0 {
                existing.latest_rank = current_rank;
            }
            if existing.age_minutes.is_none() {
                existing.age_minutes = age;
            }
        } else {
            map.insert(
                key,
                Candidate {
                    manga: item.clone(),
                    popular_rank: if is_popular { current_rank } else { 0 },
                    latest_rank: if !is_popular { current_rank } else { 0 },
                    age_minutes: age,
                },
            );
        }
    }
}

/// Ranks live `popular` + `latest` feeds (plus cached fallback) across 4 timeframes
/// with source interleaving, matching test_build_2/src/lib/featured.ts.
pub fn rank_trending_feeds(
    popular: &[MangaSummary],
    latest: &[MangaSummary],
    cached: &[MangaSummary],
    timeframe: TrendingTimeframe,
    source_filter: Option<SourceId>,
) -> Vec<RankedManga> {
    let mut map: HashMap<(SourceId, String), Candidate> = HashMap::new();

    ingest_feed(&mut map, popular, true, source_filter);
    ingest_feed(&mut map, latest, false, source_filter);

    // Fallback to cached DB summaries only if live feeds haven't populated yet
    if map.is_empty() {
        ingest_feed(&mut map, cached, true, source_filter);
    }

    let inv_rank = |r: usize| -> f32 {
        if r > 0 {
            1.0 / (r as f32)
        } else {
            0.0
        }
    };

    let has_live = !popular.is_empty() || !latest.is_empty();
    let mut scored: Vec<(Candidate, f32)> = Vec::new();
    for c in map.into_values() {
        let quality = 0.6 * (c.manga.rating.clamp(0.0, 5.0) / 5.0)
            + 0.4 * ((1.0 + c.manga.latest_chapter_num.max(0.0)).ln() / (1.0_f32 + 900.0).ln()).min(1.0);
        let pop = inv_rank(c.popular_rank);
        let lat = inv_rank(c.latest_rank);
        let age = c.age_minutes;

        let score_opt: Option<f32> = match timeframe {
            TrendingTimeframe::Today => {
                let fresh = age.map(|a| a <= 1440.0).unwrap_or(false);
                let top_of_latest = c.latest_rank > 0 && c.latest_rank <= 12;
                if has_live && !fresh && !top_of_latest {
                    None
                } else {
                    let decay = age.map(|a| (-a / 720.0).exp()).unwrap_or(0.35);
                    Some(1.15 * lat * decay + 0.42 * quality + 0.30 * pop + if fresh { 0.18 } else { 0.0 })
                }
            }
            TrendingTimeframe::ThisMonth => {
                let within = age.map(|a| a <= 44640.0).unwrap_or(true);
                if has_live && !within {
                    None
                } else {
                    let decay = age.map(|a| (-a / 20160.0).exp()).unwrap_or(0.40);
                    Some(0.62 * pop + 0.55 * lat * decay + 0.48 * quality)
                }
            }
            TrendingTimeframe::ThisYear => {
                Some(0.85 * pop + 0.62 * quality + 0.18 * lat)
            }
            TrendingTimeframe::AllTime => {
                Some(1.0 * pop + 0.90 * quality + 0.12 * lat + if c.manga.is_live { 0.05 } else { 0.0 })
            }
        };

        if let Some(score) = score_opt {
            if score > 0.0 {
                scored.push((c, score));
            }
        }
    }

    scored.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    // Interleave across sources so no single provider monopolizes the top
    let limit = 30usize;
    let cap = (limit / 2).max(4);
    let mut picked: Vec<(Candidate, f32)> = Vec::new();
    let mut used: HashSet<(SourceId, String)> = HashSet::new();
    let mut per_source: HashMap<SourceId, usize> = HashMap::new();

    for round in [0, 1] {
        let mut remaining = Vec::new();
        for (c, s) in scored.drain(..) {
            if picked.len() >= limit {
                break;
            }
            let key = (c.manga.source, c.manga.slug.clone());
            if used.contains(&key) {
                continue;
            }
            let count = *per_source.get(&c.manga.source).unwrap_or(&0);
            if round == 0 && count >= cap {
                remaining.push((c, s));
                continue;
            }
            used.insert(key);
            *per_source.entry(c.manga.source).or_insert(0) += 1;
            picked.push((c, s));
        }
        scored = remaining;
    }

    let max_score = picked.first().map(|(_, s)| *s).unwrap_or(1.0).max(0.0001);
    picked
        .into_iter()
        .enumerate()
        .map(|(idx, (c, score))| {
            let src_name = c.manga.source.name();
            let age_str = format_age(c.age_minutes);
            let reason = match timeframe {
                TrendingTimeframe::Today => {
                    if c.latest_rank > 0 && c.latest_rank <= 5 {
                        format!("#{} fresh on {} · {}", c.latest_rank, src_name, age_str)
                    } else if c.age_minutes.is_some() {
                        format!("Updated {} on {}", age_str, src_name)
                    } else {
                        format!("Latest on {}", src_name)
                    }
                }
                TrendingTimeframe::ThisMonth => {
                    if c.popular_rank > 0 && c.popular_rank <= 10 {
                        format!("#{} on {} · {}", c.popular_rank, src_name, age_str)
                    } else {
                        format!("Active · {}", c.manga.latest_chapter_text)
                    }
                }
                TrendingTimeframe::ThisYear => {
                    if c.manga.latest_chapter_num > 0.0 {
                        format!(
                            "★{:.1} · {} ch · {}",
                            c.manga.rating,
                            c.manga.latest_chapter_num.round() as i64,
                            src_name
                        )
                    } else {
                        format!("★{:.1} · {} staple", c.manga.rating, src_name)
                    }
                }
                TrendingTimeframe::AllTime => {
                    if c.popular_rank > 0 {
                        format!("All-time #{} on {}", c.popular_rank, src_name)
                    } else {
                        format!("★{:.1} · {} classic", c.manga.rating, src_name)
                    }
                }
            };
            RankedManga {
                rank: idx + 1,
                score,
                score_pct: ((score / max_score) * 100.0).round() as u32,
                age_label: age_str,
                reason,
                manga: c.manga,
            }
        })
        .collect()
}
