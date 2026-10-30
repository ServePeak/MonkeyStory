/* The twin's render of the boot room, from the REAL room record: the
 * bg layers and instance positions come from twin_boot's parse (the
 * title room is room_order[0]), not from hardcoded guesses.
 * Usage: twin_render_boot <exe> <out.ppm> */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "boot.h"
#include "loader.h"
#include "sprite.h"

void twin_render_sprite(uint8_t *frame, const struct twin_sprite *spr,
                        const twin_instance *inst, double x, double y,
                        const void *ctx);
void twin_render_background_blit(uint8_t *frame, const struct twin_sprite *spr,
                                 int32_t subimage, double x, double y, void *ctx);
void twin_render_room_clear(uint8_t *frame, uint32_t room_colour_bgr);

static struct twin_sprite *load_bg(const struct twin_gamedata *g,
                                   uint32_t slot) {
    const struct twin_section *bgs = &g->sections[TWIN_SEC_BACKGROUNDS];
    for (uint32_t r = 0; r < bgs->real_count; r++) {
        if (bgs->records[r].slot != slot) continue;
        uint32_t len = 0;
        const uint8_t *body = twin_record_body(&bgs->records[r], &len);
        struct twin_sprite *s = calloc(1, sizeof *s);
        if (twin_background_decode(body, len, s) != TWIN_OK) {
            free(s); return NULL;
        }
        return s;
    }
    return NULL;
}

static struct twin_sprite *load_sprite(const struct twin_gamedata *g,
                                       int32_t index) {
    if (index < 0) return NULL;
    const struct twin_section *sp = &g->sections[TWIN_SEC_SPRITES];
    for (uint32_t r = 0; r < sp->real_count; r++) {
        if ((int32_t)sp->records[r].slot != index) continue;
        uint32_t len = 0;
        const uint8_t *body = twin_record_body(&sp->records[r], &len);
        struct twin_sprite *s = calloc(1, sizeof *s);
        if (twin_sprite_decode(body, len, s) != TWIN_OK) {
            free(s); return NULL;
        }
        return s;
    }
    return NULL;
}

/* The room record's bg layers, re-parsed from the same record body the
 * boot path consumed (parse_room_body skips them; the harness needs
 * the slots and positions to draw). Field order: parse_room_body's. */
struct room_bg { int enabled; uint32_t bg_slot; int32_t x, y; int tile_h, tile_v; };
static int parse_room_bgs(struct twin_boot *b, struct room_bg *out, int max) {
    const struct twin_section *rooms =
        &b->gamedata->sections[TWIN_SEC_ROOMS];
    const struct twin_record *rec = NULL;
    for (uint32_t i = 0; i < rooms->real_count; i++)
        if (rooms->records[i].slot == b->room_slot) { rec = &rooms->records[i]; break; }
    if (!rec) return -1;
    uint32_t len = 0;
    const uint8_t *p = twin_record_body(rec, &len);
    const uint8_t *end = p + len;
    p += 4; /* the 0x21d version */
    #define RD() (p += 4, (uint32_t)(p[-4] | (p[-3] << 8) | ((uint32_t)p[-2] << 16) | ((uint32_t)p[-1] << 24)))
    #define SKIP(n) (p += (n))
    /* caption */
    uint32_t n = RD(); p += n;
    SKIP(4 + 4 + 4);        /* width, height, speed */
    SKIP(4);                /* flag14 */
    SKIP(4);                /* colour */
    SKIP(4);                /* flag1c */
    n = RD(); p += n;       /* creation code */
    uint32_t bg_count = RD();
    int kept = 0;
    for (uint32_t i = 0; i < bg_count && p + 40 <= end; i++) {
        int enabled = RD();
        SKIP(4);            /* foreground */
        uint32_t slot = RD();
        int32_t x = (int32_t)RD();
        int32_t y = (int32_t)RD();
        int tile_h = (int)RD();
        int tile_v = (int)RD();
        SKIP(4 * 3);        /* hspeed, vspeed, stretch */
        if (enabled && kept < max) {
            out[kept].enabled = 1;
            out[kept].bg_slot = slot;
            out[kept].x = x; out[kept].y = y;
            out[kept].tile_h = tile_h; out[kept].tile_v = tile_v;
            kept++;
        }
    }
    return kept;
}

