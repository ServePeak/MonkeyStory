# MonkeyStory on the web

The same Rust core (gmrt sim + gmgfx CPU canvas) compiled to WebAssembly
and presented on a `<canvas>` via `putImageData`. No WebGL, no wgpu in
the browser — the CPU rasteriser's bytes are shown unchanged.

## Build

Prerequisites:

- `rustup target add wasm32-unknown-unknown`
- wasm-bindgen CLI 0.2.129 (must match the crate in `Cargo.lock`):
  `cargo install wasm-bindgen-cli --version 0.2.129`
  (on this dev VM the source build fails to link `ring`; the prebuilt
  `wasm-bindgen-0.2.129-x86_64-unknown-linux-musl.tar.gz` from the
  wasm-bindgen GitHub release works instead)

```sh
./web/build.sh
```

This builds `crates/monkeystory-web` for wasm32, generates the JS glue
into `web/`, and packs `./gamedata` into `web/gamedata.pack` (~45 MB —
serve it as-is; the whole archive is fetched before boot).

## Run

`file://` will not work (fetch + wasm modules need http):

```sh
python3 -m http.server -d web 8000
# open http://localhost:8000/
```

## Controls

Keyboard (physical layout — WASD/arrows move, Enter/Space confirm),
mouse (click, wheel). The platform cursor is hidden inside the canvas;
the game's own draw events render the pointer. Sound starts after your
first click/keypress (browser autoplay policy).

## Saves

`game_save`/`game_load` files are held in memory inside the wasm and
mirrored to IndexedDB (`monkeystory-saves`) every few seconds and on
unload, so they survive reloads. Clearing site data resets them; the
game still boots to the title screen.

## Status

Compile-verified and headless-boot-verified (the wasm boots in Node,
steps frames and produces a picture from the real pack). A real browser
run (audio devices, IndexedDB, rAF timing under load) is **not yet
verified** — please report anything odd. Single-threaded wasm MVP:
the sim runs on the main thread; threaded builds (SharedArrayBuffer +
COOP/COEP headers) are a later step if a browser profile demands it.
See `docs/superpowers/specs/2026-12-11-web-port-design.md`.
