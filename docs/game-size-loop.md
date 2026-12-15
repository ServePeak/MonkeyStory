# Game size loop — storage + RAM

The infinite loop for reducing **bytes**: shipped artifact size
(file/gzip/wasm) and retained RAM. Modelled on HunterStory's
`feature/game-size-loop` (12 rounds, byte-exact subjects). This is
the size sibling of `docs/optimization-loop.md` (CPU): same
isolation protocol, different metric. CPU numbers belong there;
byte numbers belong here. A change that trades CPU for bytes must
record both (CPU delta from the other loop's harnesses).

## Discipline (binding)

1. **One change per round, one commit.** Subject format:
   `size loop round N: <change> (<delta> B <artifact>)`.
   Negative delta = smaller. No bundled drive-bys.
2. **Probe first.** Measure the ceiling before touching code
   (archive sizes, `nm`/`strings` census, retained-RSS probes).
   A rejection with numbers is a successful round — record it in
   `docs/optimization-rejected.md` (same commit) and stop.
3. **Byte-exact deltas.** Every round records raw + gzip bytes
   for each affected artifact, before/after, in the commit body.
   "≈300KB" is not evidence; `−275,360 B` is.
4. **Parity gate.** Lossless only (AGENTS.md): extraction/storage
   never drops data; transparent-pixel RGB survives. Frame
   fingerprints + `gpu_parity` must pass. Any round that changes
   boot/load order records boot time + peak load RSS too.
5. **Rebuilt artifacts are measured, not committed** (except the
   docs). `web/*.wasm`, `target/` stay out of git as today.

## Baseline (round 0, 2026-12-15, `main` @ 465e839)

| Artifact | Raw | Gzip-9 |
|---|---:|---:|
| desktop `target/release/monkeystory` | 8,471,536 | 3,314,823 |
| wasm `web/monkeystory_web_bg.wasm` (post-bindgen) | 1,566,984 | 464,544 |
| `web/gamedata.pack` | 45,067,365 | 44,917,249 |
| `packaging/MonkeyStory.app` | 49 MB total | — |

Notes: `gamedata.pack` barely compresses (already zlib blobs);
the delta hunt is in *recompression* (brotli/zstd level) and in
what the pack duplicates. Wasm raw↔bindgen output differs from
the cargo artifact (2.6 MB) by bindgen's section layout — always
measure the bindgen output that ships.

RAM baseline (from `docs/optimization-loop.md` @ iter 99):
peak RSS @300 frames 178 MB pre-swap; sprite pixels 121.6 MB raw
→ ~43.6 MB compact-modeled (lazy tree). Re-measure per round
that touches load/retention.

## Round queue (probe-first, re-rank by ceiling)

1. **Build profile split** — `[profile.release]` currently
   defaults (opt 3, no strip/panic settings beyond test).
   `panic="abort"`, `strip="symbols"` (or split debug), per-target
   features. HunterStory rounds 5/12b took −530 KB file from
   panic=abort alone. Measure unwinding users first.
2. **Pack recompression** — pack blobs are zlib; try zstd/brotli
   at max level behind the existing `pack` magic (versioned).
   Ceiling = gzip delta of the whole pack + per-blob probe.
3. **Allocator census** — default system allocator vs mimalloc/
   jemalloc *retained* RSS (HunterStory round 9 removed mimalloc
   for file size; decide by retained bytes, not vibes).
4. **Lazy-decode widening** — frames never drawn should never
   inflate (already lazy for tree boot; audit exe/pack paths and
   texture-map retention: `shed_payloads` coverage).
5. **Duplicate-frame/palette dedup audit** — compact recoding
   already shares; measure what remains duplicated across
   sprite/background/font atlases.
6. **Dependency diet** — `cargo tree` census per target; each
   crate's byte share (`cargo bloat`-style via nm). Candidates
   logged with numbers, removed one per round.
7. **Wasm specifics** — bindgen output layout, SIMD features,
   `wasm-opt` settings in CI (HunterStory wasm deltas per round).

## Round log

| Round | Change | Delta | Commit |
|---|---|---|---|
| 0 | baseline | — | (this file) |
