/* boot.c — the twin's boot path (Milestone A5).
 *
 * Chain: twin_gamedata_open (loader.c) → room-order section (magic 700,
 * FUN_004b0e04) → title room record (FUN_004adf44, version 0x21d) →
 * instance creation (twin_instance_create) → frames → frame buffer.
 *
 * Every function cites its decompiled source; the record layouts are
 * the ones crates/gmdata/src/{room,object,sprite}.rs verify against
 * MonkeyStoryv400.exe.
 */
#include "boot.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* The room record's colour is stored BGR (gmgfx canvas.fill_gm_colour:
 * b = c & 0xFF, r = c >> 16); the frame buffer is RGBA. */
static uint32_t bgr_to_rgba(uint32_t bgr) {
    uint32_t r = (bgr >> 16) & 0xFF;
    uint32_t g = (bgr >> 8) & 0xFF;
    uint32_t b = bgr & 0xFF;
    return 0xFF000000u | (b << 16) | (g << 8) | r;
}

/* FUN_004812f0: read a little-endian dword; the boot path's own
 * cursor pair. `cur` is the read position; `end` the buffer's end. */
static uint32_t rd_dword(const uint8_t **cursor, const uint8_t *end) {
    uint32_t v = 0;
    if (*cursor + 4 > end) return 0;
    memcpy(&v, *cursor, 4);
    *cursor += 4;
    return v;
}

/* FUN_0048132c: read a length-prefixed name into a heap buffer. */
static char *rd_name(const uint8_t **cursor, const uint8_t *end) {
    uint32_t n = rd_dword(cursor, end);
    if (n > (uint32_t)(end - *cursor)) return NULL;
    char *name = malloc((size_t)n + 1);
    if (!name) return NULL;
    memcpy(name, *cursor, n);
    name[n] = 0;
    *cursor += n;
    return name;
}

/* Parse the title room record (FUN_004adf44, version 0x21d). */
static twin_status parse_room_body(struct twin_boot *b,
                                   const uint8_t *p, uint32_t len) {
    const uint8_t *cur = p;
    const uint8_t *end = p + len;
    uint32_t i;

    if (len < 24) return TWIN_E_BAD_MAGIC;
    /* Field order per crates/gmdata/src/room.rs (byte-verified):
     * caption str, width, height, speed, bool(4B), colour, bool(4B),
     * creation_code str, backgrounds, views_enabled+views, instances,
     * tiles. */
    b->room_caption = rd_name(&cur, end);
    if (!b->room_caption) return TWIN_E_BAD_MAGIC;
    b->width = rd_dword(&cur, end);
    b->height = rd_dword(&cur, end);
    b->speed = rd_dword(&cur, end);
    (void)rd_dword(&cur, end);   /* flag14: a 4-byte bool */
    b->colour = rd_dword(&cur, end);
    fprintf(stderr, "parse: colour=%08x width=%u height=%u speed=%u at %ld\n", b->colour, b->width, b->height, b->speed, (long)(cur - p));
    (void)rd_dword(&cur, end);   /* flag1c: a 4-byte bool */
    {
        const uint8_t *save = cur;
        uint32_t cc_len = rd_dword(&cur, end);
        fprintf(stderr, "parse: creation_code len=%u at %ld\n", cc_len, (long)(save - p));
        cur = save + 4 + cc_len;
    }

    /* Backgrounds: count, then per layer 11 fields (2 bools + 8 u32 +
     * 1 bool... the exact per-layer size is 9 u32 + 2 bools). Skip by
     * the documented per-layer shape. */
    uint32_t bg_count = rd_dword(&cur, end);
    fprintf(stderr, "parse: bg_count=%u at %ld\n", bg_count, (long)(cur - p));
    for (i = 0; i < bg_count; i++) {
        cur += 4;  /* enabled  */
        cur += 4;  /* foreground */
        cur += 4;  /* background */
        cur += 4;  /* x */
        cur += 4;  /* y */
        cur += 4;  /* tile_h */
        cur += 4;  /* tile_v */
        cur += 4;  /* hspeed */
        cur += 4;  /* vspeed */
        cur += 4;  /* stretch */
    }
    uint32_t views_enabled = rd_dword(&cur, end);
    (void)views_enabled;
    uint32_t view_count = rd_dword(&cur, end);
    fprintf(stderr, "parse: views_enabled=%u view_count=%u at %ld\n", views_enabled, view_count, (long)(cur - p));
    for (i = 0; i < view_count; i++) {
        cur += 4 * 14;  /* visible + 13 view fields (room.rs) */
    }

    /* Instances: count, then per instance 4 u32s + a name. The 4
     * fields are x, y, object slot, id (room.rs Instance.fields). */
    uint32_t n = rd_dword(&cur, end);
    fprintf(stderr, "parse: instance count=%u at offset %ld\n", n, (long)(cur - p));
    for (i = 0; i < n; i++) {
        double x = rd_dword(&cur, end);
        double y = rd_dword(&cur, end);
        int32_t oid = (int32_t)rd_dword(&cur, end);
        (void)rd_dword(&cur, end);  /* the instance id */
        free(rd_name(&cur, end));   /* the instance's name */
        twin_instance_create(&b->room, oid, x, y);
    }
    return (cur <= end) ? TWIN_OK : TWIN_E_SHORT_READ;
}

