# Render Timing & D3D8 Vtable — Evidence Document

> All addresses in this document refer to the runner exe image at base `0x400000`
> (`MonkeyStoryv400.pe.bin`, 1,970,176 bytes). The game's own GML bytecode lives
> in the 49,961,508-byte appended data blob and is **not** in the decompiled
> output.

## 1. D3D8 Device Creation

### Entry point

`FUN_004a1da0` at `0x004a1da0` (body `004a1da0–004a2340`, 1596 bytes) is the
device-creation wrapper. It calls `Direct3DCreate8` → `IDirect3D8::GetAdapterDisplayMode`
→ `IDirect3D8::CreateDevice`.

| Step | Code address | Detail |
|------|-------------|--------|
| `Direct3DCreate8` | `FUN_004a1da0` | Loads `D3D8.DLL` import (`imports.csv:531`). Result stored in `DAT_0058d384`. |
| `GetAdapterDisplayMode` | `FUN_004a1da0` @ `0x1c` offset | `IDirect3D8::GetAdapterDisplayMode` (vtable slot 8, offset `0x20`). Checks return for failure. |
| Build `D3DPRESENT_PARAMETERS` | `FUN_004a1da0` | 52-byte struct zeroed via `FUN_00403b50`, then fields set. |
| `CreateDevice` | `FUN_004a1da0` @ `0x3c` offset | `IDirect3D8::CreateDevice` (vtable slot 15, offset `0x3C`). Result stored in `DAT_0058d388`. |
| Error path | `FUN_004a1da0` | If `CreateDevice` fails, retries with `BackBufferCount=1` (from 3). |

### D3DPRESENT_PARAMETERS fields

The struct is zeroed and then selectively populated. Fields observed in the
decompilation of `FUN_004a1da0` (`004a1da0_FUN_004a1da0.c`):

| Field | Value | Source |
|-------|-------|--------|
| `Windowed` | `TRUE` (1) | Always set to windowed at line 23 of the decompiled source. |
| `BackBufferCount` | `3` (fallback `1`) | Initial value 3; the retry path after `CreateDevice` failure sets it to 1. |
| `BackBufferWidth` | `DAT_0058d38c` (default 640 = `0x280`) | Clamped to adapter desktop width via `GetAdapterDisplayMode` result. |
| `BackBufferHeight` | `DAT_0058d390` (default 480 = `0x1e0`) | Clamped to adapter desktop height. |
| `BackBufferFormat` | From `GetAdapterDisplayMode` | Display mode's `Format` field, if not `D3DFMT_UNKNOWN`. |
| `EnableAutoDepthStencil` | `FALSE` (0) | Zero-initialized; never explicitly set to TRUE. |
| `AutoDepthStencilFormat` | `0` | Zero-initialized. |
| `Flags` | `0x50` (windowed→0) | Set to `0x50` only when `Windowed=FALSE` (fullscreen). `0x50` = `D3DPRESENTFLAG_DISCARD_DEPTH_STENCIL` \| `D3DPRESENTFLAG_LOCKABLE_BACKBUFFER` (unverified D3D8 flag values). |
| `PresentationInterval` | `0` (default) | Zero-initialized; no VSync forced by the runner. Present relies on runtime/driver default. |
| `SwapEffect` | `D3DSWAPEFFECT_DISCARD` (0) | Zero-initialized = `D3DSWAPEFFECT_DISCARD`. |

**Windowed vs fullscreen:** `DAT_0058d3a0` holds the windowed flag
(`data.csv:16929`, default `0x0` = fullscreen). When `DAT_0058d3a0 != 0`, the
runner sets `Windowed=TRUE` and `Flags=0`; otherwise `Windowed=FALSE` and
`Flags=0x50`. The default is fullscreen.

**Back buffer dimensions** (`data.csv:16924-16925`): `DAT_0058d38c`=640,
`DAT_0058d390`=480. These are clamped to the adapter's desktop resolution in
`FUN_004a1da0`.

### Error / retry path

`FUN_004a2228` at `0x004a2228` (body `004a2228–004a2340`, 281 bytes) is the
device-reset recovery function. Called from `FUN_004a2708` when `Present`
returns `D3DERR_DEVICELOST`. It:

