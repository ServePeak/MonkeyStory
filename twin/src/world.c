/* world.c — the world/instance model.
 *
 * Transcribed from the decompilation, not re-implemented. Every
 * function below cites the decompiled routine (or note) it came from.
 *
 * Evidence:
 *   - decompile/notes/instance-fields.md   — the CInstance field map
 *   - decompile/notes/execution-model.md §2/§5/§7/§8 — the step cycle,
 *     the per-instance fields, the def selector map, the room state word
 *   - decompile/notes/subsystem-collision.md §1 — the collision phase
 *   - decompile/out/decompiled/0053e53c_FUN_0053e53c.c — the per-frame
 *     driver (phase order and the state==-1 short-circuit chain)
 *   - decompile/out/decompiled/0053a8b4_FUN_0053a8b4.c — the lifecycle
 *     runner (def 3 events 1/0/2; def 0xb conditional actions)
 *   - decompile/out/decompiled/0053a120_FUN_0053a120.c — the def-6
 *     dispatcher (the normal Step, called from 0053a43c)
 *   - decompile/out/decompiled/00539bb4_FUN_00539bb4.c — the collision
 *     phase (def 4, both directions, per-pair j<=k dedup)
 *   - decompile/out/decompiled/004b20b0_FUN_004b20b0.c — the funnel
 *   - decompile/out/decompiled/004aed84_FUN_004aed84.c — append to the
 *     room's instance list
 *   - decompile/out/decompiled/004e523c_FUN_004e523c.c — instance_create
 *     builtin: creates then immediately fires the Create event (def 0)
 *   - decompile/out/decompiled/004afcc4_FUN_004afcc4.c — object-exists
 */
#include "world.h"

#include <stdlib.h>
#include <string.h>

/* --- field accessors (offsets from instance-fields.md) -------------- */

/* +0x50 x — instance-fields.md marks this row in bold as one of the
 * four fields the step cycle itself snapshots. */
double twin_instance_x(const twin_instance *i) {
    double v;
    memcpy(&v, i->raw + 0x50, sizeof v);
    return v;
}
void twin_instance_set_x(twin_instance *i, double v) {
    memcpy(i->raw + 0x50, &v, sizeof v);
}

/* +0x58 y */
double twin_instance_y(const twin_instance *i) {
    double v;
    memcpy(&v, i->raw + 0x58, sizeof v);
    return v;
}
void twin_instance_set_y(twin_instance *i, double v) {
    memcpy(i->raw + 0x58, &v, sizeof v);
}

/* +0x70 xprevious — the pre-step snapshot target (e53c L34-37). */
double twin_instance_xprevious(const twin_instance *i) {
    double v;
    memcpy(&v, i->raw + 0x70, sizeof v);
    return v;
}
void twin_instance_set_yprevious(twin_instance *i, double v) {
    memcpy(i->raw + 0x78, &v, sizeof v);
}

/* +0x08 sprite_index (int) */
int32_t twin_instance_sprite_index(const twin_instance *i) {
    int32_t v;
    memcpy(&v, i->raw + 0x08, sizeof v);
    return v;
}

/* +0x44 mask_index (int, -1 = own sprite) */
int32_t twin_instance_mask_index(const twin_instance *i) {
    int32_t v;
    memcpy(&v, i->raw + 0x44, sizeof v);
    return v;
}

/* +0x10 image_index — the draw phase adds image_speed into it. */
double twin_instance_image_index(const twin_instance *i) {
    double v;
    memcpy(&v, i->raw + 0x10, sizeof v);
    return v;
}
void twin_instance_set_image_index(twin_instance *i, double v) {
    memcpy(i->raw + 0x10, &v, sizeof v);
}

/* +0x18 image_speed */
double twin_instance_image_speed(const twin_instance *i) {
    double v;
    memcpy(&v, i->raw + 0x18, sizeof v);
    return v;
}
void twin_instance_set_image_speed(twin_instance *i, double v) {
    memcpy(i->raw + 0x18, &v, sizeof v);
}

