/* test_list_alloc.c — the scratch-value allocator must hand back real memory.
 * The transcribed FUN_0040695c replaced a void stub whose EAX return was
 * arbitrary, and its callers store that value as a list pointer.
 */
#include <stdint.h>
#include <stdio.h>
#include <string.h>

extern void *FUN_0040695c(int32_t n, void *fmt);

int main(void) {
    void *slot = FUN_0040695c(4, (void *)0);
    if (slot == 0) { fprintf(stderr, "allocator refused\n"); return 1; }
    uint8_t *p = slot;
    for (int i = 0; i < 4; i++) {
        if (p[i] != 0) { fprintf(stderr, "block not zeroed at %d\n", i); return 1; }
    }
    p[3] = 42; /* writable */
    if (FUN_0040695c(0, (void *)0) != 0) {
        fprintf(stderr, "a zero-size request must fail\n");
        return 1;
    }
    printf("scratch alloc ok\n");
    return 0;
}