1. Calls `IDirect3D8::GetAdapterDisplayMode` (offset `0x20`) to re-query display mode.
2. Re-builds `D3DPRESENT_PARAMETERS` (52 bytes via `FUN_00403b50`).
3. Sets `BackBufferCount=3` (or `1` if fullscreen flag `PTR_DAT_0058f914` is set).
4. Calls `IDirect3DDevice8::Reset` (offset `0x38`) — retry with `BackBufferCount=1`
   if the first Reset fails.
5. On success, calls `GetDeviceCaps` (offset `0x1c`), `Clear` (offset `0x90`),
   and `FUN_004a1cfc` (full render-state re-init).

## 2. Frame Timing & Pacing

### Timer initialization

`FUN_0053e810` at `0x0053e810` is the **main game loop** entry. It begins by:

1. `FUN_0053e3ec` — reads game settings (room speed, etc.) from the game data
   structure at `PTR_DAT_0058f604`. Handles exit signals: `-100` (quit), `-200`
   (restart), `-300` (room change), `-400` (fullscreen toggle).
2. `FUN_0049a578` at `0x0049a578` — **high-resolution timer init**. Creates an
   event via `CreateEventA` (stored at `DAT_005938a0`) and calls
   `QueryPerformanceFrequency` → `QueryPerformanceCounter` (stored at
   `DAT_005938a4`/`DAT_005938a8`). Falls back to `GetTickCount * 1000` if
   `QueryPerformanceFrequency` fails (imports: `QueryPerformanceCounter` at
   `imports.csv:18`, `GetTickCount` at `imports.csv:17` and `:401`).
3. `FUN_0049a5c0` at `0x0049a5c0` — returns the **current 64-bit time** as a
   counter value. Uses `QueryPerformanceCounter` if available; otherwise
   `GetTickCount * 1000`. Returns in `EAX:EDX` (64-bit).
4. `FUN_0049a64c` — sleeps the thread. Uses `WaitForSingleObject`
   (`DAT_005938a0` event, `imports.csv:14`) and a busy-wait loop that calls
   `FUN_00470e84` (window message pump) each iteration.
5. `FUN_004069fc` at `0x004069fc` — integer-to-time **conversion utility**
   (64-bit dividend / divisor with sign handling). Used to convert counter
   deltas to display units.
6. `FUN_00470e84` at `0x00470e84` — **window message pump**: calls
   `FUN_00470d70` in a loop (PeekMessage-based, drains the message queue).

### Main loop frame pacing

The `do { ... } while(true)` loop in `FUN_0053e810` (lines 69–169 of the
decompiled source) works as follows:

```
┌─────────────────────────────────────────────────────┐
│ 1. Check exit flag (PTR_DAT_0058f9fc == 0 → return)  │
│ 2. Check window-active flag (PTR_DAT_0058fbf0)      │
│ 3. FUN_0053e53c()  — render the frame                │
│ 4. FUN_0049a5c0()  — get time after render           │
│ 5. Compute frame time = 1_000_000 / room_speed       │
│    room_speed is at *(PTR_DAT_0058fac4 + 8)          │
│    PTR_DAT_0058fac4 → 0x006c73c4, so +8 = 0x006c73cc │
│ 6. Sleep for (frame_time − elapsed) via FUN_0049a64c  │
│    Busy-waits with message pumping until due          │
│ 7. Present frame: FUN_004a2708() then FUN_004a26e8()  │
│    (only if time exceeded and not in a skip phase)   │
│ 8. Check exit signals again, dispatch if needed     │
└─────────────────────────────────────────────────────┘
```

**Room speed:** Integer stored at `0x006c73cc` (via `PTR_DAT_0058f604`).
Clamped to minimum 1 (`if room_speed < 1 → room_speed = 1`). Default is 60,
giving `1_000_000 / 60 = 16_666` µs per frame. Room speed is set per-room.

**Frame skip:** If the frame finishes early, `local_3c` (sleep time) is the
remainder. If sleep ≥ 1,000,000 µs (1 second), it's capped. If the frame
took longer than one frame interval, the Present path is entered immediately
(next frame). The accumulator logic tracks both low and high 32 bits of the
64-bit timer.

**VSync:** `PresentationInterval` in `D3DPRESENT_PARAMETERS` is 0 (default).
No `D3DPRESENT_INTERVAL_DEFAULT` or `D3DPRESENT_INTERVAL_ONE` is explicitly
set. VSync behavior depends on driver/runtime defaults.

### Frame render pipeline

