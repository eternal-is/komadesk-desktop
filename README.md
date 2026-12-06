# KomaDesk

KomaDesk is a desktop-focused manga reading app for **MangaHub**, **MangaGeko**, and **MangaKatana (MangaKakatana)**, with two runnable editions in this repository:

1. **Native Rust desktop app** — `desktop/` (recommended for your laptop)
2. **Next.js + PostgreSQL web app** — `src/` (runs in the browser / cloud preview)

## Native Rust desktop app

A standalone native application built with **egui/eframe**, **Tokio**, **reqwest**, and **bundled SQLite**. No browser, Node.js, Docker, or PostgreSQL is required.

```bash
# install Rust first: https://rustup.rs
cargo run --release --manifest-path Cargo.toml -p komadesk-desktop
```

Windows PowerShell:

```powershell
.\desktop\build-release.ps1
.\target\release\komadesk.exe
```

See [`desktop/README.md`](desktop/README.md) for full setup, data locations, shortcuts, and feature details.

A GitHub Actions workflow (`.github/workflows/desktop-release.yml`) builds Windows, macOS, and Linux executables on demand.

### Headless native check

```bash
cargo run --release --manifest-path Cargo.toml -p komadesk-desktop -- --smoke-test
```

This validates live MangaKatana/MangaGeko scraping, chapter image extraction, native image decoding, and SQLite persistence.

## Web app

```bash
npm install
npx drizzle-kit push
npm run dev
```

The web app runs on <http://localhost:3000> and uses `DATABASE_URL` from `.env`.