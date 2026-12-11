#!/bin/sh
# Build MonkeyStory.app, the macOS bundle.
#
#   tools/make-app.sh [path-to-MonkeyStoryv400.exe] [output-directory]
#
# The bundle carries the ported binary, the original executable it reads its
# data from, and the original game's icon (packaging/icons/, extracted
# from the original exe's RT_GROUP_ICON). The result is self-contained:
# double-clicking it starts the game.

set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
game=${1:-$HOME/Downloads/MonkeyStoryv400.exe}
out=${2:-$root/target/app}
app="$out/MonkeyStory.app"

if [ ! -f "$game" ]; then
    echo "make-app: the game's data is not at $game" >&2
    echo "usage: tools/make-app.sh [path-to-MonkeyStoryv400.exe] [output-directory]" >&2
    exit 1
fi

echo "building the release binary"
(cd "$root" && cargo build --release -p monkeystory)

echo "assembling $app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources/gamedata"
cp "$root/target/release/monkeystory" "$app/Contents/MacOS/monkeystory"
cp "$root/packaging/Info.plist" "$app/Contents/Info.plist"
cp "$game" "$app/Contents/Resources/gamedata/MonkeyStoryv400.exe"
printf 'APPL????' > "$app/Contents/PkgInfo"

# The original game's icon, copied from the checked-in canonical icns
# (packaging/icons/README.md). This used to render a screenshot of the
# title screen through sips/iconutil; the checked-in file is the game's
# own art and needs no macOS tools beyond codesign below.
cp "$root/packaging/MonkeyStory.icns" "$app/Contents/Resources/MonkeyStory.icns"

# An unsigned bundle is fine locally; the ad-hoc signature keeps Gatekeeper from
# calling the executable damaged when it is copied around.
if command -v codesign >/dev/null 2>&1; then
    codesign --force --deep --sign - "$app" >/dev/null 2>&1 || \
        echo "make-app: ad-hoc signing failed; the app still runs from here" >&2
fi

echo "built $app"
du -sh "$app"
