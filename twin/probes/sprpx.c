#include <stdio.h>
#include <stdlib.h>
#include "loader.h"
#include "sprite.h"

int main(int argc, char **argv) {
    if (argc < 2) return 2;
    struct twin_gamedata *g = NULL;
    if (twin_gamedata_open(argv[1], &g) != 0) { printf("open fail\n"); return 1; }
    const struct twin_section *sp = &g->sections[TWIN_SEC_SPRITES];
    for (uint32_t r = 0; r < sp->real_count; r++) {
        if (sp->records[r].slot != 96) continue;
        uint32_t len = 0;
        const uint8_t *body = twin_record_body(&sp->records[r], &len);
        struct twin_sprite *s = calloc(1, sizeof *s);
        if (twin_sprite_decode(body, len, s) != 0) {
            printf("sprite 96 decode failed\n");
            return 1;
        }
        printf("sprite 96: %ux%u decoded top-left 6x6 (R,G,B,A):\n", s->width, s->height);
        for (uint32_t y = 0; y < 6; y++) {
            for (uint32_t x = 0; x < 6; x++) {
                const uint8_t *p = s->rgba + ((size_t)y * s->width + x) * 4;
                printf(" %3d,%3d,%3d,%3d", p[0], p[1], p[2], p[3]);
            }
            printf("\n");
        }
        return 0;
    }
    printf("sprite 96 missing\n");
    return 1;
}
