# Optimization Loop Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Run a never-ending parallel-subagent optimization loop: baseline this Mac, probe the ledger's DEFERRED items with Mac evidence, record every verdict with numbers.

**Architecture:** Probe-first. Each idea gets a self-contained example harness under `crates/<crate>/examples/probe_<name>.rs` (existing convention) or an env-only build variant; timing runs serialized by the coordinator; verdicts land in `docs/optimization-rejected.md` in the same change set.

**Tech Stack:** Rust workspace, existing harnesses (`bench_phases`, `bench_frames`, `bench_synth`, `--headless=N`), `/usr/bin/time -l` for RSS. Offline cargo cache only (no new network deps without noting it).

**Spec:** `docs/superpowers/specs/2026-12-11-optimization-loop-design.md`

## Global Constraints

- Strict 30 Hz parity; drawing changes byte-identical (fingerprints + `gpu_parity`). ≥1M-pixel gates stay without Mac evidence at 640×480/640×550/1300×550.
- Lossless only; no transparent-RGB zeroing. Never land LTO/PGO/jemalloc/A1/A5/A2/C9/D10/bytecode/`blobs.pack` without their own Mac/device evidence pass.
- Every probe updates `docs/optimization-rejected.md` + §7 line in the same change set; shipped items also update `docs/performance.md` + `docs/optimization-results.md`.
- Ceilings on post-pass-18 remainder only. VM absolutes never quoted as Mac ms.
- Never commit or push unless explicitly asked.

## Review Focus

- A "win" measured while load average > 4 is noise, not evidence — record load with every number.
- A faster decoder that changes output bytes by one bit is a parity break, not a win — byte-compare every decode path.
- An allocator/LTO win on bench_frames that regresses boot or RSS is not a ship — check all three surfaces.
- A probe harness that diverges from the production path (different buffer, different flags) measures nothing — reuse production functions where they exist.
- gpu_parity BLOCKED on a headless/no-adapter box must stay BLOCKED-labelled, never passed on tree evidence.

---

### Task 1: Mac baseline

**Files:**
- No code changes. Uses existing harnesses.

**Interfaces:**
- Consumes: `gamedata/` tree at repo root (49 MB, present).
- Produces: baseline rows in `docs/optimization-loop.md` (phases, bench_frames frame time, boot-to-first-frame, peak RSS @300 frames, per-frame alloc).

- [ ] **Step 1: Build harnesses fresh on this Mac**
  Run: `cargo build --release -p gmrt --example bench_phases --example bench_frames --example bench_synth -p gmgfx --example bench_present --no-default-features`
  Expected: exit 0. (Stale binaries in target/ do not count as this-Mac evidence until rebuilt.)
- [ ] **Step 2: Phase breakdown, min-of-3**
  Run: `for i in 1 2 3; do MONKEYSTORY_FRAME_TIMING=1 ./target/release/examples/bench_phases; done`
  Expected: three phase tables; record median per phase. Note `uptime` load.
