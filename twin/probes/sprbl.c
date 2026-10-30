#include <stdio.h>
#include <stdlib.h>
#include "loader.h"
#include "sprite.h"
int main(int argc, char **argv) {
    struct twin_gamedata *g = NULL;
    twin_gamedata_open(argv[1], &g);
    const struct twin_section *sp = &g->sections[TWIN_SEC_SPRITES];
    for (uint32_t r = 0; r < sp->real_count; r++) {
        if (sp->records[r].slot != 96) continue;
        uint32_t len = 0;
        const uint8_t *body = twin_record_body(&sp->records[r], &len);
        struct twin_sprite *s = calloc(1, sizeof *s);
        twin_sprite_decode(body, len, s);
        const uint8_t *bl = s->rgba + ((size_t)(s->height - 1) * s->width) * 4;
        printf("sprite 96 bottom-left (0,%u): R=%d G=%d B=%d A=%d\n",
               s->height - 1, bl[0], bl[1], bl[2], bl[3]);
        /* count black-opaque pixels */
        size_t black = 0, total = (size_t)s->width * s->height;
        for (size_t p = 0; p < total; p++) {
            const uint8_t *q = s->rgba + p * 4;
            if (q[0] == 0 && q[1] == 0 && q[2] == 0 && q[3] == 255) black++;
        }
        printf("black-opaque pixels: %zu of %zu\n", black, total);
        return 0;
    }
    return 1;
}
