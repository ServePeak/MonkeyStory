/*
 * dnd_core.c — DnD (drag-and-drop) action interpreter core.
 *
 * Transcribed from decompile/out/decompiled/ (MonkeyStoryv400.exe, PE32,
 * image base 0x400000):
 *   FUN_004b04d8 @ 0x004b04d8 (20B)  — bounds-checked element fetch
 *   FUN_004b1d8c @ 0x004b1d8c (166B) — the per-record dispatcher
 *   FUN_004b1d30 @ 0x004b1d30 (91B)  — container (type 1) walker
 *   FUN_004b1c0c @ 0x004b1c0c (272B) — GML type-5 driver
 *   FUN_004b1910 @ 0x004b1910 (336B) — DnD executor, applies-to self
 *   FUN_004b1a60 @ 0x004b1a60 (427B) — DnD executor, applies-to other
 *   FUN_004b1f34 @ 0x004b1f34 (197B) — event entry point
 *
 * Sentinel 10000000 (0x00989680) = "break/stop"; the room-state word
 * (PTR_DAT_0058f604, -1 = running) gates every dispatch level.
 */

#include <stdint.h>

#ifndef DND_SENTINEL_BREAK
#define DND_SENTINEL_BREAK 10000000
#endif
#include <stddef.h>

/* ------------------------------------------------------------------ */
/* Engine state. Addresses from decompile/out/data.csv.                */
/*   dnd_room_state -> PTR_DAT_0058f604 (room-state word, -1 = running)*/
/*   dnd_list_ctx   -> PTR_DAT_0058f85c (current action-list / def)    */
/*   dnd_step_rate  -> PTR_DAT_0058fb98 (set to 100000 by FUN_004b1f34)*/
/* ------------------------------------------------------------------ */
extern int32_t *dnd_room_state;
extern void    *dnd_list_ctx;
extern int32_t *dnd_step_rate;

/* Helper seam — engine-side helpers owned by sibling modules. */
extern int32_t FUN_00403498(void);                             /* 0x00403498 */
extern int32_t FUN_004afcbc(void);                             /* 0x004afcbc */
extern void   *FUN_004aeeb4(void *room, int32_t id);           /* 0x004aeeb4 */
extern void   *FUN_004aeee0(void *room, int32_t id, int32_t i);/* 0x004aeee0 */
extern void    FUN_00528cbc(void *self, void *other,
                            void *ccode, void *out_val);       /* 0x00528cbc */
extern void    FUN_005299c0(void *self, void *other, void *rec); /* 0x005299c0 */
extern int8_t  FUN_00529be4(void *self, void *other, void *rec); /* 0x00529be4 */
extern void    FUN_0053f44c(const char *msg, int32_t kind);      /* 0x0053f44c */
extern void   *FUN_004b16b4(void *def_ctx);                     /* 0x004b16b4 */
extern void   *FUN_004b1040(void *lst, int32_t event);          /* 0x004b1040 */
extern void   *FUN_004b1054(void *lst, int32_t event);          /* 0x004b1054 */

int32_t FUN_004b18a4(void *array, int32_t idx);        /* 0x004b18a4 */

/* Current room pointer (dnd_room_ptr, 0x006c73c4). */
extern void *dnd_room_ptr;

/* ================================================================== */
/* FUN_004b04d8 @ 0x004b04d8 (20B) — bounds-checked element fetch.     */
/* array layout: +0 = element count (int32), +4 = element table (void**)*/
/* ================================================================== */
void *FUN_004b04d8(void *array, int32_t idx)
{
    void *uVar1 = 0;
    if (-1 < idx && idx < *(int32_t *)((uint8_t *)array + 8)) {
        uVar1 = *(void **)(*(void **)((uint8_t *)array + 4) + (intptr_t)idx * 4);
    }
    return uVar1;
}

/* ================================================================== */
/* FUN_004b1d8c @ 0x004b1d8c (166B) — the per-record dispatcher.        */
/* ================================================================== */
static int32_t dnd_container(void *self, void *other, void *array, int32_t idx);
static void dnd_gml(void *self, void *other, void *array, int32_t idx);
int32_t FUN_004b1910(void *self, void *other, void *array, int32_t idx);
int32_t FUN_004b1a60(void *self, void *other, void *array, int32_t idx);

int32_t FUN_004b1d8c(void *self, void *other, void *array, int32_t idx)
{
    int32_t uVar1;
    void *iVar2;

    if ((idx < *(int32_t *)((uint8_t *)array + 8)) && (*dnd_room_state == -1)) {
        void *rec = FUN_004b04d8(array, idx);
        iVar2 = rec;
        if (*(int32_t *)((uint8_t *)iVar2 + 0xc) == 1) {
            uVar1 = dnd_container(self, other, array, idx);
        } else if (*(int32_t *)((uint8_t *)iVar2 + 0xc) == 5) {
            dnd_gml(self, other, array, idx);
            uVar1 = idx + 1;
        } else if (*(int8_t *)((uint8_t *)iVar2 + 0x11) == 0) {
            uVar1 = FUN_004b1910(self, other, array, idx);
        } else {
            uVar1 = FUN_004b1a60(self, other, array, idx);
        }
    } else {
        uVar1 = DND_SENTINEL_BREAK;
    }
    if (*dnd_room_state != -1) {
        uVar1 = DND_SENTINEL_BREAK;
    }
    return uVar1;
}

