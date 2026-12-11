# AGENTS.md — MonkeyStory Rust port

Project instructions for any agent (or human) working in this repo. Read this
first; the docs it points at are load-bearing, not background.

## Optimisation work: documentation duties (binding)

The optimisation record lives in these files — know them before proposing,
implementing, or measuring anything performance-related:

| File | What it is |
|---|---|
| `docs/optimization-rejected.md` | **Canonical ledger of every rejected, regressive, deferred-for-evidence, or wrong-for-this-codebase optimisation attempt, with the measured number that killed it.** Read it before proposing any optimisation. |
| `docs/optimization-results.md` | Per-pass evidence: probe verdicts, verbatim numbers, gates. |
| `docs/performance.md` | Inventory of what shipped and why the code is shaped that way. |
| `docs/optimization-backlog.md` | Open items (A1/A5/C9/D10/bytecode/`blobs.pack`/jemalloc/LTO-PGO…) with sketches. §G there is superseded by the rejected ledger. |
| `docs/web-research-handoff.md` | Self-contained handoff for external research. §5/§7 point at the rejected ledger — cite it, never restate its verdicts. |

### Mandatory rule: update `docs/optimization-rejected.md` in the same commit

**Every time an optimisation is probed, attempted, measured, or dismissed —
win or lose — the agent MUST update `docs/optimization-rejected.md` in the
same commit as the code/docs change.** No exceptions, including:

- an idea measured and **rejected** (slower, no gain, inside noise);
- an idea that is **regressive** on any measured shape, even if kept behind a
  gate or reverted;
- an idea found **NO-GO** by probe (ceiling ≈ 0, leg absent, wrong corpus);
- an idea that **makes no sense for this codebase** (breaks parity/
  determinism, measures a path that does not run, wrong category);
- an idea **deferred** for missing hardware/device evidence (state exactly
  which evidence unblocks it);
- a shipped item whose neighbours must not be re-opened (state the boundary).

Each new entry must include, in this shape (see the ledger's existing rows):

1. **Verdict** — `REJECTED` / `REFUTED` / `NO-GO` / `DEFERRED` / `NONSENSE`
   (definitions at the top of the ledger).
2. **The number(s) that decided it** — verbatim, with shape/size and
   run count (e.g. "352.3 vs 379.8 µs @640×480, min-of-3×200, VM release").
   VM absolutes are ratios under load; never quote them as Mac ms.
3. **Probe/test pointer** — the example, test, or doc section that reproduces
   the measurement.
4. **Pass index** — append a line to the ledger's §7 pass-indexed log in the
   same commit.

### How it fits the normal flow

- **Before** proposing an optimisation: grep `docs/optimization-rejected.md`
  for the idea. If a row matches, either rebut its measurement with new
  hardware evidence (state that up front in the ledger row you amend) or drop
  the idea. "A report/library/vendor claims 2×" is not evidence — see the
  zlib-rs row.
- **Probe-first**: measure before shipping. A rejection with numbers is a
  successful outcome, not a failure to hide.
- **Same-commit rule**: the ledger update lands with the pass's code and
  `optimization-results.md`/`performance.md` updates — never "later", never
  in a follow-up the reviewer has to ask for. A pass that changes docs but
  not the ledger when it rejected something is incomplete.
- **Ceilings** are measured on the post-pass-18 remainder (lazy/unresolved
  buckets), never the whole corpus — see the ledger's method-error row.
- When a ledger `DEFERRED` item finally lands or is measured on Mac/device,
  amend its row (keep the history; add the new evidence and date), do not
  delete the row.

## Hard constraints (summary — details in the docs above)

- Strict 30 Hz simulation parity; every drawing change is byte-identical
  (fingerprints + `tests/gpu_parity.rs` gate). Sequential deterministic sim;
  parallelise only pure/disjoint work. All ≥1M-pixel gates stay unless Mac
  evidence at the specific room sizes says otherwise.
- Lossless only for extraction/storage; transparent-pixel RGB zeroing is
  rejected (additive blends read RGB under alpha=0).
- Never land LTO/PGO, jemalloc, A1, A5, A2, C9, D10, bytecode VM, or
  `blobs.pack` changes without their own Mac/device evidence pass — bundled
  drive-by edits void their measurements.
- Fixture suites needing `MONKEYSTORY_EXE` stay BLOCKED-labelled when the exe
  is absent; never passed on tree evidence.
- Never commit or push unless explicitly asked.
