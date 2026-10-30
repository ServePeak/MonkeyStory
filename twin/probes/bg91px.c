#include <stdio.h>
#include <stdlib.h>
#include "loader.h"
#include "sprite.h"
int main(int argc, char **argv) {
    struct twin_gamedata *g = NULL;
    twin_gamedata_open(argv[1], &g);
    const struct twin_section *bgs = &g->sections[TWIN_SEC_BACKGROUNDS];
    const struct twin_record *rec = NULL;
    for (uint32_t r = 0; r < bgs->real_count; r++)
        if (bgs->records[r].slot == 91) { rec = &bgs->records[r]; break; }
    uint32_t len = 0;
    const uint8_t *body = twin_record_body(rec, &len);
    struct twin_sprite *s = calloc(1, sizeof *s);
    twin_background_decode(body, len, s);
    printf("bg91 %ux%u; pixels at (48..55, 256..259) RGBA as decoded:\n", s->width, s->height);
    for (uint32_t y = 256; y < 260; y++) {
        for (uint32_t x = 48; x < 56; x++) {
            const uint8_t *p = s->rgba + ((size_t)y * s->width + x) * 4;
            printf("%02x%02x%02x%02x ", p[0], p[1], p[2], p[3]);
        }
        printf("\n");
    }
    return 0;
}
