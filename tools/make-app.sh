#!/bin/sh
# Build MonkeyStory.app, the macOS bundle.
#
#   tools/make-app.sh [path-to-MonkeyStoryv400.exe] [output-directory]
#
# The bundle carries the ported binary, the original executable it reads its
# data from, and an icon rendered from the port's own title screen. The result
# is self-contained: double-clicking it starts the game.
#
# The icon needs macOS's own `sips` and `iconutil`; without them the bundle is
# still built, just without an icon.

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

# The icon comes from the port's own rendering of the title screen, so it is the
# game's art and not a stand-in.
if command -v sips >/dev/null 2>&1 && command -v iconutil >/dev/null 2>&1; then
    echo "rendering the icon from the title screen"
    shot="$out/icon-source.png"
    mkdir -p "$out"
    MONKEYSTORY_EXE="$game" "$app/Contents/MacOS/monkeystory" "$game" --headless=40 --png="$shot":1 >/dev/null 2>&1 || true
    if [ -f "$shot" ]; then
        iconset="$out/MonkeyStory.iconset"
        rm -rf "$iconset"
        mkdir -p "$iconset"
        for size in 16 32 64 128 256 512; do
            sips -z $size $size "$shot" --out "$iconset/icon_${size}x${size}.png" >/dev/null
            double=$((size * 2))
            sips -z $double $double "$shot" --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
        done
        iconutil -c icns "$iconset" -o "$app/Contents/Resources/MonkeyStory.icns" >/dev/null
        rm -rf "$iconset" "$shot"
    else
        echo "make-app: no title-screen capture; the bundle gets no icon" >&2
    fi
else
    echo "make-app: sips/iconutil not found; the bundle gets no icon" >&2
fi

# An unsigned bundle is fine locally; the ad-hoc signature keeps Gatekeeper from
# calling the executable damaged when it is copied around.
if command -v codesign >/dev/null 2>&1; then
    codesign --force --deep --sign - "$app" >/dev/null 2>&1 || \
        echo "make-app: ad-hoc signing failed; the app still runs from here" >&2
fi

echo "built $app"
du -sh "$app"
