use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SourceId {
    MangaDex,
    MangaKatana,
    MangaGeko,
    MangaHere,
    MangaFreak,
    MangaFox,
}

impl SourceId {
    pub fn all() -> [SourceId; 6] {
        [
            SourceId::MangaDex,
            SourceId::MangaKatana,
            SourceId::MangaGeko,
            SourceId::MangaHere,
            SourceId::MangaFreak,
            SourceId::MangaFox,
        ]
    }

    pub fn as_str(self) -> &'static str {
        match self {
            SourceId::MangaDex => "mangadex",
            SourceId::MangaKatana => "mangakatana",
            SourceId::MangaGeko => "mangageko",
            SourceId::MangaHere => "mangahere",
            SourceId::MangaFreak => "mangafreak",
            SourceId::MangaFox => "mangafox",
        }
    }

    pub fn from_str(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "mangadex" => Some(SourceId::MangaDex),
            "mangakatana" | "mangakakatana" => Some(SourceId::MangaKatana),
            "mangageko" => Some(SourceId::MangaGeko),
            "mangahere" => Some(SourceId::MangaHere),
            "mangafreak" => Some(SourceId::MangaFreak),
            "mangafox" | "fanfox" => Some(SourceId::MangaFox),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            SourceId::MangaDex => "MangaDex",
            SourceId::MangaKatana => "MangaKatana",
            SourceId::MangaGeko => "MangaGeko",
            SourceId::MangaHere => "MangaHere",
            SourceId::MangaFreak => "MangaFreak",
            SourceId::MangaFox => "MangaFox",
        }
    }

    pub fn badge(self) -> &'static str {
        match self {
            SourceId::MangaDex => "MD",
            SourceId::MangaKatana => "MK",
            SourceId::MangaGeko => "MG",
            SourceId::MangaHere => "MH",
            SourceId::MangaFreak => "MF",
            SourceId::MangaFox => "FX",
        }
    }

    pub fn alias(self) -> &'static str {
        match self {
            SourceId::MangaDex => "api.mangadex.org",
            SourceId::MangaKatana => "mangakatana.com",
            SourceId::MangaGeko => "mgeko.cc",
            SourceId::MangaHere => "mangahere.cc",
            SourceId::MangaFreak => "ww3.mangafreak.me",
            SourceId::MangaFox => "fanfox.net",
        }
    }

    pub fn base_url(self) -> &'static str {
        match self {
            SourceId::MangaDex => "https://mangadex.org",
            SourceId::MangaKatana => "https://mangakatana.com",
            SourceId::MangaGeko => "https://www.mgeko.cc",
            SourceId::MangaHere => "https://www.mangahere.cc",
            SourceId::MangaFreak => "https://ww3.mangafreak.me",
            SourceId::MangaFox => "https://fanfox.net",
        }
    }

    pub fn referer(self) -> &'static str {
        match self {
            SourceId::MangaDex => "https://mangadex.org/",
            SourceId::MangaKatana => "https://mangakatana.com/",
            SourceId::MangaGeko => "https://www.mgeko.cc/",
            SourceId::MangaHere => "https://www.mangahere.cc/",
            SourceId::MangaFreak => "https://ww3.mangafreak.me/",
            SourceId::MangaFox => "https://fanfox.net/",
        }
    }

    pub fn accent_rgb(self) -> [u8; 3] {
        match self {
            SourceId::MangaDex => [255, 103, 64],
            SourceId::MangaKatana => [56, 189, 248],
            SourceId::MangaGeko => [34, 197, 94],
            SourceId::MangaHere => [236, 72, 153],
            SourceId::MangaFreak => [168, 85, 247],
            SourceId::MangaFox => [245, 158, 11],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReadingStatus {
    Reading,
    PlanToRead,
    Completed,
    OnHold,
    Dropped,
}

impl ReadingStatus {
    pub fn all() -> [ReadingStatus; 5] {
        [
            ReadingStatus::Reading,
            ReadingStatus::PlanToRead,
            ReadingStatus::Completed,
            ReadingStatus::OnHold,
            ReadingStatus::Dropped,
        ]
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ReadingStatus::Reading => "reading",
            ReadingStatus::PlanToRead => "plan_to_read",
            ReadingStatus::Completed => "completed",
            ReadingStatus::OnHold => "on_hold",
            ReadingStatus::Dropped => "dropped",
        }
    }

    pub fn from_str(value: &str) -> Self {
        match value {
            "plan_to_read" => ReadingStatus::PlanToRead,
            "completed" => ReadingStatus::Completed,
            "on_hold" => ReadingStatus::OnHold,
            "dropped" => ReadingStatus::Dropped,
            _ => ReadingStatus::Reading,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ReadingStatus::Reading => "Reading",
            ReadingStatus::PlanToRead => "Plan to Read",
            ReadingStatus::Completed => "Completed",
            ReadingStatus::OnHold => "On Hold",
            ReadingStatus::Dropped => "Dropped",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReadingMode {
    LongStrip,
    SinglePage,
    DoublePage,
}

impl ReadingMode {
    pub fn as_str(self) -> &'static str {
        match self {
            ReadingMode::LongStrip => "long_strip",
            ReadingMode::SinglePage => "single_page",
            ReadingMode::DoublePage => "double_page",
        }
    }

    pub fn from_str(value: &str) -> Self {
        match value {
            "single_page" => ReadingMode::SinglePage,
            "double_page" => ReadingMode::DoublePage,
            _ => ReadingMode::LongStrip,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ReadingMode::LongStrip => "Long Strip",
            ReadingMode::SinglePage => "Single Page",
            ReadingMode::DoublePage => "Double Spread",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReadingDirection {
    Rtl,
    Ltr,
}

impl ReadingDirection {
    pub fn as_str(self) -> &'static str {
        match self {
            ReadingDirection::Rtl => "rtl",
            ReadingDirection::Ltr => "ltr",
        }
    }

    pub fn from_str(value: &str) -> Self {
        match value {
            "ltr" => ReadingDirection::Ltr,
            _ => ReadingDirection::Rtl,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ReadingDirection::Rtl => "Right → Left (Manga)",
            ReadingDirection::Ltr => "Left → Right (Webtoon)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FitMode {
    FitWidth,
    FitHeight,
    Original,
}

impl FitMode {
    pub fn as_str(self) -> &'static str {
        match self {
            FitMode::FitWidth => "fit_width",
            FitMode::FitHeight => "fit_height",
            FitMode::Original => "original",
        }
    }

    pub fn from_str(value: &str) -> Self {
        match value {
            "fit_height" => FitMode::FitHeight,
            "original" => FitMode::Original,
            _ => FitMode::FitWidth,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            FitMode::FitWidth => "Fit Width",
            FitMode::FitHeight => "Fit Height",
            FitMode::Original => "Original Size",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReaderSettings {
    pub reading_mode: ReadingMode,
    pub reading_direction: ReadingDirection,
    pub fit_mode: FitMode,
    pub max_width_px: u32,
    pub zoom_percent: u32,
    pub page_gap_px: u32,
    pub double_page_offset: bool,
    pub preload_count: u32,
    pub brightness: u32,
    pub warm_tint: bool,
    pub auto_hide_hud: bool,
    pub show_page_badge: bool,
}

impl Default for ReaderSettings {
    fn default() -> Self {
        Self {
            reading_mode: ReadingMode::LongStrip,
            reading_direction: ReadingDirection::Rtl,
            fit_mode: FitMode::FitWidth,
            max_width_px: 980,
            zoom_percent: 100,
            page_gap_px: 6,
            double_page_offset: true,
            preload_count: 4,
            brightness: 100,
            warm_tint: false,
            auto_hide_hud: true,
            show_page_badge: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MangaSummary {
    pub id: i64,
    pub source: SourceId,
    pub slug: String,
    pub source_url: String,
    pub title: String,
    pub cover_url: String,
    pub fallback_cover: String,
    pub author: String,
    pub status: String,
    pub format: String,
    pub genres: Vec<String>,
    pub rating: f32,
    pub latest_chapter_text: String,
    pub latest_chapter_num: f32,
    pub description: String,
    pub in_library: bool,
    pub reading_status: ReadingStatus,
    pub unread_count: i64,
    pub is_live: bool,
    #[serde(default)]
    pub updated_text: String,
}

impl MangaSummary {
    pub fn fallback_asset(seed: &str) -> &'static str {
        const COVERS: [&str; 6] = [
            "asset:kurogane",
            "asset:abyss",
            "asset:vermilion",
            "asset:starlight",
            "asset:ashen",
            "asset:lotus",
        ];
        let mut hash: u32 = 0;
        for b in seed.bytes() {
            hash = hash.wrapping_mul(31).wrapping_add(b as u32);
        }
        COVERS[(hash as usize) % COVERS.len()]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chapter {
    pub id: i64,
    pub manga_id: i64,
    pub external_id: String,
    pub source_url: String,
    pub number: f32,
    pub label: String,
    pub title: String,
    pub scanlator: String,
    pub published_text: String,
    pub page_count: usize,
    pub is_read: bool,
    pub pages_cache: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MangaDetail {
    pub summary: MangaSummary,
    pub alt_titles: String,
    pub artist: String,
    pub year: Option<i32>,
    pub chapters: Vec<Chapter>,
    pub live_mode: String,
    pub live_message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryEntry {
    pub summary: MangaSummary,
    pub category: String,
    pub favorite: bool,
    pub total_chapters: i64,
    pub last_read_at: Option<String>,
    pub last_progress: Option<ProgressEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgressEntry {
    pub manga: MangaSummary,
    pub chapter_external_id: String,
    pub chapter_label: String,
    pub chapter_title: String,
    pub page_index: usize,
    pub total_pages: usize,
    pub completed: bool,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: i64,
    pub manga: MangaSummary,
    pub chapter_external_id: String,
    pub chapter_label: String,
    pub chapter_title: String,
    pub page_index: usize,
    pub total_pages: usize,
    pub read_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceConfig {
    pub id: SourceId,
    pub name: String,
    pub base_url: String,
    pub api_url: String,
    pub referer_url: String,
    pub auth_token: String,
    pub enabled: bool,
    pub status: String,
    pub status_note: String,
    pub latency_ms: i64,
}

impl SourceConfig {
    pub fn defaults(id: SourceId) -> Self {
        Self {
            id,
            name: id.name().to_string(),
            base_url: id.base_url().to_string(),
            api_url: if id == SourceId::MangaDex {
                "https://api.mangadex.org".to_string()
            } else {
                String::new()
            },
            referer_url: id.referer().to_string(),
            auth_token: String::new(),
            enabled: true,
            status: "online".to_string(),
            status_note: String::new(),
            latency_ms: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SourceFeedStatus {
    pub source: SourceId,
    pub live: bool,
    pub latency_ms: u128,
    pub count: usize,
    pub note: String,
}

pub fn clean_text(input: &str) -> String {
    input
        .replace('\u{00a0}', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_string()
}

pub fn extract_chapter_number(label: &str) -> f32 {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let re = RE.get_or_init(|| {
        regex::Regex::new(r"(?i)(?:chapter|ch\.?|ep\.?|episode|\bc)[\s._-]*(\d+(?:\.\d+)?)")
            .unwrap()
    });
    if let Some(caps) = re.captures(label) {
        if let Some(n) = caps.get(1).and_then(|m| m.as_str().parse::<f32>().ok()) {
            return n;
        }
    }
    static ANY: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let any = ANY.get_or_init(|| regex::Regex::new(r"(\d+(?:\.\d+)?)").unwrap());
    any.captures(label)
        .and_then(|c| c.get(1))
        .and_then(|m| m.as_str().parse::<f32>().ok())
        .unwrap_or(0.0)
}

pub fn format_chapter_label(number: f32, raw: &str) -> String {
    if number > 0.0 && number.is_finite() {
        if (number.fract()).abs() < f32::EPSILON {
            format!("Ch. {}", number as i64)
        } else {
            format!("Ch. {number}")
        }
    } else if !clean_text(raw).is_empty() {
        clean_text(raw)
    } else {
        "Ch. 0".to_string()
    }
}

pub fn slug_from_href(href: &str) -> String {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let re = RE.get_or_init(|| regex::Regex::new(r"/manga/([^/?#]+)").unwrap());
    re.captures(href)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().trim_end_matches('/').to_string())
        .unwrap_or_default()
}

pub fn normalize_url(raw: &str, base: &str) -> String {
    let raw = raw.trim();
    if raw.is_empty() || raw.starts_with("data:") {
        return String::new();
    }
    if let Some(rest) = raw.strip_prefix("//") {
        return format!("https:{rest}");
    }
    if raw.starts_with("http://") || raw.starts_with("https://") {
        return raw.to_string();
    }
    let base = if base.ends_with('/') {
        base.to_string()
    } else {
        format!("{base}/")
    };
    match reqwest::Url::parse(&base).and_then(|b| b.join(raw)) {
        Ok(url) => url.to_string(),
        Err(_) => raw.to_string(),
    }
}

pub fn embedded_cover(asset: &str) -> Option<&'static [u8]> {
    match asset {
        "asset:kurogane" => Some(include_bytes!("../../public/images/cover-kurogane.png")),
        "asset:abyss" => Some(include_bytes!("../../public/images/cover-abyss.png")),
        "asset:vermilion" => Some(include_bytes!("../../public/images/cover-vermilion.png")),
        "asset:starlight" => Some(include_bytes!("../../public/images/cover-starlight.png")),
        "asset:ashen" => Some(include_bytes!("../../public/images/cover-ashen.png")),
        "asset:lotus" => Some(include_bytes!("../../public/images/cover-lotus.png")),
        "asset:page01" => Some(include_bytes!("../../public/images/manga-page-01.png")),
        "asset:page02" => Some(include_bytes!("../../public/images/manga-page-02.png")),
        "asset:page03" => Some(include_bytes!("../../public/images/manga-page-03.png")),
        "asset:page04" => Some(include_bytes!("../../public/images/manga-page-04.png")),
        _ => None,
    }
}
