import http from "node:http";
import { URL } from "node:url";

const PORT = Number(process.env.KOMADESK_PROXY_PORT || 4173);
const HOST = "127.0.0.1";
const USER_AGENT =
  "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const MAX_IMAGE_BYTES = 20 * 1024 * 1024;

function isAllowedExternalUrl(raw) {
  let parsed;
  try {
    parsed = new URL(raw);
  } catch {
    return null;
  }
  if (parsed.protocol !== "http:" && parsed.protocol !== "https:") return null;
  const host = parsed.hostname.toLowerCase();
  if (
    host === "localhost" ||
    host.endsWith(".localhost") ||
    host.endsWith(".local") ||
    host.endsWith(".internal") ||
    host === "127.0.0.1" ||
    host === "::1" ||
    host.startsWith("10.") ||
    host.startsWith("192.168.") ||
    /^172\.(1[6-9]|2\d|3[01])\./.test(host) ||
    host.startsWith("169.254.")
  ) {
    return null;
  }
  return parsed;
}

function setCors(req, res) {
  const origin = req.headers.origin || "";
  if (
    origin === "https://eternal-is.github.io" ||
    /^https?:\/\/(localhost|127\.0\.0\.1)(:\d+)?$/.test(origin)
  ) {
    res.setHeader("Access-Control-Allow-Origin", origin);
  } else {
    res.setHeader("Access-Control-Allow-Origin", "https://eternal-is.github.io");
  }
  res.setHeader("Access-Control-Allow-Methods", "GET, OPTIONS");
  res.setHeader("Access-Control-Allow-Headers", "Content-Type");
}

function sendJson(res, status, data) {
  res.writeHead(status, { "Content-Type": "application/json; charset=utf-8" });
  res.end(JSON.stringify(data));
}

async function fetchText(url, referer = "https://mangakatana.com/") {
  const valid = isAllowedExternalUrl(url);
  if (!valid) throw new Error("Disallowed URL");
  const ctrl = new AbortController();
  const timer = setTimeout(() => ctrl.abort(), 12000);
  try {
    const r = await fetch(valid.toString(), {
      headers: {
        "User-Agent": USER_AGENT,
        Referer: referer,
        Accept: "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
        "Accept-Language": "en-US,en;q=0.9",
      },
      signal: ctrl.signal,
    });
    if (!r.ok) throw new Error(`HTTP ${r.status}`);
    return await r.text();
  } finally {
    clearTimeout(timer);
  }
}

function extractJsArray(html, varName) {
  const re = new RegExp(`var\\s+${varName}\\s*=\\s*(\\[[\\s\\S]*?\\]);`);
  const m = html.match(re);
  if (!m) return [];
  const urls = [];
  const strRe = /['"](https?:\/\/[^'"]+)['"]/g;
  let sm;
  while ((sm = strRe.exec(m[1])) !== null) {
    urls.push(sm[1]);
  }
  return urls;
}