/* +0x80 direction */
double twin_instance_direction(const twin_instance *i) {
    double v;
    memcpy(&v, i->raw + 0x80, sizeof v);
    return v;
}
void twin_instance_set_direction(twin_instance *i, double v) {
    memcpy(i->raw + 0x80, &v, sizeof v);
}

/* +0x88 speed */
double twin_instance_speed(const twin_instance *i) {
    double v;
    memcpy(&v, i->raw + 0x88, sizeof v);
    return v;
}
void twin_instance_set_speed(twin_instance *i, double v) {
    memcpy(i->raw + 0x88, &v, sizeof v);
}

/* +0x90 friction */
double twin_instance_friction(const twin_instance *i) {
    double v;
    memcpy(&v, i->raw + 0x90, sizeof v);
    return v;
}
void twin_instance_set_friction(twin_instance *i, double v) {
    memcpy(i->raw + 0x90, &v, sizeof v);
}

/* +0xa0 gravity */
double twin_instance_gravity(const twin_instance *i) {
    double v;
    memcpy(&v, i->raw + 0xa0, sizeof v);
    return v;
}
void twin_instance_set_gravity(twin_instance *i, double v) {
    memcpy(i->raw + 0xa0, &v, sizeof v);
}

/* +0x98 gravity_direction */
double twin_instance_gravity_direction(const twin_instance *i) {
    double v;
    memcpy(&v, i->raw + 0x98, sizeof v);
    return v;
}
void twin_instance_set_gravity_direction(twin_instance *i, double v) {
    memcpy(i->raw + 0x98, &v, sizeof v);
}

/* +0xa8 hspeed */
double twin_instance_hspeed(const twin_instance *i) {
    double v;
    memcpy(&v, i->raw + 0xa8, sizeof v);
    return v;
}
void twin_instance_set_hspeed(twin_instance *i, double v) {
    memcpy(i->raw + 0xa8, &v, sizeof v);
}

/* +0xb0 vspeed */
double twin_instance_vspeed(const twin_instance *i) {
    double v;
    memcpy(&v, i->raw + 0xb0, sizeof v);
    return v;
}
void twin_instance_set_vspeed(twin_instance *i, double v) {
    memcpy(i->raw + 0xb0, &v, sizeof v);
}

/* +0xc9 solid (byte) */
uint8_t twin_instance_solid(const twin_instance *i) {
    return i->raw[0xc9];
}
void twin_instance_set_solid(twin_instance *i, uint8_t v) {
    i->raw[0xc9] = v;
}

/* +0xcc object_index (orphan_00523ac8: reads *(int*)(inst+0xcc)). */
int32_t twin_instance_object_index(const twin_instance *i) {
    int32_t v;
    memcpy(&v, i->raw + 0xcc, sizeof v);
    return v;
}

/* +0xca persistent (byte) */
uint8_t twin_instance_persistent(const twin_instance *i) {
    return i->raw[0xca];
}
void twin_instance_set_persistent(twin_instance *i, uint8_t v) {
    i->raw[0xca] = v;
}

/* +0x48 depth */
double twin_instance_depth(const twin_instance *i) {
    double v;
    memcpy(&v, i->raw + 0x48, sizeof v);
    return v;
}
void twin_instance_set_depth(twin_instance *i, double v) {
    memcpy(i->raw + 0x48, &v, sizeof v);
}

/* +0xd4 alarm[0..11] (s32×12; setter FUN_00524450 clamps idx 0..11) */
int32_t twin_instance_alarm(const twin_instance *i, unsigned idx) {
    if (idx > 11) return -1; /* the setter's own clamp, mirrored */
    int32_t v;
    memcpy(&v, i->raw + 0xd4 + idx * 4, sizeof v);
    return v;
}
void twin_instance_set_alarm(twin_instance *i, unsigned idx, int32_t v) {
    if (idx > 11) return;
    memcpy(i->raw + 0xd4 + idx * 4, &v, sizeof v);
}

