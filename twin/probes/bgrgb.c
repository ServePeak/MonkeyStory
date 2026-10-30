#include <stdio.h>
#include <stdlib.h>
#include "loader.h"
int main(int argc, char **argv) {
    struct twin_gamedata *g = NULL;
    twin_gamedata_open(argv[1], &g);
    const struct twin_section *bgs = &g->sections[TWIN_SEC_BACKGROUNDS];
    uint32_t slot = (uint32_t)atoi(argv[2]);
    int x0 = atoi(argv[3]), x1 = atoi(argv[4]);
    int y0 = atoi(argv[5]), y1 = atoi(argv[6]);
    const struct twin_record *rec = NULL;
    for (uint32_t r = 0; r < bgs->real_count; r++)
        if (bgs->records[r].slot == slot) { rec = &bgs->records[r]; break; }
    uint32_t len = 0;
    const uint8_t *body = twin_record_body(rec, &len);
    const uint8_t *c = body + 4 + 4;
    uint32_t w = c[0]|(c[1]<<8)|(c[2]<<16)|(c[3]<<24); c += 4;
    uint32_t h = c[0]|(c[1]<<8)|(c[2]<<16)|(c[3]<<24); c += 4;
    const uint8_t *px = c;
    printf("bg %u: %ux%u\n", slot, w, h);
    for (int y = y0; y < y1 && y < (int)h; y += 4) {
        printf("y=%3d BGR:", y);
        for (int x = x0; x < x1; x += 4) {
            const uint8_t *p = px + ((size_t)y*w + x)*4;
            printf(" %02x%02x%02x%02x", p[0], p[1], p[2], p[3]);
        }
        printf("\n");
    }
    return 0;
}