/* ================================================================== */
/* FUN_004b1d30 @ 0x004b1d30 (91B) — container (type 1) walker.        */
/* ================================================================== */
static int32_t dnd_container(void *self, void *other, void *array, int32_t idx)
{
    int32_t iVar1;
    int32_t uVar2;

    idx = idx + 1;
    do {
        if ((*(int32_t *)((uint8_t *)array + 8) <= idx) ||
            (iVar1 = *(int32_t *)((uint8_t *)FUN_004b04d8(array, idx) + 0xc), iVar1 == 2)) {
            return idx + 1;
        }
        uVar2 = FUN_004b1d8c(self, other, array, idx);
        idx = (int32_t)(intptr_t)uVar2;
    } while ((idx != DND_SENTINEL_BREAK) && (*dnd_room_state == -1));
    return DND_SENTINEL_BREAK;
}

/* ================================================================== */
/* FUN_004b1c0c @ 0x004b1c0c (272B) — GML type-5 driver.               */
/* ================================================================== */
static void dnd_gml(void *self, void *other, void *array, int32_t idx)
{
    uint8_t local_1c[24];
    void *puVar4;
    int32_t iVar2;
    int32_t iVar3;

    if ((idx < *(int32_t *)((uint8_t *)array + 8)) && (*dnd_room_state == -1)) {
        void *rec = FUN_004b04d8(array, idx);
        if (*(int32_t *)((uint8_t *)rec + 0x28) == -1) {
            (void)FUN_004b04d8(array, idx);   /* decompile keeps the fetch */
            iVar2 = FUN_00403498();
        } else {
            puVar4 = local_1c;
            FUN_00528cbc(self, other, *(void **)((uint8_t *)rec + 0x130), puVar4);
            iVar2 = FUN_00403498();
        }
        if (*dnd_room_state == -1) {
            if (0 < iVar2) {
                do {
                    iVar3 = FUN_004b1d8c(self, other, array, idx + 1);
                    if ((iVar3 == DND_SENTINEL_BREAK) || (*dnd_room_state != -1)) goto LAB_004b1d00;
                    idx = idx + 1;
                    iVar2 = iVar2 - 1;
                } while (iVar2 != 0);
            }
            FUN_004b18a4(array, idx + 1);
        }
    }
LAB_004b1d00:
    return;
}

/* ================================================================== */
/* FUN_004b1910 @ 0x004b1910 (336B) — DnD executor, applies-to self.   */
/* ================================================================== */
int32_t FUN_004b1910(void *self, void *other, void *array, int32_t idx)
{
    int32_t iVar1;
    void *uVar2;
    int32_t local_18;
    int32_t local_10;
    int32_t local_c;

    if ((idx < *(int32_t *)((uint8_t *)array + 8)) && (*dnd_room_state == -1)) {
        void *rec = FUN_004b04d8(array, idx);
        local_c = idx + 1;
        if (*(int32_t *)((uint8_t *)rec + 0xc) == 4) {
            local_c = DND_SENTINEL_BREAK;
        } else {
            if (*(int8_t *)((uint8_t *)rec + 0x11) == 0) {
                uVar2 = FUN_004b04d8(array, idx);
                FUN_005299c0(self, other, uVar2);
            } else {
                iVar1 = *(int32_t *)((uint8_t *)rec + 0x48);
                if (iVar1 == -1) {
                    uVar2 = FUN_004b04d8(array, idx);
                    FUN_005299c0(other, self, uVar2);
                } else if (((-1 < iVar1) && (iVar1 <= FUN_004afcbc())) &&
                          ((local_18 = (int32_t)(intptr_t)FUN_004aeeb4(*(void **)dnd_room_ptr, iVar1), local_18 - 1) >= 0)) {
                    local_10 = 0;
                    do {
                        uVar2 = FUN_004aeee0(*(void **)dnd_room_ptr, iVar1, local_10);
                        if (*(int8_t *)((uint8_t *)uVar2 + 0x108) == '\0') {
                            FUN_005299c0(uVar2, other, FUN_004b04d8(array, idx));
                            if (*dnd_room_state != -1) return DND_SENTINEL_BREAK;
                        }
                        local_10 = local_10 + 1;
                        local_18 = local_18 - 1;
                    } while (local_18 != 0);
                }
            }
        }
    } else {
        local_c = DND_SENTINEL_BREAK;
    }
    return local_c;
}

