# MonkeyStory icon assets

The original game's icon, extracted from its PE resources. It is a 32x32
pixel sprite, so there is exactly one size — systems upscale it as needed.
Do not regenerate these from a screenshot: they are the game's own art.

Source: `decompile/MonkeyStoryv400.pe.bin` (the original
MonkeyStoryv400.exe), `.rsrc` section:

- RT_GROUP_ICON (type 14), id 1, at file offset 0x1e079c (20 bytes):
  one entry, 32x32, 32 bpp, image size 4264, pointing at RT_ICON id 1.
- RT_ICON (type 3), id 1, at file offset 0x1af714 (4264 bytes):
  BITMAPINFOHEADER (32x32, height doubled to 64 for XOR+AND), BGRA
  bottom-up pixels, 1-bit AND mask. XOR alpha is 0 exactly where the AND
  mask is 1 (407 transparent pixels), so the decoded PNGs keep that alpha.

Files (all the single 32x32 image, no scaled derivatives):

- `monkeystory.ico` — Windows icon: one entry, the original RT_ICON image
  verbatim. Embedded into the exe as a PE resource by
  `crates/monkeystory/build.rs` (windres).
- `MonkeyStory.icns` — macOS bundle icon (also copied to
  `packaging/MonkeyStory.icns`, the file the packaging scripts copy into
  `MonkeyStory.app/Contents/Resources/`): a full iconset (16–512px)
  built from the same 32×32 art (nearest-neighbour slots; the art
  itself is unchanged). The original single-`icp5` file rendered as
  red noise on macOS: its 407 transparent pixels carry RGB
  `(0,255,0)`, and LaunchServices' upscaling/premultiply of that
  lone slot zeroes G,B (`iconutil`'s own export of the old file is
  red noise; the embedded PNG bytes were always correct). Fix:
  transparent RGB zeroed in every slot + all sizes present, so no
  slot is ever upscaled from the 32px one. Verified by round-tripping
  the new `.icns` through `iconutil` and inspecting the pixels.
- `monkeystory-32.png` — the 32x32 PNG decoded from the RT_ICON pixels
  (kept verbatim, green-under-transparent and all; only the `.icns`
  slots zero it).
- `../../android/res/mipmap-mdpi/ic_launcher.png` (and
  `ic_launcher_round.png`) — the same 32x32 PNG; Android upscales it.