- [ ] **Step 3: Boot + RSS**
  Run: `/usr/bin/time -l ./target/release/monkeystory gamedata --headless=300` (adjust to the binary's actual arg shape if `--headless=300` differs; use `bench_frames`+`mem_profile` equivalents only if headless mode is absent — check `--help` first)
  Expected: max RSS line recorded; boot time from `--headless=1` min-of-5.
- [ ] **Step 4: Per-frame allocation**
  Run: `./target/release/examples/bench_synth`
  Expected: B/frame figure for 600-instance synthetic.

### Task 2: zlib probe (DEFERRED, Mac retest explicitly allowed)

**Files:**
- Create: scratch crate under `/tmp` (not kept) OR `crates/mkboot/examples/probe_zlib_mac.rs` if it needs workspace deps; prefer scratch crate in /tmp with path/cache deps `miniz_oxide = "0.8"`, `flate2`, `zlib-rs = "0.6"` — all present in `~/.cargo/registry/cache`.
- Corpus: `gamedata/blobs/*` (2,308 files) + inflate each.

**Interfaces:**
- Consumes: ledger §4 zlib-rs row (VM: miniz 203.2/183.4/136.5 MB/s vs flate2 176.1/111.1/69.3 best-of-3-trial pattern).
- Produces: Mac MB/s per decoder (min-of-3 full-corpus passes), bit-identical yes/no per decoder.

- [ ] **Step 1: Write probe** — inflate every blob with each decoder, hash outputs (FNV or sha via std DefaultHasher is fine for equality within the probe), assert all three hashes equal per blob; time each decoder over the full corpus, 3 trials, report min + median MB/s.
- [ ] **Step 2: Run interleaved** on a quiet-ish moment; record load.
- [ ] **Step 3: Verdict** — if zlib-rs ≥10% faster than miniz on Mac with identical bytes: candidate SHIP (separate change, own commit set). Else amend ledger row with Mac numbers (DEFERRED→REJECTED on both archs, or note Intel-vs-AS split honestly).

### Task 3: Allocator probe (DEFERRED)

**Files:**
- Create: `crates/gmrt/examples/probe_alloc_mac.rs` variants are messy in-workspace; preferred: copy-tree build in /tmp worktree with a one-line `#[global_allocator]` in bench binary only. If `mimalloc` crate is not in the offline cache, record BLOCKED-offline in ledger and stop (do not fetch silently — check `ls ~/.cargo/registry/cache/*/ | grep mimalloc` first; same for `tikv-jemallocator`).

**Interfaces:**
- Consumes: bench_frames + bench_synth as the workload (production code untouched in probe tree).
- Produces: frame ms + B/frame + peak RSS per allocator (system baseline from Task 1).

- [ ] **Step 1: Check offline availability** of mimalloc / jemalloc crates.
- [ ] **Step 2: Build probe variants** in a /tmp worktree (never the main tree): system (baseline rerun), mimalloc, jemalloc if available. Interleave runs.
- [ ] **Step 3: Verdict** — ship only if ≥5% frame win AND no RSS regression AND ≥1M-gate-relevant shapes re-checked; else ledger row with numbers.

### Task 4: LTO env-only A/B (DEFERRED)

**Files:**
- No file changes: `CARGO_PROFILE_RELEASE_LTO=fat cargo build --release ...` env override only.

**Interfaces:**
- Consumes: bench_frames binary built both ways.
- Produces: interleaved frame-time pair (build time recorded too).

- [ ] **Step 1: Build** bench_frames default and with `CARGO_PROFILE_RELEASE_LTO=fat` (separate target dirs to avoid clobber).
- [ ] **Step 2: Interleave** 3 runs each, min-of-3.
- [ ] **Step 3: Verdict** — ≥5% win → propose profile change as its own pass (PGO after). Else ledger amend. Build-time cost noted either way.

### Task 5: Fingerprint hash Mac rerun (VM-rejected xxh3 half)

**Files:**
- Create: `crates/gmgfx/examples/probe_fingerprint_mac.rs` — current `Canvas::fingerprint` (FNV-1a words) vs a hand-copied xxh3-64 implementation in the probe (or `xxhash-rust` if cached) vs plain word-sum/xor-fold sanity variants. Corpus: real 640×480 and 1300×550 canvas buffers (fill from bench_present-shaped data or a real composed frame if cheap).

**Interfaces:**
- Consumes: `gmgfx::canvas::Canvas::fingerprint` (production fn, called directly).
- Produces: µs/hash per variant at both sizes; sensitivity spot-check (tail byte flip detected by every variant).

- [ ] **Step 1: Write probe;** verify each variant detects single-byte flips at head/middle/tail (the property the tail-hash tests pin).
- [ ] **Step 2: Run** min-of-5 per size.
- [ ] **Step 3: Verdict** — only propose changing production hash if ≥2× faster on Mac AND flip-sensitivity holds; note collision-quality tradeoff explicitly (fingerprint is same-run only, never persisted — see canvas.rs doc comment).

### Task 6: Record + hand off

**Files:**
- Modify: `docs/optimization-rejected.md` (rows + §7 lines for every probe), `docs/optimization-results.md` (iteration-1 pass entry with Mac baseline + probe table), `docs/performance.md` (only if something ships), `docs/optimization-loop.md` (state).

- [ ] **Step 1: Ledger updates** — one row per probe, verbatim numbers with shape/run-count/load, probe pointer.
- [ ] **Step 2: Loop state doc** — baseline table, verdicts, next queue (Apple Silicon retests, Windows GUI check, Android device items C9/Audio, browser profile for wasm threads).
- [ ] **Step 3: Verify** — `cargo test -p gmgfx -p gmrt --no-default-features` spot suite passes; `git status` shows only intended files; no scratch left in tree.

## Self-Review

- Spec coverage: loop protocol ✓ (Tasks 1–6), metrics table ✓ (Tasks 1–3 + present-bytes note in loop doc), platform matrix ✓ (Task 6 next-queue), DEFERRED scope ✓ (Tasks 2–5).
- Type consistency: probe names follow existing `probe_*.rs` convention; binary paths match workspace examples layout.
- Review Focus items each owned: load recording (Task 1), byte-identity (Task 2), multi-surface ship gate (Tasks 3–4), production-fn reuse (Task 5), BLOCKED labelling (Task 6).
- Proportion: plan ≈ spec length; no code bodies dictated beyond probe requirements.