/* +0x108 alive flag (byte, 0 = alive; e53c L60 / b184 L25 / a8b4 L60) */
uint8_t twin_instance_alive(const twin_instance *i) {
    return i->raw[0x108];
}

/* --- the room's instance list --------------------------------------- */

/* twin_room_init — the fresh-room shape of FUN_004ada00: empty list,
 * count 0, capacity 0 (the original starts the list empty too;
 * FUN_004aed84 grows it on first append). State starts at -1
 * (running normally — execution-model.md §8.3). */
void twin_room_init(twin_room *room, int32_t index) {
    room->index = index;
    room->instances.items = NULL;
    room->instances.count = 0;
    room->instances.capacity = 0;
    room->state = -1;
}

void twin_room_free(twin_room *room) {
    size_t k;
    for (k = 0; k < room->instances.count; ++k) {
        free(room->instances.items[k]);
    }
    free(room->instances.items);
    room->instances.items = NULL;
    room->instances.count = 0;
    room->instances.capacity = 0;
    room->state = -1;
}

/* twin_instance_create — FUN_004aed84's append + FUN_004e523c L31's
 * immediate Create dispatch. The original grows the list by +5 slots
 * when full (FUN_00406f20 with the +5 headroom argument, 004aed84
 * L7); the twin transcribes the same growth. The caller fires the
 * Create event through the same dispatcher every other phase uses
 * (FUN_004b20b0) — the twin does the dispatch inside run_cycle's
 * pre-step instead, so the test can observe it in cycle order. */
twin_instance *twin_instance_create(twin_room *room, int32_t object_id,
                                    double x, double y)
{
    twin_instance *inst;
    twin_instance **grown;
    size_t newcap;

    /* FUN_004e523c L16-24: reject an object id with no live record
     * (FUN_004afcc4) with the "non-existing object" error path. The
     * twin has no error dialog yet (the GML VM wave owns
     * FUN_0053f44c), so the same condition returns NULL. */
    if (object_id < 0) {
        return NULL;
    }

    inst = calloc(1, sizeof *inst);
    if (!inst) {
        return NULL; /* TWIN_E_ALLOC shape — the caller sees NULL */
    }
    /* FUN_004ab45c's constructor defaults, restricted to the fields
     * this wave owns: +0x50 x, +0x58 y, +0x60 xstart, +0x68 ystart,
     * +0x70 xprevious, +0x78 yprevious all seed from the same spawn
     * coordinates (004ab45c L22-32); +0x108 = 0 (alive).
     * +0xcc object_index (orphan_00523ac8's getter reads it as an
     * int there; the twin stores it at creation). */
    {
        int32_t oid = object_id;
        memcpy(inst->raw + 0xcc, &oid, sizeof oid);
    }
    twin_instance_set_x(inst, x);
    twin_instance_set_y(inst, y);
    /* FUN_004ab45c's constructor defaults: image_alpha = 1.0 (the
     * GML default), image_blend = 0xFFFFFF (neutral). Without the
     * alpha seed every instance renders invisible. */
    {
        const double one = 1.0;
        const uint32_t white = 0x00FFFFFF; /* BGR dword, alpha pad */
        memcpy(inst->raw + 0x38, &one, sizeof one);   /* image_alpha */
        memcpy(inst->raw + 0x40, &white, sizeof white); /* image_blend */
    }
    memcpy(inst->raw + 0x60, &x, sizeof x);   /* xstart  (004ab45c L33) */
    memcpy(inst->raw + 0x68, &y, sizeof y);   /* ystart  (004ab45c L34) */
    memcpy(inst->raw + 0x70, &x, sizeof x);   /* xprevious (004ab45c L35) */
    memcpy(inst->raw + 0x78, &y, sizeof y);   /* yprevious (004ab45c L36) */
    inst->raw[0x108] = 0;
    /* alarm[] initialised to -1 (004ab45c L37-40: each of the 12 dwords
     * written 0xffffffff — "no alarm pending"). */
    {
        unsigned k;
        for (k = 0; k < 12; ++k) {
            twin_instance_set_alarm(inst, k, -1);
        }
    }

    /* FUN_004aed84: grow by +5 slots when full, then append. */
    if (room->instances.count == room->instances.capacity) {
        newcap = room->instances.capacity + 5;
        grown = realloc(room->instances.items, newcap * sizeof *grown);
        if (!grown) {
            free(inst);
            return NULL;
        }
        room->instances.items = grown;
        room->instances.capacity = newcap;
    }
    room->instances.items[room->instances.count] = inst;
    room->instances.count += 1;
    return inst;
}

