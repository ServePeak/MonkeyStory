#include <stdio.h>
#include <stdlib.h>
#include "loader.h"
#include "sprite.h"

/* Isolate: load bg slot 91 exactly as the harness does. */
int main(int argc, char **argv) {
    struct twin_gamedata *g = NULL;
    twin_status st = twin_gamedata_open(argv[1], &g);
    printf("open: %d\n", st);
    const struct twin_section *bgs = &g->sections[TWIN_SEC_BACKGROUNDS];
    const struct twin_record *rec = NULL;
    for (uint32_t r = 0; r < bgs->real_count; r++)
        if (bgs->records[r].slot == 91) { rec = &bgs->records[r]; break; }
    if (!rec) { printf("slot 91: NOT FOUND\n"); return 1; }
    printf("found: rec slot %u data_len %u body_off %u\n",
           rec->slot, rec->data_len, rec->body_off);
    uint32_t len = 0;
    const uint8_t *body = twin_record_body(rec, &len);
    printf("body len %u\n", len);
    fflush(stdout);
    struct twin_sprite *s = calloc(1, sizeof *s);
    twin_status st2 = twin_background_decode(body, len, s);
    printf("decode: %d (%ux%u)\n", st2, s->width, s->height);
    fflush(stdout);
    return 0;
}
