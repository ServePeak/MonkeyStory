# MonkeyStory Rust Port — Execution Plan (full-coverage edition)

This plan executes `identical-port-spec.md`. The spec defines the goal and
gates; this document is the order of work. Both supersede the previous
parity-plan scope ("fix the two known divergences"): that scope is closed
(audit items 1–5 done); the remaining mandate is total function coverage.

## Phase 1 — Track A: the C twin (dependency order, wave-parallel)

The C twin is the keystone: it is the offline oracle that makes "transcribed,
not re-implemented" checkable on every platform, and it forces the
decompilation to be read in full. Build order is dependency order from
`calls.csv`, starting where the port already has identified semantics:

| Stage | Deliverable | Verified by |
| --- | --- | --- |
| A1 | Twin skeleton: entry, memory, the Delphi types (`decompile/out/delphi_classes.json` → C structs), the function table | twin compiles standalone |
| A2 | Data layer: the loader chain (unshuffle → inflate → stream → per-resource readers), transcribed | twin loads the real exe's data section and prints the same resource counts as `gmdata` |
| A3 | GML VM + DnD interpreter: the bytecode dispatcher, expression evaluator, action runner | twin executes the anticheat's Begin Step with the same decisions as the port's fixed `compare()` |
| A4 | World model: instances, events, collision, motion, room transitions | twin boots the title and produces a frame buffer |
| A5 | Platform layer seams: input, audio mixer, render target — the runner's own call contracts | twin renders the journey headlessly, frames dumpable |
| A6 | The rest of the reachable set (`docs/queue.md`, 734 functions, 14 groups, smallest groups first) | each group's queue rows move to a ledger verdict |

 
## Phase 0 — certify the decompile (before any transcription wave)

"Proper decompile before migration" is a hard gate, and it is *parallel*:
the certification itself runs as subagent batches, because it is pure
per-function work with no shared state:

| Step | Work | Worker type |
| --- | --- | --- |
| P0.1 | Re-run the orphan/sweep scripts over every unaccounted `.text` range (`OrphanCode`, `SweepUndefined`, `RefillSplits`, `AddMissedEntries`) | serial, one Ghidra project |
| P0.2 | Verify each of the 12,529 functions has a decompiled `.c` with no failure marker; flag any whose C references undefined data | ≤ 32 subagents, read-only, batched by address range |
| P0.3 | The 277,368 bytes of `.text` that are neither instructions nor defined data: each range gets a verdict (code → recover, data → name it, padding → record) | subagents propose, integrator applies in Ghidra |
| P0.4 | Regenerate the inventory (`ExportAll`, `Coverage.java`, `function_ledger.py`) and commit; the ledger row count must equal the analyzed count | serial |

Exit: `docs/decompile-coverage.md` regenerates with zero unaccounted bytes and
every row carries either an assignment, a note, or a queue classification.
Until then, no transcription wave launches — a transcription of a partial
decompile is a port of the wrong program.

## Phase 1+ — transcription waves (the parallel engine)

Every wave after certification follows one shape:

1. **Integrator (this agent):** build the wave manifest — a leaf-first
   function batch from `docs/queue.md` (callees already transcribed), each
   function with its decompiled C path, the shared context files (read-only),
   and the one twin module + test file each worker owns.
2. **Subagents (≤ 32 in flight):** one manifest each. A worker transcribes
   its functions into its owned twin module, writes twin-vs-port tests,
   fills its ledger rows (address + gate), and returns the diff. It does
   not build the workspace, run formatters, or touch shared files — those
   are the integrator's, per platform parallel-work rules.
3. **Integrator:** apply diffs, resolve collisions (rare by construction),
   build once, run the full suite, record the wave's rows-per-hour in the
   ledger, commit. Any disagreement is filed as a note in `decompile/notes/`,
   never silently patched.

Sizing: the 734 reachable unnamed functions at ~32 concurrent workers is a
few waves, not a few months of serial time; the 5,530-strong unexamined set
follows as its callees complete. The serial bottleneck is honest to name: it
is *wave integration* (build + suite + ledger) and Ghidra round-trips, not
the reading.

Track B items below run inside the same discipline: B1 is a solo task
(single shared DLL), B2 is an integrator task, B3–B6 are subagent tasks
against the twin the moment their twin modules exist.

## Track B in parallel

While the twin grows, the port's existing plausible implementations are
upgraded to transcriptions, and every disagreement becomes a *filing*:
ledger row → source address → test vs twin. Known open items first:

| # | Item | Gate |
| --- | --- | --- |
| B1 | Oracle M0: the D3D8 `Present` hook DLL + injection under Wine (`tools/oracle-capture.c` is the stub) | a captured frame from the original on disk |
| B2 | Ledger enforcement in CI: unexamined ≠ 0 fails the build | the check itself |
| B3 | Upgrade `gmrt` collision + motion to transcriptions (queue groups 3, 9) | twin-vs-port unit diffs |
| B4 | RNG + timing + fixed-point bit-exactness (spec M3) | adversarial input tests |
| B5 | Audio contract (spec M5) | audio harness |
| B6 | Save byte parity (spec M7) | round-trip diff |

## Working protocol (per function, unchanged until the end)

1. Read the decompiled C; write the twin function; cite the address in the
   ledger (`docs/ledger/assignments.tsv`).
2. Write a port-side check against the twin (or the Wine oracle when the
   function is pixels/audio).
3. Classify any callees newly surfaced; repeat.
4. A function can also exit as `grouped`, `unreachable` (with the
   reachability proof committed), or `platform` — the four gates in the spec.

