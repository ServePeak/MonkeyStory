/* test_boot.c — the boot chain's acceptance test.
 *
 * Boot from the real exe, assert the title room, instance count, the
 * frame buffer's non-constancy, and boot determinism.
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "boot.h"

static int failures;

static void check(int cond, const char *what) {
    if (!cond) {
        fprintf(stderr, "FAIL: %s\n", what);
        failures++;
    }
}

int main(int argc, char **argv) {
    const char *exe = argc > 1 ? argv[1]
                               : "/Users/jia/Downloads/MonkeyStoryv400.exe";
    struct twin_boot *b = NULL;
    twin_status st = twin_boot(exe, &b);
    check(st == TWIN_OK, "boot succeeds");
    check(b != NULL, "boot returns the game");
    if (!b) return 1;

    printf("booted room: \"%s\" (slot %u) %ux%u speed=%u\n",
           b->room_name ? b->room_name : "(none)",
           b->room_slot, b->width, b->height, b->speed);
    printf("instances: %zu\n", b->room.instances.count);
    check(b->room.instances.count > 0, "the title room has instances");

    uint8_t *frame_copy = malloc(b->frame_size);
    memcpy(frame_copy, b->frame, b->frame_size);

    twin_boot_run(b, NULL, NULL);
    check(b->frames_run == TWIN_BOOT_FRAMES, "30 frames ran");

    /* Non-constant: at least two distinct pixel values. */
    unsigned distinct = 0;
    uint8_t seen[256] = {0};
    for (size_t i = 0; i < b->frame_size; i += 4) {
        if (!seen[b->frame[i]]) { seen[b->frame[i]] = 1; distinct++; }
    }
    printf("distinct red-channel values: %u\n", distinct);
    check(distinct >= 2, "the frame buffer is non-constant");

    /* Determinism: a second boot produces identical frames. */
    struct twin_boot *b2 = NULL;
    check(twin_boot(exe, &b2) == TWIN_OK && b2, "second boot");
    twin_boot_run(b2, NULL, NULL);
    check(memcmp(b->frame, b2->frame, b->frame_size) == 0,
          "two boots are byte-identical");

    twin_boot_close(b2);
    twin_boot_close(b);
    free(frame_copy);

    if (failures == 0) printf("test_boot: all passed\n");
    else printf("test_boot: %d failure(s)\n", failures);
    return failures != 0;
}
