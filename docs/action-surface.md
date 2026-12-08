# The behaviour surface

An object's behaviour is not only its drag-and-drop actions: an event's
records are 20627 in all, and the record's kind field says what each is.

| record kind | records | named |
| --- | --- | --- |
| standard action | 10673 | 10671 |
| assignment | 3194 | 0 |
| block end | 2650 | 0 |
| block begin | 2623 | 0 |
| else | 851 | 0 |
| code action | 636 | 0 |

The 10671 named actions are the behaviour on the first table below; the 636 code
actions carry GML in their first text parameter, and an assignment's target and
value are GML too, so both are scanned for calls along with the scripts and the
room creation code.

| | count | implemented | verified (G2) |
| --- | --- | --- | --- |
| drag-and-drop actions | 50 | 50 | 50 |
| code calls | 59 | 59 | 59 |

"Implemented" means a handler exists. "Verified" means a test with
distinguishing parameters passes against the decompiled handler — the G2
gate of `docs/parity-plan.md`. The verification evidence:

- `crates/gmrt/tests/actions_verify_a.rs`, `actions_verify_b.rs`,
  `actions_verify_c.rs`, `builtins_verify_d.rs` — the 2026-11-01 sweep; each
  test cites its decompiled handler address and states which wrong
  implementation it kills.
- `crates/gmrt/tests/dnd_ops.rs` — the comparison op tables for
  `action_if_variable`/`if_number`/`if_score` pinned to
  `FUN_0054c7e0`/`FUN_0054cf60`.
