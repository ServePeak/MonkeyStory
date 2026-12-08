/* test_surface.c — the drawing-surface table's unregister path.
 *
 * FUN_0049b984 clears a 0x50-byte slot and decrements the registered count
 * only when that slot was set. The table used to be a null pointer, which
 * made the decompiled body's first read crash.
 */
#include <stdint.h>
#include <stdio.h>

extern uint8_t DAT_00593904[];
extern int32_t DAT_0058d33c;
extern void FUN_0049b984(int32_t index);
extern void FUN_0049b9b0(void);
extern void FUN_0049b8b4(int32_t index, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t);

int main(void) {
    uint8_t *slot = DAT_00593904;
    slot[0] = 0;
    DAT_0058d33c = 0;
    FUN_0049b984(0);
    if (DAT_0058d33c != 0) { fprintf(stderr, "empty slot decremented\n"); return 1; }

    slot[0] = 1;
    DAT_0058d33c = 1;
    FUN_0049b984(0);
    if (slot[0] != 0 || DAT_0058d33c != 0) {
        fprintf(stderr, "slot %d count %d\n", slot[0], DAT_0058d33c);
        return 1;
    }

    slot[2 * 0x50] = 1;   /* a different 0x50-byte entry */
    DAT_0058d33c = 1;
    FUN_0049b984(2);
    if (slot[2 * 0x50] != 0 || DAT_0058d33c != 0) {
        fprintf(stderr, "entry 2 not cleared\n");
        return 1;
    }
    DAT_0058d33c = 0;
    FUN_0049b8b4(5, 0, 0, 7, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
    if (slot[5 * 0x50] == 0 || DAT_0058d33c != 1) {
        fprintf(stderr, "register failed\n");
        return 1;
    }
    if (*(uint32_t *)(slot + 5 * 0x50 + 0x48) != 7 ||
        *(uint32_t *)(slot + 5 * 0x50 + 0x4c) != 8) {
        fprintf(stderr, "fields not written\n");
        return 1;
    }
    FUN_0049b984(5);
    if (slot[5 * 0x50] != 0 || DAT_0058d33c != 0) {
        fprintf(stderr, "unregister after register failed\n");
        return 1;
    }
    FUN_0049b8b4(1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
    FUN_0049b8b4(9, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
    FUN_0049b9b0();
    if (DAT_0058d33c != 0) {
        fprintf(stderr, "reset left count %d\n", DAT_0058d33c);
        return 1;
    }
    for (int i = 0; i < 32; i++) {
        if (slot[i * 0x50] != 0) {
            fprintf(stderr, "reset left entry %d set\n", i);
            return 1;
        }
    }
    printf("surface register/unregister/reset ok\n");
    return 0;
}
