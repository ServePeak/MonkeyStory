# Web (WASM) port — design (SDD)

**Status:** approved by the user 2026-12-11 ("start the work, don't stop
until complete; document using SDD then implement, as you suggest").
**How choices were made:** the user delegated method/approach ("using any
method you choose"), so the architecture below is the builder's call,
recorded here for review. Anything marked *open* needs a hardware/browser
check, not a decision now.

## Intent and why

The Rust port already runs natively on Windows (GUI exe), macOS (app
bundle) and Android (mobile crate). The user asked for a web version so
the game can run in a browser tab with no install. The port's core
(`gmrt` simulation/VM + `gmgfx` CPU rasteriser + `mkboot` boot/data) is
already platform-agnostic in logic — proven by the mobile shell driving
the same core through host/audio traits. The web version is therefore a
**third thin shell** around the same core, not a rewrite.

## Goals

1. Compile the existing core (`gmdata`, `gmvm`, `gmsnd`, `gmrt`, `gmgfx`,
   `mkdata`/`mkboot` as needed) to `wasm32-unknown-unknown` and run the
   unmodified game logic in a browser.
2. **Byte-identical drawing:** reuse the CPU rasteriser unchanged; present
   its final pixel buffer to a `<canvas>` (one texture upload / `putImageData`-equivalent).
   No shader blending, no wgpu present path, so the fingerprints/`gpu_parity`
   contract is preserved by construction.
3. Fixed **30 Hz simulation** with a `requestAnimationFrame` accumulator
   and a catch-up cap (tab-background stalls must not spiral).
4. Single-threaded wasm for the MVP: no `SharedArrayBuffer`/COOP-COEP
   requirement. All rayon/≥1M-pixel parallel paths must compile to their
   serial equivalents on wasm (gates already route there when threads are
   unavailable — verify, don't assume).
5. Asset delivery without a filesystem: fetch the extracted `gamedata/`
   tree (2,311 files / 44,991,146 B) as one packed archive, feed it to an
   in-memory blob store, so `mkboot`'s synchronous reads work unchanged.
6. WebAudio backend behind the existing `gmrt::audio::Backend` trait:
   SFX decoded to buffers; music streamed (blob URL via `HTMLMediaElement`
   or short-track buffers) rather than whole-track PCM. Boot waits for a
   user gesture before starting audio (browser autoplay policy).
7. Saves in IndexedDB (opaque blob) with localStorage fallback; export/import optional later.
8. Keyboard + mouse input mapped through the existing key table
   (`crates/monkeystory/src/keys.rs` equivalents) and the retained-mouse
   logic from the 2026-12-11 desktop fixes (outside-canvas reuses last
   inside position; platform cursor hidden inside the canvas because the
   game draws its own, object 125).
9. First-picture compose on room change (bug 5): no gray flash — the
   canvas resizes in place and the destination picture is composed before
   present, exactly like the desktop/mobile shells.

## Non-goals

- Touch controls / phone layout (later phase; desktop browser first).
- Wasm threads (`SharedArrayBuffer`) — only if measurement on real
  hardware demands it (see `docs/optimization-rejected.md` gate rules).
- wgpu/WebGPU present path for the game (the parity harness may stay
  desktop-only; hardware blending is refuted for parity in the ledger).
- Server-side streaming, TypeScript rewrite, Emscripten port of anything.
- Public hosting decisions (itch.io etc.) and the legal posture of
  bundling extracted game assets — local/self-hosted deployment is the
  MVP; a "bring your own data" mode (player supplies the exe/tree, parsed
  client-side) is the documented fallback if public hosting is wanted.

## Anti-goals (what would make this a failure even if it "works")

- Any change to simulation or drawing bytes vs the native builds.
- Any tweak to the shared core that breaks the native Windows/Mac/Android
  builds or the `gpu_parity`/fingerprint gates.
- Blocking the main thread on the full asset download+inflate with no
  loading progress indication.
- Audio that starts before a user gesture (autoplay rejection/console errors).

## Constraints (project-wide, from AGENTS.md and the ledger)

- Strict 30 Hz sequential deterministic sim; parallelise only pure/disjoint work.
- Every drawing change byte-identical (fingerprints + `tests/gpu_parity.rs`).
- Lossless only for extraction/storage; transparent-pixel RGB zeroing rejected.
- No LTO/PGO/jemalloc/A1/A5/etc. drive-bys bundled into this work.
- Ledger rule: update `docs/optimization-rejected.md` in the same change
  for any optimisation outcome touched here (e.g. serial-wasm performance
  observations, thread deferral evidence).
- Fixture suites needing `MONKEYSTORY_EXE` stay BLOCKED-labelled when absent.
- Never commit/push unless explicitly asked (standing user instruction).

## Architecture

```
web/                         (new, static host assets)
  index.html                 canvas, loading bar, favicon = original 32x32 icon
  monkeystory-web.wasm       (built)
  gamedata.pack              (built: single archive of ./gamedata, see §Assets)
crates/monkeystory-web/      (new crate, cdylib for wasm32)
  src/lib.rs                 wasm-bindgen entry: init(pack bytes, callbacks)
    App { scene/scene state mirroring monkeystory-mobile::Scene lifecycle }
    present: FrameRenderer canvas -> JS ImageData / WebGL texture upload
    loop: rAF timestamp -> accumulator -> step 30Hz sim -> present
    input: keyboard/mouse listeners -> gmrt::frame::Input (keys table, retained mouse)
  src/audio.rs               WebAudio Backend impl (SFX buffers, music element)
  src/assets.rs              in-memory blob store implementing the read seam mkboot needs
  src/save.rs                IndexedDB/localStorage save blob get/set
```

### Core seams that already exist (reuse, don't reinvent)

- `gmrt::frame::draw` / `frame_with_background` — mobile shell composes
  the first picture with these in `enter_with`; web mirrors it.
- `gmrt::audio::Backend` trait — mobile implements it with AAudio; web
  implements it with WebAudio.
- `mkboot::Game` construction from a resource tree — the seam to satisfy
  on wasm is *reading*; provide an in-memory filesystem behind whatever
  read functions the tree boot path uses (index.bin + records.bin + blobs).
- `Texture::resolved_storage()` — lazy `PixelStorage::Lazy` resolution is
  `OnceLock`-based and thread-safe; on wasm it resolves synchronously on
  first draw. The desktop portal-AOT background-thread warm-up has no wasm
  analogue in the MVP (single thread); the first-picture compose still
  prevents the flash because decode happens before present, off-screen.

### Present path

The renderer's canvas is a CPU pixel buffer. Copy it into a JS
`Uint8ClampedArray` (BGRA→RGBA swizzle identical to the desktop
`present_buffer`) and `putImageData` to a 2D canvas sized to the surface,
scaled by CSS with `image-rendering: pixelated`. This is deliberately the
dumbest correct option: no WebGL context, no GPU rounding, works
everywhere including old Safari. WebGL single-quad upload is the documented
upgrade only if profiling shows `putImageData` dominating — at 640×480–1300×550
× 30 fps the upload is ~35–90 MB/s of copies, not a bottleneck by the
project's own measurements.

### Assets (§Assets)

Build step (`web/build-pack` script or example) packs `./gamedata` into a
single archive with a tiny header index (name → offset/length), optionally
zlib-compressed as a whole. The page fetches it with progress, hands the
`ArrayBuffer` to wasm, and `assets.rs` serves slices by path. Whole-archive
fetch is chosen over per-room chunking for the MVP because `mkboot` reads
synchronously; per-room lazy fetch would require async plumbing through
texture resolution — deferred until the 45 MB upfront cost is actually
felt. IndexedDB caching of the fetched bytes (so repeat visits skip the
download) is a polish item in the plan if time permits.

### Saves

The native shells persist `gmrt::save::Save` blobs. On web: store the
serialised save bytes in IndexedDB under a fixed key; load on boot if
present. Export/import (download/upload the blob as a file) is a small
JS-side addition if included in the plan.

## Phases (each independently verifiable)

1. **Spike:** `cargo check --target wasm32-unknown-unknown` for the core
   crates; fix only cfg/toolchain blockers (e.g. wgpu/rayon/minifb-free
   builds) without changing native behaviour. Deliverable: core compiles to wasm.
2. **Headless frame:** a wasm-exported (or native-test) path that builds a
   `Game` from an in-memory tree and steps one frame, producing the same
   fingerprint as native for the title room. Deliverable: parity evidence.
3. **Browser shell:** canvas present, rAF loop, input, audio backend,
   saves, loading UI, build script producing `web/`. Deliverable: playable
   locally via any static file server.
4. **Polish (only if spike/MVP measurements demand):** IndexedDB asset +
   save caching, WebGL present, touch controls, wasm threads behind
   cross-origin headers.

## Open items (require a real browser/hardware — labelling, not blockers)

- Actual frame rate of the serial wasm rasteriser in browsers at
  1300×550 (VM has no browser; Chrome absent on the build VM).
- Safari/iOS audio-unlock and memory behaviour.
- Whether 45 MB upfront fetch is acceptable vs. chunked loading (user/server dependent).
- `SharedArrayBuffer` availability where hosted (decides phase 4 threading).

## Out of scope for the builder to decide silently

- Public hosting / asset redistribution posture (see Non-goals).
- Touch UI design.
- Any core-simulation or rasteriser change (byte-identical constraint).