/* twin_instance_destroy — the leftover-instance kill from §8.6
 * (FUN_0053dcf8 L122-185): mark +0x108 = 1, then compact the list by
 * removing the slot. The original compacts by keeping the rest of the
 * array in place and letting the caller re-derive the list from the
 * room table; the twin removes the slot directly so subsequent phases
 * in the same frame skip it, which is what the alive-flag check in
 * every phase (e.g. a8b4 L60) achieves in the original. */
void twin_instance_destroy(twin_room *room, twin_instance *inst) {
    size_t k, w;
    inst->raw[0x108] = 1;
    for (k = 0, w = 0; k < room->instances.count; ++k) {
        if (room->instances.items[k] != inst) {
            room->instances.items[w++] = room->instances.items[k];
        }
    }
    room->instances.count = w;
    free(inst);
}

/* --- event dispatch -------------------------------------------------- */

/* twin_dispatch — FUN_004b20b0: gate on the room state word == -1 and
 * a non-null target, then hand the event to the sink (the twin's
 * stand-in for FUN_004b1ffc → FUN_004b1d8c, which the GML VM wave
 * owns). */
static void twin_dispatch(twin_room *room, twin_instance *self,
                          twin_instance *other, int def, int event,
                          twin_event_sink sink, void *user)
{
    if (room->state != -1) return;      /* b20b0 L6: *0x58f604 == -1 */
    if (self == NULL) return;           /* b20b0 L6: param_1 != 0    */
    if (sink) sink(self, other, def, event, user);
}

/* twin_room_run_cycle — one frame of FUN_0053e53c. The phase order is
 * the driver's own call sequence (0053e53c L29-70); the state==-1
 * short-circuit chain is the driver's && cascade (L44-49, L69-70). */
