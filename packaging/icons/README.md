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
  `MonkeyStory.app/Contents/Resources/`): all ten standard slots
  (`icp4/icp5/ic11/ic12/ic07/ic13/ic08/ic14/ic09/ic10`, 16–1024px
  including retina) as PNGs, nearest-neighbour upscaled from the
  32×32 art with transparent-pixel RGB zeroed. History: the original
  file was a single legacy raw-ARGB slot whose 407 transparent pixels
  carry RGB `(0,255,0)`; LaunchServices upscales that lone slot and
  renders it as red noise on macOS. A later "fixed" file still carried
  raw-ARGB `ic04`/`ic05` slots alongside PNGs, so small sizes (Dock at
  small scale, Finder) could still pick the junk. Regenerate with the
  generator in the commit that introduced this file's current bytes.
  Caveat on verification: `iconutil -c iconset` *exports* mangled
  pixels even from a correct icns (it re-encodes), so it proves slot
  structure only; check the embedded PNGs by decoding them directly.
- `monkeystory-32.png` — the 32x32 PNG decoded from the RT_ICON pixels
  (kept verbatim, green-under-transparent and all; only the `.icns`
  slots zero it).
- `../../android/res/mipmap-mdpi/ic_launcher.png` (and
  `ic_launcher_round.png`) — the same 32x32 PNG; Android upscales it.
