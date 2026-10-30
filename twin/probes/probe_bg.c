/* Probe the backgrounds section's records: version dwords and names,
 * to learn the background record's layout in the twin's loader. */
#include <stdio.h>
#include <stdlib.h>
#include "loader.h"
#include "contracts.h"

int main(int argc, char **argv) {
    if (argc < 2) { fprintf(stderr, "usage: %s <exe>\n", argv[0]); return 2; }
    struct twin_gamedata *g = NULL;
    if (twin_gamedata_open(argv[1], &g) != TWIN_OK) { fprintf(stderr, "open failed\n"); return 1; }
    const struct twin_section *bgs = &g->sections[TWIN_SEC_BACKGROUNDS];
    printf("backgrounds: slots=%u real=%u\n", bgs->slot_count, bgs->real_count);
    for (uint32_t r = 0; r < bgs->real_count && r < 12; r++) {
        const struct twin_record *rec = &bgs->records[r];
        uint32_t len = 0;
        const uint8_t *body = twin_record_body(rec, &len);
        uint32_t v = body[0] | (body[1] << 8) | ((uint32_t)body[2] << 16) | ((uint32_t)body[3] << 24);
        printf("rec[%u] slot %u name '%s' data_len %u body_off %u first dword %08x\n",
               r, rec->slot, rec->name ? rec->name : "(null)",
               rec->data_len, rec->body_off, v);
    }
    return 0;
}
