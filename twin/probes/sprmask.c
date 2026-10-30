#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "loader.h"
#include "sprite.h"

/* Dump sprite 96's mask header + the first rows' mask bytes, aligned
 * against the decoded pixels, to test whether the mask is the draw
 * visibility (the black-opaque pixels should carry mask 0). */
int main(int argc, char **argv) {
    if (argc < 2) return 2;
    struct twin_gamedata *g = NULL;
    if (twin_gamedata_open(argv[1], &g) != 0) return 1;
    const struct twin_section *sp = &g->sections[TWIN_SEC_SPRITES];
    for (uint32_t r = 0; r < sp->real_count; r++) {
        if (sp->records[r].slot != 96) continue;
        uint32_t len = 0;
        const uint8_t *body = twin_record_body(&sp->records[r], &len);
        const uint8_t *c = body;
        const uint8_t *end = body + len;
        /* sprite header */
        c += 16; /* version, origin_x, origin_y, subimage_count */
        /* bitmap: version, w, h, blob_len, blob */
        c += 4;
        uint32_t w = c[0]|(c[1]<<8)|(c[2]<<16)|(c[3]<<24); c += 4;
        uint32_t h = c[0]|(c[1]<<8)|(c[2]<<16)|(c[3]<<24); c += 4;
        uint32_t bl = c[0]|(c[1]<<8)|(c[2]<<16)|(c[3]<<24); c += 4;
        c += bl;
        printf("after bitmap: %u bytes left (mask header 28 + %u*%u*4=%u)\n",
               (uint32_t)(end - c), w, h, w * h * 4);
        uint32_t tflag = *c++; /* transparent flag, 1 byte */
        printf("transparent flag: %u\n", tflag);
        /* mask: version, w, h, left, right, bottom, top, then w*h dwords */
        uint32_t mver = c[0]|(c[1]<<8)|(c[2]<<16)|(c[3]<<24); c += 4;
        uint32_t mw = c[0]|(c[1]<<8)|(c[2]<<16)|(c[3]<<24); c += 4;
        uint32_t mh = c[0]|(c[1]<<8)|(c[2]<<16)|(c[3]<<24); c += 4;
        uint32_t left = c[0]|(c[1]<<8)|(c[2]<<16)|(c[3]<<24); c += 4;
        uint32_t right = c[0]|(c[1]<<8)|(c[2]<<16)|(c[3]<<24); c += 4;
        uint32_t bottom = c[0]|(c[1]<<8)|(c[2]<<16)|(c[3]<<24); c += 4;
        uint32_t top = c[0]|(c[1]<<8)|(c[2]<<16)|(c[3]<<24); c += 4;
        printf("mask: ver %u %ux%u bbox l=%u r=%u b=%u t=%u\n",
               mver, mw, mh, left, right, bottom, top);
        /* mask bytes for the top-left 6x6 */
        for (uint32_t y = 0; y < 6; y++) {
            printf("mask y=%u:", y);
            for (uint32_t x = 0; x < 6; x++) {
                const uint8_t *d = c + ((size_t)y * mw + x) * 4;
                printf(" %u", d[0] ? 1 : 0);
            }
            printf("\n");
        }
        return 0;
    }
    return 1;
}
