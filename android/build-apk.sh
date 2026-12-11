#!/bin/sh
# Package the Android shell into an installable APK, without Gradle.
#
# Inputs:
#   the built shell:  target/aarch64-linux-android/release/libmonkeystory_mobile.so
#   the game data:    the exe from $MONKEYSTORY_EXE (default ../MonkeyStoryv400.exe)
#   the Android SDK:  $ANDROID_SDK_ROOT (default ~/Library/Android/sdk)
#   the signing key:  android/debug.keystore, created on first run
#
# Output: android/monkey.apk — install with `adb install -r android/monkey.apk`.
set -e
cd "$(dirname "$0")"

SDK="${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}"
BT="$SDK/build-tools/34.0.0"
JAR="$SDK/platforms/android-34/android.jar"
EXE="${MONKEYSTORY_EXE:-../MonkeyStoryv400.exe}"
case "$EXE" in /*) ;; *) EXE="$PWD/$EXE" ;; esac
SO="../target/aarch64-linux-android/release/libmonkeystory_mobile.so"

[ -f "$BT/aapt2" ] || { echo "aapt2 not found at $BT — install the Android build-tools"; exit 1; }
[ -f "$JAR" ] || { echo "android.jar not found — install platforms;android-34"; exit 1; }
[ -f "$SO" ] || { echo "the shell is not built: cargo build --release --target aarch64-linux-android -p monkeystory-mobile"; exit 1; }
[ -f "$EXE" ] || { echo "the game exe is missing at $EXE (set MONKEYSTORY_EXE)"; exit 1; }

# The signing key, made once.
if [ ! -f debug.keystore ]; then
    keytool -genkeypair -keystore debug.keystore -alias monkey -keyalg RSA \
        -keysize 2048 -validity 10000 -storepass monkeypass -keypass monkeypass \
        -dname "CN=MonkeyStory" >/dev/null 2>&1
fi

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

# 1. The manifest and the launcher icons (android/res/, the original
#    game's icon at every density; see packaging/icons/README.md). The
#    shell itself is pure native (hasCode=false) and needs no code res.
"$BT/aapt2" compile --dir res -o "$WORK/res.zip"
"$BT/aapt2" link -I "$JAR" --manifest AndroidManifest.xml "$WORK/res.zip" -o "$WORK/base.apk"

# 2. The native library and the game's own data. Prefer the extracted tree
# (docs/gamedata-tree.md) when ./gamedata (workspace root) exists.
mkdir -p "$WORK/lib/arm64-v8a" "$WORK/assets"
cp "$SO" "$WORK/lib/arm64-v8a/"
cd ..
if [ -d gamedata ] && [ -f gamedata/index.bin ]; then
  cp -R gamedata "$WORK/assets/gamedata"
  (cd "$WORK" && zip -q -r base.apk lib/arm64-v8a/libmonkeystory_mobile.so assets/gamedata)
  echo "packaged extracted tree from ./gamedata"
else
  cp "$EXE" "$WORK/assets/MonkeyStoryv400.exe"
  (cd "$WORK" && zip -q base.apk lib/arm64-v8a/libmonkeystory_mobile.so assets/MonkeyStoryv400.exe)
fi

# 3. Align and sign.
"$BT/zipalign" -f 4 "$WORK/base.apk" "$WORK/aligned.apk"
"$BT/apksigner" sign --ks debug.keystore --ks-pass pass:monkeypass \
    --key-pass pass:monkeypass --out monkey.apk "$WORK/aligned.apk"
"$BT/apksigner" verify monkey.apk
echo "android/monkey.apk ready — adb install -r android/monkey.apk"
