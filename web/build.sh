#!/usr/bin/env bash
# Build the web version into web/ (next to index.html):
#   ./web/build.sh
# Requires: rustup target wasm32-unknown-unknown, wasm-bindgen-cli 0.2.129
#   cargo install wasm-bindgen-cli --version 0.2.129
# Then serve web/ over http(s), e.g.:  python3 -m http.server -d web 8000
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build -p monkeystory-web --target wasm32-unknown-unknown --release

mkdir -p web
wasm-bindgen --target web --no-typescript \
  --out-dir web \
  target/wasm32-unknown-unknown/release/monkeystory_web.wasm

cargo run -p monkeystory-web --example pack_gamedata -- gamedata web/gamedata.pack

echo "Built: web/monkeystory_web.js, web/monkeystory_web_bg.wasm, web/gamedata.pack"
echo "Serve it:  python3 -m http.server -d web 8000   # then open http://localhost:8000/"
