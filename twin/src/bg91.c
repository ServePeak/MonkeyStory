#include <stdio.h>
#include "loader.h"
int main(int argc, char **argv) {
    struct twin_gamedata *g = NULL;
    twin_gamedata_open(argv[1], &g);
    const struct twin_section *bgs = &g->sections[TWIN_SEC_BACKGROUNDS];
    printf("slot_count=%u real_count=%u\n", bgs->slot_count, bgs->real_count);
    for (uint32_t r = 0; r < bgs->real_count; r++) {
        const struct twin_record *rec = &bgs->records[r];
        if (rec->slot == 91 || rec->slot == 5)
            printf("MATCH rec[%u] slot %u kind %u name '%s'\n", r, rec->slot,
                   rec->kind, rec->name ? rec->name : "?");
    }
    printf("last 3 records:\n");
    for (uint32_t r = bgs->real_count - 3; r < bgs->real_count; r++) {
        const struct twin_record *rec = &bgs->records[r];
        printf("rec[%u] slot %u kind %u name '%s'\n", r, rec->slot, rec->kind,
               rec->name ? rec->name : "?");
    }
    return 0;
}
