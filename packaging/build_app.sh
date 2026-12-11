#!/bin/bash
# Build the macOS app bundle: packaging/MonkeyStory.app, with the ported binary
# and the gamedata path the binary already reads.
#
# The binary's own search order (crates/monkeystory/src/main.rs) tries
# `../Resources/gamedata/MonkeyStoryv400.exe` first, so a bundle only has to
# carry the executable's path layout — no wrapper script and no options.
#
# Usage: packaging/build_app.sh [path-to-MonkeyStoryv400.exe]
# The exe argument is only needed when ./gamedata (the extracted tree) is
# absent — then it is packaged as the fallback payload. With a tree present
# the exe is not required at all.
set -euo pipefail
cd "$(dirname "$0")/.."   # the workspace root, so target/ resolves

APP=packaging/MonkeyStory.app
EXE="${1:-}"
if [ ! -d gamedata ] || [ ! -f gamedata/index.bin ]; then
  # No extracted tree to package: the exe is the payload, so require one.
  # Never hard-code a developer's home directory: accept an explicit path,
  # then the conventional locations next to the workspace and in ~/Downloads.
  if [ -z "$EXE" ]; then
    for candidate in MonkeyStoryv400.exe "$HOME/Downloads/MonkeyStoryv400.exe"; do
      if [ -f "$candidate" ]; then EXE="$candidate"; break; fi
    done
  fi
  if [ -z "$EXE" ] || [ ! -f "$EXE" ]; then
    echo "no ./gamedata tree found, and no exe given." >&2
    echo "usage: $0 [path-to-MonkeyStoryv400.exe]" >&2
    echo "  (or extract the tree first: cargo run -p mkboot --example extract_tree -- <exe> gamedata)" >&2
    exit 1
  fi
fi

rm -rf "$APP/Contents/Resources/gamedata"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
# NOTE: do not pre-create Resources/gamedata — `cp -R gamedata <dir>` where
# <dir> exists nests the tree at gamedata/gamedata/, which the binary then
# finds as an empty outer directory and fails on the missing index.bin.

cargo build --release -p monkeystory
cp target/release/monkeystory "$APP/Contents/MacOS/monkeystory"
# Prefer the extracted tree (docs/gamedata-tree.md) when present: the binary
# searches `../Resources/gamedata` as a directory first and the exe inside it
# as fallback, so either layout loads. Regenerate the tree with:
#   cargo run -p mkboot --example extract_tree -- "$EXE" gamedata
if [ -d gamedata ] && [ -f gamedata/index.bin ]; then
  cp -R gamedata "$APP/Contents/Resources/gamedata"
  [ -f "$APP/Contents/Resources/gamedata/index.bin" ] || {
    echo "error: packaged tree is mis-nested (no index.bin at Resources/gamedata/)" >&2
    exit 1
  }
  echo "packaged extracted tree from ./gamedata"
else
  mkdir -p "$APP/Contents/Resources/gamedata"
  cp "$EXE" "$APP/Contents/Resources/gamedata/MonkeyStoryv400.exe"
fi

# Use the checked-in template: writing a stripped one here dropped the icon
# and rewrote the bundle id/version on every build.
cp packaging/Info.plist "$APP/Contents/Info.plist"
# The original game's icon (packaging/icons/README.md), copied every build:
# only copying it here kept a stale title-screenshot icon in the bundle.
cp packaging/MonkeyStory.icns "$APP/Contents/Resources/MonkeyStory.icns"
codesign --force --sign - "$APP/Contents/MacOS/monkeystory"

echo "built $APP"
echo "  run it:     open $APP"
echo "  or direct:  $APP/Contents/MacOS/monkeystory"
