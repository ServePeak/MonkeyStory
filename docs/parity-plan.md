# MonkeyStory Rust Port — Execution Plan (full-coverage edition)

This plan executes `identical-port-spec.md`. The spec defines the goal and
gates; this document is the order of work. Both supersede the previous
parity-plan scope ("fix the two known divergences"): that scope is closed
(audit items 1–5 done); the remaining mandate is total function coverage.

## Track A first, because it unblocks everything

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

Each stage lands with the differential harness run against the port: the port
must match the twin's outputs from the first day the twin exists.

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

## Status as of 2026-10-26

- Port: 248+ tests green, 78-room sweep clean, journey trace deterministic,
  the differential findings (comparison table, globals, `image_blend`,
  aligned text, Game Start) all fixed with regression tests.
- Ledger: 37 functions assigned, 320 identified by notes, 5,530 unexamined;
  the reachable unnamed subset is already classified 14 ways in
  `docs/queue.md`.
- Oracle: Wine runs the original; pixel capture blocked on the D3D8 hook
  (M0/B1).

The previous plan's four steps are all complete; this plan replaces it.
