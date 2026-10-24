#!/bin/bash
# Build the macOS app bundle: packaging/MonkeyStory.app, with the ported binary
# and the gamedata path the binary already reads.
#
# The binary's own search order (crates/monkeystory/src/main.rs) tries
# `../Resources/gamedata/MonkeyStoryv400.exe` first, so a bundle only has to
# carry the executable's path layout — no wrapper script and no options.
#
# Usage: packaging/build_app.sh [path-to-MonkeyStoryv400.exe]
set -euo pipefail
cd "$(dirname "$0")/.."   # the workspace root, so target/ resolves

APP=packaging/MonkeyStory.app
EXE="${1:-/Users/jia/Downloads/MonkeyStoryv400.exe}"   # the game's executable

rm -rf "$APP/Contents/Resources/gamedata"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources/gamedata"

cargo build --release -p monkeystory
cp target/release/monkeystory "$APP/Contents/MacOS/monkeystory"
cp "$EXE" "$APP/Contents/Resources/gamedata/MonkeyStoryv400.exe"
codesign --force --sign - "$APP/Contents/MacOS/monkeystory"

echo "built $APP"
echo "  run it:     open $APP"
echo "  or direct:  $APP/Contents/MacOS/monkeystory"
