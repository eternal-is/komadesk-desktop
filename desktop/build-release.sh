#!/usr/bin/env bash
# Produce an optimized native executable in target/release/.
set -euo pipefail
cd "$(dirname "$0")/.."

export PATH="$HOME/.cargo/bin:$PATH"
cargo build --manifest-path Cargo.toml --release -p komadesk-desktop

echo ""
echo "Native build complete:"
echo "  Linux/macOS: target/release/komadesk"
echo "  Windows:     target\\release\\komadesk.exe"
echo ""
echo "Run the headless backend smoke test with:"
echo "  target/release/komadesk --smoke-test"
echo ""
echo "On Windows, use:  .\\desktop\\build-release.ps1"