# MonkeyStory, ported to Rust

A 1:1 parity port of the GameMaker 8.1 game shipped as `MonkeyStoryv400.exe`.
The runner's own semantics are decompiled and implemented; the game's own GML and
drag-and-drop actions are read out of the executable and executed verbatim. No
game logic is rewritten by hand.

**Status: the game plays.** The decompilation, the data decoder and the subsystem
notes exist and are verified; the crates below read the executable, run the
game's own GML and drag-and-drop actions, draw through the room's view, play its
music and effects through an output device, take the whole keyboard, and show the
game's own message boxes and prompts — from the title screen through character
creation into the maps, where the player walks, jumps, swings at the monsters and
teleports between maps. `docs/action-surface.md` is the behaviour surface — the 10,671 drag-and-drop
actions the objects use, the 636 code actions and the 3,194 assignments beside
them, and every call the scripts and room code make — and
`tools/action_parity.py --check` fails if any of them stops being implemented.
`docs/decompile-coverage.md` carries the remaining gap two ways: the ledger of
every analysed runner function, and a reachability pass that ranks the engine
functions the game can reach but the port has not examined. `tools/gml_names.py` audits the other direction — the variables the game's
GML mentions that nothing in the port defines, which is how a missing
`bbox_bottom` or `keyboard_key` is found before a player does (`docs/gml-names.md`).
`docs/decode-parity.md` pins the data layer: every decoded field carries its
loader provenance, the audited divergences are fixed, and a decode gate fails
loudly without the game's executable.

`docs/queue.md` classifies what is left — by subsystem, and by address block — and
`decompile/notes/remaining-queue.md` says how to read it.

## Building and running

Release binaries are **standalone**: the extracted game data
(`gamedata.pack`, 43 MB) is embedded at build time — no original exe,
no companion files. Local dev builds point `MONKEYSTORY_PACK` at a pack
(`./web/build.sh` packs `./gamedata`):

```
MONKEYSTORY_PACK=$PWD/web/gamedata.pack cargo run --release -p monkeystory
# or, explicitly, any data source: tree dir, .pack file, or the original exe:
cargo run --release -p monkeystory -- ./gamedata
```

On macOS, `packaging/build_app.sh` builds the embedded binary and
bundles it as `packaging/MonkeyStory.app`:

```
packaging/build_app.sh
open packaging/MonkeyStory.app
```

### Android

`android/build-apk.sh` packages the mobile shell (`monkeystory-mobile`: winit
NativeActivity + softbuffer, the same game core) into a signed APK with no
Gradle — aapt2, zip, zipalign, apksigner. Requires the Android SDK
(build-tools 34, platforms;android-34) and the NDK for the aarch64 linker:

```
export ANDROID_NDK_HOME=$HOME/Library/Android/sdk/ndk/30.0.16248370   # macOS
# export ANDROID_NDK_HOME=$HOME/Android/Sdk/ndk/30.0.16248370         # Linux
HOST_TAG=$(uname -s | sed 's/Darwin/darwin-x86_64/; s/Linux/linux-x86_64/')
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/$HOST_TAG/bin/aarch64-linux-android24-clang"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_AR="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/$HOST_TAG/bin/llvm-ar"
android/build-apk.sh   # embeds the pack itself (see crates/mkboot/build.rs)
adb install -r android/monkey.apk
```

The linker comes from the environment rather than a checked-in path, so the
repository builds on any host with an NDK; `.cargo/config.toml` carries only
the target's page-size flag.

The game data is embedded in the APK's native library; nothing else ships.
Verified installed and running on a device.

### iOS

`cargo check --target aarch64-apple-ios -p monkeystory-mobile` type-checks the
shell. The final link needs Xcode's iPhoneOS SDK (`xcode-select` with a full
Xcode), which the packaging script will use once present.

The headless harness the tests use is the same binary:
`--headless=N` runs N frames and stops, `--png=path` writes the last frame, and
`--click-at=frame:x,y`, `--type=text`, `--type-at=frame`, `--hold=key:from:to`
drive the input the way a player's would. `--keymap` prints the key table
against the bindings the game's events declare.

## Ground rules

* **Evidence or nothing.** Every claim about behaviour carries the runner address
  it came from, and every address resolves in `decompile/`. A claim that cannot
  be pointed at is marked `[INFERENCE]` or not made.
* **The original is the authority**, not the previous port. `~/Downloads/monkeystory-port`
  is a comparison target only: it is known to have extracted the game's data and
  code correctly and to have diverged in *semantics*, which is the part this port
  derives from the decompilation instead.
* **Nothing is dropped quietly.** A missing builtin, an unhandled event type or a
  decode failure fails loudly. `docs/decompile-coverage.md` is the ledger that
  makes "nothing missed" checkable: ported, identified, or unexamined.
* **No game assets in this repository.** The runtime reads the user's own
  `MonkeyStoryv400.exe`. The extracted artifacts are derived and are not
  committed.

## Layout

| Path | What it is |
| --- | --- |
| `docs/superpowers/specs/` | the design document |
| `docs/decompile-coverage.md` | the function ledger: ported / identified / unexamined |
| `docs/ledger/assignments.tsv` | the rows that ledger is built from |
| `decompile/` | the Ghidra project scripts, the export method, and what it produced |
| `decompile/notes/` | the subsystem notes: data format, execution model, GML surface |
| `tools/` | the analysis tools the evidence comes from |
| `packaging/` | the macOS bundle and its Info.plist |

## What is known, in one screen

* **Runner**: Delphi 7 PE32, image base 0x400000, Direct3D 8 for drawing,
  DirectDraw surfaces, `winmm` for audio (MCI and `sndPlaySound`) and `timeGetTime`
  for the clock. 7,488 functions analysed, 6,960 decompiled with no failures; 427
  Delphi classes recovered from RTTI with their instance sizes. Its own classes
  declare no virtual methods, so the engine is static calls — which is why the
  engine's code is reached by address, not by name.

## Agent instructions

See **`AGENTS.md`** (repo root) — including the binding rule that every
rejected/regressive/nonsense optimisation attempt is recorded in
`docs/optimization-rejected.md` in the same commit it is measured.