const server = http.createServer(async (req, res) => {
  setCors(req, res);
  if (req.method === "OPTIONS") {
    res.writeHead(204);
    res.end();
    return;
  }

  const reqUrl = new URL(req.url || "/", `http://${HOST}:${PORT}`);

  try {
    if (reqUrl.pathname === "/health") {
      return sendJson(res, 200, {
        ok: true,
        service: "komadesk-local-proxy",
        version: "3.0.0",
      });
    }

    if (reqUrl.pathname === "/api/mangakatana/search") {
      const q = (reqUrl.searchParams.get("q") || "").trim();
      if (!q) return sendJson(res, 400, { error: "Missing q" });
      const html = await fetchText(
        `https://mangakatana.com/?search=${encodeURIComponent(q)}&search_by=book_name`
      );
      const items = [];
      const linkRe = /<h3[^>]*class="title"[^>]*>\s*<a[^>]*href="(https:\/\/mangakatana\.com\/manga\/[^"]+)"[^>]*>([^<]+)<\/a>/gi;
      let m;
      while ((m = linkRe.exec(html)) !== null && items.length < 12) {
        items.push({ url: m[1], title: m[2].trim() });
      }
      // Fallback if single exact match redirected directly to manga page
      if (items.length === 0) {
        const ogUrl = html.match(/<meta\s+property="og:url"\s+content="(https:\/\/mangakatana\.com\/manga\/[^"]+)"/i);
        const ogTitle = html.match(/<h1[^>]*class="heading"[^>]*>([^<]+)<\/h1>/i);
        if (ogUrl && ogTitle) {
          items.push({ url: ogUrl[1], title: ogTitle[1].trim() });
        }
      }
      return sendJson(res, 200, { items });
    }

    if (reqUrl.pathname === "/api/mangakatana/chapters") {
      const mangaUrl = reqUrl.searchParams.get("url") || "";
      if (!mangaUrl.startsWith("https://mangakatana.com/manga/")) {
        return sendJson(res, 400, { error: "Invalid MangaKatana URL" });
      }
      const html = await fetchText(mangaUrl);
      const chapters = [];
      const chRe = /<div[^>]*class="chapter"[^>]*>\s*<a[^>]*href="(https:\/\/mangakatana\.com\/manga\/[^"]+)"[^>]*>([^<]+)<\/a>/gi;
      let m;
      while ((m = chRe.exec(html)) !== null) {
        const label = m[2].trim();
        const numMatch = label.match(/(\d+(?:\.\d+)?)/);
        chapters.push({
          url: m[1],
          label,
          number: numMatch ? Number(numMatch[1]) : 0,
        });
      }
      return sendJson(res, 200, { chapters });
    }

    if (reqUrl.pathname === "/api/mangakatana/pages") {
      const chUrl = reqUrl.searchParams.get("url") || "";
      if (!chUrl.startsWith("https://mangakatana.com/manga/")) {
        return sendJson(res, 400, { error: "Invalid chapter URL" });
      }
      const html = await fetchText(chUrl);
      let pages = extractJsArray(html, "thzq");
      if (pages.length === 0) pages = extractJsArray(html, "ytaw");
      return sendJson(res, 200, { pages });
    }

    if (reqUrl.pathname === "/api/image") {
      const target = reqUrl.searchParams.get("url") || "";
      const referer = reqUrl.searchParams.get("referer") || "https://mangakatana.com/";
      const valid = isAllowedExternalUrl(target);
      if (!valid) return sendJson(res, 403, { error: "Disallowed image URL" });

      const ctrl = new AbortController();
      const timer = setTimeout(() => ctrl.abort(), 14000);
      try {
        const upstream = await fetch(valid.toString(), {
          headers: {
            "User-Agent": USER_AGENT,
            Referer: referer,
            Accept: "image/avif,image/webp,image/apng,image/*,*/*;q=0.8",
          },
          signal: ctrl.signal,
        });
        if (!upstream.ok) {
          res.writeHead(502);
          res.end(`Upstream ${upstream.status}`);
          return;
        }
        const buf = Buffer.from(await upstream.arrayBuffer());
        if (buf.length === 0 || buf.length > MAX_IMAGE_BYTES) {
          res.writeHead(413);
          res.end("Invalid image size");
          return;
        }
        const ct = upstream.headers.get("content-type") || "image/jpeg";
        if (ct.includes("text/html") && buf[0] === 0x3c) {
          res.writeHead(502);
          res.end("Upstream returned HTML");
          return;
        }
        res.writeHead(200, {
          "Content-Type": ct,
          "Cache-Control": "public, max-age=86400",
          "X-Content-Type-Options": "nosniff",
        });
        res.end(buf);
      } finally {
        clearTimeout(timer);
      }
      return;
    }

    sendJson(res, 404, { error: "Not found" });
  } catch (err) {
    sendJson(res, 500, {
      error: err instanceof Error ? err.message : "Proxy error",
    });
  }
});

server.listen(PORT, HOST, () => {
  console.log(`KomaDesk local proxy listening on http://${HOST}:${PORT}`);
});
