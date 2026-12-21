const DEFAULT_PROXY_URL = "http://127.0.0.1:4173";

export async function isLocalProxyAvailable(baseUrl = DEFAULT_PROXY_URL): Promise<boolean> {
  try {
    const ctrl = new AbortController();
    const timer = window.setTimeout(() => ctrl.abort(), 1200);
    const res = await fetch(`${baseUrl}/health`, { signal: ctrl.signal });
    window.clearTimeout(timer);
    if (!res.ok) return false;
    const data = (await res.json()) as { ok?: boolean };
    return Boolean(data.ok);
  } catch {
    return false;
  }
}

export async function fetchLiveChapterPagesViaProxy(
  mangaTitle: string,
  chapterNumber: number,
  baseUrl = DEFAULT_PROXY_URL
): Promise<string[]> {
  const searchRes = await fetch(
    `${baseUrl}/api/mangakatana/search?q=${encodeURIComponent(mangaTitle)}`
  );
  if (!searchRes.ok) return [];
  const searchJson = (await searchRes.json()) as {
    items?: Array<{ url: string; title: string }>;
  };
  const first = searchJson.items?.[0];
  if (!first) return [];

  const chRes = await fetch(
    `${baseUrl}/api/mangakatana/chapters?url=${encodeURIComponent(first.url)}`
  );
  if (!chRes.ok) return [];
  const chJson = (await chRes.json()) as {
    chapters?: Array<{ url: string; label: string; number: number }>;
  };
  const chapters = chJson.chapters || [];
  if (chapters.length === 0) return [];

  const matched =
    chapters.find((c) => Math.abs(c.number - chapterNumber) < 0.01) ||
    chapters[chapters.length - 1];

  const pagesRes = await fetch(
    `${baseUrl}/api/mangakatana/pages?url=${encodeURIComponent(matched.url)}`
  );
  if (!pagesRes.ok) return [];
  const pagesJson = (await pagesRes.json()) as { pages?: string[] };
  return (pagesJson.pages || []).map(
    (u) => `${baseUrl}/api/image?url=${encodeURIComponent(u)}`
  );
}
