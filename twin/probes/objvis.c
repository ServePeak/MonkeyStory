#include <stdio.h>
#include <stdlib.h>
#include "loader.h"

/* Object record body: [version 0x1ae][sprite][solid][visible][depth]
 * [persistent][parent][mask] — f08 = solid, f09 (the 2nd bool) =
 * visible per GM8 order. Dump both bools for each of the room's objects. */
int main(int argc, char **argv) {
    if (argc < 2) return 2;
    struct twin_gamedata *g = NULL;
    if (twin_gamedata_open(argv[1], &g) != 0) return 1;
    const struct twin_section *objs = &g->sections[TWIN_SEC_OBJECTS];
    const int room_objs[] = {19, 21, 23, 94, 126, 210, 93, 20, 641, 833, 125};
    for (unsigned k = 0; k < sizeof room_objs / sizeof *room_objs; k++) {
        int oid = room_objs[k];
        for (uint32_t r = 0; r < objs->real_count; r++) {
            if ((int)objs->records[r].slot != oid) continue;
            uint32_t len = 0;
            const uint8_t *b = twin_record_body(&objs->records[r], &len);
            uint32_t ver = b[0]|(b[1]<<8)|(b[2]<<16)|((uint32_t)b[3]<<24);
            uint32_t f04 = b[4]|(b[5]<<8)|(b[6]<<16)|((uint32_t)b[7]<<24);
            uint32_t f08 = b[8]|(b[9]<<8)|(b[10]<<16)|((uint32_t)b[11]<<24);
            uint32_t f09 = b[12]|(b[13]<<8)|(b[14]<<16)|((uint32_t)b[15]<<24);
            printf("obj %d: ver %x sprite %u solid %u visible %u\n",
                   oid, ver, f04, f08, f09);
            break;
        }
    }
    return 0;
}
