# The extracted gamedata tree

Everything the build relies on, pulled out of the game executable into its
own clean, nested folder — then optimised losslessly. The tree is
**derived data**: generated from the user's own copy of
`MonkeyStoryv400.exe`, never committed (`.gitignore`), regenerated in one
command. Loading it reconstructs exactly the `Game` the exe decodes —
same slots, same bytes, same sharing.

## Regenerate

```sh
cargo run -p mkboot --example extract_tree -- <path-to-MonkeyStoryv400.exe> gamedata
cargo run -p mkboot --example extract_tree -- --verify <exe> gamedata   # deep equality proof
```

The extractor prints the tree size and blob count; `--verify` compares the
tree's `Game` against the exe's field by field (every sprite frame's bytes,
every mask pixel, every object action, room layer/view/instance/tile, font
table, sound header and audio byte) and also checks that byte-identical
frames share one allocation.

## Layout

```text
gamedata/
  index.bin            manifest: magic MSGDTA01, game id, room order,
                       constants, and per-section slot counts with
                       per-slot presence + name (slot gaps preserved)
  records.bin          instructions only, zlib-9: one packed record per
                       present slot, in section/slot order — scripts,
                       fonts, objects, rooms, plus sprite/background/
                       sound headers referencing blobs by content hash;
                       masks packed 1-bit-per-pixel inline
  blobs/<hh>/<hash64>.z
                       raw pixel/audio payloads, zlib-9, content-
                       addressed (FNV-1a hash + length, equality-verified
                       on write): each distinct byte string stored once
```

Loader: `mkboot::tree::load_tree` (and `mkboot::load_path`, which dispatches
on directory-vs-file). Writer: `mkboot::tree::write_tree`. Shells
(`crates/monkeystory`, `crates/monkeystory-mobile`) search for the tree
first and fall back to the exe; `packaging/build_app.sh` and
`android/build-apk.sh` package the tree when `./gamedata` exists, else the
exe (the Android shell extracts `assets/gamedata/**` from the APK when
present).

## What was optimised losslessly

Measured on the real data (payload audit + extractor output, Linux VM):

| Item | Before (in exe / decoded) | After (tree / live) |
|---|---|---|
| On-disk size | 51,931,684 B exe | 44,984,998 B tree (86.6%) |
| Duplicate sprite frames | 972 groups, 1,165 extra frames, 32,055,964 B stored twice | stored once as blobs; live frames share one `Arc` |
| Duplicate sound payloads | 2 groups, 2,889,975 B stored twice | stored once; live sounds share one `Arc` |
| Collision masks | 4 bytes/pixel in the runner stream (23,230,444 px) | 1 bit/pixel packed (only `dword != 0` is ever read) |
| Container overhead | PE image + shuffled sections decoded at load | none: records + blobs read directly |

2,308 distinct blobs serve 3,274 sprite frames + 154 backgrounds + 46
sounds + font atlases. `records.bin` compresses 7,164,480 B → 594,554 B at
zlib level 9; `index.bin` is 29 KB.

The same sharing is also applied to the exe load path
(`mkboot::share_pixels` in the `assemble` walk), so `Game`s loaded from the
exe and from the tree have identical sharing. RAM compaction (pass 18) is
layered on top of sharing, in memory only — the on-disk format is
unchanged: bitmaps live as `gmdata::sprite::PixelStorage` (Compact:
all-zero-border crop + optional 8-bit palette, strictly lossless; Lazy:
tree blobs held compressed until first touch; Raw: everything else).
Live resident set (distinct payloads, `resident_probe`):

- sprites 89.6 MB raw → 43.6 MB compact (exe eager); 6.9 MB compressed at
  tree load, compacting on first touch
- backgrounds 32.8 MB → 30.1 MB compact; 4.4 MB compressed at tree load
- sounds ≈ 34.0 MB distinct (36.9 MB with duplicates), masks ≈ 2.9 MB
  packed — unchanged

Fresh-process VmRSS on this VM: tree-lazy load+world **80 MB** (debug);
exe path 191 MB flat after load (release `mem_profile`) — the exe figure
is the load-time transient peak (full raw decode beside the compact
recodings), not the resident set; the honest resident figure is the
110.6 MB distinct-payload sum (exe) vs 48.3 MB (tree, pre-touch). Load +
first-world wall time (debug, fresh processes, this VM): exe 29.4 s vs
tree 14.6–15.6 s pre-compaction, roughly 2×, from skipping the PE
container/shuffle decode. Treat the times as shape only (debug build,
shared VM).

## Deliberately not done

Transparent-pixel RGB zeroing (RGB=0 wherever alpha=0; 8,930,826 px,
59.4% of sprite pixels have alpha 0) would shrink the pixel set further
but is **not byte-lossless** — the stored RGB bytes under fully transparent
pixels are not reconstructed — so it was rejected for the extraction.