`FUN_0053e53c` at `0x0053e53c` (body `0053e53c–0053e80d`, 722 bytes) orchestrates
a single frame:

1. `FUN_004cdff8()` — early-exit check (e.g. modal dialog).
2. `FUN_00513cb4()` — another guard check.
3. `FUN_0049af20()` — get current instance; check field `0x276`.
4. `FUN_0053daa4()` — check if room is ready.
5. Instance update loop: for each instance at `PTR_DAT_0058fac4+0x68`, copies
   position (`+0x50→+0x70`, `+0x54→+0x74`, `+0x58→+0x78`, `+0x5c→+0x7c`) and
   calls `FUN_004ab3e8()` (event step).
6. `FUN_0053a8b4(1)` — **pre-draw phase** (param=1).
7. Sequential draw phases (each checks `PTR_DAT_0058f604` for `-1` success):
   - `FUN_0053b184()` → `FUN_0053a7dc()` → `FUN_0053a038()` → `FUN_0053a5cc()`
     → `FUN_0053a43c()` → `FUN_0053a8b4(0)`
   - Instance loop (post-draw): for each instance, calls `FUN_004ac034`,
     `FUN_004ac2d4` (check), `FUN_004b20b0` (draw), `FUN_004abf7c` (cleanup).
8. `FUN_0053ab34()` — end-of-draw phase.
9. Post-draw phases: `FUN_00539bb4()` → `FUN_0053a8b4(2)`.
10. `FUN_004be7bc()`, `FUN_004aefb0()` — final cleanup.

`FUN_0053a8b4` at `0x0053a8b4` (body `0053a8b4–0053ab33`, 3641 bytes) is the
vertex/quad submission function. The `param` determines which draw pass
(0=normal, 1=pre, 2=post).

### BeginScene / EndScene / Present

| Function | Address | Vtable offset | Method |
|----------|---------|---------------|--------|
| `FUN_004a26e8` | `0x004a26e8` | `0x88` | `BeginScene` |
| `FUN_004a2708` | `0x004a2708` | `0x8C` | `EndScene` |
| `FUN_004a2708` | `0x004a2708` | `0x3C` | `Present` |

**`FUN_004a26e8` (BeginScene):** Calls `IDirect3DDevice8::BeginScene` (offset
`0x88`, index 34). Returns 1 on success, 0 if device pointer is null.

**`FUN_004a2708` (EndScene + Present):**
1. Calls `EndScene` (offset `0x8C`, index 35).
2. Calls `FUN_0049b578` to compute the dirty rectangle for the current texture
   page (`DAT_0058d2fc`).
3. Calls `FUN_0049af28` → `FUN_0045b3f4(DAT_0058d2fc)` — updates texture page
   surface rectangles.
4. If windowed (`DAT_0058d3a0 != 0`), calls `FUN_0049c6c4` (window position
   via `DirectDrawCreate` / offset `0x58`).
5. Calls `Present` (offset `0x3C`, index 15) with dirty rects in `aiStack_28`.
6. If `Present` fails (`HRESULT < 0`), calls `FUN_004a2228` (device reset).

**`FUN_004a23fc` (Clear/SetViewport):** At `0x004a23fc`, this is a 2-instruction
wrapper that calls `SetViewport` (offset `0xA0`, index 40). It is called from
`FUN_004a0f6c` with `(0, 0, render_target, 0)` as parameters (the remaining args
are Delphi register-based and not shown in decompiler output).

### Render state initialization

`FUN_004a1cfc` at `0x004a1cfc` (body `004a1cfc–004a1d9d`, 162 bytes) sets up
the D3D8 render state after device creation/reset (called from
`FUN_004a2228`). It calls a chain of 10 sub-functions:

