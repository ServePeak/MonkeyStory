/* The twin's render of the boot room, dumped as a PPM for the oracle
 * comparison: clear, the two background layers, then the logo sprite —
 * all through the twin's transcribed render paths. If the twin (the
 * original's own math) also differs from the oracle's capture by the
 * ~3.7% the port shows, the residue is in the capture, not the render.
 * Usage: twin_render_boot <exe> <out.ppm> */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "loader.h"
#include "sprite.h"

/* From twin/src/queue/render.c (the twin's render.h is internal). */
void twin_render_sprite(uint8_t *frame, const struct twin_sprite *spr,
                        const void *inst, double x, double y, const void *ctx);
void twin_render_background_blit(uint8_t *frame, const struct twin_sprite *spr,
                                 int32_t subimage, double x, double y, void *ctx);
void twin_render_room_clear(uint8_t *frame, uint32_t room_colour_bgr);

#define W 800
#define H 600

static uint8_t frame[H * W * 4];

/* A live draw context: the def slot is the live-draw gate (100000 =
 * TWIN_DRAW_DEF_NONE, render.c:52). */
struct twin_draw_ctx { int def; };
#define TWIN_DRAW_DEF_NONE 100000
static struct twin_draw_ctx ctx = { TWIN_DRAW_DEF_NONE };

int main(int argc, char **argv) {
    if (argc < 3) { fprintf(stderr, "usage: %s <exe> <out.ppm>\n", argv[0]); return 2; }
    struct twin_gamedata *g = NULL;
    if (twin_gamedata_open(argv[1], &g) != TWIN_OK) {
        fprintf(stderr, "open failed\n"); return 1;
    }

    /* Sprites by slot: the two background layers and the logo. */
    struct twin_sprite *sprites[3] = { 0, 0, 0 };
    uint32_t slots[3] = { 5, 91, 26 };
    const struct twin_section *sp = &g->sections[1]; /* SPRITES = 1 */
    for (int i = 0; i < 3; i++) {
        const struct twin_record *rec = NULL;
        for (uint32_t r = 0; r < sp->real_count; r++)
            if (sp->records[r].slot == slots[i]) { rec = &sp->records[r]; break; }
        if (!rec) { fprintf(stderr, "sprite %u missing\n", slots[i]); return 1; }
        uint32_t len = 0;
        const uint8_t *body = twin_record_body(rec, &len);
        sprites[i] = malloc(sizeof *sprites[i]);
        if (twin_sprite_decode(body, len, sprites[i]) != TWIN_OK) {
            fprintf(stderr, "decode %u failed\n", slots[i]); return 1;
        }
    }

    twin_render_room_clear(frame, 0x00c0c0c0);
    for (int pass = 0; pass < 2; pass++) {
        struct twin_sprite *s = sprites[pass];
        for (int32_t y = 0; y < (int32_t)H; y += (int32_t)s->height)
            for (int32_t x = 0; x < (int32_t)W; x += (int32_t)s->width)
                twin_render_background_blit(frame, s, 0, (double)x, (double)y, &ctx);
    }
    twin_render_sprite(frame, sprites[2], NULL, 128.0, 64.0, &ctx);

    FILE *f = fopen(argv[2], "wb");
    fprintf(f, "P6\n%d %d\n255\n", 640, 480);
    for (uint32_t y = 0; y < 480; y++)
        for (uint32_t x = 0; x < 640; x++) {
            uint32_t i = y * W + x;
        fputc(frame[i * 4 + 2], f); /* R */
        fputc(frame[i * 4 + 1], f); /* G */
        fputc(frame[i * 4 + 0], f); /* B */
    }
    fclose(f);
    printf("twin boot render written\n");
    return 0;
}
