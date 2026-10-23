# MonkeyStory `gmgfx` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** turn the runtime's draw list into pixels — sprites at their positions, scaled and clipped, with the room's colour, backgrounds and tiles behind them — through a CPU rasterizer that produces a frame buffer a test can diff, and a `wgpu` backend for the real window later.

**Architecture:** one crate, `gmgfx`. A `Canvas` is a frame buffer with the drawing primitives the runner has (`draw_sprite`, `draw_sprite_part`, `draw_rectangle`, `draw_set_color`, blend modes). A `FrameRenderer` implements `gmrt::render::Renderer` by walking the instance list in depth order and blitting each instance's current sub-image, then pasting into a `Canvas` scene buffer. `wgpu` is a later task in the same crate and shares the draw list, so the rasterizer is the reference the GPU path must match.

**Tech Stack:** Rust 2021, `thiserror`. Depends on `gmdata` (sprite bitmaps and masks), `gmvm`, `gmrt`. `wgpu` is added only in the task that needs it.

**Spec:** `docs/superpowers/specs/2026-10-23-monkeystory-1to1-rust-port-design.md`.
**Evidence:** `decompile/notes/subsystem-render.md` (the draw pipeline and its order), `decompile/notes/subsystem-data-formats.md` (bitmap layout: `w*h*4`, one byte per mask pixel).

## Global Constraints

- The rasterizer is the reference. Anything the GPU backend does must match it pixel for pixel, and the test that says so is a frame-buffer comparison, not an eyeball.
- Sprite bitmaps are `width * height * 4` bytes as stored, drawn with the sprite's origin; masks are one byte per pixel and never drawn.
- Draw order is the runner's: sorted by depth (descending), then creation order.
- `image_index` selects the sub-image; `image_xscale`/`image_yscale` scale about the origin; a sub-image past the end wraps the way `advance_animation` wraps.
- Blending: `bm_normal` replaces with alpha, `bm_add` adds. Others are errors, not silent passes.
- No panics on empty or degenerate sprites (0×0 areas are legal in this data): they draw nothing.
- A frame is a `Canvas` of the room's size; a view offset shifts where it is blitted.

## File Structure

| File | Responsibility |
| --- | --- |
| `crates/gmgfx/src/canvas.rs` | the frame buffer and its primitives |
| `crates/gmgfx/src/texture.rs` | a sprite's sub-images as a drawable texture |
| `crates/gmgfx/src/draw.rs` | blitting with scale, origin and blend |
| `crates/gmgfx/src/renderer.rs` | `gmrt::render::Renderer` over the runtime |
| `crates/gmgfx/src/view.rs` | the eight views and their offsets |

## Task 1: Canvas and blending

**Files:** create the crate, `canvas.rs`; test `tests/canvas.rs`.

**Interfaces:** `Canvas { width: u32, height: u32, pixels: Vec<u8> }` (BGRA as the data stores it), `Canvas::new`, `set`, `get`, `fill`, `save_ppm(path)`.

- [ ] **Step 1: Write the failing tests** — a new canvas is the room's colour everywhere; `set`/`get` round-trip a pixel; filling outside the bounds is a no-op, not a panic; `save_ppm` writes a header and the pixels in order.
- [ ] **Step 2: Run** — expect a compile error. **Step 3: Implement.** **Step 4: Run.** **Step 5: Commit** — `gmgfx: the canvas`.

## Task 2: Textures

**Files:** `texture.rs`; test `tests/texture.rs`.

**Interfaces:** `Texture { width: u32, height: u32, pixels: Vec<u8> }`, `texture_from_sprite(sprite: &gmdata::sprite::Sprite, index: usize) -> Option<Texture>`.

- [ ] **Step 1: Write the failing tests** — an index past the end returns `None`; a 0×0 sub-image returns an empty texture and never panics; the texture's bytes are the bitmap's bytes, unmodified; a known sprite's first sub-image is 56×66 (Monkeyattack).
- [ ] **Step 2: Run** — expect FAIL. **Step 3: Implement.** **Step 4: Run.** **Step 5: Commit** — `gmgfx: textures`.