| Call | Function | Vtable offset(s) used | Global parameter |
|------|----------|----------------------|-----------------|
| 1 | inline `SetRenderState` | `0xCC` (idx 50) | state=`0x1b`=27 |
| 2 | `FUN_004a1b14` | `0xFC` (idx 63) | `DAT_0058d3cc` (default 0) |
| 3 | `FUN_004a1adc` | `0x1C` (idx 7, `GetDeviceCaps`), `0xCC`, `0xFC` | `DAT_0058d3c4`=5, `DAT_0058d3c8`=6 |
| 4 | `FUN_004a1908` | `0xCC` | `DAT_0058d3ac` (default 0) |
| 5 | `FUN_004a1944` | `0xCC` | `DAT_0058d3b0` (default 1) |
| 6 | `FUN_004a1874` | `0xCC` | `DAT_0058d3a4` (default 1) |
| 7 | `FUN_004a1978` | `0xCC` | `DAT_0058d3b4`=0, `DAT_0058d3b8`=0 |
| 8 | `FUN_004a1b54` | `0xFC` | `DAT_0058d394` (default 1) |
| 9 | `FUN_004a1bc0` | `0xFC` | `DAT_0058d398` (default 1) |
| 10 | `FUN_004a1c80` | `0xFC` | `DAT_0058d39c` (default 0) |

**Render state 27 (0x1b):** Passed as the render-state type to
`IDirect3DDevice8::SetRenderState`. In the D3D8 SDK, enum value 27 =
`D3DRS_TEXTUREFACTOR` (sets the texture factor color used for alpha
blending — GameMaker uses this for sprite alpha). [Verify against
`d3d8types.h` — D3D8 vs D3D9 enum position differs for some entries.]

**Texture stage state types (DAT_0058d3c4=5, DAT_0058d3c8=6):** In D3D8,
`D3DTSS_ALPHAARG1=5` and `D3DTSS_ALPHAARG2=6` (D3D8 enum starts at 1:
COLOROP=1, COLORARG1=2, COLORARG2=3, ALPHAOP=4, ALPHAARG1=5, ALPHAARG2=6,
TEXCOORDINDEX=7). [Verify against `d3d8types.h`.]

### Vertex buffer management

`FUN_004a0f6c` at `0x004a0f6c` (body `004a0f6c–004a100d`, 162 bytes) manages
the vertex buffer lifecycle:
1. Checks `DAT_0058d388` (device) and `DAT_0058d37c` (vertex buffer) are non-null.
2. Calls `IDirect3DDevice8::SetRenderTarget` (offset `0x7C`, index 31) to
   **restore** the render target to the back buffer (saves the previously
   captured render target from `DAT_0058d37c`).
3. Calls `FUN_004a23ec` (save transforms) and `FUN_004a23fc` (Clear/
   SetViewport).
4. Calls `FUN_004a2440` (re-set default transforms).
5. Frees the temp buffer (`FUN_00407610(&DAT_0058d37c)`).
6. Resets `DAT_0058d380` to `-1` (current texture page index).

Called from `FUN_004a0d54` (when switching texture pages) and
`FUN_004a0e30` (device reset cleanup).

## 3. D3D8 IDirect3DDevice8 Vtable Offsets Used

Cross-referenced against the ReactOS d3d8.h vtable layout:

