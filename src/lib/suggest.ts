import { type LibraryEntry, type NormalizedMangaDetail } from "./types";

export interface SuggestedManga {
  score: number;
  reason: string;
  matchedGenres: string[];
  manga: NormalizedMangaDetail;
}

const STOPWORDS = new Set([
  "the", "and", "for", "with", "from", "that", "this", "his", "her", "she", "him",
  "into", "over", "under", "after", "before", "when", "while", "their", "they",
  "manga", "manhwa", "manhua", "chapter", "series", "story", "comic", "world",
]);

function extractKeywords(text?: string): Set<string> {
  const out = new Set<string>();
  if (!text) return out;
  for (const raw of text.toLowerCase().split(/[^a-z0-9]+/)) {
    const w = raw.trim();
    if (w.length > 3 && !STOPWORDS.has(w) && !/^\d+$/.test(w)) {
      out.add(w);
    }
  }
  return out;
}

/**
 * Scores catalog manga against the user's library (genres, authors, and synopsis keywords)
 * or a specific anchor manga (for "Similar / Suggested For You" on detail pages).
 */
export function computeSuggestions(
  catalog: NormalizedMangaDetail[],
  library: LibraryEntry[],
  anchor?: NormalizedMangaDetail | null,
  limit = 6
): SuggestedManga[] {
  const librarySlugs = new Set(
    library.map((l) => `${l.sourceId}:${l.externalSlug}`)
  );

  const genreWeights = new Map<string, number>();
  const authorWeights = new Map<string, number>();
  const keywordWeights = new Map<string, number>();

  if (anchor) {
    anchor.genres.forEach((g) => genreWeights.set(g.toLowerCase(), 3));
    if (anchor.author) authorWeights.set(anchor.author.toLowerCase(), 4);
    extractKeywords(anchor.description).forEach((k) => keywordWeights.set(k, 1));
  } else {
    for (const entry of library) {
      const weight = entry.favorite ? 3 : entry.readingStatus === "reading" ? 2 : 1;
      entry.manga.genres.forEach((g) => {
        const key = g.toLowerCase();
        genreWeights.set(key, (genreWeights.get(key) || 0) + weight);
      });
      if (entry.manga.author) {
        const aKey = entry.manga.author.toLowerCase();
        authorWeights.set(aKey, (authorWeights.get(aKey) || 0) + weight * 1.5);
      }
      extractKeywords(entry.manga.description).forEach((k) => {
        keywordWeights.set(k, (keywordWeights.get(k) || 0) + 0.5);
      });
    }
  }

  const scored: SuggestedManga[] = [];

  for (const m of catalog) {
    if (anchor && m.sourceId === anchor.sourceId && m.externalSlug === anchor.externalSlug) {
      continue;
    }
    if (!anchor && librarySlugs.has(`${m.sourceId}:${m.externalSlug}`)) {
      continue;
    }

    let score = 0;
    const matchedGenres: string[] = [];

    for (const g of m.genres) {
      const w = genreWeights.get(g.toLowerCase());
      if (w) {
        score += w * 2;
        matchedGenres.push(g);
      }
    }

    if (m.author && authorWeights.has(m.author.toLowerCase())) {
      score += (authorWeights.get(m.author.toLowerCase()) || 0) * 2;
    }

    let kwMatches = 0;
    extractKeywords(m.description).forEach((k) => {
      const w = keywordWeights.get(k);
      if (w) {
        score += w;
        kwMatches++;
      }
    });

    // Small rating tie-breaker
    score += (m.rating || 0) * 0.15;

    if (score > 1.5 || genreWeights.size === 0) {
      const reason =
        matchedGenres.length > 0
          ? `Matches ${matchedGenres.slice(0, 2).join(" & ")}`
          : kwMatches > 0
          ? "Similar themes to your shelf"
          : `Top rated (${m.rating.toFixed(1)})`;

      scored.push({
        score,
        reason,
        matchedGenres,
        manga: m,
      });
    }
  }

  scored.sort((a, b) => b.score - a.score);
  return scored.slice(0, limit);
}
