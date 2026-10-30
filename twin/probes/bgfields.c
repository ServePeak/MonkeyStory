#include <stdio.h>
#include <stdlib.h>
#include "boot.h"
#include "loader.h"

int main(int argc, char **argv) {
    if (argc < 2) return 2;
    struct twin_boot *b = NULL;
    if (twin_boot(argv[1], &b) != TWIN_OK) { printf("boot failed\n"); return 1; }
    const struct twin_section *rooms = &b->gamedata->sections[TWIN_SEC_ROOMS];
    const struct twin_record *rec = NULL;
    for (uint32_t i = 0; i < rooms->real_count; i++)
        if (rooms->records[i].slot == b->room_slot) { rec = &rooms->records[i]; break; }
    if (!rec) { printf("room record missing\n"); return 1; }
    uint32_t len = 0;
    const uint8_t *p = twin_record_body(rec, &len);
    const uint8_t *end = p + len;
    p += 4; /* version */
    uint32_t n = p[0]|(p[1]<<8)|(p[2]<<16)|(p[3]<<24); p += 4 + n; /* caption */
    p += 16; /* w h speed flag14 */
    p += 4;  /* colour */
    p += 4;  /* flag1c */
    n = p[0]|(p[1]<<8)|(p[2]<<16)|(p[3]<<24); p += 4 + n; /* creation code */
    uint32_t bg_count = p[0]|(p[1]<<8)|(p[2]<<16)|(p[3]<<24); p += 4;
    printf("bg layers: %u\n", bg_count);
    for (uint32_t i = 0; i < bg_count && p + 40 <= end; i++) {
        uint32_t enabled = p[0]|(p[1]<<8)|(p[2]<<16)|(p[3]<<24);
        uint32_t fg = p[4]|(p[5]<<8)|(p[6]<<16)|(p[7]<<24);
        uint32_t bgid = p[8]|(p[9]<<8)|(p[10]<<16)|(p[11]<<24);
        int32_t x = (int32_t)(p[12]|(p[13]<<8)|(p[14]<<16)|((uint32_t)p[15]<<24));
        int32_t y = (int32_t)(p[16]|(p[17]<<8)|(p[18]<<16)|((uint32_t)p[19]<<24));
        uint32_t th = p[20];
        uint32_t tv = p[21];
        int32_t hs = (int32_t)(p[24]|(p[25]<<8)|(p[26]<<16)|((uint32_t)p[27]<<24));
        int32_t vs = (int32_t)(p[28]|(p[29]<<8)|(p[30]<<16)|((uint32_t)p[31]<<24));
        uint32_t stretch = p[32];
        printf("  bg[%u] enabled=%u fg=%u slot=%u pos=(%d,%d) tile=%u,%u speed=(%d,%d) stretch=%u\n",
               i, enabled, fg, bgid, x, y, th, tv, hs, vs, stretch);
        p += 40;
    }
    return 0;
}