- Gaps the sweep found and closed: `action_if_next_room`'s true side (the
  old test only covered the false side, so an always-false stub passed);
  `action_move_contact`'s y sign (was +sin — direction 90 moved down);
  compound assignment on qualified targets (wrote the bare RHS — every
  `Monkey.x += v` in the game's GML lost its accumulation); Set-Variable and
  code actions bypassing the applies-to qualifier. `if_number`'s op 2 was also
  settled from `FUN_0054c7e0` and Banana's Create: it is `value < count`, not
  equality (`builtins.rs` handler, `dnd_ops.rs`, `docs/parity-plan.md`).

## Actions the objects use

| action | uses | runner handler | implemented |
| --- | --- | --- | --- |
| `action_if_variable` | 1565 | `&LAB_0054cd2c` | yes |
| `action_create_object` | 1544 | `&LAB_0054b560` | yes |
| `action_kill_object` | 1540 | `&LAB_0054b91c` | yes |
| `action_set_alarm` | 1094 | `&LAB_0054bcb4` | yes |
| `action_sprite_set` | 987 | `&LAB_0054b98c` | yes |
| `action_move` | 561 | `&LAB_0054ad08` | yes |
| `action_if_dice` | 512 | `&LAB_0054c9bc` | yes |
| `action_if_number` | 411 | `FUN_0054c7e0` | yes |
| `action_if_object` | 318 | `&LAB_0054c88c` | yes |
| `action_move_to` | 305 | `&LAB_0054b05c` | yes |
| `action_set_gravity` | 289 | `FUN_0054af68` | yes |
| `action_set_vspeed` | 229 | `FUN_0054af30` | yes |
| `action_sound` | 146 | `FUN_0054baa8` | yes |
| `action_if` | 129 | `FUN_0054c7c8` | yes |
| `action_draw_variable` | 122 | `&LAB_0054ce34` | yes |
| `action_font` | 122 | `FUN_0054e9f8` | yes |
| `action_draw_text` | 110 | `&LAB_0054e494` | yes |
| `action_color` | 99 | `FUN_0054e9e0` | yes |
| `action_reverse_xdir` | 86 | `&LAB_0054b2b0` | yes |
| `action_set_score` | 82 | `&LAB_0054cf28` | yes |
| `action_another_room` | 81 | `FUN_0054bc28` | yes |
| `action_message` | 77 | `&LAB_0054bf00` | yes |
| `action_set_health` | 41 | `&LAB_0054d460` | yes |
| `action_draw_sprite` | 40 | `&LAB_0054e1b8` | yes |
| `action_set_hspeed` | 30 | `&LAB_0054aef8` | yes |
| `action_if_health` | 23 | `&LAB_0054d4e8` | yes |
| `action_previous_room` | 18 | `&LAB_0054bbe0` | yes |
| `action_bounce` | 14 | `&LAB_0054b320` | yes |
| `action_set_motion` | 12 | `&LAB_0054aeac` | yes |
| `action_if_life` | 11 | `FUN_0054d1f8` | yes |
| `action_if_question` | 11 | `&LAB_0054c918` | yes |
| `action_next_room` | 7 | `FUN_0054bbf8` | yes |
| `action_create_object_motion` | 6 | `&LAB_0054b684` | yes |
| `action_if_empty` | 6 | `&LAB_0054c674` | yes |
| `action_move_start` | 6 | `FUN_0054b0a4` | yes |
| `action_change_object` | 5 | `FUN_0054b8d0` | yes |
| `action_move_point` | 5 | `&LAB_0054b000` | yes |
| `action_draw_rectangle` | 4 | `FUN_0054e57c` | yes |
| `action_end_sound` | 4 | `&LAB_0054bb28` | yes |
| `action_move_contact` | 4 | `FUN_0054b2e8` | yes |
| `action_restart_game` | 4 | `FUN_0054c314` | yes |
| `action_end_game` | 2 | `FUN_0054c308` | yes |
| `action_set_life` | 2 | `FUN_0054d198` | yes |
| `action_draw_ellipse` | 1 | `FUN_0054e7c0` | yes |
| `action_draw_life` | 1 | `&LAB_0054d294` | yes |
| `action_if_next_room` | 1 | `&LAB_0054bc80` | yes |
| `action_if_score` | 1 | `FUN_0054cf60` | yes |
| `action_if_sound` | 1 | `&LAB_0054bb90` | yes |
| `action_reverse_ydir` | 1 | `FUN_0054b2cc` | yes |
| `action_set_caption` | 1 | `&LAB_0054d860` | yes |

## Code the scripts and room creation run

| call | uses | implemented |
| --- | --- | --- |
| `random` | 763 | yes |
| `draw_sprite` | 613 | yes |
| `round` | 345 | yes |
| `ceil` | 193 | yes |
| `get_nth` | 152 | yes |
| `string` | 129 | yes |
| `show_message` | 117 | yes |
| `floor` | 108 | yes |
| `keyboard_check` | 83 | yes |
| `sound_loop` | 82 | yes |
| `instance_destroy` | 81 | yes |
| `instance_create` | 80 | yes |
| `place_meeting` | 78 | yes |
| `draw_text` | 76 | yes |
| `sound_isplaying` | 74 | yes |
| `get_integer` | 67 | yes |
| `draw_set_color` | 58 | yes |
| `instance_number` | 58 | yes |
| `draw_rectangle` | 52 | yes |
| `show_question` | 45 | yes |
| `sound_play` | 27 | yes |
| `draw_set_alpha` | 19 | yes |
| `show_message_ext` | 19 | yes |
| `keyboard_check_pressed` | 17 | yes |
| `draw_sprite_stretched` | 16 | yes |
| `sound_stop` | 16 | yes |
| `room_goto` | 13 | yes |
| `power` | 12 | yes |
| `slotmove` | 11 | yes |
| `slotre` | 11 | yes |
| `slotscr` | 11 | yes |
| `execute_string` | 7 | yes |
| `sprite_get_name` | 7 | yes |
| `message_background` | 6 | yes |
| `message_size` | 6 | yes |
| `game_save` | 5 | yes |
| `keyboard_check_released` | 5 | yes |
| `distance_to_object` | 4 | yes |
| `message_text_font` | 4 | yes |
| `draw_sprite_part` | 3 | yes |
| `instance_change` | 3 | yes |
| `abs` | 2 | yes |
| `Dragdraw` | 1 | yes |
| `FangBladedraw` | 1 | yes |
| `UndeadHP` | 1 | yes |
| `YuriHPer` | 1 | yes |
| `ZomLorddraw` | 1 | yes |
| `expbar` | 1 | yes |
| `file_exists` | 1 | yes |
| `game_load` | 1 | yes |
| `get_string` | 1 | yes |
| `healthbar` | 1 | yes |
| `lengthdir_x` | 1 | yes |
| `lengthdir_y` | 1 | yes |
| `move_towards_point` | 1 | yes |
| `mpbar` | 1 | yes |
| `sound_stop_all` | 1 | yes |
| `string_copy` | 1 | yes |
| `string_length` | 1 | yes |
