#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "loader.h"
#include "sprite.h"

/* Dump sprite 96's raw first-frame pixels + mask bits side by side
 * with the oracle's render of the same rect, 16 pixels of row 0. */
int main(int argc, char **argv) {
    if (argc < 2) return 2;
    struct twin_gamedata *g = NULL;
    if (twin_gamedata_open(argv[1], &g) != 0) { printf("open fail\n"); return 1; }
    const struct twin_section *sp = &g->sections[TWIN_SEC_SPRITES];
    const struct twin_record *rec = NULL;
    for (uint32_t r = 0; r < sp->real_count; r++) {
        if (sp->records[r].slot == 96) { rec = &sp->records[r]; break; }
    }
    if (!rec) { printf("sprite 96 missing\n"); return 1; }
    uint32_t len = 0;
    const uint8_t *body = twin_record_body(rec, &len);
    /* sprite header: version, ox, oy, count */
    uint32_t ver = body[0]|(body[1]<<8)|(body[2]<<16)|((uint32_t)body[3]<<24);
    uint32_t ox = body[4]|(body[5]<<8)|(body[6]<<16)|((uint32_t)body[7]<<24);
    uint32_t oy = body[8]|(body[9]<<8)|(body[10]<<16)|((uint32_t)body[11]<<24);
    uint32_t count = body[12]|(body[13]<<8)|(body[14]<<16)|((uint32_t)body[15]<<24);
    printf("sprite 96: ver %u origin (%u,%u) frames %u body %u\n",
           ver, ox, oy, count, len);
    /* first frame's bitmap header */
    const uint8_t *c = body + 16;
    uint32_t bver = c[0]|(c[1]<<8)|(c[2]<<16)|(c[3]<<24);
    uint32_t w = c[4]|(c[5]<<8)|(c[6]<<16)|(c[7]<<24);
    uint32_t h = c[8]|(c[9]<<8)|(c[10]<<16)|(c[11]<<24);
    printf("bitmap: ver %u %ux%u\n", bver, w, h);
    const uint8_t *px = c + 12;
    printf("first 16 raw pixels of frame 0 (bytes as stored):\n");
    for (int i = 0; i < 16; i++) {
        printf("  px %2d: %02x %02x %02x %02x\n", i,
               px[i*4], px[i*4+1], px[i*4+2], px[i*4+3]);
    }
    return 0;
}
