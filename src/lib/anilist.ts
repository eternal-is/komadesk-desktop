import { asset, type NormalizedChapter, type NormalizedMangaDetail, type SourceId } from "./types";

const ANILIST_ENDPOINT = "https://graphql.anilist.co";
const CACHE_KEY = "komadesk_anilist_cache_v1";
const CACHE_TTL_MS = 1000 * 60 * 15; // 15 minutes

interface AniListMedia {
  id: number;
  title: {
    romaji?: string | null;
    english?: string | null;
    native?: string | null;
  };
  coverImage?: {
    extraLarge?: string | null;
    large?: string | null;
  } | null;
  description?: string | null;
  genres?: string[] | null;
  averageScore?: number | null;
  popularity?: number | null;
  trending?: number | null;
  favourites?: number | null;
  chapters?: number | null;
  volumes?: number | null;
  status?: string | null;
  format?: string | null;
  countryOfOrigin?: string | null;
  startDate?: { year?: number | null } | null;
  updatedAt?: number | null;
  siteUrl?: string | null;
  staff?: {
    edges?: Array<{
      role?: string | null;
      node?: { name?: { full?: string | null } | null } | null;
    }> | null;
  } | null;
}

function cleanDescription(raw?: string | null): string {
  if (!raw) return "No synopsis available.";
  return raw
    .replace(/<br\s*\/?>/gi, "\n")
    .replace(/<[^>]+>/g, "")
    .replace(/&quot;/g, '"')
    .replace(/&amp;/g, "&")
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&#39;/g, "'")
    .trim();
}

function mapStatus(status?: string | null): string {
  switch (status) {
    case "RELEASING":
      return "Ongoing";
    case "FINISHED":
      return "Completed";
    case "HIATUS":
      return "On Hiatus";
    case "CANCELLED":
      return "Cancelled";
    default:
      return "Ongoing";
  }
}

function mapFormat(country?: string | null, format?: string | null): string {
  if (format === "ONE_SHOT") return "One-Shot";
  if (country === "KR") return "Manhwa";
  if (country === "CN" || country === "TW") return "Manhua";
  return "Manga";
}

function pickSource(id: number, country?: string | null): SourceId {
  if (country === "KR" || country === "CN") return "mangageko";
  return id % 2 === 0 ? "mangahub" : "mangakatana";
}

function buildChapterStubs(
  media: AniListMedia,
  sourceUrl: string
): NormalizedChapter[] {
  const total = Math.min(Math.max(media.chapters || 12, 1), 30);
  const list: NormalizedChapter[] = [];
  for (let i = total; i >= 1; i--) {
    list.push({
      externalId: `chapter-${i}`,
      sourceUrl,
      chapterNumber: i,
      chapterLabel: `Ch. ${i}`,
      title: i === total ? "Latest Release" : `Chapter ${i}`,
      scanlator: "AniList Index · Import .CBZ to read",
      publishedText:
        i === total && media.updatedAt
          ? new Date(media.updatedAt * 1000).toLocaleDateString()
          : "Indexed",
      pageCount: 4,
      isRead: false,
      completed: false,
    });
  }
  return list;
}

export function mapAniListToManga(
  m: AniListMedia,
  idx = 0
): NormalizedMangaDetail {
  const title =
    m.title.english || m.title.romaji || m.title.native || `Manga #${m.id}`;
  const altParts = [m.title.romaji, m.title.native].filter(
    (v): v is string => Boolean(v && v !== title)
  );
  const sourceId = pickSource(m.id, m.countryOfOrigin);
  const externalSlug = `al-${m.id}`;
  const sourceUrl = m.siteUrl || `https://anilist.co/manga/${m.id}`;
  const coverUrl =
    m.coverImage?.extraLarge ||
    m.coverImage?.large ||
    asset("images/cover-kurogane.png");

  const staffEdges = m.staff?.edges || [];
  const authorEdge = staffEdges.find((e) =>
    (e.role || "").toLowerCase().includes("story")
  );
  const artistEdge = staffEdges.find((e) =>
    (e.role || "").toLowerCase().includes("art")
  );
  const author =
    authorEdge?.node?.name?.full ||
    staffEdges[0]?.node?.name?.full ||
    "Unknown Author";
  const artist = artistEdge?.node?.name?.full || author;

  const chNum = m.chapters || (m.volumes ? m.volumes * 8 : 12);
  const popularity = m.popularity || 1000;
  const trending = m.trending || 100;

  return {
    sourceId,
    externalSlug,
    sourceUrl,
    title,
    altTitles: altParts.join(" · "),
    coverUrl,
    fallbackCover: asset("images/cover-kurogane.png"),
    author,
    artist,
    status: mapStatus(m.status),
    format: mapFormat(m.countryOfOrigin, m.format),
    genres: (m.genres || ["Manga"]).slice(0, 5),
    rating: m.averageScore ? Number((m.averageScore / 10).toFixed(1)) : 8.2,
    year: m.startDate?.year || new Date().getFullYear(),
    liveFetchMode: "live",
    latestChapterText: m.chapters ? `Ch. ${m.chapters}` : "Ongoing",
    latestChapterNum: chNum,
    description: cleanDescription(m.description),
    updatedText: m.updatedAt
      ? new Date(m.updatedAt * 1000).toLocaleDateString()
      : "Recently updated",
    isLive: true,
    viewsToday: trending * 420 + 1200,
    viewsMonth: popularity * 18,
    viewsYear: popularity * 95,
    viewsAllTime: (m.favourites || 500) * 320 + popularity * 140,
    popularityRank: idx + 1,
    trendingRankToday: idx + 1,
    bookmarksCount: m.favourites || Math.round(popularity * 0.15),
    growthPercentToday: Math.min(240, Math.max(8, Math.round(trending / 3))),
    isPopularToday: trending > 40 || idx < 10,
    isPopularMonth: popularity > 15000,
    isPopularYear: popularity > 30000,
    isAllTimeLegend: (m.favourites || 0) > 5000,
    isStaffPick: (m.averageScore || 0) >= 82,
    isNewRelease: (m.startDate?.year || 0) >= 2023,
    chapters: buildChapterStubs(m, sourceUrl),
  };
}