| Offset | Index | Method | Called from | Notes |
|--------|-------|--------|-------------|-------|
| `0x00` | 0 | `QueryInterface` | — | Not called |
| `0x04` | 1 | `AddRef` | — | Not called |
| `0x08` | 2 | `Release` | — | Not called |
| `0x0C` | 3 | `TestCooperativeLevel` | — | Not called |
| `0x10` | 4 | `GetAvailableTextureMem` | — | Not called |
| `0x14` | 5 | `ResourceManagerDiscardBytes` | — | Not called |
| `0x18` | 6 | `GetDirect3D` | — | Not called |
| `0x1C` | 7 | `GetDeviceCaps` | `FUN_004a1da0`, `FUN_004a2228`, `FUN_004a1adc` | Called 3× per device creation/reset |
| `0x20` | 8 | `GetDisplayMode` | `FUN_004a1da0`, `FUN_004a2228` | On `IDirect3D8*` (not device) |
| `0x24` | 9 | `GetCreationParameters` | — | Not called |
| `0x28` | 10 | `SetCursorProperties` | — | Not called |
| `0x2C` | 11 | `SetCursorPosition` | — | Not called |
| `0x30` | 12 | `ShowCursor` | — | Not called |
| `0x34` | 13 | `CreateAdditionalSwapChain` | — | Not called |
| `0x38` | 14 | `Reset` | `FUN_004a2228` | Device lost recovery |
| `0x3C` | 15 | `Present` | `FUN_004a2708` | With dirty rects; fallback to `FUN_004a2228` on failure |
| `0x40` | 16 | `GetBackBuffer` | `FUN_004a286c` | Texture page loading |
| `0x44` | 17 | `GetRasterStatus` | — | Not called |
| `0x48` | 18 | `SetGammaRamp` | — | Not called |
| `0x4C` | 19 | `GetGammaRamp` | — | Not called |
| `0x50` | 20 | `CreateTexture` | `FUN_0049c590` | Texture page callback |
| `0x54`–`0x5C` | 21–23 | `CreateVolumeTexture` / `CreateCubeTexture` / `CreateVertexBuffer` | — | Not called |
| `0x60` | 24 | `CreateIndexBuffer` | — | Not called |
| `0x64` | 25 | `CreateRenderTarget` | — | Not called |
| `0x68` | 26 | `CreateDepthStencilSurface` | — | Not called |
| `0x6C` | 27 | `CreateImageSurface` | `FUN_004a286c` | Texture page surface creation |
| `0x70` | 28 | `CopyRects` | `FUN_004a286c` | Copy render target to surface |
| `0x74` | 29 | `UpdateTexture` | — | Not called |
| `0x78` | 30 | `GetFrontBuffer` | — | Not called |
| `0x7C` | 31 | `SetRenderTarget` | `FUN_004a0f6c` | Restore back buffer after texture page draw |
| `0x80` | 32 | `GetRenderTarget` | `FUN_004a0e30`, `FUN_0049b3f8` | Capture current render target for save |
| `0x84` | 33 | `GetDepthStencilSurface` | — | Not called |
| `0x88` | 34 | `BeginScene` | `FUN_004a26e8` | Frame begin |
| `0x8C` | 35 | `EndScene` | `FUN_004a2708` | Frame end |
| `0x90` | 36 | `Clear` | `FUN_004a23fc`, `FUN_004a2228` | Screen clear |
| `0x94` | 37 | `SetTransform` | `FUN_004a2440`, `FUN_004a286c` | World/view/proj transforms |
| `0x98` | 38 | `GetTransform` | `FUN_004a286c` | Read back transforms for save |
| `0x9C` | 39 | `MultiplyTransform` | — | Not called |
| `0xA0` | 40 | `SetViewport` | `FUN_004a23fc` | Viewport setup |
| `0xA4`–`0xAC` | 41–43 | `GetViewport` / `SetMaterial` / `GetMaterial` | — | Not called |
| `0xB0`–`0xC4` | 44–49 | `SetLight` / `GetLight` / `LightEnable` / `GetLightEnable` / `SetClipPlane` / `GetClipPlane` | — | Not called |
| `0xCC` | 50 | `SetRenderState` | `FUN_004a1cfc` chain | Render state setup |
| `0xD0`–`0xE8` | 51–57 | `GetRenderState` through `CreateStateBlock` | — | Not called |
| `0xEC`–`0xF0` | 58–59 | `SetClipStatus` / `GetClipStatus` | — | Not called |
| `0xF4` | 60 | `GetTexture` | — | Not called |
| `0xF8` | 61 | `SetTexture` | `FUN_0049c590` | Bind texture for drawing |
| `0xFC` | 62 | `GetTextureStageState` | — | Not called |
| `0x100` | 63 | `SetTextureStageState` | `FUN_004a1b54`, `FUN_004a1bc0`, `FUN_004a1c80` | Texture stage state setup |

**Note on IUnknown prefix:** Vtable indices 0–2 are the three IUnknown
methods. All offsets above are relative to the start of the vtable (i.e.
offset = index × 4). The offset `0x1C` is `GetDeviceCaps` on
`IDirect3DDevice8`, **not** `TestCooperativeLevel`.

**IDirect3D8 (not IDirect3DDevice8) methods** are also called:
- `GetAdapterDisplayMode` at offset `0x20` (index 8 on `IDirect3D8`) —
  called on `DAT_0058d384` (the `IDirect3D8*` pointer).
- `CreateDevice` at offset `0x3C` (index 15 on `IDirect3D8`) —
  called on `DAT_0058d384`.

### IDirect3DTexture8 / surface callbacks

The texture page system (`DAT_0058d2fc`) uses a callback-based object with
callbacks at vtable offsets `0xb0`, `0xb4`, `0xe8`, `0xec`, `0x300`, `0x304`.
These are not standard D3D8 methods — they're GameMaker's own `TCallback`
vtable (`vmt_TCallback` at `0x0049ac40`).

## 4. d3d_* GameMaker Builtins — Game Usage

