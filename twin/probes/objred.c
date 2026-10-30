#include <stdio.h>
#include <stdlib.h>
#include "boot.h"
#include "loader.h"

/* Dump the boot's object reductions for the title room's objects. */
int main(int argc, char **argv) {
    if (argc < 2) return 2;
    struct twin_boot *b = NULL;
    if (twin_boot(argv[1], &b) != TWIN_OK) { printf("boot failed\n"); return 1; }
    const int objs[] = {19, 21, 23, 94, 126, 210, 93, 20, 641, 833, 125};
    for (unsigned k = 0; k < sizeof objs / sizeof *objs; k++) {
        const struct twin_boot_object *ob = object_at(b, (uint32_t)objs[k]);
        if (!ob) { printf("obj %d: NULL\n", objs[k]); continue; }
        printf("obj %d: sprite %d depth %.1f visible %u has_draw %u\n",
               objs[k], ob->sprite, ob->depth, ob->visible, ob->has_draw);
    }
    return 0;
}
