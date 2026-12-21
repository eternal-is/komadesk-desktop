export const asset = (p: string) =>
  `${import.meta.env.BASE_URL}${p.replace(/^\//, "")}`;

export const SOURCE_IDS = ["mangahub", "mangageko", "mangakatana"] as const;
export type SourceId = (typeof SOURCE_IDS)[number];

export const READING_STATUSES = [
  "reading",
  "plan_to_read",
  "completed",
  "on_hold",
  "dropped",
] as const;
export type ReadingStatus = (typeof READING_STATUSES)[number];

export const READING_MODES = ["long_strip", "single_page", "double_page"] as const;
export type ReadingMode = (typeof READING_MODES)[number];

export const READING_DIRECTIONS = ["rtl", "ltr"] as const;
export type ReadingDirection = (typeof READING_DIRECTIONS)[number];

export const FIT_MODES = ["fit_width", "fit_height", "original"] as const;
export type FitMode = (typeof FIT_MODES)[number];

export interface SourceMeta {
  id: SourceId;
  name: string;
  displayAlias: string;
  badgeCode: string;
  accentColor: string;
  badgeClass: string;
  dotClass: string;
  baseUrl: string;
  refererUrl: string;
  description: string;
}

export const SOURCE_META: Record<SourceId, SourceMeta> = {
  mangahub: {
    id: "mangahub",
    name: "MangaHub",
    displayAlias: "mangahub.io",
    badgeCode: "MH",
    accentColor: "#FF5722",
    badgeClass: "bg-[#FF5722]/15 text-[#FF7A50] border-[#FF5722]/35",
    dotClass: "bg-[#FF5722]",
    baseUrl: "https://mangahub.io",
    refererUrl: "https://mangahub.io/",
    description: "GraphQL & catalog connector (supports x-mhub-access token + offline showcase cache)",
  },
  mangageko: {
    id: "mangageko",
    name: "MangaGeko",
    displayAlias: "mgeko.cc",
    badgeCode: "MG",
    accentColor: "#22C55E",
    badgeClass: "bg-emerald-500/15 text-emerald-400 border-emerald-500/35",
    dotClass: "bg-emerald-400",
    baseUrl: "https://www.mgeko.cc",
    refererUrl: "https://www.mgeko.cc/",
    description: "Fast-updating Manhwa, Manhua & Manga live HTML connector",
  },
  mangakatana: {
    id: "mangakatana",
    name: "MangaKatana",
    displayAlias: "mangakatana.com",
    badgeCode: "MK",
    accentColor: "#38BDF8",
    badgeClass: "bg-sky-500/15 text-sky-400 border-sky-500/35",
    dotClass: "bg-sky-400",
    baseUrl: "https://mangakatana.com",
    refererUrl: "https://mangakatana.com/",
    description: "High-res Japanese Manga & Seinen live connector (MangaKakatana)",
  },
};

export const STATUS_LABELS: Record<ReadingStatus, string> = {
  reading: "Reading",
  plan_to_read: "Plan to Read",
  completed: "Completed",
  on_hold: "On Hold",
  dropped: "Dropped",
};

export interface NormalizedChapter {
  id?: number;
  externalId: string;
  sourceUrl: string;
  chapterNumber: number;
  chapterLabel: string;
  title: string;
  scanlator: string;
  publishedText: string;
  pageCount: number;
  pages?: string[];
  isRead?: boolean;
  pageIndex?: number;
  totalPages?: number;
  completed?: boolean;
}

export interface NormalizedMangaSummary {
  id?: number;
  sourceId: SourceId;
  externalSlug: string;
  sourceUrl: string;
  title: string;
  coverUrl: string;
  fallbackCover: string;
  author?: string;
  artist?: string;
  status: string;
  format: string;
  genres: string[];
  rating: number;
  year?: number;
  latestChapterText: string;
  latestChapterNum: number;
  description?: string;
  updatedText?: string;
  isLive?: boolean;
  inLibrary?: boolean;
  readingStatus?: ReadingStatus | null;
  unreadCount?: number;
  altTitles?: string;

  // New popularity and suggestion metrics
  viewsToday?: number;
  viewsMonth?: number;
  viewsYear?: number;
  viewsAllTime?: number;
  popularityRank?: number;
  trendingRankToday?: number;
  trendingRankMonth?: number;
  trendingRankYear?: number;
  trendingRankAllTime?: number;
  bookmarksCount?: number;
  growthPercentToday?: number;
  isPopularToday?: boolean;
  isPopularMonth?: boolean;
  isPopularYear?: boolean;
  isAllTimeLegend?: boolean;
  isStaffPick?: boolean;
  isNewRelease?: boolean;
  similarReason?: string;
}

