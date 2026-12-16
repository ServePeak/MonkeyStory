#!/bin/sh
# Package the standalone Android shell into an installable APK, without
# Gradle. The native library embeds the game data (MONKEYSTORY_PACK at
# cargo build time, see crates/mkboot/build.rs); no assets needed.
#
# Inputs:
#   the standalone shell: built with MONKEYSTORY_PACK=<pack> (this script
#     packs ./gamedata into web/gamedata.pack first when present)
#   the Android SDK:  $ANDROID_SDK_ROOT (default ~/Library/Android/sdk)
#   the signing key:  android/debug.keystore, created on first run
#
# Output: android/monkey.apk — install with `adb install -r android/monkey.apk`.
set -e
cd "$(dirname "$0")"
cd ..   # workspace root

SDK="${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}"
BT="$SDK/build-tools/34.0.0"
JAR="$SDK/platforms/android-34/android.jar"
SO="target/aarch64-linux-android/release/libmonkeystory_mobile.so"

[ -f "$BT/aapt2" ] || { echo "aapt2 not found at $BT — install the Android build-tools"; exit 1; }
[ -f "$JAR" ] || { echo "android.jar not found — install platforms;android-34"; exit 1; }

if [ ! -s web/gamedata.pack ]; then
  if [ -d gamedata ] && [ -f gamedata/index.bin ]; then
    cargo run -q -p monkeystory-web --example pack_gamedata -- gamedata web/gamedata.pack
  elif command -v gh >/dev/null 2>&1; then
    gh release download pages-data -p gamedata.pack -D web
  else
    echo "no pack: run ./web/build.sh first" >&2; exit 1
  fi
fi
[ -s web/gamedata.pack ] || { echo "web/gamedata.pack missing or empty" >&2; exit 1; }

export MONKEYSTORY_PACK="$PWD/web/gamedata.pack"
cargo build --release --locked --lib -p monkeystory-mobile --target aarch64-linux-android
[ -f "$SO" ] || { echo "the shell is not built: $SO missing"; exit 1; }

# The signing key, made once.
if [ ! -f android/debug.keystore ]; then
    keytool -genkeypair -keystore android/debug.keystore -alias monkey -keyalg RSA \
        -keysize 2048 -validity 10000 -storepass monkeypass -keypass monkeypass \
        -dname "CN=MonkeyStory" >/dev/null 2>&1
fi

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

# 1. The manifest and the launcher icons (android/res/, the original
#    game's icon at every density; see packaging/icons/README.md).
"$BT/aapt2" compile --dir android/res -o "$WORK/res.zip"
"$BT/aapt2" link -I "$JAR" --manifest android/AndroidManifest.xml "$WORK/res.zip" -o "$WORK/base.apk"

# 2. The standalone native library (game data embedded; no assets).
mkdir -p "$WORK/lib/arm64-v8a"
cp "$SO" "$WORK/lib/arm64-v8a/"
(cd "$WORK" && zip -q base.apk lib/arm64-v8a/libmonkeystory_mobile.so)

# 2b. The SAF bridge activity (android/src/…/TransferBridgeActivity.java)
#     compiled to classes.dex. Needs a JDK (javac) + build-tools d8.
command -v javac >/dev/null 2>&1 || { echo "javac not found — install a JDK for the SAF bridge"; exit 1; }
[ -x "$BT/d8" ] || { echo "d8 not found at $BT — install the Android build-tools"; exit 1; }
mkdir -p "$WORK/classes"
javac -source 8 -target 8 -cp "$JAR" -d "$WORK/classes" \
    android/src/com/servepeak/monkeystory/TransferBridgeActivity.java
(cd "$WORK/classes" && "$BT/d8" --min-api 24 --output "$WORK" $(find . -name '*.class'))
(cd "$WORK" && zip -q base.apk classes.dex)

# 3. Align and sign.
"$BT/zipalign" -f 4 "$WORK/base.apk" "$WORK/aligned.apk"
"$BT/apksigner" sign --ks android/debug.keystore --ks-pass pass:monkeypass \
    --key-pass pass:monkeypass --out android/monkey.apk "$WORK/aligned.apk"
"$BT/apksigner" verify android/monkey.apk
echo "android/monkey.apk ready (standalone) — adb install -r android/monkey.apk"
