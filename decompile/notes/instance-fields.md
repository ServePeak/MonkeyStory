# Instance fields, from the runner's own accessors

The authoritative map for `CInstance` (368 bytes). Not read out of decompiled C
and attributed to a pointer by eye — derived from the routines GameMaker itself
calls when GML reads or writes each variable:

    FUN_00525c08("xprevious", GETTER, SETTER, writable);

Each getter copies the field into a 24-byte GML value: it writes the type tag,
then reads the low and high dwords of the double. So the offset in the accessor
*is* the field offset. Reproduce with:

    python3 tools/instance_fields.py decompile/MonkeyStoryv400.pe.bin \
        decompile/out/decompiled/00525154_FUN_00525154.c decompile/out/instance-fields.csv

Thirty of the thirty-nine registered instance variables decode this way.

| Variable | Offset | Span | Getter |
| --- | --- | --- | --- |
| `image_xscale` | +0x20 | 8 | 0x00523cb8 |
| `image_yscale` | +0x28 | 8 | 0x00523ccc |
| `image_angle` | +0x30 | 8 | 0x00523ce0 |
| `image_alpha` | +0x38 | 8 | 0x00523cf4 |
| `image_blend` | +0x40 | 4 | 0x00523d08 |
| `depth` | +0x48 | 8 | 0x00523adc |
| **`x`** | **+0x50** | 8 | 0x005238e8 |
| **`y`** | **+0x58** | 8 | 0x005238fc |
| `xstart` | +0x60 | 8 | 0x00523938 |
| `ystart` | +0x68 | 8 | 0x0052394c |
| `xprevious` | +0x70 | 8 | 0x00523910 |
| `yprevious` | +0x78 | 8 | 0x00523924 |
| `direction` | +0x80 | 8 | 0x00523998 |
| `speed` | +0x88 | 8 | 0x005239b4 |
| `friction` | +0x90 | 8 | 0x005239d0 |
| `gravity_direction` | +0x98 | 8 | 0x00523a08 |
| `gravity` | +0xa0 | 8 | 0x005239ec |
| `hspeed` | +0xa8 | 8 | 0x00523960 |
| `vspeed` | +0xb0 | 8 | 0x0052397c |
| `path_position` | +0x110 | 8 | 0x00523d60 |
| `path_positionprevious` | +0x118 | 8 | 0x00523d7c |
| `path_speed` | +0x120 | 8 | 0x00523d98 |
| `path_scale` | +0x128 | 8 | 0x00523db4 |
| `path_orientation` | +0x130 | 8 | 0x00523dd0 |
| `timeline_position` | +0x158 | 8 | 0x00523e14 |
| `timeline_speed` | +0x160 | 8 | 0x00523e30 |

Nine registered names did not decode: their getters read through a helper rather
than a plain `mov edx, [eax+off]`, so a single-read heuristic misses them. The
ones the other notes care about are known from their *setters* instead — `alarm`
writes `inst+0xd4+idx*4` (`FUN_00524450`, clamped to 0..11) — and the rest are
listed in `out/instance-fields.csv` with empty offsets for whoever needs them.

Two names decoded to the same offset: `sprite_index` and `image_index` both
report +0x10. Either they are aliases in this build, or one getter reads a second
field that the heuristic cannot see. Worth settling before the port defines its
struct: the difference decides whether `sprite_index` and `image_index` are one
field or two.

## One discrepancy this map exposes

The step loop's draw phase contains

    *(double *)(inst + 0x10) = *(double *)(inst + 0x10) + *(double *)(inst + 0x18);
    if (camera_bound <= floor(...)) { ... subtract the camera ...; dispatch(7, 8) }

which reads exactly like `x += hspeed` with camera clamping — and the earlier
execution note recorded it as such. But `+0x10` is not `x`: the accessors put
`x` at `+0x50` and `hspeed` at `+0xa8`. So either the pointer in that loop is not
a `CInstance` (`FUN_004ad5e8` returns `room->instances[slot]`, from `room+0x6c`),
or the draw phase integrates a second pair of doubles that shadows the real
position. The port cannot guess this one: the step loop is the parity core, so
the field must be identified before `gmrt` fixes its struct. Recorded as an open
question rather than resolved by preference.