export interface NormalizedMangaDetail extends NormalizedMangaSummary {
  altTitles: string;
  artist: string;
  year: number;
  chapters: NormalizedChapter[];
  liveFetchMode: "live" | "cached" | "fallback";
  liveMessage?: string;
}

export interface ReaderSettingsDTO {
  id: number;
  readingMode: ReadingMode;
  readingDirection: ReadingDirection;
  fitMode: FitMode;
  maxWidthPx: number;
  zoomPercent: number;
  pageGapPx: number;
  doublePageOffset: boolean;
  preloadCount: number;
  brightness: number;
  warmTint: boolean;
  autoHideHud: boolean;
  showPageNumberBadge: boolean;
  sidebarCollapsed: boolean;
}

export const DEFAULT_READER_SETTINGS: ReaderSettingsDTO = {
  id: 1,
  readingMode: "long_strip",
  readingDirection: "rtl",
  fitMode: "fit_width",
  maxWidthPx: 980,
  zoomPercent: 100,
  pageGapPx: 8,
  doublePageOffset: true,
  preloadCount: 4,
  brightness: 100,
  warmTint: false,
  autoHideHud: true,
  showPageNumberBadge: true,
  sidebarCollapsed: false,
};

export interface LibraryEntry {
  id: string;
  sourceId: SourceId;
  externalSlug: string;
  readingStatus: ReadingStatus;
  category: string;
  favorite: boolean;
  unreadCount: number;
  totalChapters: number;
  addedAt: string;
  lastReadAt: string | null;
  manga: NormalizedMangaSummary;
  lastProgress: {
    chapterExternalId: string;
    chapterLabel: string;
    pageIndex: number;
    totalPages: number;
  } | null;
}

export interface HistoryEntry {
  id: string;
  sourceId: SourceId;
  externalSlug: string;
  mangaTitle: string;
  coverUrl: string;
  chapterExternalId: string;
  chapterLabel: string;
  chapterTitle: string;
  pageIndex: number;
  totalPages: number;
  timestamp: number;
  completed: boolean;
}

export interface ReleaseUpdate {
  id: string;
  sourceId: SourceId;
  externalSlug: string;
  mangaTitle: string;
  coverUrl: string;
  chapterExternalId: string;
  chapterLabel: string;
  chapterTitle: string;
  timeText: string;
  timestamp: number;
  isRead: boolean;
}

export interface SourceConfig {
  id: SourceId;
  name: string;
  displayAlias: string;
  badgeCode: string;
  accentColor: string;
  baseUrl: string;
  apiUrl: string | null;
  refererUrl: string;
  description: string;
  enabled: boolean;
  authToken: string | null;
  customCookie: string | null;
  status: "online" | "cached" | "offline";
  statusNote: string;
  lastLatencyMs: number | null;
  lastCheckedAt: string | null;
}

export function isValidSourceId(value: string): value is SourceId {
  return (SOURCE_IDS as readonly string[]).includes(value as SourceId);
}

export function parseDirectMangaUrl(
  rawUrl: string
): { sourceId: SourceId; externalSlug: string } | null {
  try {
    const trimmed = rawUrl.trim();
    const u = new URL(trimmed.startsWith("http") ? trimmed : `https://${trimmed}`);
    const host = u.hostname.toLowerCase();
    const parts = u.pathname.split("/").filter(Boolean);

    if (host.includes("mangakatana")) {
      const idx = parts.indexOf("manga");
      if (idx !== -1 && parts[idx + 1]) {
        return { sourceId: "mangakatana", externalSlug: parts[idx + 1] };
      }
    }
    if (host.includes("mgeko") || host.includes("mangageko")) {
      const idx = parts.indexOf("manga");
      if (idx !== -1 && parts[idx + 1]) {
        return { sourceId: "mangageko", externalSlug: parts[idx + 1] };
      }
    }
    if (host.includes("mangahub")) {
      const idx = parts.indexOf("manga");
      if (idx !== -1 && parts[idx + 1]) {
        return { sourceId: "mangahub", externalSlug: parts[idx + 1] };
      }
    }
    return null;
  } catch {
    return null;
  }
}
