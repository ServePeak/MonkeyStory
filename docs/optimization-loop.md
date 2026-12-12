# Optimization loop — pickup state

**Read this first when resuming.** Single resume point for the loop
defined in `docs/superpowers/specs/2026-12-11-optimization-loop-design.md`
(plan: `docs/superpowers/plans/2026-12-11-optimization-loop.md`).
If this file and `docs/optimization-rejected.md` disagree, the ledger
wins; fix this file next.

**Current iteration:** 99 (2026-12-11) + cleanup pass.
**Status:** complete; rowbuf retest gate-skipped (watches
8.3–10.3 1-min, above gate); param REJECTED stands; cleanup
pass landed (dead code deleted, tests split out, broken
example fixed). Next: iteration 100 queue below.
Host load during baseline: 9–52 (1-min avg), mostly OrbStack + a
foreign cargo build — every row below is min/median under that load,
`time -l` CPU seconds primary. Wrapper: `/tmp/ms_isolation2.sh`
(v2; v1 mis-parsed macOS `time -l`'s one-line `real/user/sys`).

| Metric | Value | Notes |
|---|---|---|
| bench_phases (cage, tree) | sum 3,669.9 / 3,561.8 / 3,146.7 µs/frame (3 runs); shares agree ±1pt: step ~30%, draw events ~30%, collision 17.7%, motion+boundary ~11.5%, begin-step ~4%, input events ~3.6% | wall phases under load — shares trustworthy, absolutes inflated; eff 0.89–0.93 |
| bench_frames (unpaced) | best 4,337 frames/12 s (2.8 ms/frame wall); CPU-time ≈3.0 ms/frame; spread 3,787–4,337 excl. burst run (2,491, eff 0.87) | tree boot (bench_frames gained the pass-23 tree fallback) |
| bench_synth alloc/frame | **10,474 B/frame** (exact, all runs — matches gate); frame 0.65–0.99 ms wall under load | 600 instances, counting allocator |
| Boot to first frame | wall min 0.84 s; CPU 0.82–0.85 s (clean runs) | `--headless=1`, min-of-5 |
| Peak RSS @300 frames | 178.0–179.5 MB (pre-swap); 139.2 MB post-swap single run (contaminated wall, RSS still valid) | `time -l` maxrss (bytes) |
| bench_present (640×480) | fingerprint 267.1 µs (4,601 MB/s) warmup; BGRA→0RGB byte-wise 346.9 µs vs word-mask 524.9 µs (+51%) | word-mask loss re-confirmed on Mac Intel |
| GPU surface | UHD 630 (Metal 3) + Radeon Pro 555X 4 GB; present = 1,228,800 B/frame @640×480 arithmetic; `gpu_parity` NOT run this iteration (no timed GPU claim made) | headless harnesses touch no GPU |

## Machine / environment (recorded 2026-12-11)

| | |
|---|---|
| Host | Darwin x86_64, macOS 15.8.1 (24.6.0), Intel i7-8750H, 6 physical / 12 logical, 34 GB RAM |
| GPU | Intel UHD 630 (Metal 3) + Radeon Pro 555X 4 GB (Metal 2) — only relevant to `gpu_parity` correctness, never timed headlessly |
| Repo | `/Users/jia/Downloads/monkeystory-rust`, HEAD `6cb6fe6`; untracked `cq` pre-existing, untouched |
| Data | `gamedata/` tree (49 MB: `blobs/`, `index.bin`, `records.bin`) — boot path on this box; no `MonkeyStoryv400.exe` needed by tree harnesses |
| Offline cache | has `zlib-rs-0.6.8/0.6.9`, `flate2-1.1.10/1.1.11`; **no** `mimalloc`, `tikv-jemallocator`, or `xxhash-rust` found 2026-12-11 (re-check before concluding) |

## Isolation protocol (contended machine — binding for every number)

Other programs on this Mac use heavy CPU/GPU/RAM at all times (user
report, 2026-12-11 — ground truth, do not re-litigate). Every timing run
must therefore isolate its data:

1. **Snapshot before and after each run:** `uptime` load averages,
   `ps aux` top-10 by %CPU, `memory_pressure` free/compressed pages.
   Attach the snapshot to the recorded numbers.
2. **CPU time is the primary metric, wall time secondary.** Wrap runs in
   `/usr/bin/time -l`: report user+sys CPU seconds and max RSS
   (per-process, contention-independent except under paging), plus
   wall. Efficiency = cpu_time / wall_time; a run with efficiency
   < ~0.85 on a phase harness is flagged CONTAMINATED and repeated,
   not averaged in.
3. **Interleave A/B/A/B and take min-of-N (N≥3) per side.** Drift and
   competitor bursts hit both sides; interpolating the baseline between
   neighbours cancels slow drift. Never compare a variant run against a
   baseline taken an hour earlier.
4. **Warmup discarded.** First run of each binary per session is a
   warmup (frequency scaling, page cache, lazy inflate); never recorded.
5. **One timing run at a time, machine-wide.** Subagents prepare code
   and may smoke-test correctness on subsets; only the coordinator runs
   timed executions, sequentially. Two harnesses timing in parallel
   measure each other, not the code.
6. **Phase harness caveat:** `MONKEYSTORY_FRAME_TIMING=1` phases use
   wall `Instant`s, so contention inflates all phases; use phase
   *shares* under contention, and absolute µs only from runs whose
   efficiency flag is clean. `bench_frames` totals are cross-checked
   against `time -l` CPU seconds.
7. **GPU claims:** headless harnesses touch no GPU. Competitor GPU load
   cannot contaminate CPU/RSS numbers except through the CPU/RAM they
   consume (captured by 1–3). `gpu_parity` speed is never claimed; only
   byte-equality verdicts. Present-path cost = CPU conversion measured
   by `bench_present`; upload bytes are arithmetic, not timings.
8. **Report spread, not just best:** min / median / max + load avg +
   top competitor %CPU for every recorded result. A win smaller than
   the observed spread is NO-GO ("inside noise"), matching ledger
   precedent (e.g. collision-skip row).


## Probe queue (iteration 1)

| # | Probe | Ledger row | Owner | State |
|---|---|---|---|---|
| P1 | zlib: miniz_oxide vs zlib-rs vs flate2, real corpus, byte-identical | §4 zlib-rs DEFERRED-on-Mac | **SHIP — landed** (see §7 line + ledger row): byte-identical ×2 runs; Inflate-direct medians 221.9/467.2 vs miniz 191.1/349.2 MB/s. Landed in `gmdata::inflate` (zlib-rs direct, 5 sites); deflate stays miniz. AS retest owed. |
| P2 | fingerprint: FNV-word (production) vs xxh64/hand variants @640×480 + 1300×550, flip sensitivity | §7 pass 22 xxh3-half REJECTED (VM) | **NO-GO (ship)**: prod 169.4/170.4 µs @640×480, 409.7/397.4 @1300×550; xxh64 (**not xxh3**) 83.3/83.4, 205.2/215.2 µs (~2×, all pass flip checks). Frame math: fingerprint ≈5% of cage frame, cage never skips → ~2.5% ceiling needs composed A/B. Probe kept. |
| P3 | allocator: system vs mimalloc vs jemalloc | §5 DEFERRED (Mac measure first) | **BLOCKED-offline**: no mimalloc/tikv-jemallocator in cargo cache 2026-12-11. Retest when fetchable. |
| P4 | LTO=fat env-only A/B on bench_frames | §5 DEFERRED (Mac-native A/B) | **NO-GO on this host (inside noise)**: interleaved walls default 2,491(burst)/3,562/4,196 vs LTO 4,185/3,912/4,589 fr/12 s; CPU medians ≈2.94 vs 2.84 ms/fr overlap; bench_synth overlaps fully. No profile change; quiet-machine rerun owed. |
| P5 | isolation snapshot wrapper script | this doc | **done**: `/tmp/ms_isolation2.sh` (v2; v1 mis-parsed macOS one-line time format). |
| P6 | platform cfg audit (macos/windows/android/wasm seams) for iteration-2 queue | — | **done inline** (scout failed to start): table at file end. |

Timing execution order after baseline: P5 wrapper first, then P1, P2,
P4, P3 (if crates available). Each verdict → ledger row + §7 line same
change set; shipped items → `performance.md` + `optimization-results.md`
iteration-1 entry.

## Iteration-2 verdicts (2026-12-11, contended) + iteration-3 queue

| # | Probe | Verdict |
|---|---|---|
| P7 | Boot profile (`probe_boot_phases`, min-of-3) | DEFERRED stays with Mac ceiling: blobs read-compressed leg 67.9 ms warm (VM 304.3) of 455.9 ms whole load; pack ceiling ≤68 ms warm-cache. Ledger §4 amended. |
| P8 | Fingerprint composed A/B (`bench_unchanged`, interleaved) | **NO-GO**: correctness identical (299/300, 0/300); ranges overlap composed. FNV-word stays. Variant scratch at `/tmp/ms-fp-variant`. |
| P9 | LTO quiet rerun | SKIPPED-contended (load ≥9 all iteration). Quiet A/B still owed. |
| P10 | RAM breakdown | Harness limit: `mem_profile` is Linux-`/proc` only (0 MB on macOS). `time -l` RSS (139–180 MB) stands. |

Iteration-3 queue (in order):
1. `mem_profile` macOS RSS reader (`getrusage` RUSAGE_SELF maxrss) — small harness fix, unblocks per-stage Mac RSS.
2. LTO quiet-machine A/B when load < ~6 (check `uptime` first; record skip otherwise).
3. Allocator probe when mimalloc/jemalloc crates become fetchable.
4. Apple-Silicon retests (zlib NEON, fingerprint) when an AS Mac is available.
5. A6 GUI verification on this Mac (first GUI run; UHD 630 present path under isolation, record GPU competitors).
6. A5 presenter / A1 GPU renderer / A2 dirty-rect: L-effort, own passes.
7. C9/D10/bytecode: still DEFERRED pending device/Mac-profile evidence.
8. Web: real-browser profile before thread work (pass 8b).

## Iteration-3 verdicts (2026-12-11) + iteration-4 queue

| # | Probe | Verdict |
|---|---|---|
| P11 | `mem_profile` macOS RSS (`getrusage` peak; Linux/Windows live) | **FIXED** — closes P10. Tree-only Mac: 130–143 MB vs `time -l` 136.7–150.8 MB. Cross-checks exit 0 (windows/android/wasm). |
| P12 | Independent review of iteration-1 zlib diff | **SHIP-WITH-FIXES applied**: no blocker/major; M2 feature trim + M1 boundary tests landed, re-verified (unit pass, cross-checks, headless-60 clean). |
| P9/P3/P-AS | LTO quiet / allocator / Apple Silicon | Still blocked: load ≥9, 0 allocator crates cached, host Intel x86_64. |

Iteration-4 queue (in order):
1. LTO quiet-machine A/B when load < ~6 (gate on `uptime`; record skip otherwise — do not burn a turn re-proving contention).
2. Allocator probe when mimalloc/jemalloc crates become fetchable (recheck cache each iteration).
3. Apple-Silicon retests (zlib NEON, fingerprint) when an AS Mac is available.
4. A6 GUI verification on this Mac (first GUI run; UHD 630 present path under isolation, record GPU competitors).
5. A5 presenter / A1 GPU renderer / A2 dirty-rect: L-effort, own passes.
6. C9/D10/bytecode: still DEFERRED pending device/Mac-profile evidence.
7. Web: real-browser profile before thread work (pass 8b).
8. Per-stage exe-leg `mem_profile` once `MONKEYSTORY_EXE` exists on a box (BLOCKED-labelled until then).

## Iteration-4 verdicts (2026-12-11) + iteration-5 queue

| # | Probe | Verdict |
|---|---|---|
| P13 | Step sample profile (Mac, debug=1 `bench_frames`, 2×8 s windows) | **Dispatch-overhead hypothesis REFUTED** for D10/bytecode: eval self 5.3–5.4%, dispatch_one self 2.1%, lookup 0.6%; collision queries ≈18% self. Ledger §3 rows amended. No variant built (evidence gate). |
| P9/P3/AS | LTO / allocator / AS | Still blocked (load 14–31, 0 crates, Intel). |

Iteration-5 queue (in order):
1. Collision-query path probe (`collides_at`/`bbox_of`/`slot_of` ≈18% self + SipHash ~6%): source-map first (hash-map keyed by what? per-instance bbox recompute?), then minimal variant only if a parity-safe cut exists. This is now the largest *addressable* self-time bucket found on Mac.
2. Free micro-fix candidate when next touching interp: single `lookup` (pass `&Builtin` into `check_call`) — measured 0.6% total, do not spend a pass on it alone.
3. LTO quiet A/B when load < ~6. Allocator when fetchable. AS retests when available. A6 GUI verification.
4. A5/A1/A2 presenter passes (L-effort). C9/D10/bytecode DEFERRED. Web browser profile.

## Iteration-5 verdicts (2026-12-11) + iteration-6 queue

| # | Probe | Verdict |
|---|---|---|
| P14 | Collision hasher variant (`IdHasher` splitmix for `id_index`/`box_by_id` + `slot_of` routing in `instance_get/set`) | **NO-GO inside noise, not landed.** Medians −14% CPU/fr but pairs flip sign; phase shares overlap. Parity on variant copy: collision 23 + events 17 pass (3 failures = exe-gate BLOCKED). Code ready at `/tmp/ms-coll-variant2` for a quiet-machine retest. |

Iteration-6 queue (in order):
1. Quiet-machine retests when load < ~6 (single window, do all three): P14 hasher variant A/B, LTO=fat A/B, allocator if crates fetchable.
2. `collides_at` grid-broadphase design probe (linear scan over all live instances today): must prove candidate-order equivalence vs the runner's probes before any timing claim; source-map + equivalence test first, variant second.
3. Free micro-fix when next touching interp: single `registry::lookup`.
4. AS retests when available. A6 GUI verification. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.

## Iteration-6 verdicts (2026-12-11) + iteration-7 queue

| # | Probe | Verdict |
|---|---|---|
| P9/P14/P3/AS | Quiet bundle (hasher retest, LTO, allocator) | SKIPPED-contended again (load ≥12.7 at gate). Still owed; do not re-gate every iteration — check once, record, move on. |
| P15 | `collides_at` grid broadphase design | **GO-to-variant (spec only)**: boolean order-independent; grid from `boxes()` only; re-apply solid/class/self filters per candidate (not box-affecting → staleness trap if pre-filtered). Expected frame effect single-digit %. |

Iteration-7 queue (in order):
1. Grid variant in copy tree: `collides_at` candidates from a cell index over `boxes()` (CELL=128 precedent in collision.rs), per-candidate filters unchanged, differential equivalence test (synthetic worlds: straddlers, zero-scale, dead, solid toggles) BEFORE timing; then isolated A/B (quiet gate still applies — contended A/B recorded as such, not shipped).
2. Quiet bundle when load < ~6 (P14 hasher, LTO, allocator-if-fetchable).
3. Free micro-fix when next touching interp: single `registry::lookup`.
4. AS retests / A6 GUI / A5-A1-A2 (L) / C9-D10-bytecode DEFERRED / web browser profile.

## Iteration-7 verdicts (2026-12-11) + iteration-8 queue

| # | Probe | Verdict |
|---|---|---|
| P16 | Grid broadphase variant (`collides_at` over `boxes()` cell index) | **Equivalence-proven, timing NO-GO-to-ship**: differential test PASS (straddler/zero-scale/dead/solid-toggle + sweep); A/B pairs all favor variant but drift-inflated (main burst-contaminated). Code at `/tmp/ms-grid-variant`. |

Iteration-8 queue (in order):
1. Quiet-window bundle when load < ~6 (single window, in this order): grid variant A/B → hasher variant A/B (P14, `/tmp/ms-coll-variant2`) → LTO=fat A/B. Ship each only on a clear interleaved win; record magnitudes against the same-window baseline.
2. Free micro-fix when next touching interp: single `registry::lookup`.
3. Allocator when crates fetchable. AS retests when available. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.

## Iteration-8 verdicts (2026-12-11, quiet window) + iteration-9 queue

| # | Probe | Verdict |
|---|---|---|
| P17 | Grid broadphase quiet A/B | **NO-GO**: medians −4.8%, pairs flip. Not landed; code in `/tmp/ms-grid-variant`. |
| P18 | IdHasher (`IdMap` + `slot_of` routing) | **SHIPPED**: medians −8.8% CPU/fr, all pairs ≥0; main-tree parity 25/31/17 + headless clean. AS/VM retest owed. |
| P19 | LTO=fat quiet A/B | Inside noise (bursts both sides); DEFERRED stands, no profile change. |

Iteration-9 queue (in order):
1. AS/VM retests of shipped items (zlib NEON, hasher) when hardware available.
2. Free micro-fix when next touching interp: single `registry::lookup` (0.6% — bundle only).
3. Allocator when crates fetchable. A6 GUI verification on this Mac.
4. A5/A1/A2 presenter passes (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Re-profile (sample) after hasher lands: does the SipHash ~6% bucket move? Next addressable bucket by evidence.

## Iteration-9 verdicts (2026-12-11) + iteration-10 queue

| # | Probe | Verdict |
|---|---|---|
| P20 | Post-hasher re-profile | SipHash 6.4/5.5% → 4.0/4.2%; hasher win corroborated by profile. Residual hash = other caches. |
| P21 | Single-`lookup` micro-fix | Parity clean, **inside noise on timing** (ceiling ~0.5%); not landed. Code at `/tmp/ms-lookup-variant`. |

Iteration-10 queue (in order):
1. Collision-phase grid probe (`cell_candidates` 8% self now top bucket): source-map the phase cost structure first — execution vs scan overhead needs its own evidence before any variant.
2. Land lookup micro-fix only bundled with an interp-touching change that has its own measured win.
3. Allocator when fetchable. AS retests when available. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.

## Iteration-10 verdicts (2026-12-11) + iteration-11 queue

| # | Probe | Verdict |
|---|---|---|
| P22 | Collision-phase H1+H2 (cheap hasher maps + `box_object`) | **SHIPPED**: all pairs +19%, medians 2.213 → 1.800 ms/fr CPU; parity 25/31/17 + headless clean on main tree. |

Iteration-11 queue (in order):
1. Re-profile after phase landing (sample, 2 windows): next bucket by evidence (candidates: remaining SipHash in scripts/expr caches ~4%, `cell_candidates` residual, draw events ~30%).
2. AS/VM retests of shipped items (zlib, hasher×2) when hardware available.
3. Lookup micro-fix bundled with next interp-touching measured win. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. NOTE: never run whole-file rustfmt in this repo (iteration-9 incident: 7k-line reformat, reverted).

## Iteration-11 verdicts (2026-12-11) + iteration-12 queue

| # | Probe | Verdict |
|---|---|---|
| P23 | Re-profile post-phase | SipHash 4.0→2.9%; phase win corroborated. |
| P24 | Tuple caches + `ui_roots` + expr short-circuit (H1+H3) | **SHIPPED**: all pairs +13…31%, medians 2.491 → 2.048 ms/fr CPU (−17.8%); parity 25/31/17 + headless clean. |

Iteration-12 queue (in order):
1. Map H2: string-keyed cheap hasher for scripts/resources/constants (gmvm-side type; `globals` excluded — save-order observable). Bundle with single-`lookup` micro-fix (both touch interp call path).
2. Re-profile after tuple landing; next bucket by evidence.
3. AS/VM retests of shipped items (zlib, hashers×3) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.

## Iteration-12 verdicts (2026-12-11) + iteration-13 queue

| # | Probe | Verdict |
|---|---|---|
| P25 | String-key bundle (scripts `ByteHasher` + single-`lookup`) | **NO-GO inside noise**: medians +17.4% but pair 2 reverses; burst asymmetry. Not landed; code at `/tmp/ms-str-variant`. |

Iteration-13 queue (in order):
1. Quiet-window retest of P25 with ≥5 pairs (ship only on pair-consistent win); same window also re-runs grid variant only if a fresh profile reopens it.
2. Re-profile after tuple landing was queue item 2 — fold into item 1's window (sample before A/B).
3. AS/VM retests of shipped items (zlib, hashers×3) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.

## Iteration-13 verdicts (2026-12-11) + iteration-14 queue

| # | Probe | Verdict |
|---|---|---|
| P26 | Post-tuple re-profile | SipHash 2.9→1.7–2.1%; corroborated. |
| P27 | String-bundle 5-pair quiet retest | **NO-GO, measured small (+1.5% median, 3/5 pairs)**: iteration-12's +17% was burst asymmetry. Not landed. |

Iteration-14 queue (in order):
1. Next bucket by profile: `cell_candidates` 8.8% + `collides_at` 6% + `bbox_of` 6% (collision execution, not hash overhead) and draw events ~30% phase share. Source-map draw-events op emission (allocation points per visible instance) before proposing anything.
2. String bundle revisited only bundled with resources/constants retype (mkboot Game cascade) with its own A/B, or on a quieter host.
3. AS/VM retests of shipped items (zlib, hashers×3) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.

## Iteration-14 verdicts (2026-12-11) + iteration-15 queue

| # | Probe | Verdict |
|---|---|---|
| P28 | Draw-emission source map | Plan building reuse-complete; waste = draw_text double-alloc (structural), literal re-parse, sort ord_bits (~0.3% ceiling). |
| P29 | Literal-param template variant | **NO-GO inside noise** (+3.8% median, pairs flip). Not landed; code at `/tmp/ms-param-variant`. |

Iteration-15 queue (in order):
1. Quiet-window retests (load < ~6, ≥5 pairs): string bundle (P25/P27) and param template (P29) — ship only on pair-consistent wins. Both variants are built and parity-clean.
2. Collision-execution bucket (`cell_candidates` 8.8% + `collides_at` 6%): dedicated count probe (candidates/survivors per frame) before any variant — execution vs overhead split still unmeasured.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.

## Iteration-15 verdicts (2026-12-11) + iteration-16 queue

| # | Probe | Verdict |
|---|---|---|
| P30 | Collision count probe | Per frame: raw 16,531 / deduped 15,110 / overlap 2,992 / enqueued 10.9 / mask 10.4. Candidate volume structural to CELL=128 clustering, not hash overhead. |
| P31 | Quiet retests (string bundle, param template) | SKIPPED-contended (load 6.8 > 6). |

Iteration-16 queue (in order):
1. CELL sweep probe (64/96/128/192) with the count harness in the copy tree: counts first (memberships vs false candidates), then interleaved A/B on the best two. Order-invariance proven; ship only on pair-consistent win.
2. Quiet-window retests (load < ~6, ≥5 pairs): string bundle + param template.
3. AS/VM retests of shipped items when hardware available. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.

## Iteration-16 verdicts (2026-12-11) + iteration-17 queue

| # | Probe | Verdict |
|---|---|---|
| P32 | CELL sweep counts (64/96/128/192) | Raw scans 9.6k→28.4k by size; overlap/enqueued/mask identical at every CELL. |
| P33 | CELL=64 variant 5-pair A/B | **NO-GO inside noise** (medians −0.7%, pairs flip). CELL=128 stands. |

Iteration-17 queue (in order):
1. Quiet-window retests (load < ~6, ≥5 pairs): string bundle + param template (both built, parity-clean). Ship only pair-consistent.
2. Draw-events execution bucket: source-map `draw_instance` dispatch cost per visible instance (get_ref×3 + has_actions probe + Rc clone) — smallcuts only, no answer caching (pass-14 ledger).
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.

## Iteration-17 verdicts (2026-12-11) + iteration-18 queue

| # | Probe | Verdict |
|---|---|---|
| P34 | String-bundle 5-pair retest #2 | **NO-GO confirmed** (+0.9% median, 3/5): door closed with iteration 13. |
| P35 | Param-template retest | Gate-skipped (load rose >6). Still owed one quiet run. |
| P36 | Draw-dispatch inline map | ≈3 slot_of probes/Draw-event instance; slot-carrying DrawItem est. <1% — recorded, not built. |

Iteration-18 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. Draw-events execution: slot-carrying DrawItem variant ONLY bundled with a re-profile showing dispatch_draw self ≫2.5%.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.

## Iteration-18 verdicts (2026-12-11) + iteration-19 queue

| # | Probe | Verdict |
|---|---|---|
| P37 | Param-template quiet retest | Gate-skipped (load 10.3). Still owed. |
| P38 | Draw-dispatch resolution map | 3 IdMap + 2 TupleMap probes/Draw-event instance; slot-carrying DrawItem est. <1% — recorded, not built. |

Iteration-19 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host — do not build variants whose profile ceiling is below that without a quieter machine.

## Iteration-19 verdicts (2026-12-11) + iteration-20 queue

| # | Probe | Verdict |
|---|---|---|
| P39 | Param-template retest | Gate-skipped again (load 10.5). |
| P40 | Raster-seam map | **No ≥5% cut exists**: banded path dead at room sizes (<1M px gate); serial costs sub-1%. |

Iteration-20 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. Raster-share measurement (paired Recording-vs-FrameRenderer via bench_unchanged tree fallback) — closes the last unmeasured bucket; only if a future profile needs it.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
6. Standing rule: effects ≤4% are unresolvable on this host.

## Iteration-20 verdicts (2026-12-11) + iteration-21 queue

| # | Probe | Verdict |
|---|---|---|
| P41 | Param-template retest | Gate-skipped (4th). |
| P42 | Raster-share measurement | **Raster ≈ 77–79% of cage frame** (6.7–7.3 ms of ~8.6–9.3 ms; ±10pt). Dominant cost; prior wins all attacked the ~22% sim/emission slice. |

Iteration-21 queue (in order):
1. Rasteriser hot-path map (subagent): blit/blit_part/blend kernels, per-op dispatch, texture resolution — with bench_unchanged-shape harness as measurement base. Respect: byte-identical (fingerprints + gpu_parity gate), ≥1M gates, pass-20/21 kernel verdicts (widened forms REJECTED — bandwidth-bound; new forms need a bandwidth argument).
2. Param-template quiet retest when load < ~6.
3. AS/VM retests of shipped items when hardware available. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.

## Iteration-21 verdicts (2026-12-11) + iteration-22 queue

| # | Probe | Verdict |
|---|---|---|
| P43 | Raster sample profile | `blit_tiled` 23.2% self; tex-row TLS ~12.6%; row_rgba 5.9%. |
| P44 | Kernel source map | **No ≥5% cut exists in this seam**: fast paths already copy-based, div255 is shift/add; excesses are bounds/index recomputation (small shares). Most of the 78% is bandwidth. |

Iteration-22 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-22 verdicts (2026-12-11) + iteration-23 queue

| # | Probe | Verdict |
|---|---|---|
| P43 | Param-template retest | Gate-skipped (5th; load 6.9). |
| P44 | Text-op census | **14.0 Op::Text/frame** of 165 total — draw_text double-alloc is a non-issue at cage scale. Closed. |

Iteration-23 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent. (Variants ready: `/tmp/ms-param-variant`, `/tmp/ms-str-variant` shelved.)
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-23 verdicts (2026-12-11) + iteration-24 queue

| # | Probe | Verdict |
|---|---|---|
| P45 | Param-template retest | Gate-skipped (6th; load 8.8). |
| P46 | Motion+boundary map | Motion loop trivial; costs structural (post-motion box rebuild, boundary scans). No ≥5% cut. |

Iteration-24 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand. Every sim bucket is now mapped; remaining work is hardware-gated or L-effort.

## Iteration-24 verdicts (2026-12-11) + iteration-25 queue

| # | Probe | Verdict |
|---|---|---|
| P47 | Param-template retest | Gate-skipped (7th; load 7.3). |
| P48 | Animation-advance map | Per-instance frames probe (~600/frame, sub-1%); passes already scratch-buffered. No ≥5% cut. Every sim bucket now mapped. |

Iteration-25 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-25 verdicts (2026-12-11) + iteration-26 queue

| # | Probe | Verdict |
|---|---|---|
| P49 | Param-template retest | Gate-skipped (8th; load 6.5). |
| P50 | Begin-step/input/alarms map | All scratch-buffered already; held-keys clone load-bearing. No ≥5% cut. Every frame phase now mapped. |

Iteration-26 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-26 verdicts (2026-12-11) + iteration-27 queue

| # | Probe | Verdict |
|---|---|---|
| P51 | Param-template retest | Gate-skipped (9th; load 6.6). |
| P52 | Purge+present map | Purge early-exits; present is O(ops) moves + measured signature fold. No ≥5% cut. Every fixed cost mapped. |

Iteration-27 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-27 verdicts (2026-12-11) + iteration-28 queue

| # | Probe | Verdict |
|---|---|---|
| P53 | Param-template retest | Gate-skipped (10th; load 7.1). |
| P54 | Draw-event census | 555 Draw-event vs 45 implicit instances/frame (92.5%): draw phase is genuine GML execution; resolution overhead sub-1%. |

Iteration-28 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-28 verdicts (2026-12-11) + iteration-29 queue

| # | Probe | Verdict |
|---|---|---|
| P55 | Param-template retest | Gate-skipped (11th; load 10.2). |
| P56 | Step-dispatch census | 600k dispatches, 0 skipped-dead ≈110/frame: zero wasted dispatch; step = genuine execution. |

Iteration-29 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-29 verdicts (2026-12-11) + iteration-30 queue

| # | Probe | Verdict |
|---|---|---|
| P57 | Param-template retest | Gate-skipped (12th; load 13.5). |
| P58 | Composed census | CPU/fr 2.35–2.97 ms at load 10–14 (same band as iter-1 baseline at load 9–52); alloc gate holds at 10,474 B/fr. Census only, no composed claim. |

Iteration-30 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-30 verdicts (2026-12-11) + iteration-31 queue

| # | Probe | Verdict |
|---|---|---|
| P59 | Param-template retest | Gate-skipped (13th; load 9.7). |
| P60 | End-step+present map | Window scans trivial, shifts early-exit, partition mapped. No ≥5% cut. Every phase/seam now mapped or counted. |

Iteration-31 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-31 verdicts (2026-12-11) + iteration-32 queue

| # | Probe | Verdict |
|---|---|---|
| P61 | Param-template retest | Gate-skipped (14th; load 10.0). |
| P62 | RAM census refresh | Peak RSS median 150.5 MB @300fr; boot wall min 0.55 s / CPU 0.52–0.59 s (clean). Census only. |

Iteration-32 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-32 verdicts (2026-12-11) + iteration-33 queue

| # | Probe | Verdict |
|---|---|---|
| P63 | Param-template retest | Gate-skipped (15th; load 9.7). |
| P64 | Camera/view-follow map | Fresh BTreeMap/view (~8 entries) is sub-1% by construction. No ≥5% cut. |

Iteration-33 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-33 verdicts (2026-12-11) + iteration-34 queue

| # | Probe | Verdict |
|---|---|---|
| P65 | Param-template retest | Gate-skipped (16th; load 10.8). |
| P66 | Scope vars.get map | Empty-set fast path + locals scan + D23 binary search; remaining cost = D10 territory, profile-refuted. No ≥5% cut. |

Iteration-34 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-34 verdicts (2026-12-11) + iteration-35 queue

| # | Probe | Verdict |
|---|---|---|
| P67 | Param-template retest | Gate-skipped (17th; load 10.4). |
| P68 | `program_for` map | One-entry memo first; hash only on object switches. Already shipped shape. No ≥5% cut. |

Iteration-35 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-35 verdicts (2026-12-11) + iteration-36 queue

| # | Probe | Verdict |
|---|---|---|
| P69 | Param-template retest | Gate-skipped (18th; load 11.0). |
| P70 | `run_gml_for_targets` map | Non-inverted = direct run_instance_code; inverted paths mirror run_for_targets scratch discipline. No ≥5% cut. |

Iteration-36 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-36 verdicts (2026-12-11) + iteration-37 queue

| # | Probe | Verdict |
|---|---|---|
| P71 | Param-template retest | Gate-skipped (19th; load 11.0). |
| P72 | `action_args` pool map | One pooled buffer + guard; re-entrant fresh Vec rare by construction. No ≥5% cut. |

Iteration-37 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-37 verdicts (2026-12-11) + iteration-38 queue

| # | Probe | Verdict |
|---|---|---|
| P73 | Param-template retest | Gate-skipped (20th; load 15.6). |
| P74 | `args_scratch` map | Depth-keyed Vec pool; steady-state per-eval alloc zero. No ≥5% cut. |

Iteration-38 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-38 verdicts (2026-12-11) + iteration-39 queue

| # | Probe | Verdict |
|---|---|---|
| P75 | Param-template retest | Gate-skipped (21st; load 12.5). |
| P76 | Scope-pool map | Pooled Scope (cap 8), reset on take; steady-state alloc zero. No ≥5% cut. |

Iteration-39 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-39 verdicts (2026-12-11) + iteration-40 queue

| # | Probe | Verdict |
|---|---|---|
| P77 | Param-template retest | Gate-skipped (22nd; load 10.9). |
| P78 | `encode_index` map | Pure integer packing, no alloc; minority path only. No ≥5% cut. |

Iteration-40 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-40 verdicts (2026-12-11) + iteration-41 queue

| # | Probe | Verdict |
|---|---|---|
| P79 | Param-template retest | Gate-skipped (23rd; load 9.6). |
| P80 | `resource_reference` map | Char scan + one boot-index hash probe; linear scan fallback only. No ≥5% cut. |

Iteration-41 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-41 verdicts (2026-12-11) + iteration-42 queue

| # | Probe | Verdict |
|---|---|---|
| P81 | Param-template retest | Gate-skipped (24th; load 8.5). |
| P82 | `view_var`/`world_variable` map | String-match fallthroughs inside the refuted eval share. No ≥5% cut. |

Iteration-42 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-42 verdicts (2026-12-11) + iteration-43 queue

| # | Probe | Verdict |
|---|---|---|
| P83 | Param-template retest | Gate-skipped (25th; load 9.2). |
| P84 | Builtin-dispatch map | Scripts probe + string match + registry search, inside refuted eval share. No ≥5% cut. |

Iteration-43 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-43 verdicts (2026-12-11) + iteration-44 queue

| # | Probe | Verdict |
|---|---|---|
| P85 | Param-template retest | Gate-skipped (26th; load 8.9). |
| P86 | `object_grouped` map | Per-comparison key recomputation on handful-sized sets — sub-1% by construction. No ≥5% cut. |

Iteration-44 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-44 verdicts (2026-12-11) + iteration-45 queue

| # | Probe | Verdict |
|---|---|---|
| P87 | Param-template retest | Gate-skipped (27th; load 8.5). |
| P88 | Draw-sort key map | Per-comparison ord_bits recomputation ~10–20 µs/frame (~0.1%). Recorded, not built. |

Iteration-45 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-45 verdicts (2026-12-11) + iteration-46 queue

| # | Probe | Verdict |
|---|---|---|
| P89 | Param-template retest | Gate-skipped (28th; load 8.5). |
| P90 | `step_axis` map | ~16 integer-arithmetic calls/frame. No ≥5% cut. |

Iteration-46 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-46 verdicts (2026-12-11) + iteration-47 queue

| # | Probe | Verdict |
|---|---|---|
| P91 | Param-template retest | Gate-skipped (29th; load 8.8). |
| P92 | `follower` fallback map | Zero production callers (test-only). No cost, no cut. |

Iteration-47 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-47 verdicts (2026-12-11) + iteration-48 queue

| # | Probe | Verdict |
|---|---|---|
| P93 | Param-template retest | Gate-skipped (30th; load 11.3). |
| P94 | `sprite_of` map | Direct return when sprite_index set; parent walk bounded 64, sprite-less only. No ≥5% cut. |

Iteration-48 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-48 verdicts (2026-12-11) + iteration-49 queue

| # | Probe | Verdict |
|---|---|---|
| P95 | Param-template retest | Gate-skipped (31st; load 11.2). |
| P96 | `mask_of` map | One Vec index + branch, fallback to sprite_of. No ≥5% cut. |

Iteration-49 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-49 verdicts (2026-12-11) + iteration-50 queue

| # | Probe | Verdict |
|---|---|---|
| P97 | Param-template retest | Gate-skipped (32nd; load 14.0). |
| P98 | `mask_for` map | Length check + floor/modulo + Vec index. No ≥5% cut. |

Iteration-50 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-50 verdicts (2026-12-11) + iteration-51 queue

| # | Probe | Verdict |
|---|---|---|
| P99 | Param-template retest | Gate-skipped (33rd; load 11.7). |
| P100 | `masks_overlap_at` map | Word-parallel fast path shipped (pass 22); ~10 mask tests/frame. No ≥5% cut. |

Iteration-51 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-51 verdicts (2026-12-11) + iteration-52 queue

| # | Probe | Verdict |
|---|---|---|
| P101 | Param-template retest | Gate-skipped (34th; load 10.6). |
| P102 | `overlaps_bits` map | Word-at-a-time AND kernel (pass 22 shipped, alignment-tested). <1% at ~10 tests/frame. |

Iteration-52 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-52 verdicts (2026-12-11) + iteration-53 queue

| # | Probe | Verdict |
|---|---|---|
| P103 | Param-template retest | Gate-skipped (35th; load 8.7). |
| P104 | `MaskPixels::has` map | Bounds check + word index + shift/mask. No cut possible. |

Iteration-53 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-53 verdicts (2026-12-11) + iteration-54 queue

| # | Probe | Verdict |
|---|---|---|
| P105 | Param-template retest | Gate-skipped (36th; load 10.9). |
| P106 | `word_at` map | Bounds-checked fetch + shift/or, aligned fast path. Already minimal. No ≥5% cut. |

Iteration-54 queue (in order):
1. Param-template quiet retest (≥5 pairs) when load < ~6; ship only pair-consistent.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-54 verdicts (2026-12-11) + iteration-55 queue

| # | Probe | Verdict |
|---|---|---|
| P107 | Param-template retest | Gate-skipped (37th; load 11.3). |
| P108 | `row_rgba` in-place expansion variant | Byte-identical, parity clean; A/B +5.2% median drift-inflated at load 13–18 — inside noise, not landed. |

Iteration-55 queue (in order):
1. Quiet-window retests (load < ~6, ≥5 pairs, ship only pair-consistent): param template, rowbuf expansion. Three ready variants now await windows (str bundle shelved ≤2%).
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-55 verdicts (2026-12-11) + iteration-56 queue

| # | Probe | Verdict |
|---|---|---|
| P109 | Quiet retests (param + rowbuf) | Gate-skipped (load 10.4; param 38th). |
| P110 | `background_layers` map | Skip-check cheap; serial paint at room sizes (rayon fill ≥4Mpx only). No ≥5% cut. |

Iteration-56 queue (in order):
1. Quiet-window retests (load < ~6, ≥5 pairs, ship only pair-consistent): param template, rowbuf expansion.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-56 verdicts (2026-12-11) + iteration-57 queue

| # | Probe | Verdict |
|---|---|---|
| P111 | Quiet retests (param + rowbuf) | Gate-skipped (load 9.3). |
| P112 | `signature_inputs_fold` map | ~957-entry origins fold inside a measured 7.3–12.4 µs whole signature. No ≥5% cut. |

Iteration-57 queue (in order):
1. Quiet-window retests (load < ~6, ≥5 pairs, ship only pair-consistent): param template, rowbuf expansion.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-57 verdicts (2026-12-11) + iteration-58 queue

| # | Probe | Verdict |
|---|---|---|
| P113 | Quiet retests (param + rowbuf) | Gate-skipped (load 8.6). |
| P114 | `advance_offsets` map | Resize-check + 2 float adds/layer (~8). No ≥5% cut. |

Iteration-58 queue (in order):
1. Quiet-window retests (load < ~6, ≥5 pairs, ship only pair-consistent): param template, rowbuf expansion.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-58 verdicts (2026-12-11) + iteration-59 queue

| # | Probe | Verdict |
|---|---|---|
| P115 | Quiet retests (param + rowbuf) | Gate-skipped (load 8.9). |
| P116 | `layers()` map | Skip-guard + ≥1M banded gate (never at room sizes) → serial tiled blit. No ≥5% cut. |

Iteration-59 queue (in order):
1. Quiet-window retests (load < ~6, ≥5 pairs, ship only pair-consistent): param template, rowbuf expansion.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-59 verdicts (2026-12-11) + iteration-60 queue

| # | Probe | Verdict |
|---|---|---|
| P117 | Quiet retests (param + rowbuf) | Gate-skipped (load 9.8). |
| P118 | `layers_serial` map | Slot-indexed get + offset read per layer → blit/blit_tiled (mapped). No ≥5% cut. |

Iteration-60 queue (in order):
1. Quiet-window retests (load < ~6, ≥5 pairs, ship only pair-consistent): param template, rowbuf expansion.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-60 verdicts (2026-12-11) + iteration-61 queue

| # | Probe | Verdict |
|---|---|---|
| P119 | Quiet retests (param + rowbuf) | Gate-skipped (load 8.7). |
| P120 | Tiled-wrap map | rem_euclid + ceil/div per layer — nanoseconds. No ≥5% cut. |

Iteration-61 queue (in order):
1. Quiet-window retests (load < ~6, ≥5 pairs, ship only pair-consistent): param template, rowbuf expansion.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-61 verdicts (2026-12-11) + iteration-62 queue

| # | Probe | Verdict |
|---|---|---|
| P121 | Quiet retests (param + rowbuf) | Gate-skipped (load 8.6). |
| P122 | `blit_tiled` dense-path map | Per-row rem_euclid + tex_row; opaque runs copy. 23% self is bandwidth. No ≥5% cut. |

Iteration-62 queue (in order):
1. Quiet-window retests (load < ~6, ≥5 pairs, ship only pair-consistent): param template, rowbuf expansion.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-62 verdicts (2026-12-11) + iteration-63 queue

| # | Probe | Verdict |
|---|---|---|
| P123 | Quiet retests (param + rowbuf) | Gate-skipped (load 9.0). |
| P124 | Scaled-blit map | Nearest = run copies; scaled = B9 column table. No ≥5% cut. |

Iteration-63 queue (in order):
1. Quiet-window retests (load < ~6, ≥5 pairs, ship only pair-consistent): param template, rowbuf expansion.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-63 verdicts (2026-12-11) + iteration-64 queue

| # | Probe | Verdict |
|---|---|---|
| P125 | Quiet retests (param + rowbuf) | Gate-skipped (load 9.0). |
| P126 | Rotated-blit map | Per-pixel f64 divisions (rot=0 tinted) / inverse-rotate walk; rare paths, sub-1%. No ≥5% cut. |

Iteration-64 queue (in order):
1. Quiet-window retests (load < ~6, ≥5 pairs, ship only pair-consistent): param template, rowbuf expansion.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-64 verdicts (2026-12-11) + iteration-65 queue

| # | Probe | Verdict |
|---|---|---|
| P127 | Quiet retests (param + rowbuf) | Gate-skipped (load 10.6). |
| P128 | Blend/put_pixel map | Partial-alpha bounds/index recomputation per pixel; minority path, sub-5% ceiling. No ≥5% cut. |

Iteration-65 queue (in order):
1. Quiet-window retests (load < ~6, ≥5 pairs, ship only pair-consistent): param template, rowbuf expansion.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-65 verdicts (2026-12-11) + iteration-66 queue

| # | Probe | Verdict |
|---|---|---|
| P129 | Quiet retests (param + rowbuf) | Gate-skipped (load 10.5). |
| P130 | Canvas get/set map | Bounds+index recomputation per pixel; blend pays twice. `Canvas::get` 4.3% all-callers. No ≥5% cut. |

Iteration-66 queue (in order):
1. Quiet-window retests (load < ~6, ≥5 pairs, ship only pair-consistent): param template, rowbuf expansion.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-66 verdicts (2026-12-11) + iteration-67 queue

| # | Probe | Verdict |
|---|---|---|
| P131 | Quiet retests (param + rowbuf) | Gate-skipped (load 16.6). |
| P132 | `in_bounds` map | Four compares — already minimal; skipping needs row-slice API. No ≥5% cut. |

Iteration-67 queue (in order):
1. Quiet-window retests (load < ~6, ≥5 pairs, ship only pair-consistent): param template, rowbuf expansion.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-67 verdicts (2026-12-11) + iteration-68 queue

| # | Probe | Verdict |
|---|---|---|
| P133 | Quiet retests (param + rowbuf) | Gate-skipped (load 17.2). |
| P134 | `fill_gm_colour`/`fill_pixels` map | 16-byte wide copies already (prior ~1.3 ms VM win); bandwidth-bound. No ≥5% cut. |

Iteration-68 queue (in order):
1. Quiet-window retests (load < ~6, ≥5 pairs, ship only pair-consistent): param template, rowbuf expansion.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-68 verdicts (2026-12-11) + iteration-69 queue

| # | Probe | Verdict |
|---|---|---|
| P135 | Quiet retests (param + rowbuf) | Gate-skipped (load 17.0). |
| P136 | `div255` map | Two adds + shift — minimal, inlinable, exact. No ≥5% cut. |

Iteration-69 queue (in order):
1. Quiet-window retests (load < ~6, ≥5 pairs, ship only pair-consistent): param template, rowbuf expansion.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-69 verdicts (2026-12-11) + iteration-70 queue

| # | Probe | Verdict |
|---|---|---|
| P137 | Quiet retests (param + rowbuf) | Gate-skipped (load 11.9). |
| P138 | Subagent hot-path audit (`task` role) | None found — every smell ruled out by its ledger line. No ≥5% cut. |

Iteration-70 queue (in order):
1. Quiet-window retests (load < ~6, ≥5 pairs, ship only pair-consistent): param template, rowbuf expansion.
2. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
3. Allocator when fetchable. A6 GUI verification.
4. A5/A1/A2 (L). C9/D10/bytecode DEFERRED. Web browser profile.
5. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-70 verdicts (2026-12-11) + iteration-71 queue

| # | Probe | Verdict |
|---|---|---|
| P139 | Quiet retests (param + rowbuf) | Gate-skipped (load 10.2). |
| P140 | Platform/presenter audit (`task` role) | **Candidate found:** web unconditional present on zero-step rAF ticks (`monkeystory-web/src/lib.rs:488-489,555-556`; `web/index.html:127-130`). Desktop A3 + mobile already elide. Unmeasured — probe queued. |

Iteration-71 queue (in order):
1. Web zero-step present probe: gate `overlay`+`present_rgba`+upload on `steps == 0` (and no current message, ≥1 prior present) in a copy tree; headless Node counters for Rust-side share (swizzle+clone µs, zero-step fraction at 60/120/144 Hz synthetic timestamps, 1,800 frames) + distinct-frame byte-sequence parity; then in-browser A/B (`performance.now()` brackets, ≥5 pairs) on this Mac. Ship only ≥5% pair-consistent (60 Hz non-negative required).
2. Quiet-window retests (load < ~6, ≥5 pairs, ship only pair-consistent): param template, rowbuf expansion.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-71 verdicts (2026-12-11) + iteration-72 queue

| # | Probe | Verdict |
|---|---|---|
| P141 | Quiet retests (param + rowbuf) | Gate-skipped (load 9.4). |
| P142 | Web zero-step present probe | **DEFERRED (not rejected)** — claim + gate design verified in-tree; unblockers: browser session for the ≥5-pair A/B (no browser profile exists, §8b) + counter-variant WASM rebuild (`web/build.sh`, `wasm-pack` off PATH) under load < ~6. |

Iteration-72 queue (in order):
1. Web zero-step present probe (needs browser session + quiet rebuild; see P142).
2. Quiet-window retests (load < ~6, ≥5 pairs, ship only pair-consistent): param template, rowbuf expansion.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-72 verdicts (2026-12-11) + iteration-73 queue

| # | Probe | Verdict |
|---|---|---|
| P143 | Quiet retests (param + rowbuf) | Gate-skipped (load 8.0). |
| P144 | Web probe feasibility re-check | Toolchain cleared (`wasm-bindgen` CLI present; wasm32 target installed); stays DEFERRED on scriptable-browser A/B + load < ~6 rebuild. |

Iteration-73 queue (in order):
1. Web zero-step present probe (needs scriptable browser; see P142/P144).
2. Quiet-window retests (load < ~6, ≥5 pairs, ship only pair-consistent): param template, rowbuf expansion.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-73 verdicts (2026-12-11) + iteration-74 queue

| # | Probe | Verdict |
|---|---|---|
| P145 | Quiet retests (param + rowbuf) | Gate-skipped — 60 s watch eased 8.6→7.3 (1-min), plateaued above ~6 gate (5-min 10.3). |
| P146 | Web zero-step present probe | Unchanged — still browser-automation-blocked (P144). |

Iteration-74 queue (in order):
1. Web zero-step present probe (needs scriptable browser; see P142/P144).
2. Quiet-window retests (load < ~6, ≥5 pairs, ship only pair-consistent): param template, rowbuf expansion.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-74 verdicts (2026-12-11) + iteration-75 queue

| # | Probe | Verdict |
|---|---|---|
| P147 | Quiet retests (param + rowbuf) | Gate-skipped (6.7 1-min / 9.8 5-min). |
| P148 | Web stage-1 headless probe | `present_rgba` ≈0.37–0.50 ms/call @640×480 (Node, load 7–10). Zero-step fraction **not decidable** headlessly (byte-identity 99.8% is an upper bound; stock exports hide steps). Stays DEFERRED on counter-build + browser A/B. |

Iteration-75 queue (in order):
1. Web counter-variant build (steps/tick counters, `web/build.sh`) under load < ~6 → Node fraction; then in-browser A/B ≥5 pairs. Ship only ≥5% pair-consistent.
2. Quiet-window retests (load < ~6, ≥5 pairs, ship only pair-consistent): param template, rowbuf expansion.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-75 verdicts (2026-12-11) + iteration-76 queue

| # | Probe | Verdict |
|---|---|---|
| P149 | Param-template quiet retest (5 pairs) | **REJECTED** — medians 12.300 vs 12.270 s CPU (−0.2%), pairs flip sign, all \|Δ\| ≤1.3%, eff-clean. NO-GO inside noise; iteration-14 verdict confirmed decisively. Closed. |
| P150 | Rowbuf quiet retest | Not run (load 7.0 at window end) — stays queued. |

Iteration-76 queue (in order):
1. Rowbuf quiet retest (load < ~6, ≥5 pairs, ship only pair-consistent): `bench_unchanged` baseline vs `/tmp/ms-rowbuf-variant`.
2. Web counter-variant build (steps/tick counters, `web/build.sh`) under load < ~6 → Node fraction; then in-browser A/B ≥5 pairs. Ship only ≥5% pair-consistent.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-76 verdicts (2026-12-11) + iteration-77 queue

| # | Probe | Verdict |
|---|---|---|
| P151 | Rowbuf quiet retest | Gate-skipped (load spiked 13.9→16.1 1-min during watch; 12.3 at record). Stays queued first. |

Iteration-77 queue (in order):
1. Rowbuf quiet retest (load < ~6, ≥5 pairs, ship only pair-consistent): `bench_unchanged` baseline vs `/tmp/ms-rowbuf-variant`.
2. Web counter-variant build (steps/tick counters, `web/build.sh`) under load < ~6 → Node fraction; then in-browser A/B ≥5 pairs. Ship only ≥5% pair-consistent.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-77 verdicts (2026-12-11) + iteration-78 queue

| # | Probe | Verdict |
|---|---|---|
| P152 | Rowbuf quiet retest | Gate-skipped (60 s watch 11.6→8.9 1-min, above ~6 gate). Stays queued first. |

Iteration-78 queue (in order):
1. Rowbuf quiet retest (load < ~6, ≥5 pairs, ship only pair-consistent): `bench_unchanged` baseline vs `/tmp/ms-rowbuf-variant`.
2. Web counter-variant build (steps/tick counters, `web/build.sh`) under load < ~6 → Node fraction; then in-browser A/B ≥5 pairs. Ship only ≥5% pair-consistent.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-78 verdicts (2026-12-11) + iteration-79 queue

| # | Probe | Verdict |
|---|---|---|
| P153 | Rowbuf quiet retest | Gate-skipped (60 s watch flat 7.9–8.5 1-min, above ~6 gate). Stays queued first. |

Iteration-79 queue (in order):
1. Rowbuf quiet retest (load < ~6, ≥5 pairs, ship only pair-consistent): `bench_unchanged` baseline vs `/tmp/ms-rowbuf-variant`.
2. Web counter-variant build (steps/tick counters, `web/build.sh`) under load < ~6 → Node fraction; then in-browser A/B ≥5 pairs. Ship only ≥5% pair-consistent.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-79 verdicts (2026-12-11) + iteration-80 queue

| # | Probe | Verdict |
|---|---|---|
| P154 | Rowbuf quiet retest | Gate-skipped (60 s watch 8.1→10.1→9.5 1-min, above ~6 gate). Stays queued first. |

Iteration-80 queue (in order):
1. Rowbuf quiet retest (load < ~6, ≥5 pairs, ship only pair-consistent): `bench_unchanged` baseline vs `/tmp/ms-rowbuf-variant`.
2. Web counter-variant build (steps/tick counters, `web/build.sh`) under load < ~6 → Node fraction; then in-browser A/B ≥5 pairs. Ship only ≥5% pair-consistent.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-80 verdicts (2026-12-11) + iteration-81 queue

| # | Probe | Verdict |
|---|---|---|
| P155 | Rowbuf quiet retest | Gate-skipped (60 s watch 11.6→9.5→9.0 1-min, above ~6 gate). Stays queued first. |

Iteration-81 queue (in order):
1. Rowbuf quiet retest (load < ~6, ≥5 pairs, ship only pair-consistent): `bench_unchanged` baseline vs `/tmp/ms-rowbuf-variant`.
2. Web counter-variant build (steps/tick counters, `web/build.sh`) under load < ~6 → Node fraction; then in-browser A/B ≥5 pairs. Ship only ≥5% pair-consistent.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-81 verdicts (2026-12-11) + iteration-82 queue

| # | Probe | Verdict |
|---|---|---|
| P156 | Rowbuf quiet retest | Gate-skipped (60 s watch 7.5–10.2 1-min, above ~6 gate). Stays queued first. |

Iteration-82 queue (in order):
1. Rowbuf quiet retest (load < ~6, ≥5 pairs, ship only pair-consistent): `bench_unchanged` baseline vs `/tmp/ms-rowbuf-variant`.
2. Web counter-variant build (steps/tick counters, `web/build.sh`) under load < ~6 → Node fraction; then in-browser A/B ≥5 pairs. Ship only ≥5% pair-consistent.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-82 verdicts (2026-12-11) + iteration-83 queue

| # | Probe | Verdict |
|---|---|---|
| P157 | Rowbuf quiet retest | Gate-skipped (60 s watch 11.5–14.8 1-min, above ~6 gate). Stays queued first. |

Iteration-83 queue (in order):
1. Rowbuf quiet retest (load < ~6, ≥5 pairs, ship only pair-consistent): `bench_unchanged` baseline vs `/tmp/ms-rowbuf-variant`.
2. Web counter-variant build (steps/tick counters, `web/build.sh`) under load < ~6 → Node fraction; then in-browser A/B ≥5 pairs. Ship only ≥5% pair-consistent.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-83 verdicts (2026-12-11) + iteration-84 queue

| # | Probe | Verdict |
|---|---|---|
| P158 | Rowbuf quiet retest | Gate-skipped (60 s watch eased 9.8→7.1 1-min, above ~6 gate). Stays queued first. |

Iteration-84 queue (in order):
1. Rowbuf quiet retest (load < ~6, ≥5 pairs, ship only pair-consistent): `bench_unchanged` baseline vs `/tmp/ms-rowbuf-variant`.
2. Web counter-variant build (steps/tick counters, `web/build.sh`) under load < ~6 → Node fraction; then in-browser A/B ≥5 pairs. Ship only ≥5% pair-consistent.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-84 verdicts (2026-12-11) + iteration-85 queue

| # | Probe | Verdict |
|---|---|---|
| P159 | Rowbuf quiet retest | Gate-skipped (watch eased 7.3→6.4 1-min then spiked 9.3; no sustained sub-6 window). Stays queued first. |

Iteration-85 queue (in order):
1. Rowbuf quiet retest (load < ~6, ≥5 pairs, ship only pair-consistent): `bench_unchanged` baseline vs `/tmp/ms-rowbuf-variant`.
2. Web counter-variant build (steps/tick counters, `web/build.sh`) under load < ~6 → Node fraction; then in-browser A/B ≥5 pairs. Ship only ≥5% pair-consistent.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-85 verdicts (2026-12-11) + iteration-86 queue

| # | Probe | Verdict |
|---|---|---|
| P160 | Rowbuf quiet retest | Gate-skipped (60 s watch eased 9.3→8.2 1-min, above ~6 gate). Stays queued first. |

Iteration-86 queue (in order):
1. Rowbuf quiet retest (load < ~6, ≥5 pairs, ship only pair-consistent): `bench_unchanged` baseline vs `/tmp/ms-rowbuf-variant`.
2. Web counter-variant build (steps/tick counters, `web/build.sh`) under load < ~6 → Node fraction; then in-browser A/B ≥5 pairs. Ship only ≥5% pair-consistent.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-86 verdicts (2026-12-11) + iteration-87 queue

| # | Probe | Verdict |
|---|---|---|
| P161 | Rowbuf quiet retest | Gate-skipped (60 s watch 11.1–14.8 1-min, above ~6 gate). Stays queued first. |

Iteration-87 queue (in order):
1. Rowbuf quiet retest (load < ~6, ≥5 pairs, ship only pair-consistent): `bench_unchanged` baseline vs `/tmp/ms-rowbuf-variant`.
2. Web counter-variant build (steps/tick counters, `web/build.sh`) under load < ~6 → Node fraction; then in-browser A/B ≥5 pairs. Ship only ≥5% pair-consistent.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-87 verdicts (2026-12-11) + iteration-88 queue

| # | Probe | Verdict |
|---|---|---|
| P162 | Rowbuf quiet retest | Gate-skipped (60 s watch 8.9–10.5 1-min, above ~6 gate). Stays queued first. |

Iteration-88 queue (in order):
1. Rowbuf quiet retest (load < ~6, ≥5 pairs, ship only pair-consistent): `bench_unchanged` baseline vs `/tmp/ms-rowbuf-variant`.
2. Web counter-variant build (steps/tick counters, `web/build.sh`) under load < ~6 → Node fraction; then in-browser A/B ≥5 pairs. Ship only ≥5% pair-consistent.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-88 verdicts (2026-12-11) + iteration-89 queue

| # | Probe | Verdict |
|---|---|---|
| P163 | Rowbuf quiet retest | Gate-skipped (watch eased 8.1→6.5 1-min, held 6.4–6.6 — near but not sustained below ~6 gate). Stays queued first. |

Iteration-89 queue (in order):
1. Rowbuf quiet retest (load < ~6, ≥5 pairs, ship only pair-consistent): `bench_unchanged` baseline vs `/tmp/ms-rowbuf-variant`.
2. Web counter-variant build (steps/tick counters, `web/build.sh`) under load < ~6 → Node fraction; then in-browser A/B ≥5 pairs. Ship only ≥5% pair-consistent.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-89 verdicts (2026-12-11) + iteration-90 queue

| # | Probe | Verdict |
|---|---|---|
| P164 | Rowbuf quiet retest | Gate-skipped (watch held 6.3–6.6 1-min — near gate, not sustained below). Stays queued first. |

Iteration-90 queue (in order):
1. Rowbuf quiet retest (load < ~6, ≥5 pairs, ship only pair-consistent): `bench_unchanged` baseline vs `/tmp/ms-rowbuf-variant`.
2. Web counter-variant build (steps/tick counters, `web/build.sh`) under load < ~6 → Node fraction; then in-browser A/B ≥5 pairs. Ship only ≥5% pair-consistent.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-90 verdicts (2026-12-11) + iteration-91 queue

| # | Probe | Verdict |
|---|---|---|
| P165 | Rowbuf quiet retest | Gate-skipped (60 s watch 7.7–8.8 1-min, above ~6 gate). Stays queued first. |

Iteration-91 queue (in order):
1. Rowbuf quiet retest (load < ~6, ≥5 pairs, ship only pair-consistent): `bench_unchanged` baseline vs `/tmp/ms-rowbuf-variant`.
2. Web counter-variant build (steps/tick counters, `web/build.sh`) under load < ~6 → Node fraction; then in-browser A/B ≥5 pairs. Ship only ≥5% pair-consistent.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-91 verdicts (2026-12-11) + iteration-92 queue

| # | Probe | Verdict |
|---|---|---|
| P166 | Rowbuf quiet retest | Gate-skipped (60 s watch eased 8.9→8.1 1-min, above ~6 gate). Stays queued first. |

Iteration-92 queue (in order):
1. Rowbuf quiet retest (load < ~6, ≥5 pairs, ship only pair-consistent): `bench_unchanged` baseline vs `/tmp/ms-rowbuf-variant`.
2. Web counter-variant build (steps/tick counters, `web/build.sh`) under load < ~6 → Node fraction; then in-browser A/B ≥5 pairs. Ship only ≥5% pair-consistent.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-92 verdicts (2026-12-11) + iteration-93 queue

| # | Probe | Verdict |
|---|---|---|
| P167 | Rowbuf quiet retest | Gate-skipped (60 s watch eased 9.6→8.1 1-min, above ~6 gate). Stays queued first. |

Iteration-93 queue (in order):
1. Rowbuf quiet retest (load < ~6, ≥5 pairs, ship only pair-consistent): `bench_unchanged` baseline vs `/tmp/ms-rowbuf-variant`.
2. Web counter-variant build (steps/tick counters, `web/build.sh`) under load < ~6 → Node fraction; then in-browser A/B ≥5 pairs. Ship only ≥5% pair-consistent.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-93 verdicts (2026-12-11) + iteration-94 queue

| # | Probe | Verdict |
|---|---|---|
| P168 | Rowbuf quiet retest | Gate-skipped (60 s watch rose 10.2→12.2 1-min, above ~6 gate). Stays queued first. |

Iteration-94 queue (in order):
1. Rowbuf quiet retest (load < ~6, ≥5 pairs, ship only pair-consistent): `bench_unchanged` baseline vs `/tmp/ms-rowbuf-variant`.
2. Web counter-variant build (steps/tick counters, `web/build.sh`) under load < ~6 → Node fraction; then in-browser A/B ≥5 pairs. Ship only ≥5% pair-consistent.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-94 verdicts (2026-12-11) + iteration-95 queue

| # | Probe | Verdict |
|---|---|---|
| P169 | Rowbuf quiet retest | Gate-skipped (60 s watch 9.1–10.5 1-min, above ~6 gate). Stays queued first. |

Iteration-95 queue (in order):
1. Rowbuf quiet retest (load < ~6, ≥5 pairs, ship only pair-consistent): `bench_unchanged` baseline vs `/tmp/ms-rowbuf-variant`.
2. Web counter-variant build (steps/tick counters, `web/build.sh`) under load < ~6 → Node fraction; then in-browser A/B ≥5 pairs. Ship only ≥5% pair-consistent.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-95 verdicts (2026-12-11) + iteration-96 queue

| # | Probe | Verdict |
|---|---|---|
| P170 | Rowbuf quiet retest | Gate-skipped (60 s watch eased 9.4→7.8 1-min, above ~6 gate). Stays queued first. |

Iteration-96 queue (in order):
1. Rowbuf quiet retest (load < ~6, ≥5 pairs, ship only pair-consistent): `bench_unchanged` baseline vs `/tmp/ms-rowbuf-variant`.
2. Web counter-variant build (steps/tick counters, `web/build.sh`) under load < ~6 → Node fraction; then in-browser A/B ≥5 pairs. Ship only ≥5% pair-consistent.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-96 verdicts (2026-12-11) + iteration-97 queue

| # | Probe | Verdict |
|---|---|---|
| P171 | Rowbuf quiet retest | Gate-skipped (watch held ~7.8 1-min then spiked 11.0; above ~6 gate). Stays queued first. |

Iteration-97 queue (in order):
1. Rowbuf quiet retest (load < ~6, ≥5 pairs, ship only pair-consistent): `bench_unchanged` baseline vs `/tmp/ms-rowbuf-variant`.
2. Web counter-variant build (steps/tick counters, `web/build.sh`) under load < ~6 → Node fraction; then in-browser A/B ≥5 pairs. Ship only ≥5% pair-consistent.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-97 verdicts (2026-12-11) + iteration-98 queue

| # | Probe | Verdict |
|---|---|---|
| P172 | Rowbuf quiet retest | Gate-skipped (60 s watch 8.1–9.8 1-min, above ~6 gate). Stays queued first. |

Iteration-98 queue (in order):
1. Rowbuf quiet retest (load < ~6, ≥5 pairs, ship only pair-consistent): `bench_unchanged` baseline vs `/tmp/ms-rowbuf-variant`.
2. Web counter-variant build (steps/tick counters, `web/build.sh`) under load < ~6 → Node fraction; then in-browser A/B ≥5 pairs. Ship only ≥5% pair-consistent.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-98 verdicts (2026-12-11) + iteration-99 queue

| # | Probe | Verdict |
|---|---|---|
| P173 | Rowbuf quiet retest | Gate-skipped (60 s watch 7.7–10.3 1-min, above ~6 gate). Stays queued first. |

Iteration-99 queue (in order):
1. Rowbuf quiet retest (load < ~6, ≥5 pairs, ship only pair-consistent): `bench_unchanged` baseline vs `/tmp/ms-rowbuf-variant`.
2. Web counter-variant build (steps/tick counters, `web/build.sh`) under load < ~6 → Node fraction; then in-browser A/B ≥5 pairs. Ship only ≥5% pair-consistent.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Iteration-99 verdicts (2026-12-11) + iteration-100 queue

| # | Probe | Verdict |
|---|---|---|
| P174 | Rowbuf quiet retest | Gate-skipped (watches 8.3–10.3 1-min, above ~6 gate). Stays queued first. |

Iteration-100 queue (in order):
1. Rowbuf quiet retest (load < ~6, ≥5 pairs, ship only pair-consistent): `bench_unchanged` baseline vs `/tmp/ms-rowbuf-variant`.
2. Web counter-variant build (steps/tick counters, `web/build.sh`) under load < ~6 → Node fraction; then in-browser A/B ≥5 pairs. Ship only ≥5% pair-consistent.
3. AS/VM retests of shipped items (zlib, hashers×3, tuple) when hardware available.
4. Allocator when fetchable. A6 GUI verification.
5. A5/A1/A2 (L). C9/D10/bytecode DEFERRED.
6. Standing rule: effects ≤4% are unresolvable on this host; ≥1M gates stand.

## Cleanup pass verdicts (2026-12-11) — not a perf iteration

| Item | Verdict |
|---|---|
| Dead-code audit (workspace check) | Zero warnings outside 3 `allow(dead_code)` sites; 2 genuinely dead deleted (`distinct_bytes`, web `Scene.name`), 1 kept (`Voice.gain` liveness), 3 dead test helpers + 2 unused imports deleted (`probe_dump.rs`). |
| Broken example | `bench_message_box` fixed (cursor-helper stubs); compiles again. |
| Split (conservative) | `main.rs` inline tests (~298 lines) → `src/main/tests.rs`; 21/21 pass. |
| Split (aggressive, user-directed) | `world.rs` 3,531 → `world/` (mod.rs 856 + 12 concern files); `builtins.rs` 2,283 → 1,718 + `builtins_actions.rs` 952 (42 `action_*` arms delegated; unknown-name error identical). Zero call-site changes. BEFORE bench_frames median 4.7 ms/frame (load ~8–11) vs AFTER 5.1 (load 29–31, minima 3.9 vs 3.2 overlap) — no resolvable delta, as expected for a mechanical split. Parity suites green modulo exe gates. |
| Clean-code pass (2026-12-12) | Audit of 986 fns; docs on world submodules + public gaps (`Phase`, `Op` variants, `Value`, `Flags`, `table`); 5 type aliases (`type_complexity` 22 → 4); seam extractions `input_events()`/`seed_candidates()`/`read_var_triples()`; dispatchers (`call`, `exec`, `present`) deliberately left whole. Suites green modulo exe gates; bench unresolvable at load 112. |
| Regression bench + cleanup 2 + tests (2026-12-12) | `bench_frames` min 4.2 inside historical band @ ~5× load — no regression. Pass-1 `s.reset()` duplication fixed. Aliases `SavedInstance`/`DrawRect`/`PhaseObjectList`/`BlobCache`, `TileRow` pub (type_complexity 8 → 2). +29 component tests green. |
| Goal loop (user, 7 h) | Find genuine cleanup/optimisation/test work only; measure before acting; stop after 10 consecutive empty audits. Baseline audits below as they land. |
| Goal loop 1 (2026-12-12): audit sweep | Full clippy/warning/doc/dead-code/test-gap sweep: no coverage holes (every module has a test file); lib warnings fixed (`dispatch` import, dead `u32_at` param in `read_var_triples`). `cargo fix` cleared tests/examples cosmetics (17 needless-`mut` → 0). |
| Goal loop 2 (2026-12-12): residual polish | Duplicated `#[test]` attr (gmvm value.rs), dead `first` binding (room_colour), dead `h`/`comb` assignments in mkboot probes, scope.rs mut corrected per-site. Workspace: 0 errors, remaining warnings only platform-cfg stubs + example-only items. Touched suites green (scope 6, value 9, room_colour 1). |
| Goal loop 3 (2026-12-12): backlog re-check | Order-of-work items are shipped (C1/C10/A3), dropped-after-measurement (C10 lazy), or gate-blocked: rowbuf retest + web probe need load < ~6 (now ~67); AS/VM retests need hardware. No backlog item is actionable without quiet-host evidence. |
| Goal loop 4 (2026-12-12): phase-ratio probe | `bench_phases` with timing at load ~67: step 22.6%, draw 40.0%, collision 17.2% of phase sum — collision share identical to census (17.2%), draw/step in-band. Absolutes load-inflated (24.2 ms vs 2.8 ms census). No disproportionate phase regression; no optimisation attempted under the ≤4%-unresolvable rule. |
| Goal loops 5–9 (2026-12-12) | L5 stale path refs in comments: none (split left no stale pointers). L6 doc accuracy: `builtins_actions` header claimed "tries first" — routing is literals-then-guard; corrected. L7 timing-mark survival after `input_events` extraction: intact (line 376; phases bench shows live input-events time). L8 `cargo doc`: 2 broken intra-doc links in mkdata usage text — escaped. L9 fmt drift from hand patches: reformatted, clean. All touched suites green. Consecutive-empty count: 0. |
| Goal loops 10–11 (2026-12-12) | L10 dead public API deleted (`is_dead_self`, `object_is_enemy`, plural `settle_spawned_actors`, `version_codes`); `data_file_dirs` private. L11 pre-existing HEAD failure fixed: null-`other` distance sentinel -1 → 1e6 (`FUN_0055b438`), bisected at HEAD first. 48/48 + 25/25 green. Consecutive-empty: 0. |
| Goal loops 12–14 (2026-12-12) | L12 full sweep (8 crates, exe gates skipped): only the L11 distance bug + `dump_rust_payload` exe gate — otherwise clean. L13 shell/example audit: web exports all JS-called; probe examples are ledger tooling — empty. L14 panic-surface audit: 13 lib unwrap/expect sites, 11 length/invariant-proven; `host.rs` object_get/object_set expectations hardened to graceful fallbacks (behaviour-preserving). Verified 48/25/25. Consecutive-empty: 1 (L13). |
| Goal loops 15–25 (2026-12-12) | Empty: L15 long lines (1 debug eprintln), L16 ignored/tautological tests (none), L17 dependency hygiene (miniz live for deflate; lean otherwise), L19 performance.md provenance (verbatim from results), L22 shell method drift (platform shapes), L24 web↔desktop VK equivalence (0 mismatches). Accepted: L18 `Box::leak` error strings (13 sites, rare paths, gmvm Error API shape — widening not justified). Deferred-real: L20 web↔mobile shell duplication (~242 lines, longest run 18) — shared-core extraction needs both platform toolchains to verify; recorded, not forced. Fixes: L23 web `parse_pack` ungated to crate root + first host tests (round-trip/reject); L25 mobile `vk_code` first test (desktop-parity values, modifier folding). Consecutive-empty: 6, pending L21 clean sweep (bg_168). |
| Goal loops 26–28 (2026-12-12) | L26 gmsnd sweep: `MAX_MUSIC_NAME` demoted private (internal use only; `Table::name_too_long` stays pub, 3 callers). L27 gmgfx sweep: `Renderer::invalidate_skip`/`ops_parallel` demoted private (internal callers only). L28 gmvm/gmdata sweep: `Signal`, `ARGUMENT_SLOTS`, `MAX_DEPTH`, `Parser`, `Scope::return_frame` demoted; dead alias `SPRITE_RECORD_VERSION` deleted; fallout unused imports cleaned (`VERSION_CODES`, `SPRITE_VERSION`). Version consts + `SectionInfo` kept pub (format contract / pub-API return type). All suites green. Consecutive-empty: 0. |
| Goal loops 29–30 (2026-12-12) | L29 mkboot sweep: `*_shared` accessors verified used; `BootState` is pub `boot_once` return type — both kept, empty. L30 gmrt sweep: `run_actions` + `view::follower` demoted private (internal/test-module callers); save-format magics demoted private; dead `UserVars` alias deleted; `SavedInstance`/`DrawRect`/`SharedEvents` kept pub (pub-API types). Suites green. Consecutive-empty: 0. |
| Goal loops 29–33 (2026-12-12) | L29 mkboot sweep empty (keepers verified). L30 gmrt sweep: `run_actions`/`follower`/save magics demoted, `UserVars` deleted. L31 doc re-sweep after demotions: clean. L32 convergence sweep: only verified keepers remain (pub-API types, version consts, `*_shared`, `BootState`). L33 clippy safe-classes fixed: clone-on-Copy ×4, needless-borrow ×4 (save.rs), hex grouping ×3 — all zero now; deliberate classes (`chunks_exact`, casts, `div_ceil`/`is_multiple_of` rewrites in hot paths) untouched. Suites green. Consecutive-empty: 1 (L31) + L32 pending sweep verdict. |
| Goal loops 34–36 (2026-12-12) | L34 deferred/workaround comment markers: 3 hits, all legitimate descriptive uses — empty. L35 unsafe audit: 43 sites, FFI + two clusters (`inflate` set_len, `MutInstance` phantom borrow); both clusters already carry SAFETY comments except `Drop`'s raw deref and the AAudio callback buffer — notes added. L36 doc factual spot-checks (object counts, iteration header, performance.md provenance): consistent — empty. Consecutive-empty: 2 (L34, L36; L35 non-empty between). |
| Goal loops 37–42 (2026-12-12) | L37 clippy safe-classes closed (`values()` iteration in audit example; loop-rewrite suggestions declined — parser/audio_decode loop forms clearer and safer). L38 lib-only workspace sweep: clean. L39 test-name/allow audit: empty (1 short probe name; 5 deliberate too-many-arg allows). L40 diff sanity: clean. L41 error-swallow sweep: 21 sites, all deliberate (gated debug block, best-effort mkdir, unused-param silences). L42 two unjustified `let _ =` silences given one-line reasons (health-bar colour, instance var name). Consecutive-empty: 2 (L39, L41) — L40/L42 non-empty micro-fixes between. |
| Goal loops 43–45 (2026-12-12) | L43 magic-number sweep: RNG LCG step (duplicated ×2 in random/random_real) extracted to `next_rng()`; distance sentinel literal documented in place. Colour-table literals are the table. L44 workspace config: uniform edition inheritance — empty. L45 stale doc pointers: `docs/parity-audit.md` cited pre-split lines (`world.rs:1006`, `builtins.rs:875/958/163`, `interp.rs:348`) — repointed to current locations, historical ref preserved parenthetically. Consecutive-empty: 0. |
| Goal loop 46 (2026-12-12) | `performance.md`/`optimization-backlog.md` cited deleted `gmrt/src/world.rs` in 7 places — repointed to `world/{bbox,eval,objects,instances,spawn,mod}.rs` homes (grep-verified). Remaining `builtins.rs` citations verified accurate. |
| Goal loops 47–48 (2026-12-12) | L47 doc-tests: none exist (0 across workspace) — no example-rot surface. L48 convergence battery: fmt drift + 1 useless comparison (`u32 >= 0` dead guard in pixel_opt_probe) found and fixed; battery now fully clean (0 errors, 0 non-cfg warnings, 0 doc warnings, fmt/diff clean). Consecutive-empty: 1 (L47). |
| Goal loops 49–53 (2026-12-12) | L49 twin/oracle untouched check: clean. L50–51 extraction seam reviews (collision seed, input_events warped conversions ×8, save triples): clean. L52 builtins delegation seam: pattern-set diff vs HEAD shows 0 lost arms (4 apparent losses are multi-line pattern heads; `hspeed` was never a pattern — probe expectation corrected, verified by grep). L53 `follower` demotion fallout (dead-code warning in lib build) fixed with `#[cfg(test)]`. Probe example removed. Consecutive-empty: 3 (L49–51), reset by L53. |
| GameMaker references | All 42 are parity comments (y-down, inclusive edges, runner semantics) — kept as documentation. `twin/` oracle untouched. |
| Goal loops 54–62 (2026-12-12) | Empty: L54 duplicated-constant sweep (`VERSION_CODES` vs record versions — distinct semantics, kept), L55 surface suites green, L57 convergence battery clean, L58 README paths verify, L59 tools py_compile clean, L61 gitignore adequate. Non-empty: L56 cfg-gated `Instance` import in view.rs; L60 stray 8-byte `cq` ar fragment at repo root — pre-existing untracked debris, flagged only (not mine to delete silently); L62 edited-suites re-verification all green. Formal consecutive-empty count: 1 (L61), after L60. |
| Goal loops 63–71 (2026-12-12) | Empty audits: L63 crate-root surfaces clean; L64 workspace manifest minimal/defaults; L65 `bench_synth` allocation gate exact at 10,474 B/frame (zero drift from today's edits); L66 repaired `bench_message_box` runs, parity self-check passes; L67 superpowers plan/spec docs accurately referenced; L68 mobile 7/7 + mkdata clean; L69 gmdata/gmgfx suites green modulo exe gates; L70–71 chunk sweep (gmvm/gmsnd/mkdata clean; mkboot 5 decode-gate exe failures only). Full-workspace single-run sweep times out at 1800 s under foreign load with zero failure lines in partial output; per-crate chunks cover it. Consecutive-empty: 8. |
| Goal loops 72–73 (2026-12-12) — STOP | L72 debug-macro sweep: zero `dbg!`/`todo!`/`unimplemented!`/`unreachable!`/`panic!` in lib code. L73 convergence battery + gmdata modulo gates: clean (0 errors/unused/unresolved, fmt/diff clean). Consecutive-empty audits L63–73 = 10 → stop rule met per user instruction. Deferred-real remains: web↔mobile shared-core extraction (L20, needs both toolchains); rowbuf/web probes (load-gated). |
| Goal loop FINAL (2026-12-12) | 10 consecutive empty audits reached (L63, L64, L65, L66, L67, L68, L69, L70, L71/L72, L73). Goal closed. Session totals: 3 clean-code/restructure passes, 1 pre-existing bug fixed (distance sentinel), 4 dead APIs deleted, ~20 demotions, 29+3 new tests, allocation gate exact, zero perf regression. |
| Device-opt pass (2026-12-12) | PGO unblocked-but-no-gain (bundled profdata v23; coverage profile not IR-level); target-cpu=native + LTO=fat inside noise — no profile shipped. SHIPPED: AVX2 present kernel (106.9 µs/present @640×480, byte-test), web zero-step present skip, mobile/web signature-skip arming, wasm +simd128, wasm parse_pack E0603 fix. Atlas/PNG + serde rows NONSENSE for this tree (measured). Full evidence: optimization-results.md device-opt section + rejected-ledger row. |

Iteration-100 queue unchanged (rowbuf retest first; web probe second).


## Platform seams audit (iteration-1 scout, done inline 2026-12-11)

Read-only inventory for iteration-2 queue. `Scout` subagent failed to
start (no model configured for that role); audit done by coordinator.

| Platform | Seam (file:line) | Current state | Next probe | Blocker |
|---|---|---|---|---|
| macOS | `crates/monkeystory/src/main.rs:826` `metal_view_draw` (cfg macos), `:661-668` A6 flags, `:740-817` paused MTKView + fps cap, `:1028-1035` QoS | Paused view, draw-on-demand, A6 shipped pass 23 unverified on hardware | First GUI run on this Mac verifies A6 + QoS; time present path under isolation (record GPU competitors) | GUI session needed |
| Windows | `main.rs:1226-1245` `set_os_cursor_visible` (per-HWND `SetCursor`), `:1194-1210` live `GetCursorPos` poll, `:885-910` hide/move hidden window | Per-handle cursor (no counter leak, §8c); window hidden until first picture | GUI retest on Windows hardware | Windows box |
| Android | `crates/monkeystory-mobile/src/lib.rs:679-689` softbuffer `buffer_mut`→`present`, `ControlFlow::WaitUntil` (Poll fixed pass 22); `aaudio.rs` + `audio_decode.rs:72` `DecodeCache`; `audio_mixer.rs` CPU mix | Present converts canvas→buffer per frame (A7 open); D19 decode cache shipped | A7: compose straight into softbuffer memory; C9 music streaming | Real device |
| Web | `crates/monkeystory-web/src/lib.rs:493` BGRA→RGBA swizzle into reusable buffer, `putImageData`; no threads (ledger §8b) | Swizzle copy per frame; rAF cap-3 accumulator | Browser profile: swizzle share + thread feasibility (COOP/COEP) | Real browser |
| Desktop audio | `crates/gmsnd/src/backend_rodio.rs:46` `Decoder::new(BufReader<File>)` streams from disk; `:82` `Cursor<Arc<[u8]>>` for effects (D12) | Music streams (no whole-track decode); effects zero-copy | None open; D19-equivalent already desktop-native | — |
| cfg surface | `main.rs` macos×10 / windows×11 cfg sites; mobile android×3 | Metal/Windows helpers stubbed off-platform (`:865-878`) | Cross-compile checks in CI-shaped runs (windows-gnu target, apple-darwin) | — |