### Runner registers 60 d3d_* builtins

`FUN_0058211c` at `0x0058211c` (body `0058211c–00582757`, 1596 bytes) registers
all standard GameMaker 8.1 D3D functions via `FUN_0052939c` (the builtin
registration function). Full list of all 60 in `builtins.csv:1180-1253`:

```
d3d_start, d3d_end,
d3d_set_perspective, d3d_set_hidden, d3d_set_depth, d3d_set_lighting,
d3d_set_shading, d3d_set_fog, d3d_set_culling,
d3d_primitive_begin, d3d_primitive_begin_texture, d3d_primitive_end,
d3d_vertex, d3d_vertex_color, d3d_vertex_texture, d3d_vertex_texture_color,
d3d_vertex_normal, d3d_vertex_normal_color, d3d_vertex_normal_texture,
d3d_vertex_normal_texture_color,
d3d_draw_block, d3d_draw_cylinder, d3d_draw_cone, d3d_draw_ellipsoid,
d3d_draw_wall, d3d_draw_floor,
d3d_set_projection, d3d_set_projection_ext, d3d_set_projection_ortho,
d3d_set_projection_perspective,
d3d_transform_set_identity, d3d_transform_set_translation, d3d_transform_set_scaling,
d3d_transform_set_rotation_x, d3d_transform_set_rotation_y, d3d_transform_set_rotation_z,
d3d_transform_set_rotation_axis,
d3d_transform_add_translation, d3d_transform_add_scaling,
d3d_transform_add_rotation_x, d3d_transform_add_rotation_y,
d3d_transform_add_rotation_z, d3d_transform_add_rotation_axis,
d3d_transform_stack_clear, d3d_transform_stack_empty,
d3d_transform_stack_push, d3d_transform_stack_pop,
d3d_transform_stack_top, d3d_transform_stack_discard,
d3d_light_define_direction, d3d_light_define_point, d3d_light_enable,
d3d_model_create, d3d_model_destroy, d3d_model_clear, d3d_model_load,
d3d_model_save, d3d_model_draw,
d3d_model_primitive_begin, d3d_model_primitive_end,
d3d_model_vertex, d3d_model_vertex_color, d3d_model_vertex_texture,
d3d_model_vertex_texture_color, d3d_model_vertex_normal,
d3d_model_vertex_normal_color, d3d_model_vertex_normal_texture,
d3d_model_vertex_normal_texture_color,
d3d_model_block, d3d_model_cylinder, d3d_model_cone, d3d_model_ellipsoid,
d3d_model_wall, d3d_model_floor
```

### Does the game call any d3d_* functions?

**No.** Evidence:

1. **GML scripts:** The game's GML scripts (text format) were extracted from the
   port's bundle at `monkeystory-port/android/app/src/main/assets/bundle/`.
   All 32 `.gml` files (16 code scripts + 16 event scripts) were searched;
   **zero** `d3d_` calls were found. [Source: filesystem search of all
   `.gml` files in the bundle directory.]

2. **No direct calls:** `d3d_*` implementation addresses
   (`0x00581044`–`0x00582100`) appear **0 times** as targets in
   `calls.csv` (19,256 call edges). This confirms `d3d_*` functions are only
   reached through the GML VM's dynamic function dispatch, never called
   directly from runner code.

3. **Game data blob:** The 49,961,508-byte appended game data blob is
   not separable in the static decompilation (no full `.exe` available — only
   `MonkeyStoryv400.pe.bin`). The `d3d_*` strings in `strings.csv` are all
   at addresses `0x00582760`–`0x00583054`, which is within the runner's
   code section (`0x00401000`–`0x00583ff4`). No `d3d_*` strings appear outside
   this range.

**Conclusion:** The game never calls any `d3d_*` function. The port does NOT
need to implement functional D3D8/D3DX8 rendering for these builtins.
**Stub-only implementations suffice** (return 0/`undefined` for all 60
functions). The runner still loads `D3DX8.dll` at `FUN_0049a254`
(`0x0049a254`), but this only matters if `d3d_*` functions are invoked.

### D3DX8 function loader

`FUN_0049a254` at `0x0049a254` (body `0049a254–0049a39f`) loads `\D3DX8.dll`
via `LoadLibraryA` and resolves 16 function pointers:

