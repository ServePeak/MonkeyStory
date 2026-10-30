#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "loader.h"
int main(int argc, char **argv) {
    struct twin_gamedata *g = NULL;
    twin_gamedata_open(argv[1], &g);
    const struct twin_section *objs = &g->sections[TWIN_SEC_OBJECTS];
    const struct twin_record *rec = NULL;
    for (uint32_t r = 0; r < objs->real_count; r++)
        if (objs->records[r].slot == 125) { rec = &objs->records[r]; break; }
    if (!rec) { printf("obj 125 missing\n"); return 1; }
    uint32_t len = 0;
    const uint8_t *p = twin_record_body(rec, &len);
    const uint8_t *end = p + len;
    /* [ver][f04][f08][f09][f0c depth double][f10][f14][f18][groups] */
    p += 4;
    uint32_t f04 = p[0]|(p[1]<<8)|((uint32_t)p[2]<<16)|((uint32_t)p[3]<<24);
    uint32_t f09 = p[12]|(p[13]<<8)|((uint32_t)p[14]<<16)|((uint32_t)p[15]<<24);
    double depth; memcpy(&depth, p + 16, 8);
    const uint8_t *c = p + 36;
    uint32_t groups = c[0]|(c[1]<<8)|((uint32_t)c[2]<<16)|((uint32_t)c[3]<<24);
    c += 4;
    printf("obj 125: sprite %u visible %u depth %.1f groups %u\n", f04, f09, depth, groups);
    for (uint32_t gi = 0; gi <= groups && c + 4 <= end; gi++) {
        for (;;) {
            if (c + 4 > end) break;
            int32_t kind = (int32_t)(c[0]|(c[1]<<8)|((uint32_t)c[2]<<16)|((uint32_t)c[3]<<24));
            c += 4;
            if (kind < 0) break;
            if (c + 8 > end) break;
            uint32_t acount = c[4]|(c[5]<<8)|((uint32_t)c[6]<<16)|((uint32_t)c[7]<<24);
            printf("  event group %u kind %d actions %u\n", gi, kind, acount);
            /* skip actions */
            for (uint32_t a = 0; a < acount && c + 28 <= end; a++) {
                c += 28;
                uint32_t n;
                n = c[0]|(c[1]<<8)|((uint32_t)c[2]<<16)|((uint32_t)c[3]<<24); c += 4 + n;
                n = c[0]|(c[1]<<8)|((uint32_t)c[2]<<16)|((uint32_t)c[3]<<24); c += 4 + n;
                c += 4;
                uint32_t ints = c[0]|(c[1]<<8)|((uint32_t)c[2]<<16)|((uint32_t)c[3]<<24); c += 4 + 4*ints;
                c += 8;
                uint32_t strs = c[0]|(c[1]<<8)|((uint32_t)c[2]<<16)|((uint32_t)c[3]<<24); c += 4;
                for (uint32_t s = 0; s < strs && c + 4 <= end; s++) {
                    n = c[0]|(c[1]<<8)|((uint32_t)c[2]<<16)|((uint32_t)c[3]<<24); c += 4 + n;
                }
                c += 4;
                if (c > end) { printf("  (walk past end)\n"); c = end; break; }
            }
        }
    }
    printf("walked to %u of %u\n", (uint32_t)(c - (end - len)), len);
    return 0;
}