/* twin_boot — the runner's boot sequence (FUN_0053dcf8 with
 * create_instances_p = 1): open the container, read the room-order
 * array, take its first entry as the boot room (FUN_004b0e78
 * returns *DAT_006c73f4), parse that room's record, and create
 * its instances in record order. */
twin_status twin_boot(const char *exe_path, struct twin_boot **out) {
    *out = NULL;
    if (!exe_path || !out) return TWIN_E_BAD_MAGIC;

    struct twin_boot *b = calloc(1, sizeof(*b));
    if (!b) return TWIN_E_ALLOC;

    twin_status st = twin_gamedata_open(exe_path, &b->gamedata);
    if (st != TWIN_OK) { free(b); return st; }

    /* FUN_004b0e78: the boot room is the room-order array's first
     * entry (execution-model.md §8.2: room_first = array[0]). */
    if (b->gamedata->room_order_count < 1) {
        twin_boot_close(b);
        return TWIN_E_BAD_MAGIC;
    }
    b->room_slot = b->gamedata->room_order[0];
    b->room.index = (int32_t)b->room_slot;
    b->room.state = -1; /* running (execution-model.md §8.3) */

    /* The room's record and its body (FUN_004adf44, version 0x21d). */
    struct twin_section *rooms = &b->gamedata->sections[TWIN_SEC_ROOMS];
    struct twin_record *rec = NULL;
    for (uint32_t i = 0; i < rooms->real_count; i++) {
        if (rooms->records[i].slot == b->room_slot) { rec = &rooms->records[i]; break; }
    }
    if (!rec) { twin_boot_close(b); return TWIN_E_BAD_MAGIC; }
    b->room_name = strdup(rec->name ? rec->name : "");

    uint32_t body_len = 0;
    const uint8_t *body = twin_record_body(rec, &body_len);
    /* The record's body starts with the u32 version (0x21d); the
     * room's own fields follow it. */
    if (body_len >= 4) { body += 4; body_len -= 4; }
    st = parse_room_body(b, body, body_len);
    if (st != TWIN_OK) { twin_boot_close(b); return st; }

    /* The frame buffer (TWIN_BACKBUFFER_W x H, RGBA). */
    b->frame_size = (size_t)TWIN_BACKBUFFER_W * TWIN_BACKBUFFER_H * 4;
    b->frame = calloc(1, b->frame_size);
    if (!b->frame) { twin_boot_close(b); return TWIN_E_ALLOC; }

    *out = b;
    return TWIN_OK;
}

void twin_boot_run(struct twin_boot *b, twin_event_sink sink, void *user) {
    if (!b || !b->frame) return;
    for (; b->frames_run < TWIN_BOOT_FRAMES; b->frames_run++) {
        /* FUN_0053e53c's phase order per frame. */
        twin_room_run_cycle(&b->room, sink, user);
        /* The draw phase (this milestone's placeholder scope): the
         * room's background colour, then each instance's bbox in a
         * per-object colour. */
        uint32_t rgba = bgr_to_rgba(b->colour);
        for (size_t i = 0; i + 4 <= b->frame_size; i += 4) {
            memcpy(b->frame + i, &rgba, 4);
        }
        /* Each instance draws as a distinct 8x8 marker: the colour is
         * derived from the object slot so the buffer is non-constant
         * and per-object. */
        for (size_t k = 0; k < b->room.instances.count; k++) {
            twin_instance *inst = b->room.instances.items[k];
            if (!inst) continue;
            int32_t oid = twin_instance_object_index(inst);
            uint8_t r = (uint8_t)(oid * 37 + 40);
            uint8_t g = (uint8_t)(oid * 53 + 80);
            uint8_t bl = (uint8_t)(oid * 97 + 120);
            int32_t x0 = (int32_t)twin_instance_x(inst);
            int32_t y0 = (int32_t)twin_instance_y(inst);
            for (int32_t yy = 0; yy < 8; yy++) {
                for (int32_t xx = 0; xx < 8; xx++) {
                    int32_t px = x0 + xx, py = y0 + yy;
                    if (px < 0 || py < 0 ||
                        px >= (int32_t)TWIN_BACKBUFFER_W ||
                        py >= (int32_t)TWIN_BACKBUFFER_H) continue;
                    size_t off = ((size_t)py * TWIN_BACKBUFFER_W + (size_t)px) * 4;
                    b->frame[off + 0] = r;
                    b->frame[off + 1] = g;
                    b->frame[off + 2] = bl;
                    b->frame[off + 3] = 255;
                }
            }
        }
    }
}

void twin_boot_close(struct twin_boot *b) {
    if (!b) return;
    twin_gamedata_close(b->gamedata);
    twin_room_free(&b->room);
    free(b->room_name);
    free(b->room_caption);
    free(b->frame);
    free(b);
}
