#!/usr/bin/env bash
# Build the web version into web/ (next to index.html):
#   ./web/build.sh
# Requires: rustup target wasm32-unknown-unknown, wasm-bindgen-cli 0.2.129
#   cargo install wasm-bindgen-cli --version 0.2.129
# Then serve web/ over http(s), e.g.:  python3 -m http.server -d web 8000
# The folder is standalone: index.html + js/wasm + gamedata.pack.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build -p monkeystory-web --target wasm32-unknown-unknown --release

mkdir -p web
wasm-bindgen --target web --no-typescript \
  --out-dir web \
  target/wasm32-unknown-unknown/release/monkeystory_web.wasm

cargo run -p monkeystory-web --example pack_gamedata -- gamedata web/gamedata.pack

# Google Drive cloud saves need an OAuth web client id with this origin
# authorised (see docs/save-transfer.md). Thebaked default below is the
# project's web client; override with GOOGLE_CLIENT_ID at build time.
# Without any client id the cloud buttons stay disabled and everything
# local still works.
GOOGLE_CLIENT_ID="${GOOGLE_CLIENT_ID:-755447036134-8cnc7a82koptjutguo9l0qn91b5k8l6o.apps.googleusercontent.com}"
if [ -n "${GOOGLE_CLIENT_ID:-}" ]; then
  python3 - "$GOOGLE_CLIENT_ID" <<'PYEOF'
import pathlib, re, sys
p = pathlib.Path("web/index.html"); t = p.read_text()
t = re.sub(r"window\.MONKEYSTORY_GOOGLE_CLIENT_ID = '[^']*';",
           f"window.MONKEYSTORY_GOOGLE_CLIENT_ID = '{sys.argv[1]}';", t)
if "MONKEYSTORY_GOOGLE_CLIENT_ID = '" not in t:
    t = t.replace("let wasm = null, booted = false;",
                  "let wasm = null, booted = false;\n"
                  f"window.MONKEYSTORY_GOOGLE_CLIENT_ID = '{sys.argv[1]}';", 1)
p.write_text(t); print("Baked Google client id into web/index.html")
PYEOF
fi

echo "Built: web/monkeystory_web.js, web/monkeystory_web_bg.wasm, web/gamedata.pack"
echo "Serve it:  python3 -m http.server -d web 8000   # then open http://localhost:8000/"
