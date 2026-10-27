/* lists.c — the GML list primitive batch (twin model).
 *
 * Five functions transcribed from decompile/out/decompiled/, each
 * cited to its address. The instance-table trio reads the runner's
 * global handler/instance table (DAT_0058d4c0 array, DAT_0058d4c8
 * count), defined in globals.c; here they are extern with the
 * decompile's addresses.
 */
#include <stdint.h>

/* ---- externs (callees outside this batch) -------------------------- */

/* FUN_00406d94 @ 0x00406d94 (body 0x00406d94-0x00406f1e): the GML
 * list resize workhorse (list slot, filler, depth, per-dim counts).
 * Signature per its decompile. */
extern void FUN_00406d94(void **list_slot, void *filler, int32_t depth,
                         int32_t *counts);

/* ---- runner globals (defined in globals.c) -------------------------- */
extern void *DAT_0058d4c0;       /* 0x0058d4c0: instance-slot array */
extern int32_t DAT_0058d4c8;     /* 0x0058d4c8: instance count      */

/* FUN_00406d64 @ 0x00406d64 (body 0x00406d64-0x00406d6b, 8 bytes):
 * read a list's element capacity. The runner's list header sits
 * immediately before the element pointer: the count is the dword at
 * list - 4. A null list reads as 0. */
int32_t FUN_00406d64(void *list)
{
    int32_t capacity = 0;
    if (list != (void *)0) {
        capacity = *((int32_t *)list - 1);      /* *(int32_t *)(list - 4) */
    }
    return capacity;
}

/* FUN_00406f20 @ 0x00406f20 (body 0x00406f20-0x00406f2a, 11 bytes):
 * the GML list resize entry. Ghidra's body is a single tail call to
 * FUN_00406d94 with the incoming registers untouched, so the
 * forwarding signature is FUN_00406d94's (the twin's callers,
 * e.g. collision_small.c and w2_collision_1.c, pass
 * (list slot, filler, flag, n)). */
void FUN_00406f20(void **list_slot, void *filler, int32_t flag,
                  int32_t n)
{
    FUN_00406d94(list_slot, filler, flag, &n);
}

/* FUN_004afcbc @ 0x004afcbc (body 0x004afcbc-0x004afcc1, 6 bytes):
 * return the current instance count. */
int32_t FUN_004afcbc(void)
{
    return DAT_0058d4c8;
}

/* FUN_004afcc4 @ 0x004afcc4 (body 0x004afcc4-0x004afce1, 30 bytes):
 * object-exists check. True (1) iff the id is in range
 * [0, DAT_0058d4c8) and the slot is non-null; else 0. */
int8_t FUN_004afcc4(int32_t id)
{
    if ((-1 < id) && (id < DAT_0058d4c8) &&
        (((int32_t *)DAT_0058d4c0)[id] != 0)) {
        return 1;
    }
    return 0;
}

/* FUN_004afdb0 @ 0x004afdb0 (body 0x004afdb0-0x004afdc9, 26 bytes):
 * object lookup. Returns the slot's pointer word, or null when the
 * id is out of range [0, DAT_0058d4c8). */
void *FUN_004afdb0(int32_t id)
{
    void *obj = (void *)0;
    if ((-1 < id) && (id < DAT_0058d4c8)) {
        obj = ((void **)DAT_0058d4c0)[id];
    }
    return obj;
}
