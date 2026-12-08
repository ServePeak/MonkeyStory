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
#include "render.h"
#include "sprite.h"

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

/* A little-endian dword at an already bounds-checked position. */
static uint32_t rd32_at(const uint8_t *p) {
    return (uint32_t)p[0] | ((uint32_t)p[1] << 8)
         | ((uint32_t)p[2] << 16) | ((uint32_t)p[3] << 24);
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
    (void)rd_dword(&cur, end);   /* flag1c: a 4-byte bool */
    {
        const uint8_t *save = cur;
        uint32_t cc_len = rd_dword(&cur, end);
        cur = save + 4 + cc_len;
    }

    /* Backgrounds: count, then per layer 10 dwords (the booleans are
     * dwords on disk: enabled, foreground, background, x, y, tile_h,
     * tile_v, hspeed, vspeed, stretch). Store the enabled layers for
     * the draw phase. */
    uint32_t bg_count = rd_dword(&cur, end);
    b->bg_count = 0;
    for (i = 0; i < bg_count; i++) {
        const uint8_t *f = cur;
        cur += 4 * 10;
        if (cur > end) return TWIN_E_SHORT_READ;
        uint32_t enabled = f[0] | (f[1] << 8) | ((uint32_t)f[2] << 16) | ((uint32_t)f[3] << 24);
        uint32_t foreground = f[4] | (f[5] << 8) | ((uint32_t)f[6] << 16) | ((uint32_t)f[7] << 24);
        uint32_t background = f[8] | (f[9] << 8) | ((uint32_t)f[10] << 16) | ((uint32_t)f[11] << 24);
        int32_t bx = (int32_t)(f[12] | (f[13] << 8) | ((uint32_t)f[14] << 16) | ((uint32_t)f[15] << 24));
        int32_t by = (int32_t)(f[16] | (f[17] << 8) | ((uint32_t)f[18] << 16) | ((uint32_t)f[19] << 24));
        uint32_t tile_h = f[20] | (f[21] << 8) | ((uint32_t)f[22] << 16) | ((uint32_t)f[23] << 24);
        uint32_t tile_v = f[24] | (f[25] << 8) | ((uint32_t)f[26] << 16) | ((uint32_t)f[27] << 24);
        if (enabled && b->bg_count < 8) {
            struct twin_room_bg *bg = &b->bgs[b->bg_count++];
            bg->enabled = 1;
            bg->foreground = (uint8_t)(foreground != 0);
            bg->background = background;
            bg->x = bx;
            bg->y = by;
            bg->tile_h = (uint8_t)(tile_h != 0);
            bg->tile_v = (uint8_t)(tile_v != 0);
        }
    }
    uint32_t views_enabled = rd_dword(&cur, end);
    (void)views_enabled;
    uint32_t view_count = rd_dword(&cur, end);
    for (i = 0; i < view_count; i++) {
        cur += 4 * 14;  /* visible + 13 view fields (room.rs) */
    }

    /* Instances: count, then per instance 4 u32s + a name. The 4
     * fields are x, y, object slot, id (room.rs Instance.fields). */
    uint32_t n = rd_dword(&cur, end);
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
static void build_reductions(struct twin_boot *b);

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

    build_reductions(b);
    *out = b;
    return TWIN_OK;
}

/* build_reductions — fill b->objects[slot] for every real OBJECTS
 * record: the sprite (f04), the visible flag (f09), the depth (f0c,
 * stored raw — the boot draw sorts on it) and has_draw (the object
 * carries a (8,0) Draw event: gmdata/object.rs's event walk — for
 * each of groups+1 group slots, the event kinds until a negative
 * terminator; a kind 0 in the group whose INDEX is 8 = the plain
 * Draw). The action bodies are skipped, not parsed. */
