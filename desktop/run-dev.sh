#!/usr/bin/env bash
# Build and run the native KomaDesk desktop app.
set -euo pipefail
cd "$(dirname "$0")/.."

export PATH="$HOME/.cargo/bin:$PATH"
cargo run --manifest-path Cargo.toml -p komadesk-desktop "$@"