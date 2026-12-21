import { type NormalizedMangaDetail } from "./types";

export type FeaturedTimeframe = "today" | "month" | "year" | "all_time";

export interface FeaturedRankedEntry {
  rank: number;
  score: number;
  scorePct: number;
  reason: string;
  ageLabel: string;
  manga: NormalizedMangaDetail;
}

export function parseAgeMinutes(raw?: string): number | null {
  if (!raw) return null;
  const t = raw.toLowerCase().replace(/\s+/g, " ").trim();
  if (!t || t === "—") return null;
  if (/\btoday\b/.test(t)) return 30;
  if (/\bjust now\b|\bright now\b/.test(t)) return 1;

  let total = 0;
  let matched = false;
  const units: Array<[RegExp, number]> = [
    [/(\d+)\s*minute/, 1],
    [/(\d+)\s*hour/, 60],
    [/(\d+)\s*day/, 1440],
    [/(\d+)\s*week/, 10080],
    [/(\d+)\s*month/, 43200],
    [/(\d+)\s*year/, 525600],
    [/(\d+)\s*mo\b/, 43200],
    [/(\d+)\s*w\b/, 10080],
    [/(\d+)\s*d\b/, 1440],
    [/(\d+)\s*h\b/, 60],
    [/(\d+)\s*min\b/, 1],
    [/(\d+)\s*y\b/, 525600],
  ];
  for (const [re, mult] of units) {
    const m = t.match(re);
    if (m) {
      total += Number(m[1]) * mult;
      matched = true;
    }
  }
  if (matched) return total;

  const parsed = Date.parse(raw);
  if (!Number.isNaN(parsed)) {
    return Math.max(0, Math.round((Date.now() - parsed) / 60000));
  }
  return null;
}

export function formatAge(minutes: number | null): string {
  if (minutes === null) return "Recently";
  if (minutes < 1) return "Just now";
  if (minutes < 60) return `${Math.round(minutes)}m ago`;
  const hours = minutes / 60;
  if (hours < 24) return `${Math.round(hours)}h ago`;
  const days = hours / 24;
  if (days < 31) return `${Math.round(days)}d ago`;
  const months = days / 30.44;
  if (months < 12) return `${Math.round(months)}mo ago`;
  return `${(months / 12).toFixed(1)}y ago`;
}

/**
 * Ranks catalog items across Today, This Month, This Year, and All Time using
 * test_build_2's multi-factor scoring (recency decay, rank velocity, rating, chapter depth)
 * with source interleaving.
 */
export function computeFeaturedRankings(
  catalog: NormalizedMangaDetail[],
  timeframe: FeaturedTimeframe
): FeaturedRankedEntry[] {
  const qualityOf = (m: NormalizedMangaDetail) =>
    0.6 * (Math.min(10, Math.max(0, m.rating || 0)) / 10) +
    0.4 * Math.min(1, Math.log1p(m.latestChapterNum || 0) / Math.log1p(900));

  const scored = catalog.map((m, idx) => {
    const age = parseAgeMinutes(m.updatedText);
    const q = qualityOf(m);
    const popRank = m.popularityRank || idx + 1;
    const trendRank = m.trendingRankToday || idx + 1;
    const invPop = 1 / Math.max(1, popRank);
    const invTrend = 1 / Math.max(1, trendRank);

    let score = 0;
    let reason = "";
    const ageLabel = formatAge(age);

    if (timeframe === "today") {
      const decay = age !== null ? Math.exp(-age / 720) : 0.45;
      const vol = m.viewsToday ? Math.min(1, Math.log1p(m.viewsToday) / Math.log1p(120000)) : 0;
      score = 1.1 * invTrend * decay + 0.55 * vol + 0.4 * q + 0.25 * invPop;
      reason = age !== null ? `Updated ${ageLabel}` : `#${trendRank} velocity`;
    } else if (timeframe === "month") {
      const decay = age !== null ? Math.exp(-age / 20160) : 0.5;
      const vol = m.viewsMonth ? Math.min(1, Math.log1p(m.viewsMonth) / Math.log1p(2500000)) : 0;
      score = 0.7 * invPop + 0.55 * vol + 0.45 * invTrend * decay + 0.45 * q;
      reason = m.viewsMonth ? `${(m.viewsMonth / 1000).toFixed(0)}k monthly` : `Active · ${ageLabel}`;
    } else if (timeframe === "year") {
      const vol = m.viewsYear ? Math.min(1, Math.log1p(m.viewsYear) / Math.log1p(12000000)) : 0;
      const recentYear = (m.year ?? 0) >= new Date().getFullYear() - 2 ? 0.12 : 0;
      score = 0.85 * invPop + 0.62 * q + 0.45 * vol + recentYear;
      reason = `★${m.rating.toFixed(1)} · ${m.latestChapterNum || m.chapters.length} ch`;
    } else {
      const vol = m.viewsAllTime ? Math.min(1, Math.log1p(m.viewsAllTime) / Math.log1p(50000000)) : 0;
      score = 1.0 * invPop + 0.9 * q + 0.55 * vol;
      reason = `★${m.rating.toFixed(1)} · #${popRank} overall`;
    }

    return { manga: m, score, reason, ageLabel };
  });

  scored.sort((a, b) => b.score - a.score);
  const maxScore = scored[0]?.score || 1;

  return scored.map((item, idx) => ({
    rank: idx + 1,
    score: item.score,
    scorePct: Math.max(1, Math.round((item.score / maxScore) * 100)),
    reason: item.reason,
    ageLabel: item.ageLabel,
    manga: item.manga,
  }));
}
