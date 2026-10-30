/* Dump one sprite's first frame as PPM + alpha plane, to compare the
 * twin's decode against the port's gmdata texture byte for byte.
 * Usage: twin_dump_sprite <exe> <slot> <out.ppm>
 */
#include <stdio.h>
#include <stdlib.h>
#include "loader.h"
#include "sprite.h"

int main(int argc, char **argv) {
    if (argc < 4) { fprintf(stderr, "usage: %s <exe> <slot> <out.ppm>\n", argv[0]); return 2; }
    struct twin_gamedata *g = NULL;
    if (twin_gamedata_open(argv[1], &g) != TWIN_OK) { fprintf(stderr, "open failed\n"); return 1; }
    uint32_t slot = (uint32_t)atoi(argv[2]);
    const struct twin_section *s = &g->sections[1]; /* SPRITES = 1 */
    const struct twin_record *rec = NULL;
    for (uint32_t i = 0; i < s->real_count; i++) {
        if (s->records[i].slot == slot) { rec = &s->records[i]; break; }
    }
    if (!rec) { fprintf(stderr, "no record for slot %u\n", slot); return 1; }
    uint32_t len = 0;
    const uint8_t *body = twin_record_body(rec, &len);
    if (!body) { fprintf(stderr, "empty record\n"); return 1; }
    struct twin_sprite spr;
    if (twin_sprite_decode(body, len, &spr) != TWIN_OK) {
        fprintf(stderr, "decode failed\n"); return 1;
    }
    FILE *f = fopen(argv[3], "wb");
    fprintf(f, "P6\n%u %u\n255\n", spr.width, spr.height);
    for (uint32_t i = 0; i < spr.width * spr.height; i++) {
        fputc(spr.rgba[i * 4 + 2], f); /* R */
        fputc(spr.rgba[i * 4 + 1], f); /* G */
        fputc(spr.rgba[i * 4 + 0], f); /* B */
    }
    for (uint32_t i = 0; i < spr.width * spr.height; i++) fputc(spr.rgba[i * 4 + 3], f);
    fclose(f);
    printf("%ux%u + alpha plane\n", spr.width, spr.height);
    return 0;
}
