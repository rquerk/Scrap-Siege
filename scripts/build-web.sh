#!/usr/bin/env bash
# Builds the browser version into web/public/ (served by Cloudflare, see web/wrangler.jsonc).
# Try it locally: `cd web && npx wrangler dev`, then http://localhost:8787
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
cargo build --release --target wasm32-unknown-unknown
PUB="$ROOT/web/public"
mkdir -p "$PUB"
cp target/wasm32-unknown-unknown/release/scrap-siege.wasm "$PUB/"
cp web/index.html web/gamepad.js "$PUB/"
# macroquad's JS loader, from the local cargo registry copy
MQ_DIR="$(cargo metadata --format-version 1 | python3 -I -c 'import json,sys,os; d=json.load(sys.stdin); print(next(os.path.dirname(p["manifest_path"]) for p in d["packages"] if p["name"]=="macroquad"))')"
cp "$MQ_DIR/js/mq_js_bundle.js" "$PUB/"
echo "web build ready in $PUB"
