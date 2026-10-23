# MonkeyStory `gmdata` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** read `MonkeyStoryv400.exe` and expose every resource the game ships — sounds, sprites, backgrounds, scripts, fonts, objects, rooms — with byte-exact fidelity to what the runner itself loads.

**Architecture:** one crate, `gmdata`, with a module per concern: the container (header, shuffle, stream), the record framing, one module per record type, and an inventory that ties the counts to the evidence notes. It reads a file and returns typed structs; it knows nothing about rendering, the VM, or the game.

**Tech Stack:** Rust 2021, `miniz_oxide` for zlib, `thiserror` for typed errors. No other dependencies. No `unsafe`.

**Spec:** `docs/superpowers/specs/2026-10-23-monkeystory-1to1-rust-port-design.md` (draft: decisions pending the human partner's review). This plan implements its data layer only.

**Evidence the tests lean on:** `decompile/notes/data-inventory.md` (container, contents, section order), `decompile/notes/subsystem-data-formats.md` (six record layouts, each verified to end at EOF), `decompile/notes/subsystem-fonts.md` (font layout), and `tools/unshuffle_inventory.py` (an independent reader whose numbers are the acceptance oracle).

## Global Constraints

- Fidelity over convenience: a value that differs from the runner's reading is a bug, including padding and empty slots.
- No panics on malformed input: every read returns a typed error, including truncation, absurd lengths, and a bad zlib stream.
- No `unsafe`, no `unwrap()` outside tests, no `panic!` in library code.
- No game assets in the repository; tests read the executable from an environment variable and skip (with a message) when it is absent.
- Determinism: parsing the same file twice yields identical values, and the inventory output is stable and sorted.
- Every count and offset in a test comes from the notes, not from the implementation's own output.

## File Structure

| File | Responsibility |
| --- | --- |
| `crates/gmdata/src/lib.rs` | public API: `GameData::parse(path)`, re-exports |
| `crates/gmdata/src/container.rs` | header location and validation, plain records, the unshuffle |
| `crates/gmdata/src/stream.rs` | decoded-stream walk: filler, header, empty sections, constants, sections |
| `crates/gmdata/src/record.rs` | `[u32 len][zlib or raw]` framing, name prefix, empty-slot rule |
| `crates/gmdata/src/sound.rs` | sound records and their self-describing strings |
| `crates/gmdata/src/sprite.rs` | sprite records, bitmaps, masks |
| `crates/gmdata/src/background.rs` | background records |
| `crates/gmdata/src/script.rs` | script records (GML text) |
| `crates/gmdata/src/font.rs` | font records, glyph tables, atlas |
| `crates/gmdata/src/object.rs` | object records, events, embedded code |
| `crates/gmdata/src/room.rs` | room records: header, views, instances, tiles |
| `crates/gmdata/src/inventory.rs` | counts and names per section, the CLI's data |
| `crates/gmdata/tests/fixtures.rs` | locating the executable, the shared skip helper |
| `crates/mkdata/src/main.rs` | CLI: print the inventory, optionally compare two readers |

## Task 1: Workspace and crate skeleton

**Files:** create `Cargo.toml`, `crates/gmdata/Cargo.toml`, `crates/gmdata/src/lib.rs`, `crates/gmdata/tests/fixtures.rs`, `.gitignore` entry for `target/`.

**Interfaces:**
- Produces: `gmdata::GameData` (empty for now), `fixtures::executable() -> Option<PathBuf>`.

- [ ] **Step 1: Write the failing test** — `tests/fixtures.rs` asserts `fixtures::executable()` returns `Some` when `MONKEYSTORY_EXE` is set to an existing file, and `None` otherwise, printing why.
- [ ] **Step 2: Run it** — `cargo test -p gmdata --test fixtures`; expect a compile error: no crate `gmdata`.
- [ ] **Step 3: Implement** the workspace and the helper.
- [ ] **Step 4: Run** the test; expect PASS both ways (set and unset the variable).
- [ ] **Step 5: Commit** — `git add Cargo.toml crates/gmdata && git commit -m "gmdata: workspace and fixture helper"`.

## Task 2: The container header

**Files:** create `crates/gmdata/src/container.rs`; test `tests/container.rs`.

**Interfaces:**
- Produces: `container::Header { magic: u32, version: u32, reserved: u32, version2: u32, offset: u64 }`, `container::find_header(&[u8]) -> Result<Header, Error>`.

- [ ] **Step 1: Write the failing test** — with the executable present: the header is found at `0x1E8480`; `magic == 0x0012D591`; `version == 0x320`; `reserved == 0`; `version2 == 0x320`. Each asserted separately so a failure says which field is wrong. Plus a synthetic image built in the test with the same four dwords at `0x1E9000` instead: it must also be found, because an earlier build stores its header below the window.
- [ ] **Step 2: Run** — expect FAIL: `find_header` does not exist.
- [ ] **Step 3: Implement** `find_header`: try `0x1E8480`, validate the four dwords, and on mismatch scan the overlay for the magic with the same validation (an earlier build stores its header elsewhere).
- [ ] **Step 4: Run** — expect PASS.
- [ ] **Step 5: Commit** — `gmdata: locate and validate the gamedata header`.

## Task 3: The shuffle

**Files:** create the unshuffle in `container.rs`; test `tests/shuffle.rs`.

**Interfaces:**
- Produces: `container::Preamble { skip_a: u32, skip_b: u32, key: [u8; 256], payload_offset: u64, payload_len: u64 }`, `container::find_preamble(&[u8], Header) -> Result<Preamble, Error>`, `container::unshuffle(&Preamble, Vec<u8>) -> Result<Vec<u8>, Error>`.

- [ ] **Step 1: Write the failing test** — for this build: `payload_offset == 0x22CE6F`, `payload_len == 49_650_613`, `key` is a permutation of `0..=255` (sorted equals the range). Then: the unshuffled stream's first dword is `2_820`.
- [ ] **Step 2: Run** — expect FAIL.
- [ ] **Step 3: Implement** exactly `FUN_00481884`: read `skip_a`, `skip_b`, skip that many dwords, read 256 key bytes, skip `skip_b` dwords, read the length, copy the payload; then `inv[key[i]] = i`; then backwards `payload[i] = inv[payload[i]] - payload[i-1] - i` (wrapping); then backwards `j = max(0, i - key[i & 0xFF]); swap(i, j)`. Locate the preamble by the rule that its payload runs exactly to EOF, and reject a key that is not a permutation.
- [ ] **Step 4: Run** — expect PASS.
- [ ] **Step 5: Commit** — `gmdata: undo the shuffle exactly as the runner does`.

## Task 4: The stream walk

**Files:** create `crates/gmdata/src/stream.rs`; test `tests/stream.rs`.

**Interfaces:**
- Produces: `stream::Stream { filler: u32, serial: [u8; 16], constants: Vec<(String, String)>, sections: Vec<Section> }`, `stream::parse(&[u8]) -> Result<Stream, Error>`, `Section { version: u32, records: Vec<Record>, offset: u64 }`.

- [ ] **Step 1: Write the failing test** — `filler == 2_820`; `constants` is exactly `[("vertical_indent","48"), ("horizontal_indent","10"), ("map_view","0"), ("back_alpha","0.5"), ("back_color","c_dkgray"), ("map_size","16")]`; there are 9 sections; their slot counts are `[50, 984, 173, 1, 16, 4, 2, 957, 86]`.
- [ ] **Step 2: Run** — expect FAIL.
- [ ] **Step 3: Implement** the walk: four-byte filler count, that many dwords, 24 bytes (zero, a dword, a 16-byte serial), two empty version-tagged sections, the constants section, then sections of `u32 version, u32 count` and records.
- [ ] **Step 4: Run** — expect PASS.
- [ ] **Step 5: Commit** — `gmdata: walk the decoded stream into sections`.

## Task 5: Record framing and empty slots

**Files:** create `crates/gmdata/src/record.rs`; test `tests/records.rs`.

**Interfaces:**
- Produces: `Record::payload(&self) -> Result<Vec<u8>, Error>` (decoded), `Record::decode(&self) -> Result<Decoded, Error>` where `Decoded { name: Option<Vec<u8>>, payload: Vec<u8> }` (the name lives inside the inflated record, not the stored bytes).

- [ ] **Step 1: Write the failing test** — the stream holds 2,273 records, 2,080 of them real (named); the other 193 are empty slots that decode to four zero bytes; the names of section 8's real records begin with `"Monkey Cage"` and include `"Monkey Story"`; every name round-trips byte-for-byte against the payload it came from (names are length-prefixed, so any byte is legal and none may be trimmed); the two zero-count sections before the constants are skipped and do not terminate the walk.
- [ ] **Step 2: Run** — expect FAIL.
- [ ] **Step 3: Implement** framing: `u32 length` then that many bytes; decode as zlib when the first two bytes are `78 01/5e/9c/da`, otherwise raw; read the name as `u32 len` + bytes at offset 4; treat a zero name length as an empty slot.
- [ ] **Step 4: Run** — expect PASS.
- [ ] **Step 5: Commit** — `gmdata: record framing and the empty-slot rule`.

## Task 6: Scripts

**Files:** create `crates/gmdata/src/script.rs`; test `tests/scripts.rs`.

**Interfaces:** `script::Script { name: String, source: String }`, `script::read(Record) -> Result<Script, Error>`.

- [ ] **Step 1: Write the failing test** — 14 real scripts; the one named `Debug` has a source of exactly 6,422 bytes starting `//MonkeyStory Stat debugger` and containing `buy=get_integer(No,0)`; sources keep their CRLF line endings.
- [ ] **Step 2: Run** — expect FAIL.
- [ ] **Step 3: Implement**: name, `u32 0x320`, `u32 source_len`, then `source_len` bytes decoded as Latin-1.
- [ ] **Step 4: Run** — expect PASS.
- [ ] **Step 5: Commit** — `gmdata: script records as GML text`.

## Task 7: Sounds

**Files:** create `crates/gmdata/src/sound.rs`; test `tests/sounds.rs`.

**Interfaces:** `sound::Sound { name: String, extension: String, original_file: String, data: Vec<u8> }`, `sound::read(Record) -> Result<Sound, Error>`.

- [ ] **Step 1: Write the failing test** — 46 real sounds; `HenesysBGM` has extension `.mp3`, original file `Bgm01-CavaBien.mp3`, and data of 1,284,394 bytes; `Jump` has `.wav` and begins `RIFF`; at least one sound is `DeepdungeonBGM` with `Bgm02-EvilEyes.mp3`.
- [ ] **Step 2: Run** — expect FAIL.
- [ ] **Step 3: Implement** per the data-formats note: the record's name, then the extension and original filename as length-prefixed strings, then the audio bytes.
- [ ] **Step 4: Run** — expect PASS. If the field order disagrees with the note, fix the note in `decompile/notes/subsystem-data-formats.md` in the same commit and say why.
- [ ] **Step 5: Commit** — `gmdata: sound records`.

## Task 8: Sprites

**Files:** create `crates/gmdata/src/sprite.rs`; test `tests/sprites.rs`.

**Interfaces:** `sprite::Sprite { name: String, frames: Vec<Frame>, masks: Vec<Mask>, bbox: [i32; 4], origin: (i32, i32) }`, `sprite::read(Record) -> Result<Sprite, Error>`.

- [ ] **Step 1: Write the failing test** — 907 real sprites; `Monkeyattack` has 15 masks; every sprite record is consumed exactly to its end (the test asserts the reader returns a `consumed` equal to the payload length); a sprite whose width times height is zero carries no pixel blob (the note names `background148`-style empties).
- [ ] **Step 2: Run** — expect FAIL.
- [ ] **Step 3: Implement** per the note: version, name, dimensions, per-frame bitmap `[u32 len][pixels]` only when the area is non-zero, then masks as `6 × u32` plus `cols × rows × u32`, the count following the transparent flag.
- [ ] **Step 4: Run** — expect PASS.
- [ ] **Step 5: Commit** — `gmdata: sprite records, bitmaps and masks`.

## Task 9: Backgrounds and fonts

**Files:** create `background.rs`, `font.rs`; tests `tests/backgrounds.rs`, `tests/fonts.rs`.

**Interfaces:** `background::Background { name, width, height, pixels }`; `font::Font { name, face, size, bold, italic, first_char, last_char, tables: [[u32; 256]; 6], atlas: Atlas { width, height, pixels }, trailing: u32 }`.

- [ ] **Step 1: Write the failing tests** — 154 real backgrounds, each consumed to EOF; 3 real fonts: `font0` Arial 12 with a 256×76 atlas, `leveldrawer` Arial 14 with 256×115, `Discriptionfont` Arial 10 with 128×102; every font has `first_char == 32`, `last_char == 127`, and its record is consumed exactly (with the trailing dword read, not skipped).
- [ ] **Step 2: Run** — expect FAIL.
- [ ] **Step 3: Implement** both per the notes.
- [ ] **Step 4: Run** — expect PASS.
- [ ] **Step 5: Commit** — `gmdata: background and font records`.

## Task 10: Objects

**Files:** create `object.rs`; test `tests/objects.rs`.

**Interfaces:** `object::Object { name, sprite_index, mask_index, depth, parent, solid, visible, persistent, events: Vec<Event> }`, `Event { kind: u32, sub: u32, actions: Vec<Action> }`, `Action { kind: u32, code: Option<String> }`.

- [ ] **Step 1: Write the failing test** — 878 real objects; `SCOREKEEP` exists and its actions include `action_create_object` and `action_kill_object` as names; all 20,627 actions have an empty `fn_code` because the game's GML lives entirely in its 14 scripts; every record is consumed exactly.
- [ ] **Step 2: Run** — expect FAIL.
- [ ] **Step 3: Implement** per the note's object layout, keeping the action names as strings and any embedded code as text.
- [ ] **Step 4: Run** — expect PASS.
- [ ] **Step 5: Commit** — `gmdata: object records, events and action names`.

## Task 11: Rooms

**Files:** create `room.rs`; test `tests/rooms.rs`.

**Interfaces:** `room::Room { name, caption, width, height, speed, persistent, background_colour, draw_background_colour, creation_code, views: Vec<View>, background_layers: Vec<BackgroundLayer>, instances: Vec<Instance>, tiles: Vec<Tile> }`.

- [ ] **Step 1: Write the failing test** — 78 real rooms; `Monkey Cage` is 1300×550 with `speed == 30`, `persistent`, colour `12632256`, a 58-byte creation code containing `sound_loop(HenesysBGM)`; its tile count is greater than zero; every room record is consumed exactly.
- [ ] **Step 2: Run** — expect FAIL.
- [ ] **Step 3: Implement** per the note: caption, width, height, speed, a dword, colours, flags, creation code, `n × 40`-byte views, a byte, `n × 56`-byte layers, `n × 20`-byte instances, `n × 36`-byte tiles.
- [ ] **Step 4: Run** — expect PASS. The tile element is where the previous port drew scenery wrongly, so assert the tile count and the first tile's fields explicitly rather than only the record length.
- [ ] **Step 5: Commit** — `gmdata: room records`.

## Task 12: Inventory and the round-trip oracle

**Files:** create `inventory.rs` and `crates/mkdata/src/main.rs`; test `tests/inventory.rs`.

**Interfaces:** `inventory::Inventory { sounds: Vec<String>, sprites: Vec<String>, backgrounds: Vec<String>, scripts: Vec<String>, fonts: Vec<String>, objects: Vec<String>, rooms: Vec<String>, counts: Counts }`, `inventory::Counts { sounds, sprites, backgrounds, paths, scripts, fonts, timelines, objects, rooms: usize }`, `mkdata` prints it as text.

- [ ] **Step 1: Write the failing test** — the counts are exactly `sounds 46, sprites 907, backgrounds 154, paths 0, scripts 14, fonts 3, timelines 0, objects 878, rooms 78`; the printed inventory is byte-identical on two runs.
- [ ] **Step 2: Run** — expect FAIL.
- [ ] **Step 3: Implement** the inventory and the CLI.
- [ ] **Step 4: Run** — expect PASS, then run `mkdata` and compare its counts against `python3 tools/unshuffle_inventory.py` by eye and paste both outputs into the commit message.
- [ ] **Step 5: Commit** — `gmdata: inventory and CLI`.

## Task 13: Malformed input

**Files:** extend `tests/robustness.rs`.

- [ ] **Step 1: Write the failing tests** — a truncated executable returns `Error::Truncated` for the header, for the preamble, and inside a record; a length of `0xFFFFFFFF` returns `Error::Length`; a record whose zlib stream is corrupt returns `Error::Inflate`; a file without the magic returns `Error::NoHeader`; none of these panics.
- [ ] **Step 2: Run** — expect FAIL.
- [ ] **Step 3: Implement** the error paths and length caps (a length larger than the remaining bytes is an error, never an allocation).
- [ ] **Step 4: Run** — expect PASS.
- [ ] **Step 5: Commit** — `gmdata: typed errors for malformed input`.

## Review Focus

- Names are length-prefixed bytes, so a name that is empty, contains any byte, or repeats another name must round-trip exactly — the port will look resources up by it. Pinned in Task 5.
- A build with no transform (`MonkeyStory16.exe` carries its header below the window and stores sections plainly): the container must fall back to the plain path, not fail. Pinned in Task 2 with a synthetic image.
- Zero-area bitmaps and sprites whose transparent flag selects a different mask count: the two places the previous decoder got wrong. Pinned in Task 8.
- Big records (the largest room is ~45 KB) and rooms with many tiles: offsets are read, never recomputed from counts that can disagree. Pinned in Task 11.
- Section framing edge cases: zero-count sections before the constants, and a section whose records end exactly at the stream's end. Pinned in Tasks 4 and 5.

## Roadmap (plans that follow this one)

1. **`gmdata`** — this plan. Produces a library whose output equals the runner's reading, verified against an independent reader.
2. **`gmvm`** — the value model, parser, interpreter, and the 1,252-entry builtin registry. Testable alone against the game's 47 used builtins.
3. **`gmrt`** — instances, the step loop in its verified order, events, alarms, collision. Testable headlessly through state dumps.
4. **`gmgfx`** — texture pages, the draw list, blend modes on `wgpu`; verified by frame diff once the oracle exists.
5. **`gmsnd` + `gmplatform`** — MCI-equivalent music from extracted files, memory WAV effects, the 256-entry key table, modal dialogs.
6. **`monkeystory`** — the binary, and the oracle harness that replays inputs into both it and the original.
