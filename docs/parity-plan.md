# MonkeyStory Rust Port — Parity Plan

## Why the port is not 1:1 yet

Two verified defects, both in the frame assembly order the test harness never
exercised end to end:

1. `Scene::enter` and the frame loop call the renderer in an order that lets
   `room()` (which fills the canvas with the room colour) run *after* the
   background layers have been blitted. The original runner clears first,
   draws the room colour, then layers. The port's `room()` re-fills, so the
   title screen and any room without tiles renders grey over the layers.
2. The renderer seam (`FrameRenderer`) is only exercised through the binary;
   there is no test that pins the layer order against the room data.

## The plan, one step at a time

Each step is independently verifiable; none depends on unfinished work.

| # | Step | Verified by |
|---|------|-------------|
| 1 | Fix `FrameRenderer::room` to clear first, blit layers second — matching the runner's order | PNG capture of the title screen shows `background5` under the instances |
| 2 | Pin the draw-order contract with a test that reads the room's layer list and asserts blit order | `cargo test -p gmgfx` |
| 3 | Wire `wgpu_renderer` into the same seam so the GPU path is tested, not trusted | same as 2 |
| 4 | Re-run the room sweep; every room must render with no grey fill | `--sweep=30` clean |

## Gates

A step is done when its verification command passes *and* the room sweep
reports no new failures. Nothing is done because it compiles.