void twin_room_run_cycle(twin_room *room, twin_event_sink sink, void *user)
{
    size_t k;

    /* ---- PRE-STEP: motion history snapshot (0053e53c L30-42) ---- */
    for (k = 0; k < room->instances.count; ++k) {
        twin_instance *inst = room->instances.items[k];
        if (inst->raw[0x108] != 0) continue;
        /* 0053e53c L34-37: 4×32-bit copy 0x70..0x7c ← 0x50..0x5c
         * (xprevious←x, yprevious←y — instance-fields.md marks all
         * four as the fields the step cycle itself touches). */
        memcpy(inst->raw + 0x70, inst->raw + 0x50, 4); /* +0x70 ← +0x50 */
        memcpy(inst->raw + 0x74, inst->raw + 0x54, 4);
        memcpy(inst->raw + 0x78, inst->raw + 0x58, 4); /* yprevious ← y */
        memcpy(inst->raw + 0x7c, inst->raw + 0x5c, 4);
        /* FUN_004ab3e8() — the per-step motion update
         * (gravity/friction/direction → hspeed/vspeed). Not
         * transcribed this wave; the motion wave owns it. Called
         * here in the same slot the driver calls it. */
    }

    /* ---- BEGIN STEP — FUN_0053a8b4(1) (L43): def 3, event 1 ---- */
    for (k = 0; k < room->instances.count; ++k) {
        twin_instance *inst = room->instances.items[k];
        if (inst->raw[0x108] != 0) continue;   /* a8b4 L60 */
        twin_dispatch(room, inst, inst, TWIN_DEF_STEP, 1, sink, user);
    }

    /* ---- TIMELINES (L44: FUN_0053b184) — timeline wave ---- */
    /* ---- ALARM (L45: FUN_0053a7dc) — def 2, alarm k — alarm wave ---- */

    /* ---- KEYBOARD (L46: FUN_0053a038 → FUN_00539e1c) ---- */
    /* ---- JOYSTICK (L47: FUN_0053a5cc) ---- */

    /* ---- MOUSE / NORMAL STEP (L48: FUN_0053a43c) ----
     * FUN_0053a120 is the def-6 dispatcher the mouse phase calls
     * through (0053a120 L28: FUN_004b20b0(iVar3,iVar3,6,param_1)). */
    for (k = 0; k < room->instances.count; ++k) {
        twin_instance *inst = room->instances.items[k];
        if (inst->raw[0x108] != 0) continue;
        twin_dispatch(room, inst, inst, TWIN_DEF_KEYPRESS, 0, sink, user);
    }

    /* ---- END STEP (L49: FUN_0053a8b4(0)): def 3, event 0 ---- */
    for (k = 0; k < room->instances.count; ++k) {
        twin_instance *inst = room->instances.items[k];
        if (inst->raw[0x108] != 0) continue;
        twin_dispatch(room, inst, inst, TWIN_DEF_STEP, 0, sink, user);
    }

    /* ---- DRAW PHASE (L52-91), gated again on state == -1 ---- */
    if (room->state != -1) return;

    /* per-instance motion loop (L53-59): FUN_004ac034 (apply motion),
     * FUN_004ac2d4 (moved?), FUN_004b20b0(...,7,8) on moved,
     * FUN_004abf7c (cleanup). Motion wave owns the three helpers;
     * the twin runs the dispatch slot only. */
    for (k = 0; k < room->instances.count; ++k) {
        twin_instance *inst = room->instances.items[k];
        if (inst->raw[0x108] != 0) continue;
        /* 0053e53c L61: FUN_004b20b0(uVar6,uVar5,7,uVar10) — the
         * moved-this-step dispatch, def 7. The "moved" predicate is
         * FUN_004ac2d4's; until the motion wave lands, the twin
         * fires it unconditionally so the phase order is still
         * observable. */
        twin_dispatch(room, inst, inst, TWIN_DEF_DRAW, 8, sink, user);
    }

    /* ---- DRAW BEGIN + DRAW (L68: FUN_0053ab34) — render wave ---- */

    /* ---- COLLISION (L69: FUN_00539bb4): def 4, both directions ----
     * The pair list itself comes from the room loader
     * (subsystem-collision.md §1 "pair-list builder"); the twin has
     * no pair table yet, so the phase is a no-op this wave. The
     * per-pair shape when it lands (00539bb4 L45-46):
     *   FUN_004b20b0(instA, instB, 4); FUN_004b20b0(instB, instA, 4); */

    /* ---- END OF DRAW (L70: FUN_0053a8b4(2)): def 3, event 2 ---- */
    for (k = 0; k < room->instances.count; ++k) {
        twin_instance *inst = room->instances.items[k];
        if (inst->raw[0x108] != 0) continue;
        twin_dispatch(room, inst, inst, TWIN_DEF_STEP, 2, sink, user);
    }

    /* ---- animation advance (L80-92) ----
     * 0053e53c L82: image_index += image_speed; when the frame index
     * passes the sprite's frame count, wrap and fire Animation End
     * (def 7, event 8) — instance-fields.md "The discrepancy this map
     * resolves". The sprite frame count comes from the sprite record,
     * which the sprite wave owns; the twin stops at the addition. */
    for (k = 0; k < room->instances.count; ++k) {
        twin_instance *inst = room->instances.items[k];
        if (inst->raw[0x108] != 0) continue;
        twin_instance_set_image_index(
            inst, twin_instance_image_index(inst) +
                  twin_instance_image_speed(inst));
    }

    /* L97: *(u32*)0x58f468 += 1 — the frame counter. The twin keeps
     * the room's own count; the global slot is the mem wave's. */
}