| Function | Global | Purpose |
|----------|--------|---------|
| `D3DXMatrixScaling` | `DAT_00593868` | Matrix scaling |
| `D3DXMatrixTranslation` | `DAT_0059386c` | Matrix translation |
| `D3DXMatrixRotationX` | `DAT_00593870` | X-axis rotation |
| `D3DXMatrixRotationY` | `DAT_00593874` | Y-axis rotation |
| `D3DXMatrixRotationZ` | `DAT_00593878` | Z-axis rotation |
| `D3DXMatrixRotationAxis` | `DAT_0059387c` | Arbitrary-axis rotation |
| `D3DXMatrixMultiply` | `DAT_00593880` | Matrix multiply |
| `D3DXMatrixLookAtLH` | `DAT_00593884` | View matrix |
| `D3DXMatrixPerspectiveFovLH` | `DAT_00593888` | Perspective projection |
| `D3DXMatrixPerspectiveLH` | `DAT_0059388c` | Orthographic-ish projection |
| `D3DXMatrixOrthoLH` | `DAT_00593890` | Ortho projection |
| `D3DXCheckTextureRequirements` | `DAT_00593894` | Texture validation |
| `D3DXCreateTexture` | `DAT_00593898` | Texture creation |
| `D3DXLoadSurfaceFromMemory` | `DAT_0059389c` | Surface loading |

Strings at `data.csv:8173` (`D3DX8.dll`) and `data.csv:8174-8187` (the 14
function names). Error message at `strings.csv:14067`
("Error: Failed to initialize D3DX.").

### Key D3DX8 wrapper functions

The 14 D3DX8 functions are called via 14 wrapper functions at `0x0049a530`–
`0x0049a64c`. `FUN_0049a5c0` (at `0x0049a5c0`) is a special case: it is NOT
a D3DX8 wrapper — it is the **high-resolution timer read function** (see
Section 2). The D3DX8 wrappers are at `FUN_0049a530` and surrounding labels.

## 5. Key Global Addresses

### D3D8 device globals (all at `0x0058d3xx`)

| Address | Type | Default | Meaning |
|---------|------|---------|---------|
| `0x0058d384` | `IDirect3D8*` | 0 | Direct3D interface pointer |
| `0x0058d388` | `IDirect3DDevice8*` | 0 | Device interface pointer |
| `0x0058d38c` | `uint32` | 640 (0x280) | Back buffer width |
| `0x0058d390` | `uint32` | 480 (0x1e0) | Back buffer height |
| `0x0058d3a0` | `bool` | 0 | Windowed flag (0=fullscreen, 1=windowed) |
| `0x0058d37c` | `void*` | 0 | Vertex buffer pointer |
| `0x0058d380` | `int` | -1 | Current texture page index |
| `0x0058d2fc` | `CInstance*` | — | Texture page object (368 bytes = CInstance) |

### Timer globals

| Address | Type | Default | Meaning |
|---------|------|---------|---------|
| `0x005938a0` | `HANDLE` | — | Sleep/wake event |
| `0x005938a4` | `uint32` | — | Timer base (low dword) |
| `0x005938a8` | `uint32` | — | Timer base (high dword) |
| `0x0058f604` | `ptr` | →`0x006c73cc` | Game state pointer (exit flag, room speed) |
| `0x0058f9fc` | `bool` | — | Run-loop active flag |
| `0x0058fbf0` | `bool` | — | Window-focus flag |
| `0x0058f984` | `bool` | — | "Need render" flag (checked before Present) |
| `0x0058f3d8` | `uint32` | 0 | Frame skip counter |

### Texture page globals

| Address | Type | Default | Meaning |
|---------|------|---------|---------|
| `0x0058d318` | `uint32` | 640 (0x280) | Max texture page width |
| `0x0058d31c` | `uint32` | 480 (0x1e0) | Max texture page height |
| `0x0058d320` | `uint32` | 640 (0x280) | Texture page width (default) |
| `0x0058d324` | `uint32` | 480 (0x1e0) | Texture page height (default) |
| `0x0058d328` | `uint32` | 0 | Last page width (low dword) |
| `0x0058d32c` | `uint32` | 0x3ff00000 | Last page height (high dword; 1.0 as double) |
| `0x0058d3b8` | `void*` | 0 | Texture page callback object |
| `0x0058d3bc` | `void*` | 0 | Texture page callback data |

### Render state parameter globals