static void build_reductions(struct twin_boot *b) {
    const struct twin_section *objs =
        &b->gamedata->sections[TWIN_SEC_OBJECTS];
    if (objs->slot_count == 0) return;
    b->objects = calloc(objs->slot_count, sizeof *b->objects);
    if (!b->objects) return;

    for (uint32_t r = 0; r < objs->real_count; r++) {
        const struct twin_record *rec = &objs->records[r];
        if (rec->slot >= objs->slot_count) continue;
        uint32_t len = 0;
        const uint8_t *p = twin_record_body(rec, &len);
        const uint8_t *end = p + len;
        struct twin_boot_object *ob = &b->objects[rec->slot];
        ob->have = 1;
        /* The field order and sizes are the ones crates/gmdata/src/object.rs
         * verifies against the real exe: version, f04 u32, f08/f09 bool
         * dwords, f0c a signed Delphi Integer (depth), f10 bool, f14/f18
         * u32, then the group count. The old bounds-free walk read f09 from
         * the depth field, treated f10 as a double, started the group walk
         * eight bytes late, and eventually ran off the mapped record.
         *
         * NEED is the twin's equivalent of the Rust reader's `need()`. */
#define NEED(n) do { \
        if (p > end || (size_t)(end - p) < (size_t)(n)) goto next_record; \
    } while (0)
        NEED(36);
        p += 4;                                  /* version 0x1ae */
        ob->sprite = (int32_t)rd32_at(p); p += 4;   /* f04 */
        p += 4;                                  /* f08 solid */
        ob->visible = (uint8_t)(rd32_at(p) != 0); p += 4; /* f09 */
        ob->depth = (double)(int32_t)rd32_at(p); p += 4;  /* f0c */
        p += 12;                                 /* f10, f14, f18 */
        uint32_t groups = rd32_at(p); p += 4;
        int has_draw = 0;
        for (uint32_t g = 0; g <= groups; g++) {
            NEED(4);
            int32_t kind = (int32_t)rd32_at(p); p += 4;
            if (kind < 0) break;
            NEED(8);
            p += 4;                              /* event version 0x190 */
            uint32_t acount = rd32_at(p); p += 4;
            if (g == 8 && kind == 0 && acount > 0) has_draw = 1;
            for (uint32_t a = 0; a < acount; a++) {
                NEED(32); /* version + f04..f18 + field28 (three bool dwords) */
                p += 32;
                NEED(4);
                uint32_t n = rd32_at(p); p += 4;    /* name */
                if (n > (uint32_t)(end - p)) goto next_record;
                p += n;
                NEED(4);
                n = rd32_at(p); p += 4;             /* code */
                if (n > (uint32_t)(end - p)) goto next_record;
                p += n;
                NEED(8);
                uint32_t ints = rd32_at(p + 4); p += 8; /* field36, int_count */
                if (ints > 1000000 || (size_t)ints * 4 > (size_t)(end - p))
                    goto next_record;
                p += 4 * ints;
                NEED(12);
                uint32_t strs = rd32_at(p + 8); p += 12; /* field72, bool, str_count */
                if (strs > 1000000) goto next_record;
                for (uint32_t s = 0; s < strs; s++) {
                    NEED(4);
                    n = rd32_at(p); p += 4;
                    if (n > (uint32_t)(end - p)) goto next_record;
                    p += n;
                }
                NEED(4);
                p += 4;                          /* trailing negate bool */
            }
        }
next_record:
        ob->has_draw = (uint8_t)has_draw;
#undef NEED
    }
}

/* The object slot's reduction (NULL when the slot is empty). */
static const struct twin_boot_object *object_at(struct twin_boot *b,
                                                uint32_t slot) {
    if (!b->objects || slot >= b->gamedata->sections[TWIN_SEC_OBJECTS].slot_count)
        return NULL;
    const struct twin_boot_object *ob = &b->objects[slot];
    return ob->have ? ob : NULL;
}

/* The sprite slot's decode (NULL when the slot is empty). */
static struct twin_sprite *sprite_at(struct twin_boot *b, uint32_t slot) {
    const struct twin_section *sp = &b->gamedata->sections[TWIN_SEC_SPRITES];
    if (slot >= sp->slot_count) return NULL;
    for (uint32_t r = 0; r < sp->real_count; r++) {
        if (sp->records[r].slot != slot) continue;
        uint32_t len = 0;
        const uint8_t *body = twin_record_body(&sp->records[r], &len);
        struct twin_sprite *s = calloc(1, sizeof *s);
        if (twin_sprite_decode(body, len, s) != TWIN_OK) {
            free(s);
            return NULL;
        }
        return s;
    }
    return NULL;
}

/* One background layer: the tile flags from the record, the layer's
 * own position (FUN_004b1f34's blit per tile). */
