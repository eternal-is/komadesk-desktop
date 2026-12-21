# KomaDesk 2.0

KomaDesk is a Windows-focused manga reading app for **MangaHub**, **MangaGeko**, and **MangaKatana**, with two runnable editions in this repository:

1. **Native Rust desktop app (Windows)** — `desktop/` (recommended for your PC)
2. **KomaDesk 2.0 Web App** — `src/` (Vite + React 19 + Tailwind CSS, zero backend required, runs in any browser or at <https://eternal-is.github.io/komadesk-desktop/>)

## Native Rust Desktop App (Windows)

A standalone native Windows application built with **egui/eframe**, **Tokio**, **reqwest**, and **bundled SQLite**. No browser, Node.js, Docker, or PostgreSQL is required.

```powershell
# install Rust first: https://rustup.rs
cargo run --release --manifest-path Cargo.toml -p komadesk-desktop
```

Build a standalone `.exe`:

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

## KomaDesk 2.0 Web App

```powershell
npm install
npm run dev
```

Or build the static bundle:

```powershell
npm run build
```

All library entries, reading history, reader settings, and backups persist locally in the browser (`localStorage`).
