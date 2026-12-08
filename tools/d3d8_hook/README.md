# d3d8_hook — Wine D3D8 Present-capture hook (oracle M0/B1)

`d3d8_hook.dll` is a drop-in replacement for Wine's `d3d8.dll` that forwards
every export to the real builtin, then patches two vtable slots on the
objects the game creates:

- `IDirect3D8::CreateDevice` (slot 15) — to find the device object
- `IDirect3DDevice8::Present` (slot 15) — the capture point

Every `Present` copies the backbuffer into a system-memory surface via
`CreateImageSurface` + `CopyRects`, `LockRect`s it, and writes a numbered
BMP. This is the only capture path that reaches the swapchain's actual
pixels; GDI `BitBlt` of the window (the `tools/oracle-capture.c` approach)
returns black under Wine's D3D↔GDI isolation, and host-side screen capture
is blocked by macOS TCC for background shells.

Both vtable slots are proven by compile-time assertion in
`vtable_check.c` (`make check`), so a future mingw-w64 header update cannot
silently move them.

## Files

| File | Purpose |
| --- | --- |
| `d3d8_hook.c` | the hook DLL source |
| `vtable_check.c` | compile-time slot assertions (make check) |
| `d3d8_probe.c` | 5-frame D3D8 smoke-test exe for the injection run |
| `Makefile` | builds all three |

## Build

Requires mingw-w64 (`brew install mingw-w64` or `port install i686-w64-mingw32`).
The game is PE32, so the 32-bit toolchain is the one that matters.

```
cd tools/d3d8_hook
make            # d3d8_hook.dll + d3d8_probe.exe
make check      # vtable-slot static assertions
```

## Injection (Wine, step by step)

The hook must be loadable *as* `d3d8.dll`, and it must be able to find the
real builtin under a different name. Do all four steps inside the game's
directory (not `system32` — Wine's builtin dir is read-only and the game's
own directory wins the search order for a native override):

```
# 1. copy the hook in as d3d8.dll
cp tools/d3d8_hook/d3d8_hook.dll  <game-dir>/d3d8.dll

# 2. copy Wine's real builtin d3d8 next to it as d3d8_real.dll
cp /opt/local/lib/wine/i386-windows/d3d8.dll <game-dir>/d3d8_real.dll
#   (on a brew install: /opt/homebrew/lib/wine/i386-windows/d3d8.dll)
#   NOTE: the copy in <prefix>/drive_c/windows/syswow64/d3d8.dll is
#   byte-identical to this file, so either source works.

# 3. make sure the game actually binds the native one
export WINEDLLOVERRIDES="d3d8=n"

# 4. run
cd <game-dir>
D3D8_HOOK_DIR='C:\frames' D3D8_HOOK_EVERY=1 wine MonkeyStoryv400.exe
```

Without step 3, Wine silently loads its own builtin d3d8 and the hook never
runs (verified: `WINEDEBUG=+loaddll` shows `d3d8.dll … builtin` instead of
`native`).

## Environment variables

| Var | Default | Meaning |
| --- | --- | --- |
| `D3D8_HOOK_DIR` | `.` | output directory for `frame_NNNNNN.bmp` |
| `D3D8_HOOK_EVERY` | `1` | dump every Nth Present |
| `D3D8_HOOK_MAX` | `100000` | stop writing after this many files |

`D3D8_HOOK_DIR` understands both Windows (`C:\frames`) and relative paths;
relative resolves against the game's working directory.

## Expected output on stderr

```
d3d8_hook: loaded (dir C:\frames, every 1, max 100000)
d3d8_hook: Direct3DCreate8(220) -> 00117CA8
d3d8_hook: CreateDevice hooked
d3d8_hook: Present hooked (slot 15, dir C:\frames, every 1)
```

## Dry run (no Windows host needed)

The probe exe replaces the game for CI/dev verification on any host with
Wine — it creates a windowed HAL device (REF fallback), clears to a
changing color, and presents 5 times.

```
mkdir -p /tmp/probe/drive_c/probe/frames
cp d3d8_hook.dll d3d8_probe.exe /tmp/probe/drive_c/probe/
cd /tmp/probe/drive_c/probe
cp d3d8_hook.dll d3d8.dll
cp /opt/local/lib/wine/i386-windows/d3d8.dll d3d8_real.dll
WINEPREFIX=/tmp/probe WINEDLLOVERRIDES="d3d8=n" \
  D3D8_HOOK_DIR='C:\probe\frames' wine d3d8_probe.exe
ls frames/   # frame_000001.bmp … frame_000005.bmp
```

Verified 2026-10-26 on Wine 11.0 / macOS (MoltenVK backend): 5 BMPs
captured, 312×206×32, center-pixel BGRA `(255, i, 0, 255)` for
`i = 0..4` — exactly the probe's clear colors, one per frame.

## Experimental in-process input driver

Set `D3D8_HOOK_DRIVE=1` to have the hook create a worker thread that waits for
the game window, clicks the title's Load button and types `D3D8_HOOK_SAVE`
(default `tes`) followed by Return. Input sent from a second Wine process is
not delivered to the game window; input generated inside the game process is
(the Load button visibly highlights). The crafted MSAV used in the experiment
was still rejected by the original's loader, so this is a driver, not a
working late-map oracle yet.

## Room jump (no save needed)

Set `D3D8_HOOK_ROOM=<room slot>` with `D3D8_HOOK_DRIVE=1`. The worker thread
writes the target slot into the runner's room-state word at `0x006c73cc`
(`PTR_DAT_0058f604`, written by `FUN_004e5668`) and the transition kind at
`0x0058d47c`, warping the original directly into a late room. This produced
real oracle captures of BossMD7 (44), SuperBossMD8 (49), TreeDungeon (60),
YurisRealm (61), MLeafreDeep3 (72), MLeafreHoF5 (79) and DefendMinigame (83)
in this session. The player carried into the room is the title's, so a fair
pixel diff needs the same player state on both sides.
