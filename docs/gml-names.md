# Variables the game reads that the port does not define

6 names, most frequent first. Each one currently reads 0 in the port:
a condition on it is quietly false, which is how `bbox_bottom` hid.

| name | uses | example sites |
| --- | --- | --- |
| `map_view` | 79 | object 0 (Monkey) 8/0  [code]; object 3 (Wall) 8/0  [code]; object 124 (1stjob NPC) 8/0  [code] |
| `horizontal_indent` | 78 | object 0 (Monkey) 8/0  [code]; object 3 (Wall) 8/0  [code]; object 124 (1stjob NPC) 8/0  [code] |
| `vertical_indent` | 77 | object 0 (Monkey) 8/0  [code]; object 3 (Wall) 8/0  [code]; object 124 (1stjob NPC) 8/0  [code] |
| `Arial` | 4 | object 0 (Monkey) 7/4  [code]; object 23 (Prep) 7/2  [code]; object 94 (Load) 2/0  [code] |
| `No` | 1 | script 4 (Debug) |
| `fouthjob` | 1 | object 700 (MonkiMastr) 6/4 action_if_variable [params] |

A name that survives all of that is one the *game* does not define either, so the
runner reads 0 there too and the port matches it by reading 0. The largest are
the minimap's `view_xview[map_view]` and its `horizontal_indent`/
`vertical_indent`, which the author never set; `Arial` is a font name passed as
a bare word to `message_text_font`, which GameMaker reads as 0 as well.
