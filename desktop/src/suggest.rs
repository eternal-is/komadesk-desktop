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
    AllTime,
}

impl TrendingTimeframe {
    pub fn all() -> [TrendingTimeframe; 3] {
        [
            TrendingTimeframe::Today,
            TrendingTimeframe::ThisMonth,
            TrendingTimeframe::AllTime,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            TrendingTimeframe::Today => "Trending Today",
            TrendingTimeframe::ThisMonth => "This Month",
            TrendingTimeframe::AllTime => "All Time",
        }
    }
}

#[derive(Debug, Clone)]
pub struct RankedManga {
    pub rank: usize,
    pub score: f32,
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
/// or a specific anchor manga (for "Similar Series" on detail pages).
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

        // Small rating tie-breaker
        score += m.rating * 0.15;

        if score > 1.2 || genre_weights.is_empty() {
            let reason = if !matched_genres.is_empty() {
                let preview: Vec<&str> = matched_genres.iter().take(2).map(|s| s.as_str()).collect();
                format!("Matches {}", preview.join(" & "))
            } else if author_matched {
                format!("By {}", m.author)
            } else if kw_matches > 0 {
                "Similar themes to your shelf".to_string()
            } else {
                format!("Top rated ({:.1}★)", m.rating)
            };

            scored.push(SuggestedManga {
                score,
                reason,
                matched_genres,
                manga: m.clone(),
            });
        }
    }

    scored.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    scored.truncate(limit);
    scored
}

/// Ranks catalog manga across Trending Today, This Month, and All Time timeframes
/// using rating, chapter depth, and live-feed position (inspired by test_build_2 featured.ts).
pub fn rank_trending(
    catalog: &[MangaSummary],
    timeframe: TrendingTimeframe,
    source_filter: Option<SourceId>,
) -> Vec<RankedManga> {
    let mut seen: HashSet<(SourceId, String)> = HashSet::new();
    let mut ranked: Vec<RankedManga> = Vec::new();

    for (idx, m) in catalog.iter().enumerate() {
        if let Some(sf) = source_filter {
            if m.source != sf {
                continue;
            }
        }
        if !seen.insert((m.source, m.slug.clone())) {
            continue;
        }

        let pos_boost = 1.0 / ((idx as f32) + 1.0);
        let rating_norm = (m.rating.clamp(0.0, 5.0)) / 5.0;
        let ch_depth = (1.0 + m.latest_chapter_num.max(0.0)).ln() / (1.0_f32 + 900.0).ln();

        let (score, reason) = match timeframe {
            TrendingTimeframe::Today => {
                let s = pos_boost * 2.4 + rating_norm * 0.8 + if m.is_live { 0.4 } else { 0.0 };
                let r = if m.is_live {
                    format!("Live · {}", m.latest_chapter_text)
                } else {
                    format!("Top pick · {:.1}★", m.rating)
                };
                (s, r)
            }
            TrendingTimeframe::ThisMonth => {
                let s = pos_boost * 1.4 + rating_norm * 1.2 + ch_depth * 0.9;
                let r = format!("{:.1}★ · {}", m.rating, m.latest_chapter_text);
                (s, r)
            }
            TrendingTimeframe::AllTime => {
                let s = rating_norm * 1.6 + ch_depth * 1.5 + pos_boost * 0.5;
                let r = if m.latest_chapter_num >= 100.0 {
                    format!("{} · {:.1}★", m.latest_chapter_text, m.rating)
                } else {
                    format!("Rated {:.1}★", m.rating)
                };
                (s, r)
            }
        };

        ranked.push(RankedManga {
            rank: 0,
            score,
            reason,
            manga: m.clone(),
        });
    }

    ranked.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for (i, item) in ranked.iter_mut().enumerate() {
        item.rank = i + 1;
    }
    ranked
}
