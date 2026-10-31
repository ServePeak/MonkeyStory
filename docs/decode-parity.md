# The decode-parity spec

## The defect class

A 1:1 port claims every byte the runner reads is read the same way. On
2026-10-31 the user reported two symptoms from playing the port: wrong
sprite layering, and a player who falls through the maps. Both trace to one
habit, not two bugs: **fields the runner stores and uses as signed were
decoded unsigned**.

| decoded field | runner truth | port read | damage |
| --- | --- | --- | --- |
| object depth (+0x0c class) | `Integer`, negative for foreground (522 of 878 objects) | `u32 as f64` | the entire foreground draws behind the scenery |
| room instance x, y | `Integer`, negative for walls past the room edge (15,687 of 42,947 instances, 74 rooms) | `u32 as f64` | platforms displaced ~4.29e9 px; the player falls through |
| tile depth | a real field of the 9-dword tile record | **dropped** by `mkboot::tiles` | tiles never depth-sort against instances |

The third row is a different failure mode of the same habit: a field whose
meaning was never established was silently narrowed away instead of being
flagged unresolved.

## Why the gate missed it

1. The evidence note (`subsystem-data-formats.md`) recorded **widths and
   EOF-consumption** — structure — and left semantics (which dword is depth,
   what is signed) unstated. That is legitimate; the failure came next.
2. `world.rs` named the fields by fitting observed values ("the reading that
   fits every object examined"), with no loader address behind the claim. The
   comment names SCOREKEEP's depth −10 while the code it documents decodes
   4294967286 — the comment was never executable.
3. The test suite asserts mechanics against **synthetic geometry** (hand-built
   `ObjectDef`s, ledges created in Rust), and every game-data test early-returns
   when `MONKEYSTORY_EXE` is unset. 282 green therefore measures the fixtures,
   not the decode. `action_parity.py --check` cannot see decode errors: they
   corrupt geometry, never remove actions.

## The rule going forward

**A decode claim is a behaviour claim.** Each carries:

1. a **provenance address** — the runner function that reads the field
   (`FUN_004ae4ec` objects, `FUN_004adf44` rooms, `FUN_004a6000` sprites,
   `FUN_004a7ad0` backgrounds, `FUN_00486d5c` sounds, `FUN_004a8da0` fonts,
   `FUN_004a8230` scripts) and, where the type matters, the runner's own use
   of the value (a signed compare, an Integer class field);
2. a **type** that matches that use — Delphi `Integer`/`LongInt` fields are
   `i32`, `Boolean`/`ByteBool` are the bool readers, `Cardinal`/`DWORD` stay
   `u32`; when the decompile does not settle the type, the field is marked
   unresolved — **kept verbatim and listed**, never silently narrowed;
3. an **executable assertion** against the user's own exe, which fails loudly
   when the exe is absent. A test that silently returns is a test that has
   stopped measuring.

## The audit

Every `take_u32`/dword read in `crates/gmdata/src/` is diffed against the
decompiled loader for its section. Each field lands in one of:

| verdict | meaning |
| --- | --- |
| **proven** | loader address + signed use cited; port type matches |
| **divergent** | runner signed (or otherwise typed), port read differs — fixed |
| **unresolved** | decompile does not settle it — kept verbatim, listed here with the address to check |

The audit covers every section, because one verified record never proves the
rest: the same unsigned read habit is now known to have shipped in three
places from one root cause.

## The gate

`crates/gmdata/tests/decode_parity.rs` — loads the real exe:

- fails (does not skip) when `MONKEYSTORY_EXE` is unset;
- asserts the known negative values decode signed: SCOREKEEP depth −10,
  `ToBackUnderground` −9, a wall at negative x/y lands at negative x/y;
- asserts the divergence list stays empty: every field in the audit table with
  verdict **proven** is re-checked here, so a future type drift fails the suite;
- the game-flow repro: booting a level room stands the player on its own
  geometry, and the draw order puts negative-depth objects in front.
