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

| | count | implemented |
| --- | --- | --- |
| drag-and-drop actions | 50 | 50 |
| code calls | 59 | 59 |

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
| `draw_sprite` | 1226 | yes |
| `random` | 419 | yes |
| `get_nth` | 304 | yes |
| `string` | 258 | yes |
| `round` | 256 | yes |
| `show_message` | 234 | yes |
| `keyboard_check` | 166 | yes |
| `instance_destroy` | 162 | yes |
| `instance_create` | 160 | yes |
| `place_meeting` | 156 | yes |
| `draw_text` | 152 | yes |
| `floor` | 127 | yes |
| `instance_number` | 116 | yes |
| `ceil` | 113 | yes |
| `draw_set_color` | 101 | yes |
| `get_integer` | 92 | yes |
| `draw_rectangle` | 91 | yes |
| `sound_loop` | 89 | yes |
| `show_question` | 86 | yes |
| `sound_isplaying` | 81 | yes |
| `sound_play` | 54 | yes |
| `draw_set_alpha` | 38 | yes |
| `show_message_ext` | 37 | yes |
| `keyboard_check_pressed` | 34 | yes |
| `draw_sprite_stretched` | 32 | yes |
| `slotmove` | 22 | yes |
| `slotre` | 22 | yes |
| `slotscr` | 22 | yes |
| `room_goto` | 20 | yes |
| `sound_stop` | 16 | yes |
| `execute_string` | 14 | yes |
| `sprite_get_name` | 14 | yes |
| `message_background` | 12 | yes |
| `message_size` | 12 | yes |
| `game_save` | 10 | yes |
| `keyboard_check_released` | 10 | yes |
| `distance_to_object` | 8 | yes |
| `message_text_font` | 8 | yes |
| `instance_change` | 6 | yes |
| `power` | 6 | yes |
| `draw_sprite_part` | 4 | yes |
| `Dragdraw` | 2 | yes |
| `FangBladedraw` | 2 | yes |
| `UndeadHP` | 2 | yes |
| `YuriHPer` | 2 | yes |
| `ZomLorddraw` | 2 | yes |
| `abs` | 2 | yes |
| `expbar` | 2 | yes |
| `file_exists` | 2 | yes |
| `game_load` | 2 | yes |
| `get_string` | 2 | yes |
| `healthbar` | 2 | yes |
| `lengthdir_x` | 2 | yes |
| `lengthdir_y` | 2 | yes |
| `move_towards_point` | 2 | yes |
| `mpbar` | 2 | yes |
| `string_copy` | 2 | yes |
| `string_length` | 2 | yes |
| `sound_stop_all` | 1 | yes |