const MEDIA_FIELDS = `
  id
  title { romaji english native }
  coverImage { extraLarge large }
  description(asHtml: false)
  genres
  averageScore
  popularity
  trending
  favourites
  chapters
  volumes
  status
  format
  countryOfOrigin
  startDate { year }
  updatedAt
  siteUrl
  staff(perPage: 3, sort: RELEVANCE) {
    edges {
      role
      node { name { full } }
    }
  }
`;

async function queryAniList<T>(
  query: string,
  variables: Record<string, unknown> = {}
): Promise<T> {
  const res = await fetch(ANILIST_ENDPOINT, {
    method: "POST",
    headers: {
      "Content-Type": "application/json",
      Accept: "application/json",
    },
    body: JSON.stringify({ query, variables }),
  });
  if (!res.ok) {
    throw new Error(`AniList HTTP ${res.status}`);
  }
  const json = (await res.json()) as { data?: T; errors?: Array<{ message: string }> };
  if (json.errors?.length) {
    throw new Error(json.errors[0].message);
  }
  if (!json.data) {
    throw new Error("Empty AniList response");
  }
  return json.data;
}

export async function fetchLiveCatalog(): Promise<NormalizedMangaDetail[]> {
  try {
    const cachedRaw = sessionStorage.getItem(CACHE_KEY);
    if (cachedRaw) {
      const cached = JSON.parse(cachedRaw) as {
        ts: number;
        items: NormalizedMangaDetail[];
      };
      if (Date.now() - cached.ts < CACHE_TTL_MS && Array.isArray(cached.items) && cached.items.length > 0) {
        return cached.items;
      }
    }
  } catch {
    // ignore cache errors
  }

  const query = `
    query LiveCatalog {
      trending: Page(page: 1, perPage: 16) {
        media(type: MANGA, isAdult: false, sort: TRENDING_DESC) {
          ${MEDIA_FIELDS}
        }
      }
      popular: Page(page: 1, perPage: 16) {
        media(type: MANGA, isAdult: false, sort: POPULARITY_DESC) {
          ${MEDIA_FIELDS}
        }
      }
      topRated: Page(page: 1, perPage: 12) {
        media(type: MANGA, isAdult: false, sort: SCORE_DESC) {
          ${MEDIA_FIELDS}
        }
      }
    }
  `;

  const data = await queryAniList<{
    trending: { media: AniListMedia[] };
    popular: { media: AniListMedia[] };
    topRated: { media: AniListMedia[] };
  }>(query);

  const seen = new Set<number>();
  const combined: NormalizedMangaDetail[] = [];
  const all = [
    ...data.trending.media,
    ...data.popular.media,
    ...data.topRated.media,
  ];
  for (const m of all) {
    if (seen.has(m.id)) continue;
    seen.add(m.id);
    combined.push(mapAniListToManga(m, combined.length));
  }

  try {
    sessionStorage.setItem(
      CACHE_KEY,
      JSON.stringify({ ts: Date.now(), items: combined })
    );
  } catch {
    // ignore storage quota
  }

  return combined;
}

export async function searchLiveManga(params: {
  search?: string;
  genre?: string;
  sort?: "TRENDING_DESC" | "POPULARITY_DESC" | "SCORE_DESC" | "UPDATED_AT_DESC";
  country?: "JP" | "KR" | "CN";
  perPage?: number;
}): Promise<NormalizedMangaDetail[]> {
  const query = `
    query SearchManga(
      $search: String,
      $genre: String,
      $sort: [MediaSort],
      $country: CountryCode,
      $perPage: Int
    ) {
      Page(page: 1, perPage: $perPage) {
        media(
          type: MANGA,
          isAdult: false,
          search: $search,
          genre: $genre,
          sort: $sort,
          countryOfOrigin: $country
        ) {
          ${MEDIA_FIELDS}
        }
      }
    }
  `;

  const vars: Record<string, unknown> = {
    perPage: params.perPage ?? 24,
    sort: [params.sort ?? (params.search ? "SEARCH_MATCH" : "TRENDING_DESC")],
  };
  if (params.search?.trim()) vars.search = params.search.trim();
  if (params.genre && params.genre !== "all") vars.genre = params.genre;
  if (params.country) vars.country = params.country;

  const data = await queryAniList<{ Page: { media: AniListMedia[] } }>(query, vars);
  return data.Page.media.map((m, i) => mapAniListToManga(m, i));
}
