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

cat > "$APP/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleName</key>
	<string>MonkeyStory</string>
	<key>CFBundleDisplayName</key>
	<string>MonkeyStory</string>
	<key>CFBundleIdentifier</key>
	<string>local.monkeystory.port</string>
	<key>CFBundleVersion</key>
	<string>1.0</string>
	<key>CFBundleShortVersionString</key>
	<string>1.0</string>
	<key>CFBundleExecutable</key>
	<string>monkeystory</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>NSHighResolutionCapable</key>
	<true/>
</dict>
</plist>
PLIST
codesign --force --sign - "$APP/Contents/MacOS/monkeystory"

echo "built $APP"
echo "  run it:     open $APP"
echo "  or direct:  $APP/Contents/MacOS/monkeystory"