## Task 3: Blitting

**Files:** `draw.rs`; test `tests/draw.rs`.

- [ ] **Step 1: Write the failing tests** — a 2×2 texture drawn at (5, 5) lands exactly there; the sprite's origin shifts it; `image_xscale = 2` doubles its width; drawing partly off-canvas clips without panic; a transparent pixel (alpha 0) leaves the destination; `bm_add` adds the channels with saturation.
- [ ] **Step 2: Run** — expect FAIL. **Step 3: Implement.** **Step 4: Run.** **Step 5: Commit** — `gmgfx: blitting`.

## Task 4: The instance renderer

**Files:** `renderer.rs`; test `tests/renderer.rs`.

- [ ] **Step 1: Write the failing tests** — with a recording-free world of two instances at different depths, the renderer draws the deeper one first; an invisible instance is not drawn; `image_index` selects the sub-image; an instance with no sprite draws nothing.
- [ ] **Step 2: Run** — expect FAIL. **Step 3: Implement** `impl Renderer for FrameRenderer`. **Step 4: Run.** **Step 5: Commit** — `gmgfx: the instance renderer`.

## Task 5: A real frame

**Files:** test `tests/scene_frame.rs` (uses `gmdata`, `gmrt`, `gmgfx`).

- [ ] **Step 1: Write the failing test** — load Monkey Cage as the runtime does, build a `FrameRenderer` with the sprite textures, run one frame, and assert a stable fingerprint of the canvas (a cheap hash over the pixels) plus the count of non-background pixels. Run it twice and require equality. Write the frame to a PPM for inspection.
- [ ] **Step 2: Run** — expect FAIL. **Step 3: Implement** whatever the frame exposes. **Step 4: Run.** **Step 5: Commit** — `gmgfx: Monkey Cage renders`.

## Task 6: Backgrounds and tiles

**Files:** extend `renderer.rs`; test `tests/layers.rs`.

- [ ] **Step 1: Write the failing tests** — the room's clear colour fills the frame first; a background layer draws under the instances; a tile draws at its position with its source rectangle; a room with no layers still draws its instances.
- [ ] **Step 2: Run** — expect FAIL. **Step 3: Implement.** **Step 4: Run.** **Step 5: Commit** — `gmgfx: room layers`.

## Task 7: Fonts

**Files:** extend `canvas.rs`; test `tests/fonts.rs`.

- [ ] **Step 1: Write the failing tests** — a string drawn with `font0` places each glyph at its recorded advance; a glyph outside `first_char..last_char` draws nothing; a newline moves down by the font's line height.
- [ ] **Step 2: Run** — expect FAIL. **Step 3: Implement** from `subsystem-fonts.md` (the six tables and the atlas). **Step 4: Run.** **Step 5: Commit** — `gmgfx: fonts`.

## Task 8: The GPU backend

**Files:** `wgpu_renderer.rs`; test `tests/gpu_parity.rs` (ignored without a device).

- [ ] **Step 1: Write the failing test** — render one room's first frame through the CPU rasterizer and through `wgpu`, read the GPU frame back, and compare pixel for pixel.
- [ ] **Step 2: Run** — expect FAIL (or a skip with a printed reason, never a silent pass).
- [ ] **Step 3: Implement** the same draw list on `wgpu`.
- [ ] **Step 4: Run.** **Step 5: Commit** — `gmgfx: the GPU path, matched to the rasterizer`.

## Review Focus

- The colour channel order: the data is 32-bit but its byte order is not yet proven. Pinned in Task 5 by a fingerprint that a wrong order changes.
- Depth sorting is descending with creation order breaking ties. Pinned in Task 4.
- Clipping never panics, including negative origins and scales. Pinned in Task 3.
- The GPU must match the rasterizer, not "look right". Pinned in Task 8.
- Zero-area sprites exist in this data and must draw nothing. Pinned in Tasks 2 and 3.