/* ================================================================== */
/* FUN_004b1a60 @ 0x004b1a60 (427B) — DnD executor, applies-to other.  */
/* ================================================================== */
int32_t FUN_004b1a60(void *self, void *other, void *array, int32_t idx)
{
    int8_t cVar1;
    int8_t cVar2;
    void *uVar3;
    void *else_rec;
    int32_t iVar4;
    int32_t iVar5;
    int32_t local_1c;
    int32_t local_10;

    if ((idx < *(int32_t *)((uint8_t *)array + 8)) && (*dnd_room_state == -1)) {
        uVar3 = FUN_004b04d8(array, idx);
        if (*(int8_t *)((uint8_t *)uVar3 + 0x11) == 0) {
            cVar1 = FUN_00529be4(self, other, uVar3);
        } else {
            iVar4 = *(int32_t *)((uint8_t *)uVar3 + 0x48);
            if (iVar4 == -1) {
                cVar1 = FUN_00529be4(self, other, uVar3);
            } else if (iVar4 == -2) {
                cVar1 = FUN_00529be4(other, self, uVar3);
            } else {
                cVar1 = 1;
                if (((-1 < iVar4) && (iVar4 <= FUN_004afcbc())) &&
                    ((local_1c = (int32_t)(intptr_t)FUN_004aeeb4(*(void **)dnd_room_ptr, iVar4), local_1c - 1) >= 0)) {
                    local_10 = 0;
                    do {
                        void *inst = FUN_004aeee0(*(void **)dnd_room_ptr, iVar4, local_10);
                        if (*(int8_t *)((uint8_t *)inst + 0x108) == '\0') {
                            cVar2 = FUN_00529be4(inst, other, uVar3);
                            if (cVar2 == '\0') {
                                cVar1 = 0;
                                break;
                            }
                            if (*dnd_room_state != -1) {
                                return DND_SENTINEL_BREAK;
                            }
                        }
                        local_10 = local_10 + 1;
                        local_1c = local_1c - 1;
                    } while (local_1c != 0);
                }
            }
        }
        if (cVar1 == '\0') {
            iVar5 = FUN_004b18a4(array, idx + 1);
        } else {
            iVar5 = FUN_004b1d8c(self, other, array, idx + 1);
        }
        if ((iVar5 < *(int32_t *)((uint8_t *)array + 8)) &&
            ((else_rec = FUN_004b04d8(array, iVar5)) != 0) &&
            (*(int32_t *)((uint8_t *)else_rec + 0xc) == 3)) {
            if (cVar1 == '\0') {
                iVar5 = FUN_004b1d8c(self, other, array, iVar5 + 1);
            } else {
                iVar5 = FUN_004b18a4(array, iVar5 + 1);
            }
        }
        if (*dnd_room_state != -1) {
            iVar5 = DND_SENTINEL_BREAK;
        }
    } else {
        iVar5 = DND_SENTINEL_BREAK;
    }
    return iVar5;
}

/* ================================================================== */
/* FUN_004b1874 @ 0x004b1874 (46B) — skip to after the matching type-2 */
/* end-block record.                                                  */
/* ================================================================== */
static int32_t FUN_004b1874(void *param_1, int32_t param_2)
{
    int32_t iVar1;

    for (param_2 = param_2 + 1; param_2 < *(int32_t *)((uint8_t *)param_1 + 8);
         param_2 = FUN_004b18a4(param_1, param_2)) {
        iVar1 = *(int32_t *)((uint8_t *)FUN_004b04d8(param_1, param_2) + 0xc);
        if (iVar1 == 2) break;
    }
    return param_2 + 1;
}

/* ================================================================== */
/* FUN_004b18a4 @ 0x004b18a4 (105B) — plain sequential runner.         */
/* ================================================================== */
int32_t FUN_004b18a4(void *param_1, int32_t param_2)
{
    int32_t iVar1;

    if (*(int32_t *)((uint8_t *)param_1 + 8) <= param_2) {
        return DND_SENTINEL_BREAK;
    }
    iVar1 = *(int32_t *)((uint8_t *)FUN_004b04d8(param_1, param_2) + 0xc);
    if (iVar1 == 1) {
        param_2 = FUN_004b1874(param_1, param_2);
    } else {
        iVar1 = *(int8_t *)((uint8_t *)FUN_004b04d8(param_1, param_2) + 0x11);
        if (iVar1 == 0) {
            iVar1 = *(int32_t *)((uint8_t *)FUN_004b04d8(param_1, param_2) + 0xc);
            if (iVar1 == 5) {
                param_2 = FUN_004b18a4(param_1, param_2 + 1);
            } else {
                param_2 = param_2 + 1;
            }
        } else {
            param_2 = FUN_004b18a4(param_1, param_2 + 1);
        }
    }
    return param_2;
}

/* ================================================================== */
/* FUN_004b1f34 @ 0x004b1f34 (197B) — event entry point.               */
/* ================================================================== */
void FUN_004b1f34(void *self, void *other, void *def_ctx, int32_t event)
{
    void *lst;
    int32_t count;
    int32_t iVar4;

    if (*dnd_room_state == -1) {
        lst = FUN_004b1040(FUN_004b16b4(def_ctx), event);
        if (lst != 0) {
            count = *(int32_t *)((uint8_t *)lst + 8);
            for (iVar4 = 0; iVar4 < count; ) {
                iVar4 = FUN_004b1d8c(self, other, lst, iVar4);
                if (*dnd_room_state != -1) break;
            }
        }
    }
}
