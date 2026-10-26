/* main.c — the twin's first transcription: the runner's entry path
 * (FUN_004a7414 is the game-data reader the notes identify; the entry
 * point the runner itself uses is FUN_004a7414's caller). The point of
 * A1 is the skeleton: load, memory model, and one transcribed function
 * proving the pipeline. */
#include "mem.h"

#include <stdio.h>

int main(int argc, char **argv) {
    if (argc < 2) {
        fprintf(stderr, "usage: twin_test <exe> [gamedata-offset]\n");
        return 2;
    }
    if (twin_mem_load(argv[1]) != 0) {
        fprintf(stderr, "twin: cannot map %s\n", argv[1]);
        return 1;
    }
    /* The runner's own sanity checks: the gamedata header. The header
     * lives at FILE offset 0x1E8480 in the appended data; in the twin's
     * space, VA == file offset there (the image part translates VA -
     * 0x401000 + 0x400, the data part is identity). */
    uint32_t magic = twin_r32(0x1E8480u);
    uint32_t version = twin_r32(0x1E8488u);
    printf("gamedata header: magic=%08x version=%08x\n", magic, version);
    if (magic != 0x0012D591u) {
        fprintf(stderr, "twin: gamedata magic mismatch\n");
        return 1;
    }
    printf("twin memory ok: %zu bytes mapped\n", twin_mem_size());
    return 0;
}