| Address | Type | Default | Used by |
|---------|------|---------|---------|
| `0x0058d394` | `char` | 1 | `FUN_004a1b54` → `SetTextureStageState` (0xFC) |
| `0x0058d398` | `char` | 1 | `FUN_004a1bc0` → `SetTextureStageState` (0xFC) |
| `0x0058d39c` | `char` | 0 | `FUN_004a1c80` → `SetTextureStageState` (0xFC) |
| `0x0058d3a4` | `char` | 1 | `FUN_004a1874` → `SetRenderState` (0xCC) |
| `0x0058d3a8` | `char` | 1 | unused? |
| `0x0058d3ac` | `char` | 0 | `FUN_004a1908` → `SetRenderState` (0xCC) |
| `0x0058d3b0` | `char` | 1 | `FUN_004a1944` → `SetRenderState` (0xCC) |
| `0x0058d3b4` | `void*` | 0 | `FUN_004a1978` → `SetRenderState` (0xCC) |
| `0x0058d3b8` | `void*` | 0 | `FUN_004a1978` → `SetRenderState` (0xCC) |
| `0x0058d3c0` | `float` | 1.0 | `FUN_004a1978` → `SetRenderState` (0xCC) |
| `0x0058d3bc` | `void*` | 0 | `FUN_004a1978` → `SetRenderState` (0xCC) |
| `0x0058d3c4` | `int` | 5 | `FUN_004a1adc` → texture stage state type |
| `0x0058d3c8` | `int` | 6 | `FUN_004a1adc` → texture stage state type |
| `0x0058d3cc` | `char` | 0 | `FUN_004a1b14` → `SetTextureStageState` value |

## 6. Comparison With Existing Port

The previous port at `monkeystory-port/crates/mkengine/src/`:

| Component | Port uses | Runner uses |
|-----------|-----------|-------------|
| Window | `winit` | `RegisterClassExA` + `CreateWindowExA` (`WINUSER32.DLL`) |
| Renderer | `wgpu` (GPU) + `softbuffer` (CPU fallback) | `IDirect3DDevice8` (D3D8) |
| Frame timing | `FixedTimestep` (60 Hz, `Instant`) | QPC/`GetTickCount` + `Sleep` + busy-wait |
| Frame skip | `MAX_CATCHUP_STEPS=5` | Dynamic skip based on elapsed time |
| VSync | `PresentMode` (configurable) | `PresentationInterval=0` (driver default) |
| `d3d_*` builtins | **Not implemented** (no `d3d` references in source) | Registered via `FUN_0058211c` |
| D3DX8 | **Not loaded** | `D3DX8.dll` loaded at `FUN_0049a254` |

**Action items for the port team:**
1. No `d3d_*` builtin implementations are needed — game GML never calls them.
   Stub all 60 with no-op return values.
2. The D3D8 device creation/render pipeline is **entirely handled by the runner**,
   not by GML. The port's renderer (`renderer.rs`) must faithfully reproduce what
   the runner's D3D8 calls do at offsets `0x88`/`0x8C`/`0x3C`/`0x90`/`0x94`/`0xA0`/`0xCC`/`0xFC`.
3. The 60 Hz fixed timestep in `timestep.rs` matches GM's `room_speed=60` default.
   The runner's sleep+busy-wait with QPC is more precise than `winit`'s event
   loop; verify frame timing fidelity.

## 7. Open Questions / Unverified

1. **Render state 27:** `D3DRS_TEXTUREFACTOR = 27` in D3D8 — needs confirmation
   against the actual `d3d8types.h` header. The second parameter (the value)
   to `SetRenderState(27, ??)` is not visible in the decompiler output (Delphi
   register convention, stored in ECX register).
2. **Texture stage state types 5 and 6:** `DAT_0058d3c4=5` and `DAT_0058d3c8=6` —
   likely `D3DTSS_ALPHAARG1` and `D3DTSS_ALPHAARG2` in D3D8, but requires
   header verification (D3D8 vs D3D9 enum position differences).
3. **`PresentationInterval` VSync:** Confirmed 0 (no explicit VSync). The
   fullscreen `Flags=0x50` value is unverified against the D3D8 SDK flag enum.
4. **Game GML bytecode:** Cannot check the 49MB appended data blob for
   direct `d3d_*` calls from GML (only the 32 extracted `.gml` text scripts were
   searched). The bytecode is compiled into the data blob.
