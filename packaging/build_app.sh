#!/bin/bash
# Build the standalone macOS app bundle: packaging/MonkeyStory.app with
# the game data embedded in the binary (no companion files). The binary
# embeds web/gamedata.pack when MONKEYSTORY_PACK is set (this script
# packs ./gamedata first, or downloads the pack from the pages-data
# prerelease); see crates/mkboot/build.rs.
set -euo pipefail
cd "$(dirname "$0")/.."   # the workspace root, so target/ resolves

APP=packaging/MonkeyStory.app
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

if [ ! -s web/gamedata.pack ]; then
  if [ -d gamedata ] && [ -f gamedata/index.bin ]; then
    cargo run -q -p monkeystory-web --example pack_gamedata -- gamedata web/gamedata.pack
  elif command -v gh >/dev/null 2>&1; then
    gh release download pages-data -p gamedata.pack -D web
  else
    echo "no pack: run ./web/build.sh, or gh release download pages-data -p gamedata.pack -D web" >&2
    exit 1
  fi
fi
[ -s web/gamedata.pack ] || { echo "web/gamedata.pack missing or empty" >&2; exit 1; }

export MONKEYSTORY_PACK="$PWD/web/gamedata.pack"
cargo build --release -p monkeystory
cp target/release/monkeystory "$APP/Contents/MacOS/monkeystory"

# Checked-in template + the original game's icon (see icons/README.md).
cp packaging/Info.plist "$APP/Contents/Info.plist"
cp packaging/MonkeyStory.icns "$APP/Contents/Resources/MonkeyStory.icns"
codesign --force --sign - "$APP/Contents/MacOS/monkeystory"

echo "built standalone $APP (game data embedded)"
echo "  run it:     open $APP"
echo "  or direct:  $APP/Contents/MacOS/monkeystory"
