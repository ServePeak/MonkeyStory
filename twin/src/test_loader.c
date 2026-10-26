/* test_loader.c — the gamedata container walker's acceptance test.
 *
 * Opens /Users/jia/Downloads/MonkeyStoryv400.exe through the twin's
 * own loader and asserts the 9 per-section slot/real counts against
 * decompile/notes/data-inventory.md's table:
 *
 *   | Section      | Slots | Real |
 *   | sounds       |    50 |   46 |
 *   | sprites      |   984 |  907 |
 *   | backgrounds  |   173 |  154 |
 *   | paths        |     1 |    0 |
 *   | scripts      |    16 |   14 |
 *   | fonts        |     4 |    3 |
 *   | timelines    |     2 |    0 |
 *   | objects      |   957 |  878 |
 *   | rooms        |    86 |   78 |
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "loader.h"

struct expect { const char *name; uint32_t slots, real; };

static const struct expect expects[TWIN_SECTION_COUNT] = {
    {"sounds", 50, 46}, {"sprites", 984, 907},
    {"backgrounds", 173, 154}, {"paths", 1, 0},
    {"scripts", 16, 14}, {"fonts", 4, 3},
    {"timelines", 2, 0}, {"objects", 957, 878}, {"rooms", 86, 78},
};

int main(int argc, char **argv) {
    if (argc < 2) { fprintf(stderr, "usage: %s <exe>\n", argv[0]); return 2; }
    struct twin_gamedata *g = NULL;
    twin_status st = twin_gamedata_open(argv[1], &g);
    if (st != TWIN_OK) { fprintf(stderr, "open failed: %d\n", st); return 1; }
    int fails = 0;
    for (uint32_t i = 0; i < TWIN_SECTION_COUNT; i++) {
        const struct twin_section *s = &g->sections[i];
        if (s->slot_count != expects[i].slots ||
            s->real_count != expects[i].real) {
            printf("FAIL %s: slots=%u real=%u (want %u/%u)\n",
                   expects[i].name, s->slot_count, s->real_count,
                   expects[i].slots, expects[i].real);
            fails++;
        }
    }
    twin_gamedata_close(g);
    if (fails) { printf("%d section count mismatches\n", fails); return 1; }
    printf("all section counts match\n");
    return 0;
}
