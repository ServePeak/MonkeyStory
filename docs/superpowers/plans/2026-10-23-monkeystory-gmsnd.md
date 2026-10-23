# MonkeyStory `gmsnd` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** reproduce the runner's audio *behaviour* — music as an extracted file handed to a platform player, effects played from memory, and nothing at all for the eleven resources that are not music.

**Architecture:** one crate, `gmsnd`: the sound table from `gmdata`, a `Backend` trait for playback (music by file, effects by bytes), the music-extraction path the runner uses (with its 127-byte name limit), and a `NullBackend` for headless tests that records what was asked for. It implements the `sound_*` builtins the runtime dispatches.

**Tech Stack:** Rust 2021, `thiserror`. Depends on `gmdata`, `gmvm`, `gmrt`. A real audio backend is a later task in the same crate; this plan delivers the behaviour and the seam.

**Evidence:** `decompile/notes/subsystem-io.md` (the sound section), `decompile/notes/subsystem-data-formats.md` (the sound record and the verdict on the eleven tracks).

## Global Constraints

- Music is played from an *extracted file*, effects from *bytes*. The distinction is in the runner (`DAT_00593854` type 3 vs otherwise), so it is in the port.
- A music name of 127 bytes or more produces no music and no crash: that is a shipped GM behaviour.
- The eleven ambiguous tracks (`FlorinaBGM`, `LuonBGM`, `ShipBGM`, `LeafreBGM`, `ZomblordsBGM`, `FangbladeBGM`, `DeepLeafBGM`, `RellikBGM`, `YuriBGM`, `TreesBGM`, `CityBGM`) are handed through unchanged and therefore produce no music, exactly as in the original. The port must not decode them.
- `sound_loop` loops, `sound_play` does not, `sound_stop` and `sound_stop_all` stop, `sound_isplaying` reports. The game calls only these five.
- No audio device in a test: the `NullBackend` is the test double and records calls.

## File Structure

| File | Responsibility |
| --- | --- |
| `crates/gmsnd/src/table.rs` | the sound resources and their classification |
| `crates/gmsnd/src/backend.rs` | the `Backend` trait and `NullBackend` |
| `crates/gmsnd/src/music.rs` | extraction, the 127-byte limit, the playing state |
| `crates/gmsnd/src/effects.rs` | the effect path and its call recording |

## Task 1: The sound table

**Files:** create the crate, `table.rs`; test `tests/table.rs`.

- [ ] **Step 1: Write the failing tests** — 46 sounds load; `HenesysBGM` is `Music`, `Jump` is an effect; a name is found by exact bytes; a name of 127 bytes or more is reported too long.
- [ ] **Step 2: Run** — expect a compile error. **Step 3: Implement.** **Step 4: Run.** **Step 5: Commit** — `gmsnd: the sound table`.

## Task 2: The backend seam

**Files:** `backend.rs`; test `tests/backend.rs`.

- [ ] **Step 1: Write the failing tests** — `NullBackend` records a music play with the extracted file's bytes and its loop flag; records an effect with the bytes; `stop_all` clears the recording; a backend that reports "could not open" leaves `is_playing` false.
- [ ] **Step 2: Run** — expect FAIL. **Step 3: Implement.** **Step 4: Run.** **Step 5: Commit** — `gmsnd: the backend seam`.

## Task 3: Music extraction and the name limit

**Files:** `music.rs`; test `tests/music.rs`.

- [ ] **Step 1: Write the failing tests** — playing `HenesysBGM` writes its 1,284,306 bytes to a file whose extension is `.mp3` and hands that path to the backend; playing the same sound twice reuses the file; a name of 127 bytes fails with the runner's message and plays nothing; a name of 126 plays.
- [ ] **Step 2: Run** — expect FAIL. **Step 3: Implement.** **Step 4: Run.** **Step 5: Commit** — `gmsnd: music extraction`.

## Task 4: The eleven that are not music

**Files:** `music.rs`; test `tests/unplayable.rs`.

- [ ] **Step 1: Write the failing tests** — each of the eleven hands its bytes through unchanged; the backend is asked to play them; the port reports no music playing afterwards (the backend refuses, as MCI would), and it does *not* silently succeed.
- [ ] **Step 2: Run** — expect FAIL. **Step 3: Implement** the refusal path with the reason recorded. **Step 4: Run.** **Step 5: Commit** — `gmsnd: the eleven unplayable tracks behave like the original`.

## Task 5: The sound builtins

**Files:** extend the runtime; test `tests/builtins.rs` in `gmrt`.

- [ ] **Step 1: Write the failing tests** — `sound_loop(name)` starts music looping; `sound_play(name)` plays an effect once; `sound_stop(name)` stops; `sound_stop_all()` stops everything; `sound_isplaying(name)` answers 1 while playing and 0 after; an unknown name is a typed error.
- [ ] **Step 2: Run** — expect FAIL. **Step 3: Implement** the five through the seam. **Step 4: Run.** **Step 5: Commit** — `gmsnd: the sound builtins`.

## Task 6: A real backend

**Files:** `backend_rodio.rs` (feature-gated); test `tests/real_backend.rs` (ignored without a device).

- [ ] **Step 1: Write the failing test** — with a device, a decoded WAV effect plays to its end and `is_playing` becomes false; without one, the test prints that it skipped.
- [ ] **Step 2: Run** — expect FAIL or a printed skip. **Step 3: Implement** behind a feature so the default build has no audio dependency.
- [ ] **Step 4: Run.** **Step 5: Commit** — `gmsnd: a real backend behind a feature`.

## Review Focus

- The eleven are not decoded. Pinned in Task 4.
- The 127-byte limit produces no music and no crash. Pinned in Task 3.
- Music by file, effects by bytes. Pinned in Tasks 2 and 3.
- `sound_isplaying` reflects the backend's truth, not the request. Pinned in Tasks 2 and 5.
