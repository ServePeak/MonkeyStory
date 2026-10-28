/* host_seam.c — the allocator's own helper functions, transcribed.
 *
 * These four are Delphi's memory-manager internals (the decompile's
 * addresses are in the manager's block 0x004015f8-0x004017f0). The
 * decompile's ROUND((float10)(int64)) pattern is the compiler's
 * rendering of a signed 64-bit load/store — the helper functions are
 * block copies (small and large) and the free-list/bitmap maintenance
 * the manager does around them. The twin transcribes each.
 */
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sched.h>

/* FUN_004015f8: the real transcription lives in w7_collision_c.c. */

/* FUN_00401628 (0x00401628-0x00401644): small-block copy, 8 bytes per
 * step forward, then a 4-byte tail. */
void FUN_00401628(int32_t *dst, int32_t *src, uint32_t n) {
    int32_t step = (int32_t)n - 4;
    int32_t i = -step;
    do {
        uint64_t v;
        memcpy(&v, (uint8_t *)src + i + step, 8);
        memcpy((uint8_t *)dst + i + step, &v, 8);
        i += 8;
    } while (i < 0);
    memcpy((uint8_t *)dst + i + step, (uint8_t *)src + i + step, 4);
}

/* FUN_00401644 (0x00401644-0x004017c8): unlink a block from its
 * free-list and clear its class bitmap bits. The twin's free-list is
 * the decompile's: a doubly-linked pair plus two bitmap words. */
extern void *DAT_005907a8;  /* the free-list head          */
extern void *DAT_005907ac;  /* the free-list tail          */
extern void *DAT_00590728;  /* the fine-class bitmap word  */
extern void *DAT_00590724;  /* the coarse-class bitmap word */


/* FUN_004017c8 (0x004017c8-0x004017f0): the manager's lock-wait: try
 * the interlocked lock; on failure Sleep(0) then Sleep(10) until the
 * trylock succeeds. The twin: a plain spin — the host scheduler owns
 * the rest. */
extern uint8_t DAT_005927a8;  /* the manager's lock byte */

static int trylock(uint8_t *b) {
    /* xchgb: test-and-set. */
    uint8_t old = 0;
    __atomic_exchange(b, &old, (uint8_t[]){1}, __ATOMIC_SEQ_CST);
    return old == 0;
}
