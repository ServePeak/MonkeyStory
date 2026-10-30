/* boot.h — the twin's boot path: loader → room table → title room →
 * instance creation → the dispatch cycle → a frame buffer.
 *
 * Milestone A5 (docs/parity-plan.md A4/A5): "twin boots the title and
 * produces a frame buffer" from real game data. Evidence:
 *   - decompile/notes/execution-model.md §1/§8 — the boot sequence
 *     (FUN_0053e404 loads FUN_004b0e78's room), the room-order array
 *     (§8.2, FUN_004b0e04), the frame loop and the 1,000,000/room_speed
 *     microsecond frame budget
 *   - decompile/notes/execution-model.md §11 — the room-order section
 *     (magic 700): its entries are room slots, the first is 1,
 *     "Monkey Story", the title screen; FUN_004b0e78 returns *DAT_006c73f4
 *   - decompile/notes/data-inventory.md — the room record's anchored
 *     field map
 *   - crates/gmdata/src/{room,object,sprite}.rs and crates/mkboot/src/
 *     lib.rs — the byte-verified record layouts the twin transcribes
 *
 * Scope of THIS milestone (documented per the assignment): the draw
 * phase fills each instance's bounding box with its sprite's
 * placeholder colour and paints the room's background colour first.
 * The real sprite decode (gmgfx::texture), the tiles, the background
 * layers and the Draw-event draw list are the render wave's.
 */
#ifndef TWIN_BOOT_H
#define TWIN_BOOT_H

#include "contracts.h"
#include "loader.h"
#include "world.h"

#include <stddef.h>
#include <stdint.h>

/* 30 frames = 1 second at speed 30 (FUN_0053e810: 1,000,000/room_speed
 * microseconds per frame; every anchored room stores speed 30). */
#define TWIN_BOOT_FRAMES 30u

/* One sprite slot, reduced to what the placeholder draw needs. Layout
 * from gmdata/sprite.rs (FUN_004a6000's read order): version 800,
 * origin_x, origin_y, subimage_count, then per frame version 800,
 * width, height, blob. The twin reads the FIRST frame's size; the
 * pixel bytes stay untouched until the render wave. */
struct twin_boot_sprite {
    uint32_t width;
    uint32_t height;
    uint32_t origin_x;
    uint32_t origin_y;
    uint8_t  have;   /* the slot holds a real record */
};

/* One object slot, reduced to what the boot draw needs. Field order
 * from gmdata/object.rs (FUN_004ae4ec's byte-verified map): version
 * 0x1ae, f04 (the sprite slot), f08, f09 (visible), f0c (depth),
 * f10, f14 (parent), f18 (mask), then the event groups. */
struct twin_boot_object {
    int32_t  sprite;    /* f04 */
    double   depth;     /* f0c — mkboot ObjectDef::from_record */
    uint8_t  visible;   /* f09 */
    uint8_t  has_draw;  /* the object carries a (8,0) Draw event */
    uint8_t  have;      /* the slot holds a real record */
};

/* The booted game. */
struct twin_boot {
    struct twin_gamedata *gamedata;

    /* The room-order section (magic 700, FUN_004b0e04): u32 count,
     * then count room-slot indices. room_order[0] is where the game
     * boots (FUN_004b0e78 returns *DAT_006c73f4, the array's first
     * entry). */
    uint32_t *room_order;
    uint32_t  room_order_count;
    uint32_t  room_slot;

    /* The room record (FUN_004adf44, version 0x21d). colour is stored
     * BGR (gmgfx canvas.fill_gm_colour: b = c & 0xFF, r = c >> 16). */
    char     *room_name;     /* the record's name (FUN_0048132c) */
    char     *room_caption;  /* the caption string */
    uint32_t  width;         /* +0x0c */
    uint32_t  height;        /* +0x10 */
    uint32_t  speed;         /* +0x08 */
    uint32_t  colour;        /* +0x18, the background/clear colour */

    /* The room's enabled background layers, in record order: the
     * fields parse_room_body skips. The draw phase draws these first
     * (non-foreground layers under the instances, foreground layers
     * above), tiling horizontally when tile_h is set. */
    struct twin_room_bg {
        uint8_t  enabled;
        uint8_t  foreground;
        uint32_t background; /* the background resource's slot */
        int32_t  x, y;
        uint8_t  tile_h, tile_v;
    } bgs[8];
    uint32_t bg_count;

    /* Slot-indexed resource reductions (every reference names a SLOT,
     * data-inventory.md "Index semantics"; the sections are sparse). */
    struct twin_boot_sprite *sprites;  /* [slot_count] */
    struct twin_boot_object *objects;  /* [slot_count] */

    /* The live room: world.c's model with the title room's instances
     * created in record order (FUN_004adf44's instance loop). */
    struct twin_room room;
    uint32_t frames_run;

    /* TWIN_BACKBUFFER_W x TWIN_BACKBUFFER_H, RGBA, 4 bytes per pixel,
     * row-major. Filled by the draw phase each frame. */
    uint8_t *frame;
    size_t   frame_size;
};

/* Boot: twin_gamedata_open, the room-order section, the title room's
 * record, the object/sprite reductions, instance creation, and the
 * room-start event sequence (FUN_0053dcf8 with create_instances_p=1).
 * Returns TWIN_OK and sets *out on success. */
twin_status twin_boot(const char *exe_path, struct twin_boot **out);

/* Run frames until TWIN_BOOT_FRAMES have run: one twin_room_run_cycle
 * (FUN_0053e53c's phase order) per frame, then the draw phase fills
 * the frame buffer. sink/user pass through to the dispatcher. */
void twin_boot_run(struct twin_boot *b, twin_event_sink sink, void *user);

/* Free everything. */
void twin_boot_close(struct twin_boot *b);

#endif /* TWIN_BOOT_H */