int main(int argc, char **argv) {
    if (argc < 3) { fprintf(stderr, "usage: %s <exe> <out.ppm>\n", argv[0]); return 2; }
    struct twin_boot *b = NULL;
    twin_status st = twin_boot(argv[1], &b);
    if (st != TWIN_OK) { fprintf(stderr, "boot failed: %d\n", st); return 1; }

    /* The room's enabled bg layers, in record order. */
    struct room_bg bgs[16];
    int nbg = parse_room_bgs(b, bgs, 16);
    fprintf(stderr, "room '%s' %ux%u: %d bg layers, %zu instances\n",
            b->room_name, b->width, b->height, nbg, b->room.instances.count);
    for (int i = 0; i < nbg; i++)
        fprintf(stderr, "  bg[%d] slot %u at (%d,%d)\n", i, bgs[i].bg_slot, bgs[i].x, bgs[i].y);

    twin_render_room_clear(b->frame, b->colour);
    for (int i = 0; i < nbg; i++) {
        struct twin_sprite *s = load_bg(b->gamedata, bgs[i].bg_slot);
        if (!s) continue;
        /* The record's flags: tile_h tiles across x; tile_v=0
         * draws the layer once at its y (no vertical repeat). */
        int32_t y0 = bgs[i].y;
        if (bgs[i].tile_v) {
            for (int32_t y = y0; y < (int32_t)TWIN_BACKBUFFER_H; y += (int32_t)s->height)
                for (int32_t x = bgs[i].x; x < (int32_t)TWIN_BACKBUFFER_W; x += (int32_t)s->width)
                    twin_render_background_blit(b->frame, s, 0, (double)x, (double)y, NULL);
        } else {
            for (int32_t x = bgs[i].x; x < (int32_t)TWIN_BACKBUFFER_W; x += (int32_t)s->width)
                twin_render_background_blit(b->frame, s, 0, (double)x, (double)y0, NULL);
        }
        twin_sprite_free(s); free(s);
    }
    for (size_t k = 0; k < b->room.instances.count; k++) {
        twin_instance *inst = b->room.instances.items[k];
        if (!inst) continue;
        /* The instance's sprite comes from its OBJECT's record: the
         * object body is [version 0x1ae][f04 = sprite_index][...]
         * (GM8 order: sprite, solid, visible, depth, ...). */
        int32_t oid = twin_instance_object_index(inst);
        const struct twin_section *objs = &b->gamedata->sections[TWIN_SEC_OBJECTS];
        int32_t sidx = twin_instance_sprite_index(inst);
        for (uint32_t r = 0; r < objs->real_count; r++) {
            if ((int32_t)objs->records[r].slot != oid) continue;
            uint32_t olen = 0;
            const uint8_t *obody = twin_record_body(&objs->records[r], &olen);
            if (olen >= 8) sidx = (int32_t)(obody[4] | (obody[5] << 8) | ((uint32_t)obody[6] << 16) | ((uint32_t)obody[7] << 24));
            break;
        }
        double x = twin_instance_x(inst);
        double y = twin_instance_y(inst);
        struct twin_sprite *s = load_sprite(b->gamedata, sidx);
        if (!s) { fprintf(stderr, "  inst %zu: obj %d sprite %d missing\n", k, oid, sidx); continue; }
        fprintf(stderr, "  inst %zu: obj %d sprite %d at (%.0f,%.0f) %ux%u\n",
                k, oid, sidx, x, y, s->width, s->height);
        twin_render_sprite(b->frame, s, inst, x, y, NULL);
        twin_sprite_free(s); free(s);
    }

    FILE *f = fopen(argv[2], "wb");
    fprintf(f, "P6\n%d %d\n255\n", TWIN_BACKBUFFER_W, TWIN_BACKBUFFER_H);
    for (uint32_t y = 0; y < TWIN_BACKBUFFER_H; y++)
        for (uint32_t x = 0; x < TWIN_BACKBUFFER_W; x++) {
            uint32_t i = y * TWIN_BACKBUFFER_W + x;
            fputc(b->frame[i * 4 + 0], f); /* R */
            fputc(b->frame[i * 4 + 1], f); /* G */
            fputc(b->frame[i * 4 + 2], f); /* B */
        }
    fclose(f);
    printf("twin boot render written\n");
    return 0;
}
