#include <stdio.h>
#include <stdlib.h>
#include "loader.h"

int main(int argc, char **argv) {
    if (argc < 3) return 2;
    struct twin_gamedata *g = NULL;
    twin_gamedata_open(argv[1], &g);
    const struct twin_section *sp = &g->sections[TWIN_SEC_SPRITES];
    uint32_t want = (uint32_t)atoi(argv[2]);
    for (uint32_t r = 0; r < sp->real_count; r++) {
        if (sp->records[r].slot != want) continue;
        uint32_t len = 0;
        const uint8_t *body = twin_record_body(&sp->records[r], &len);
        const uint8_t *c = body;
        uint32_t ver = c[0]|(c[1]<<8)|(c[2]<<16)|(c[3]<<24); c += 4;
        uint32_t ox = c[0]|(c[1]<<8)|(c[2]<<16)|(c[3]<<24); c += 4;
        uint32_t oy = c[0]|(c[1]<<8)|(c[2]<<16)|(c[3]<<24); c += 4;
        uint32_t nf = c[0]|(c[1]<<8)|(c[2]<<16)|(c[3]<<24); c += 4;
        printf("sprite %u: ver %u origin (%u,%u) subimages %u\n", want, ver, ox, oy, nf);
        return 0;
    }
    printf("sprite %u missing\n", want);
    return 1;
}
