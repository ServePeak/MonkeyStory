# I/O: sound, input, dialogs, files

What the port must reproduce, and how much of it this game actually reaches.

The I/O surface is small in usage but load-bearing where it appears: this game
shows **113 messages, 44 questions, 18 extended messages and asks for a number 65
times**, so dialogs are on the parity-critical path, not a nicety.

## Sound

The sound records in the game data are self-describing. Reading the strings out of
a record gives, in order: the GameMaker name, the extension, the original
filename, and then the audio bytes themselves:

| Resource | Extension | Original file | Embedded data |
| --- | --- | --- | --- |
| `Luckybanans` | `.wav` | `Weapon-tGlove-Attack2.wav` | `RIFF` |
| `HenesysBGM` | `.mp3` | `Bgm01-CavaBien.mp3` | MP3 frames, 1.28 MB |
| `SleepywoodBGM` | `.mp3` | `Bgm00-SleepyWood.mp3` | 1.67 MB |
| `DeepdungeonBGM` | `.mp3` | `Bgm02-EvilEyes.mp3` | 3.28 MB |

The runtime keeps a slot array at `DAT_00593854`, 20 bytes per slot: occupied
byte, a type at +4, a function pointer at +8, and a string pointer at +0x10. The
playback engine is `FUN_004859bc`:

* **type 3 = music.** The +0x10 string is treated as a *filename*: the engine
  checks the file exists, then drives an MCI device (`DAT_0058cdd8`) — stop, set
  the media name at +0x360, open, play — with the loop flag passed in. A name of
  127 bytes or more fails with `"Music file name too long for player."`, which is
  a shipped GameMaker behaviour, not a bug in the game.
* **anything else = effect.** Played through the function pointer at +8, which is
  `sndPlaySound` from memory.

So music is extracted to a file and played by MCI while effects play from memory:
the MP3s the data carries are written out at load and the WAVs are not. The port
needs an MP3 decoder (or an equivalent MCI substitute) for music and a
memory-source WAV player for effects, and it must keep the 127-byte name limit's
consequence — long names are a silent no-music, not a crash.

Builtins the game calls: `sound_loop` (81), `sound_isplaying` (73), `sound_play`
(26), `sound_stop` (16), `sound_stop_all` (1). The rest of the 33 sound builtins
are completeness work.

## Input

`keyboard_check` (`FUN_00564cc8`) reads a **256-entry key-state table** through
`FUN_00513fd0`; the argument is rounded with the same x87 ROUND helper the VM uses
(`FUN_00403498`, ties-to-even), and two values are special-cased: `vk_nokey` (0)
answers "is nothing down" and `vk_anykey` (1) "is anything down". The table is
filled from Win32 (`GetAsyncKeyState`, `GetKeyboardState`, `GetKeyState` are all
imported; there is no DirectInput), so GameMaker's `vk_*` constants are Windows
virtual-key codes and the port's mapping is that table and nothing else.

Mouse: `GetCursorPos` plus the button state, 7 builtins. Joystick: `joyGetPosEx`
and friends, 14 builtins — the game calls none of them.

The game calls `keyboard_check` (82), `keyboard_check_pressed` (17) and
`keyboard_check_released` (5).

## Dialogs

`show_message` 113, `get_integer` 65, `show_question` 44, `show_message_ext` 18,
`get_string` 1 — all through `MessageBoxA` and the VCL's input dialogs. These
block the frame and their answers change what the game does next, so the port's
platform layer has to provide real modal dialogs with the same return values, not
log lines. `show_message_ext` in particular returns the index of the button the
player chose, and the game branches on it.

## Files and the system

`GetCurrentDirectoryA` and `GetModuleFileNameA` are imported, so the game
directory is the executable's folder; `CreateDirectoryA` is there for the same
reason. The game calls exactly one file builtin: `file_exists`, once. It calls no
`ini_*` and no `registry_*`; those imports belong to the VCL.

## Saves: settled, and where the `MSAV` files come from

The writer is `FUN_004e5b10`, and its call sequence settles the layout *and the
types*:

| # | written by | field |
| --- | --- | --- |
| 1 | `FUN_004813d0` (dword) | `0x21c` |
| 2 | `FUN_004813d0` | `PTR_DAT_0058f764`, an id |
| 3 | `FUN_004813d0` | the room index (`PTR_DAT_0058f408`) |
| 4 | `FUN_004813d0` | the transition kind (`PTR_DAT_0058f43c`) |
| 5 | `FUN_004813d0` | **score as a dword** (`PTR_DAT_0058f800`) |
| 6 | `FUN_004813d0` | **lives as a dword** (`PTR_DAT_0058f56c`) |
| 7 | `FUN_004813e4` (x87 double) | **health** (`PTR_DAT_0058f5fc`) |
| 8 | `FUN_004813d0` | a dword (`PTR_DAT_0058f838`) |
| 9 | `FUN_004813d0` | **the frame counter as a dword** (`PTR_DAT_0058f468`) |
| 10 | `FUN_004814a8` (bool) | the draw flag |
| 11 | `FUN_00525b44` | the globals block |
| 12 | `FUN_004813d0` | the room count, then per room a bool and `FUN_004aea0c` |

The reader is `FUN_004e58c5`. The port writes fields 1-11 in that order and with
those types, with two stated differences: it writes the serial as a
length-prefixed string where the runner writes the id dword, and it writes only
the current room's instances rather than every loaded room's. The field types are
the part that bites — writing the frame counter as a double, or score as a float,
produces a file that reads back as something else.

The files under the bundle's `saves/` that begin with the ASCII magic `MSAV`
(version 1) are **not** the runner's format: the runner's first dword is `0x21c`,
not the four bytes `MSAV`. They were written by the other port in that bundle,
so they are not usable as fixtures for this one.

## Reachability, for the plan

Used by this game: `sound_loop`, `sound_isplaying`, `sound_play`, `sound_stop`,
`sound_stop_all`, `keyboard_check`, `keyboard_check_pressed`,
`keyboard_check_released`, `show_message`, `show_question`, `show_message_ext`,
`get_integer`, `get_string`, `file_exists`. Everything else in the I/O families —
`file_bin_*`, `file_text_*`, `ini_*`, `registry_*`, `music_*`, the joystick, the
`io_*` pair — is implemented for completeness and can only be verified against the
decompiled semantics, not against this game.
