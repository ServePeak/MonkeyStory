# Optimization loop — design (SDD spec)

**Status:** active loop, iteration 1 starts 2026-12-11 on macOS (Intel
i7-8750H, 6c/12t, 34 GB, macOS 15.8.1). This spec defines how the loop runs
so any LLM picking up mid-turn can continue without re-deriving it.

## Intent

Continuously find, measure, ship-or-reject optimizations for
monkeystory-rust across platforms (macOS desktop, Windows desktop, Linux,
Android/mobile, web/wasm). Core code first-class; per-platform code
second. Every attempt — win, loss, no-go, nonsense — is recorded with the
number that decided it, so no idea gets re-thought.

## Hard constraints (from AGENTS.md, non-negotiable)

- Strict 30 Hz simulation parity; every drawing change byte-identical
  (fingerprints + `tests/gpu_parity.rs` gate). Sequential deterministic
  sim; parallelise only pure/disjoint work. All ≥1M-pixel gates stay
  unless Mac evidence at the specific room sizes says otherwise.
- Lossless only for extraction/storage; transparent-pixel RGB zeroing
  rejected (additive blends read RGB under alpha=0).
- Never land LTO/PGO, jemalloc, A1, A5, A2, C9, D10, bytecode VM, or
  `blobs.pack` without their own Mac/device evidence pass.
- Fixture suites needing `MONKEYSTORY_EXE` stay BLOCKED-labelled when the
  exe is absent; never passed on tree evidence.
- Never commit or push unless explicitly asked.
- **Same-commit ledger rule:** every probed optimization updates
  `docs/optimization-rejected.md` in the same change set, with verdict,
  verbatim numbers (shape/size/run count), probe pointer, and a §7
  pass-index line. Shipped items also update `docs/performance.md` and
  `docs/optimization-results.md`.

## Loop protocol (one iteration)

1. **Read before proposing.** Grep `docs/optimization-rejected.md` for the
   idea. Matching row → rebut with new hardware evidence (stated up
   front) or drop it. "A report claims 2×" is not evidence.
2. **Baseline first.** On a new machine/shape, record baseline numbers
   before any probe, so deltas are against this machine's baseline.
3. **Fan out probes in parallel subagents** when slices are independent
   (different files, no shared state). Each probe is a self-contained
   harness/example binary on the bench (see `crates/*/examples/probe_*.rs`
   convention) — never a drive-by production change.
4. **Serialize timing runs.** Parallel agents may prepare code, but
   benchmark executions run one at a time on the coordinator machine;
   interleaved A/B (baseline, variant, baseline, variant), min-of-N
   (N≥3), note load average. VM absolutes are ratios only; Mac
   absolutes are compared shape-to-shape, not quoted as universal ms.
5. **Verdict per probe:** SHIP (measured win, parity-proven) / REJECTED /
   REFUTED / NO-GO / NONSENSE / DEFERRED, per ledger definitions.
   Ceilings measured on the post-pass-18 remainder, never whole corpus.
6. **Record in the same commit:** ledger row + §7 line; results pass
   entry; performance.md inventory line if shipped. Update
   `docs/optimization-loop.md` state (below) every iteration, mid-turn if
   interrupted.
7. **Cleanup:** probes kept only if named in the ledger as the
   reproducer; scratch crates deleted. No scaffolding eprintlns left.


**Isolation:** other programs may be using heavy CPU/GPU/RAM during any
run. Full protocol in `docs/optimization-loop.md` §Isolation:
before/after load snapshots, CPU-time (user+sys) as primary metric with
a contamination flag, interleaved A/B min-of-N, warmup discarded,
exactly one timed run at a time machine-wide, spread reported with
every number. A win smaller than the observed spread is NO-GO.

## Metrics per iteration (CPU/GPU/RAM)

- **Isolation on a contended machine.** Other programs may be using
  heavy CPU/GPU/RAM during any run. Full protocol in
  `docs/optimization-loop.md` §Isolation: before/after load snapshots,
  CPU-time (user+sys) as primary metric with a contamination flag,
  interleaved A/B min-of-N, warmup discarded, exactly one timed run at
  a time machine-wide, spread reported with every number. A win
  smaller than the observed spread is NO-GO.
|---|---|---|
| CPU frame phases | `MONKEYSTORY_FRAME_TIMING=1` + `bench_phases` (tree boot, no exe needed) | gmrt |
| CPU frame total | `bench_frames` (unpaced, fixed duration) interleaved A/B | gmrt |
| CPU boot | `--headless=1` wall time, min-of-5 | monkeystory |
| RAM peak RSS | `/usr/bin/time -l` max RSS, `--headless=300` | monkeystory |
| RAM per-frame alloc | `bench_synth` counting allocator | gmrt |
| GPU present path | bytes/frame uploaded (computed: canvas×4, skip-rate from A3/pre-raster instrumentation), Metal layer flags verified in code; real GPU ms only with a display harness | monkeystory/gmgfx |
| GPU parity | `cargo test -p gmgfx --test gpu_parity` (needs wgpu adapter; report headless status honestly) | gmgfx |

## Platform matrix

| Platform | Evidence available now | Blocked on |
|---|---|---|
| macOS x86_64 (this Mac) | Full: harnesses, RSS, phases | — |
| macOS Apple Silicon | Same harnesses; NEON paths differ | A Mac with AS (zlib-rs retest, allocator) |
| Windows x86_64 | PE build checks (cross via zig cc where configured) | GUI run on Windows hardware |
| Linux x86_64 | Prior passes (VM); rerun if Mac result is suspect | — |
| Android | Host-tested audio/decode; `cfg(android)` wiring uncompiled here | Real device (C9, AAudio) |
| Web/wasm32 | Node headless boot (pass 8b) | Real browser profile (threads deferred) |

## Iteration 1 scope (this turn)

DEFERRED rows this Mac can finally measure: (a) zlib: miniz_oxide 0.8 vs
zlib-rs 0.6.x vs flate2 over the real 2,308-blob corpus, bit-identical
outputs; (b) global allocator: system vs mimalloc (jemalloc needs
`tikv-jemallocator` — only if cached/offline-available, else record
blocked); (c) LTO=fat via env-only profile override A/B on bench_frames
(no Cargo.toml change unless it wins); (d) fingerprint hash: current
FNV-word vs xxh3-style on Mac at 640×480/1300×550 (VM rejected xxh3;
Mac retest is the allowed rebuttal path — needs `xxhash-rust` offline or
a hand-rolled xxh3-64 in the probe; record which). Plus the Mac baseline
all four compare against.

## Pickup protocol

`docs/optimization-loop.md` is the single resume point: current
iteration, baseline table, probe queue with exact commands, in-flight
results, next actions. Update it before ending any turn, and whenever a
probe finishes. If it and the ledger disagree, the ledger wins (it is
the measured record) and the loop doc is fixed next.
