# Instance fields, from the runner's own accessors

The authoritative map for `CInstance` (368 bytes). Not read out of decompiled C
and attributed to a pointer by eye — derived from the routines GameMaker itself
calls when GML reads each variable:

    FUN_00525c08("xprevious", GETTER, SETTER, writable);

Each getter copies the field into a 24-byte GML value, and now that the accessors
are decompiled (`decompile/ghidra/scripts/OrphanCode.java` claims them: nothing
calls them directly and they sat outside every function body) the field is right
there in the C:

    *(double *)(param_3 + 2) = *(double *)(param_1 + 0x50);      // x
    *(double *)(param_3 + 2) = (double)*(int *)(param_1 + 8);    // sprite_index

Reproduce with:

    python3 tools/instance_fields.py decompile/MonkeyStoryv400.pe.bin \
        decompile/out/decompiled/00525154_FUN_00525154.c \
        decompile/out/decompiled decompile/out/instance-fields.csv

Thirty-eight of the thirty-nine registered instance variables decode this way.

| Variable | Offset | Variable | Offset |
| --- | --- | --- | --- |
| `sprite_index` | +0x08 (int) | `direction` | +0x80 |
| `image_index` | +0x10 | `speed` | +0x88 |
| `image_single` | +0x18 | `friction` | +0x90 |
| `image_speed` | +0x18 | `gravity_direction` | +0x98 |
| `image_xscale` | +0x20 | `gravity` | +0xa0 |
| `image_yscale` | +0x28 | `hspeed` | +0xa8 |
| `image_angle` | +0x30 | `vspeed` | +0xb0 |
| `image_alpha` | +0x38 | `solid` | +0xc9 |
| `image_blend` | +0x40 | `persistent` | +0xca |
| `mask_index` | +0x44 (int) | `path_position` | +0x110 |
| `depth` | +0x48 | `path_positionprevious` | +0x118 |
| **`x`** | **+0x50** | `path_speed` | +0x120 |
| **`y`** | **+0x58** | `path_scale` | +0x128 |
| `xstart` | +0x60 | `path_orientation` | +0x130 |
| `ystart` | +0x68 | `path_endaction` | +0x138 |
| **`xprevious`** | **+0x70** | `timeline_index` | +0x150 |
| **`yprevious`** | **+0x78** | `timeline_position` | +0x158 |
| | | `timeline_speed` | +0x160 |
| | | `timeline_running` | +0x168 |
| | | `timeline_loop` | +0x169 |

`image_single` and `image_speed` both decode to +0x18: in GameMaker one is the
other's alternative, so they are plausibly one field with two names, but that is
an inference, not something these accessors prove.

## The discrepancy this map resolves

The step loop's draw phase ends with, per instance:

    *(double *)(inst + 0x10) = *(double *)(inst + 0x10) + *(double *)(inst + 0x18);
    t = FUN_004238e8();
    b = FUN_004ab370(inst);
    if (b <= t) { ... subtract b from +0x10 ...; dispatch(inst, inst, 7, 8); }

An earlier note read this as `x += hspeed` with camera clamping, because at the
time `+0x10` and `+0x18` were unattributed. With the map they are `image_index`
and `image_speed`, so the code is **the animation advance**: add the speed, and
when the frame index passes the sprite's frame count, wrap it and run the
Animation End event (`def 7`, sub-event 8). The helpers need identifying as
sprite frame count and current frame index rather than as camera maths — which
also means the earlier note's "camera clamp" was a second guess built on the
first one being wrong.

Corollary for the port: the instance's `x` is *not* integrated in the draw phase.
Where `x += hspeed` happens is still unlocated, and that is a real open question
for `gmrt`, not a detail — GM8 must apply motion somewhere, and it is not here.
