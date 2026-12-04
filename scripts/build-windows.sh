#!/usr/bin/env bash
# Builds a portable Windows executable: dist/ScrapSiege.exe (no installer,
# no extra files; all art and sound is generated at runtime).
set -euo pipefail
cd "$(dirname "$0")/.."

if ! command -v x86_64-w64-mingw32-gcc >/dev/null; then
    echo "Missing MinGW-w64. On Arch: sudo pacman -S mingw-w64-gcc" >&2
    exit 1
fi
rustup target add x86_64-pc-windows-gnu >/dev/null 2>&1 || true

cargo build --release --target x86_64-pc-windows-gnu
mkdir -p dist
cp target/x86_64-pc-windows-gnu/release/scrap-siege.exe dist/ScrapSiege.exe
echo "Built dist/ScrapSiege.exe ($(du -h dist/ScrapSiege.exe | cut -f1))"