## Status as of 2026-11-01

- Port: 286+ tests green. The G1 codemod converted all 135 silent-skip sites;
  the exe-dependent gates now panic without `MONKEYSTORY_EXE`.
- G2 sweep: all 50 DnD actions + 59 code calls verified with distinguishing
  parameters (`actions_verify_{a,b,c}.rs`, `builtins_verify_d.rs`,
  `dnd_ops.rs`). Divergences found and fixed by the sweep:
  `action_move_contact`'s y sign, compound assignment on qualified targets
  (wrote the bare RHS — every `Monkey.x += v` lost its accumulation), and
  Set-Variable/code actions bypassing the applies-to qualifier. The
  `action_if_number` op table was re-read from the handler's own op-2 branch
  (`value < count`) and from Banana's Create, which only consumes an Ilban
  upgrade when Ilbanstatus exists; op 2 is GREATER, not the equality a dead
  alarm's menu toggle had suggested. `dnd_ops.rs` pins that table.
  The question record's "Not" checkbox is CAction+0x150 (the field the loader
  had called `tail` and ignored). It is set on 205 `action_if_object` sites, 81
  `action_if_variable` sites, 16 `action_if_number` sites and one
  `action_if_sound`. Without it Monkey 3/0's `if !place_meeting(SolidJump)`
  never armed gravity, the player stood in mid-air, and every enemy's
  `if Invincible = 1` damage guard ran on the wrong polarity. The condition
  executor now inverts per applies-to target; the old name-based Invincible
  special case is gone (`tests/events.rs`).
- Fresh-flow gate green: title → Inputname → cage through the player's own
  clicks asserts lives=1/health=100, maxhp=100, the fake-stat chase, and the
  score=314 XP zero point (`tests/fresh_flow.rs`).
- G4: the fall-through, HP/MP/XP fill, and enemy-spawn classes all have
  real-flow regression tests.
- Oracle: Wine runs the original; pixel capture blocked on the D3D8 hook
  (M0/B1).

The previous plan's four steps are all complete; this plan replaces it.

## The miss-class gates (2026-11-01)

Every parity failure the user has reported — signed decode fields, the missing
landing, HP/MP/XP bars, enemy teleporting — was **present in the decompile**
and lost between decomp and behavior, in exactly three flavors: transcription
error (`move_contact` +sin vs the runner's negation), unverified porting
(ledger said "implemented", nothing checked semantics), and untested paths
(tests reached the world via load-save and teleports, so the fresh-game
chains — creation → buff objects → fake-stat chase → bars — never ran).
Four gates close each flavor for good:

**G1 — no vacuous green.** A test that can pass without executing the code
under test is itself a defect. Rules: (a) exe-dependent tests panic, never
skip, when `MONKEYSTORY_EXE` is unset (`decode_parity.rs` precedent);
(b) every flow test asserts a positive observable state change, never merely
"ran without error"; (c) flow tests reach the world through the real user
path — fresh boot → title → play → creation → stats → world — except tests
whose subject is the save system itself.

**G2 — "implemented" is not "verified".** A ledger row may claim *verified*
only with a test whose parameters distinguish correct semantics from a
plausible wrong one: directional handlers at direction ≠ 0 (where the y-down
convention is observable — `move_contact` at 0 hides the sign bug entirely),
signed fields at negative values, comparison ops at all three codes
(`FUN_004b1910`'s switch is the table to pin). The action-surface table gains
a verified column; a handler with only a smoke test stays unverified.

**G3 — the differential oracle is the finish line.** Wine 11.0 is installed
(`/opt/local/bin/wine`) and the original renders under it via MoltenVK
(verified: process at 33% CPU, 684 MB, Vulkan extensions enumerated). This
unlocks, in order of cost: (M0) *state* — `winedbg` attach reading the
runner's known-offset globals and instance fields per frame (the decompile
gives the layout) into a JSON trace; (M1) *pixels* — `screencapture
-l<windowid>` of the Wine desktop window per frame vs the port's `--png=`
dumps; (M2) *input* — a Wine-resident helper sending `SendInput` (no macOS
accessibility grants needed). GM8.1 is deterministic under fixed input and
RNG seed, so scripted segments diff exactly. M0 alone would have caught all
four failures: score/health/fake-stat/position reads per frame at the same
game time.

**G4 — user symptoms become real-flow regressions.** Each reported class
(fresh-boot stat fill, first landing, enemy spawns, room transitions) gets a
permanent test through the actual flow, so a regression reappears as a red
test, not a user report.

## Operational definition of "finished parity port"

The next goal is done when all hold, no exceptions:

1. Every action-surface row and every builtin is **verified** per G2 (distinguishing
   parameters), not merely implemented.
2. The fresh-flow harness (G1) drives Play → creation → stats → world
   headlessly and asserts the whole stat chain: base stats → buff-object caps
   → `fakehp`/`fakemp` init → bar geometry; plus score ≥ 314 clamp and the
   XP formula's zero point.
3. The Wine differential oracle runs the scripted segments (fresh boot, first
   landing, combat) with per-frame state diffs at tolerance 0 and pixel diffs
   within capture noise; every diff is either fixed or cited to a decompiled
   runner address with a written verdict.
4. No test in the suite can pass without executing its subject code; the
   decode gate and flow gates all panic (not skip) without the exe.
5. The full suite is green on the build configs of all five target platforms.

Until 1–5 hold, "1:1 parity" is unproven by construction — the port matches
whatever its tests happen to look at.