static void draw_bg_layer(struct twin_boot *b, const struct twin_room_bg *bg) {
    const struct twin_section *bgs =
        &b->gamedata->sections[TWIN_SEC_BACKGROUNDS];
    for (uint32_t r = 0; r < bgs->real_count; r++) {
        if (bgs->records[r].slot != bg->background) continue;
        uint32_t len = 0;
        const uint8_t *body = twin_record_body(&bgs->records[r], &len);
        struct twin_sprite *s = calloc(1, sizeof *s);
        if (twin_background_decode(body, len, s) != TWIN_OK) {
            free(s);
            return;
        }
        if (bg->tile_v) {
            for (int32_t y = bg->y; y < (int32_t)TWIN_BACKBUFFER_H;
                 y += (int32_t)s->height)
                for (int32_t x = bg->x; x < (int32_t)TWIN_BACKBUFFER_W;
                     x += (int32_t)s->width)
                    twin_render_background_blit(b->frame, s, 0,
                                                (double)x, (double)y, NULL);
        } else {
            for (int32_t x = bg->x; x < (int32_t)TWIN_BACKBUFFER_W;
                 x += (int32_t)s->width)
                twin_render_background_blit(b->frame, s, 0,
                                            (double)x, (double)bg->y, NULL);
        }
        twin_sprite_free(s);
        free(s);
        return;
    }
}

/* draw_room — the draw phase's room render: the room clear, the
 * non-foreground background layers (tiled per the record's flags),
 * then the instances' sprites through the object's sprite slot
 * (FUN_005299c0's funnel; the draw test is the texture's alpha).
 * Foreground layers draw above the instances (GM's layer order). */
static void draw_room(struct twin_boot *b) {
    /* The clear (the colour fill; FUN_00539e1c's device clear). */
    twin_render_room_clear(b->frame, b->colour);

    /* Non-foreground layers, in record order. */
    for (uint32_t i = 0; i < b->bg_count; i++) {
        if (b->bgs[i].foreground) continue;
        draw_bg_layer(b, &b->bgs[i]);
    }

    /* The instances' sprites, in the port's draw order: depth (f0c)
     * descending, then the record order. An object with its own Draw
     * event (has_draw) does not auto-draw its sprite — the event's
     * code owns the rendering (gmrt/frame.rs's dispatch/implicit
     * rule). */
    {
        /* Build the ordered index once. */
        size_t n = b->room.instances.count;
        size_t *order = malloc(n * sizeof *order);
        if (!order) return;
        for (size_t k = 0; k < n; k++) order[k] = k;
        /* Insertion sort: the depths descending (the higher depth
         * drawn first, behind), then the record order (a stable
         * order for the equal depths). */
        for (size_t a = 1; a < n; a++) {
            size_t v = order[a];
            const struct twin_boot_object *vob =
                object_at(b, (uint32_t)twin_instance_object_index(
                               b->room.instances.items[v]));
            double vd = vob ? vob->depth : 0.0;
            size_t c = a;
            while (c > 0) {
                size_t u = order[c - 1];
                const struct twin_boot_object *uob =
                    object_at(b, (uint32_t)twin_instance_object_index(
                                   b->room.instances.items[u]));
                double ud = uob ? uob->depth : 0.0;
                if (ud >= vd) break;
                order[c] = u;
                c--;
            }
            order[c] = v;
        }
        for (size_t k = 0; k < n; k++) {
            twin_instance *inst = b->room.instances.items[order[k]];
            if (!inst) continue;
            int32_t oid = twin_instance_object_index(inst);
            const struct twin_boot_object *ob = object_at(b, (uint32_t)oid);
            if (!ob || !ob->visible) continue;
            if (ob->has_draw) continue; /* the Draw event owns it */
            struct twin_sprite *spr = sprite_at(b, (uint32_t)ob->sprite);
            if (!spr) continue;
            twin_render_sprite(b->frame, spr, inst,
                               twin_instance_x(inst), twin_instance_y(inst),
                               NULL);
            twin_sprite_free(spr);
            free(spr);
        }
        free(order);
    }

    /* Foreground layers above the instances. */
    for (uint32_t i = 0; i < b->bg_count; i++) {
        if (!b->bgs[i].foreground) continue;
        draw_bg_layer(b, &b->bgs[i]);
    }
}

void twin_boot_run(struct twin_boot *b, twin_event_sink sink, void *user) {
    if (!b || !b->frame) return;
    for (; b->frames_run < TWIN_BOOT_FRAMES; b->frames_run++) {
        /* FUN_0053e53c's phase order per frame. */
        twin_room_run_cycle(&b->room, sink, user);
        draw_room(b);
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
