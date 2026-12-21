# KomaDesk

> **Website:** https://eternal-is.github.io/komadesk-website/  
> **Live Web App:** https://eternal-is.github.io/komadesk-desktop/  
> **Windows Release (`komadesk.exe`):** https://github.com/eternal-is/komadesk-desktop/releases/tag/v3.0.0  
> **Alpha Build (`komadesk-alpha`):** https://github.com/eternal-is/komadesk-alpha

KomaDesk is a Windows-focused manga reading app for **MangaHub**, **MangaGeko**, and **MangaKatana**, with two runnable editions in this repository:

1. **Native Rust desktop app (Windows)** — `desktop/` (recommended for your PC)
2. **KomaDesk 3.0 Web App** — `src/` (Vite + React 19 + Tailwind CSS, live AniList catalog + `.cbz`/`.zip`/image reader + optional local proxy at `server/proxy.mjs`)

---

## Native Rust Desktop App (Windows)

A standalone native Windows application built with **egui/eframe**, **Tokio**, **reqwest**, and **bundled SQLite**. No browser, Node.js, Docker, or PostgreSQL is required.

```powershell
# install Rust first: https://rustup.rs
cargo run --release --manifest-path Cargo.toml -p komadesk-desktop
```

Or download `komadesk.exe` directly from [Releases](https://github.com/eternal-is/komadesk-desktop/releases/tag/v3.0.0).

Build a standalone `.exe` from source:

```powershell
.\desktop\build-release.ps1
.\target\release\komadesk.exe
```

See [`desktop/README.md`](desktop/README.md) for full setup, data locations, shortcuts, and feature details.

### Headless native check

```powershell
cargo run --release --manifest-path Cargo.toml -p komadesk-desktop -- --smoke-test
```

This validates live MangaKatana/MangaGeko scraping, chapter image extraction, native image decoding, and SQLite persistence.

---

## KomaDesk 3.0 Web App

Use it live at **https://eternal-is.github.io/komadesk-desktop/** or run locally:

```powershell
npm install
npm run dev
```

To fetch live MangaKatana chapters and pages directly inside the web app, start the local companion proxy:

```powershell
npm run proxy
```

Build the static bundle:

```powershell
npm run build
```

All library entries, reading history, reader settings, and backups persist locally in the browser (`localStorage`).
