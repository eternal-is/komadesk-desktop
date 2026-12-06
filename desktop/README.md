# KomaDesk Desktop (Native Rust)

KomaDesk Desktop is a fully native Rust manga reader. It does **not** require Node.js, a browser, Docker, PostgreSQL, or an embedded webview. It uses:

- **eframe / egui** — immediate-mode native desktop UI (Windows, macOS, Linux)
- **reqwest + rustls + scraper** — concurrent native HTTP connectors for MangaHub, MangaGeko, and MangaKatana
- **rusqlite (bundled SQLite)** — local library, chapter read-state, progress, history, sources, and reader settings
- **Tokio** — background scraping/image-loading workers, so the UI stays responsive

The existing Next.js web app remains available in this repository; the native app lives in `desktop/` and shares the original cover/ink artwork from `public/images/`.

## Run on your laptop

1. Install Rust: <https://rustup.rs>
2. From the repository root:

### Windows (PowerShell)

```powershell
cargo run --release --manifest-path Cargo.toml -p komadesk-desktop
```

Or build a standalone `komadesk.exe`:

```powershell
.\desktop\build-release.ps1
.\target\release\komadesk.exe
```

### macOS

```bash
./desktop/run-dev.sh --release
# or
./desktop/build-release.sh
./target/release/komadesk
```

### Linux

Install the usual X11/OpenGL development packages (for example on Debian/Ubuntu):

```bash
sudo apt-get install -y pkg-config build-essential libx11-dev libxcursor-dev \
  libxrandr-dev libxi-dev libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev \
  libwayland-dev libgl1-mesa-dev libegl1-mesa-dev
./desktop/run-dev.sh --release
```

## Data location

KomaDesk stores its SQLite database, exportable backup, and settings in the OS-specific app data directory:

- Windows: `%APPDATA%\KomaDesk\data\komadesk.db`
- macOS: `~/Library/Application Support/io.KomaDesk.KomaDesk/komadesk.db`
- Linux: `~/.local/share/komadesk/komadesk.db`

Use **Settings → Native Backup** inside the app to export/import `komadesk-backup.json`.

## Features

- Live MangaKatana and MangaGeko browse, search, detail, chapter-list, and image loading
- MangaHub GraphQL connector with optional `x-mhub-access` token, plus a bundled indexed catalog with readable ink pages
- Native library with reading statuses, categories, favorites, unread counts, and update checks
- Long Strip, Single Page, and Double Spread reader modes
- RTL / LTR paging, Fit Width/Height/Original, zoom, page gap, brightness, warm tint
- Automatic page-progress & history persistence, chapter read tracking, chapter navigation
- Keyboard-driven desktop workflow: `Ctrl+K` search, `Ctrl+B` sidebar, `M`/`R`/`V`, `[`/`]`, `H`, `O`, `F11`, `?`
- Background Tokio workers and bounded texture cache to keep the UI responsive

## Headless verification

The native binary includes a backend smoke test (no display required):

```bash
cargo run --manifest-path Cargo.toml -p komadesk-desktop -- --smoke-test
```

It opens the real SQLite database, scrapes live MangaKatana and MangaGeko endpoints, loads detail/chapters, decodes the embedded cover asset, and prints the results.