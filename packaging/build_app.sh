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
# Never hard-code a developer's home directory: accept an explicit path, then
# the conventional locations next to the workspace and in ~/Downloads.
EXE="${1:-}"
if [ -z "$EXE" ]; then
  for candidate in MonkeyStoryv400.exe "$HOME/Downloads/MonkeyStoryv400.exe"; do
    if [ -f "$candidate" ]; then EXE="$candidate"; break; fi
  done
fi
if [ -z "$EXE" ] || [ ! -f "$EXE" ]; then
  echo "usage: $0 [path-to-MonkeyStoryv400.exe]" >&2
  exit 1
fi

rm -rf "$APP/Contents/Resources/gamedata"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources/gamedata"

cargo build --release -p monkeystory
cp target/release/monkeystory "$APP/Contents/MacOS/monkeystory"
cp "$EXE" "$APP/Contents/Resources/gamedata/MonkeyStoryv400.exe"

# Use the checked-in template: writing a stripped one here dropped the icon
# and rewrote the bundle id/version on every build.
cp packaging/Info.plist "$APP/Contents/Info.plist"
codesign --force --sign - "$APP/Contents/MacOS/monkeystory"

echo "built $APP"
echo "  run it:     open $APP"
echo "  or direct:  $APP/Contents/MacOS/monkeystory"
