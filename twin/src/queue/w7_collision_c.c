/* w7_collision_c.c — wave 7's small-function batch (twin model).
 *
 * Sixteen functions transcribed from decompile/out/decompiled/, each
 * cited to its address. Handles and list words arrive as int32_t in
 * the decompile; they are handled as int32_t/uint32_t with explicit
 * casts at dereference sites. Ghidra's float10 renders as long
 * double; FS-relative try frames are rendered as locals plus a
 * pointer-to-local in_FS_OFFSET (the w3 engine-wave convention).
 *
 * Callees outside this batch are declared extern with the
 * decompile's signature and a source-address comment.
 */
#include <stdbool.h>
#include <stdint.h>
#include <string.h>

#ifndef W7_P
#define P(w)   ((void *)(uintptr_t)(w))
#define I32(w) (*(int32_t *)P(w))
#define U32(w) (*(uint32_t *)P(w))
#endif

/* ---- externs (callees outside this batch) -------------------------- */

/* FUN_00402f14 @ 0x00402f14: raise the runtime error in EAX. */
extern void FUN_00402f14(int32_t code);
/* FUN_00402ee8 @ 0x00402ee8: the runtime error raise (code). */
extern void FUN_00402ee8(uint32_t code);
/* FUN_00402e90 @ 0x00402e90: dispatch the mapped error code. */
extern void FUN_00402e90(uint32_t code, int32_t param_2);
/* FUN_00407c44 @ 0x00407c44: read the current exception context. */
extern int32_t FUN_00407c44(void);
/* FUN_004014b8 @ 0x004014b8: the interlocked lock try (mode, n, lock). */
extern bool FUN_004014b8(int32_t mode, int32_t n, void *lock);
/* FUN_004018a8 @ 0x004018a8: the allocator's current-arena probe. */
extern int32_t FUN_004018a8(void);
/* ffree: the decompile's x87 FFREE — mark ST(0) free, no pop. */
extern void ffree(long double st0);
/* FUN_004034a4 @ 0x004034a4: the frame-elapsed base read. */
extern int32_t FUN_004034a4(void);
/* FUN_00405988 @ 0x00405988: string set: *dest = src with refcounting. */
extern void FUN_00405988(int32_t *dest, int32_t src);
/* FUN_00406d64 @ 0x00406d64: read a list's element capacity. */
extern int32_t FUN_00406d64(void *list);
/* FUN_00407b0c @ 0x00407b0c: the frame's slot initializer. */
extern void FUN_00407b0c(void *slot, void *arg);
/* FUN_00405934 @ 0x00405934: Delphi frame/destructor teardown. */
extern void FUN_00405934(void *frame, uint32_t fs_save, void *ret_addr);
/* FUN_0041b628 @ 0x0041b628: the list's lock release pass. */
extern void FUN_0041b628(int32_t self);
/* FUN_0041b3fc @ 0x0041b3fc: the list's destructor body. */
extern void FUN_0041b3fc(uint32_t items, int32_t param_2);
/* FUN_0041b68c @ 0x0041b68c: the list's frame teardown. */
extern void FUN_0041b68c(int32_t self, uint32_t fs_save, void *ret_addr);
/* TAppExtensionList__vmt3: the vmt-dispatched extension-list call. */
extern void TAppExtensionList__vmt3(void *vmt, int32_t list, int32_t param_3);

/* orphan_0041b23b @ 0x0041b23b: FUN_0041b1ec's frame-chain orphan. */
extern void orphan_0041b23b(void);
/* orphan_0041b686 @ 0x0041b686: FUN_0041b63c's frame-chain orphan. */
extern void orphan_0041b686(void);
/* thunk_FUN_004051c4 @ 0x004051c4: the frame's cleanup thunk. */
extern void thunk_FUN_004051c4(void);

/* ---- runner globals (addresses per decompile) ---------------------- */
extern void *DAT_00590050;       /* 0x00590050: the 0x14c-object anchor */
extern void *DAT_00590008;       /* 0x00590008: the error-logger hook   */
extern uint8_t DAT_0059004d;     /* 0x0059004d: multi-threaded flag     */
extern uint32_t DAT_00590724;    /* 0x00590724: bucket-bit word 0       */
extern uint32_t DAT_00590728[64];/* 0x00590728: bucket-bit words        */
extern uint32_t DAT_005927a8;    /* 0x005927a8: large-block in flight   */
extern uint8_t DAT_00589744[128];/* 0x00589744: error-code map          */
extern int32_t (*PTR_FUN_0058972c)(int32_t); /* 0x0058972c: alloc        */
extern int32_t (*PTR_FUN_00589730)(int32_t); /* 0x00589730: free         */
extern int32_t (*PTR_FUN_00589734)(int32_t); /* 0x00589734: realloc      */
extern void *DAT_0059021c;       /* 0x0059021c: the 0x14c-object anchor */
extern void *DAT_005903e8;       /* 0x005903e8: the second anchor       */
extern void *DAT_0058d4c0;       /* 0x0058d4c0: handler-slot array      */
extern void *DAT_0058d4c4;       /* 0x0058d4c4: handler-object array    */
extern int32_t DAT_0058d4c8;     /* 0x0058d4c8: handler count           */
extern long double DAT_004238e4; /* 0x004238e4: 10-byte x87 constant    */
extern void *PTR_vmt_TList_00418ccc; /* 0x00418ccc: TList vmt           */

/* =====================================================================
 * FUN_004015f8 @ 0x004015f8 (0x004015f8-0x00401624, 45 B)
 * Large-block copy: dst = src + delta, walking 16 bytes per step
 * backward; the ROUND((float10)(int64)) wraps are the compiler's
 * 8-byte pair moves (see host_seam.c's transcription note).
 * ===================================================================== */
void FUN_004015f8(int32_t param_1, int32_t param_2, int32_t param_3)
{
    int64_t lVar1;
    int32_t step;

    param_3 = param_3 + -0xc;
    param_1 = param_1 + param_3;
    param_2 = param_2 + param_3;
    for (step = -param_3; step < 0; step = step + 0x10) {
        memcpy(&lVar1, P(param_1 + step), 8);
        memcpy(P(param_2 + step + 8), &lVar1, 8);
        memcpy(&lVar1, P(param_1 + step + 8), 8);
        memcpy(P(param_2 + step), &lVar1, 8);
    }
    memcpy(P(param_2 + step), P(param_1 + step), 8);
    memcpy(P(param_2 + step + 8), P(param_1 + step + 8), 4);
    return;
}

/* =====================================================================
 * FUN_00401644 @ 0x00401644 (0x00401644-0x00401681, 61 B)
 * Unlink a free-list block: splice its two neighbors, and when the
 * list becomes empty clear the block's bit in the fine-class bitmap
 * DAT_00590728 and, if that word empties, the coarse word DAT_00590724.
 * ===================================================================== */
void FUN_00401644(uint32_t *param_1)
{
    uint32_t *puVar1;
    int32_t *piVar2;
    uint8_t bVar3;
    int32_t *piVar4;

    piVar4 = (int32_t *)(uintptr_t)param_1[1];
    piVar2 = (int32_t *)(uintptr_t)param_1[0];
    *piVar4 = (int32_t)(uintptr_t)piVar2;
    piVar2[1] = (int32_t)(uintptr_t)piVar4;
    if (piVar4 == piVar2) {
        piVar4 = (int32_t *)((int32_t)piVar4 + -0x1641ea);
        bVar3 = (uint8_t)(((uint32_t)(uintptr_t)piVar4 >> 3) & 0x1f);
        puVar1 = (uint32_t *)&DAT_00590728
                 + (((uint32_t)(uintptr_t)piVar4 >> 8) & 0xff);
        *puVar1 = *puVar1 & (uint32_t)(-2 << bVar3 | 0xfffffffeU >> (0x20 - bVar3));
        if (*puVar1 == 0) {
            bVar3 = (uint8_t)(((uint32_t)(uintptr_t)piVar4 >> 8) & 0x1f);
            *(uint32_t *)&DAT_00590724 =
                *(uint32_t *)&DAT_00590724
                & (uint32_t)(-2 << bVar3 | 0xfffffffeU >> (0x20 - bVar3));
            return;
        }
    }
    return;
}

/* =====================================================================
 * FUN_004017c8 @ 0x004017c8 (0x004017c8-0x00401805, 62 B)
 * The manager's lock-wait: only under the multi-threaded flag
 * DAT_0059004d, alternate FUN_004014b8(0,1,&DAT_005927a8) attempts
 * with Sleep(0)/Sleep(10) until one succeeds.
 * ===================================================================== */
extern void Sleep(uint32_t ms);

void FUN_004017c8(void)
{
    bool cVar1;

    if (DAT_0059004d != 0) {
        while (cVar1 = FUN_004014b8(0, 1, &DAT_005927a8), cVar1) {
            Sleep(0);
            cVar1 = FUN_004014b8(0, 1, &DAT_005927a8);
            if (!cVar1) {
                return;
            }
            Sleep(10);
        }
    }
    return;
}

/* =====================================================================
 * FUN_0040217c @ 0x0040217c (0x0040217c-0x004021ab, 48 B)
 * Free the block at param_1 when the remaining-arena probe allows it:
 * round the size down to a dword, probe FUN_004018a8, and while the
 * arena headroom holds, zero the block backward in doubles, then
 * store the free marker and FFREE the x87 slot.
 * ===================================================================== */
void FUN_0040217c(int32_t param_1)
{
    uint32_t *puVar1;
    int32_t iVar2;
    uint32_t uVar3;
    int32_t iVar4;

    uVar3 = (uint32_t)param_1 - 1U & 0xfffffffc;
    iVar2 = FUN_004018a8();
    puVar1 = (uint32_t *)P(uVar3 + iVar2);
    uVar3 = uVar3 | -(uint32_t)(iVar2 == 0);
    if (uVar3 < 0x40a2c) {
        iVar4 = -(int32_t)uVar3;
        do {
            *(double *)P(iVar4 + (int32_t)(uintptr_t)puVar1) = (double)0.0L;
            iVar4 = iVar4 + 8;
        } while (iVar4 < 0);
        *puVar1 = -(uint32_t)(iVar2 == 0);
        ffree(0.0L);
    }
    return;
}

/* =====================================================================
 * FUN_00402dcc @ 0x00402dcc (0x00402dcc-0x00402e18, 77 B)
 * Grow/alloc through the manager's dispatch pointers: an occupied slot
 * with size 0 frees (NULL result -> error 2); with a size reallocs
 * (NULL -> error 1); an empty slot with a size allocs (NULL -> error 1).
 * ===================================================================== */
void FUN_00402dcc(int32_t *param_1, int32_t param_2)
{
    int32_t iVar1;

    iVar1 = *param_1;
    if (iVar1 != 0) {
        if (param_2 == 0) {
            *param_1 = 0;
            iVar1 = (*PTR_FUN_00589730)(iVar1);
            if (iVar1 == 0) {
                return;
            }
            FUN_00402ee8(2);
            return;
        }
        iVar1 = (*PTR_FUN_00589734)(iVar1);
        if (iVar1 != 0) {
            *param_1 = iVar1;
            return;
        }
        FUN_00402ee8(1);
        return;
    }
    if (param_2 != 0) {
        iVar1 = (*PTR_FUN_0058972c)(param_2);
        if (iVar1 == 0) {
            FUN_00402ee8(1);
            return;
        }
        *param_1 = iVar1;
    }
    return;
}

/* =====================================================================
 * FUN_00402e9c @ 0x00402e9c (0x00402e9c-0x00402ee4, 73 B)
 * The error dispatcher: log through DAT_00590008 when set, map the
 * code through DAT_00589744 (codes below 0x19) or the exception
 * context (+4) for code 0, then forward to FUN_00402e90.
 * ===================================================================== */
void FUN_00402e9c(uint32_t param_1, int32_t param_2)
{
    int32_t iVar1;
    uint32_t uVar2;

    uVar2 = param_1 & 0xffffff7f;
    if (DAT_00590008 != (void *)0) {
        ((void (*)(uint32_t, int32_t))DAT_00590008)(uVar2, param_2);
    }
    if ((uint8_t)uVar2 == 0) {
        iVar1 = FUN_00407c44();
        uVar2 = *(uint32_t *)P(iVar1 + 4);
    }
    else if ((uint8_t)uVar2 < 0x19) {
        uVar2 = (uint32_t)DAT_00589744[param_1 & 0x7f];
    }
    FUN_00402e90(uVar2 & 0xff, param_2);
    return;
}

/* =====================================================================
 * FUN_004033f4 @ 0x004033f4 (0x004033f4-0x00403420, 45 B)
 * Empty body per the decompile (the frame-return epilogue).
 * ===================================================================== */
void FUN_004033f4(void)
{
    return;
}

/* =====================================================================
 * FUN_00403820 @ 0x00403820 (0x00403820-0x00403864, 69 B)
 * Call the 0x14c-object's method through param_2: only for the
 * +4 magic (0xd7b1..0xd7b3), and only slot values below 2 (passing
 * value - 2); the two anchor objects return 0, anything else error
 * 0x67. A nonzero result raises through FUN_00402f14.
 * ===================================================================== */
typedef int32_t (*w7_method_fn)(void *self, void *fn, uint32_t arg);

int32_t FUN_00403820(uint8_t *param_1, w7_method_fn param_2)
{
    uint16_t uVar1;
    int32_t iVar2;

    if ((uint16_t)(*(int16_t *)P(param_1 + 4) + 0x284fU) == 0) {
        iVar2 = 0;
    }
    else {
        iVar2 = (int32_t)(uint16_t)(*(int16_t *)P(param_1 + 4) + 0x284fU) - 1;
        uVar1 = (uint16_t)iVar2;
        if (uVar1 < 2) {
            /* CONCAT22((short)(iVar2 >> 0x10), uVar1 - 2): the dword
             * argument assembled from the two 16-bit halves. */
            uint32_t arg = (uint32_t)(uint16_t)(uVar1 - 2)
                         | ((uint32_t)(uint16_t)(int16_t)((uint32_t)iVar2 >> 0x10) << 16);
            iVar2 = (*param_2)(param_1, (void *)param_2, arg);
        }
        else if ((param_1 == (uint8_t *)&DAT_0059021c)
              || (param_1 == (uint8_t *)&DAT_005903e8)) {
            iVar2 = 0;
        }
        else {
            iVar2 = 0x67;
        }
    }
    if (iVar2 != 0) {
        FUN_00402f14(iVar2);
    }
    return iVar2;
}

/* =====================================================================
 * FUN_00403880 @ 0x00403880 (0x00403880-0x004038d5, 86 B)
 * Run the 0x14c-object: require the +4 magic 0xd7b2 (+/-1), call the
 * +0x1c method slot and, if it returns 0, the +0x24 slot; nonzero
 * results raise through FUN_00402f14 (non-members raise 0x67 unless
 * the object is the DAT_00590050 anchor).
 * ===================================================================== */
int32_t FUN_00403880(uint8_t *param_1)
{
    uint16_t uVar1;
    int32_t iVar2;

    iVar2 = 0;
    uVar1 = *(uint16_t *)P(param_1 + 4);
    if ((uVar1 < 0xd7b1) || (0xd7b3 < uVar1)) {
        if (param_1 != (uint8_t *)&DAT_00590050) {
            FUN_00402f14(0x67);
        }
    }
    else {
        if ((uVar1 & 0xd7b2) == 0xd7b2) {
            iVar2 = (*(int32_t (**)(uint8_t *))P(param_1 + 0x1c))(param_1);
        }
        if (iVar2 == 0) {
            iVar2 = (*(int32_t (**)(uint8_t *))P(param_1 + 0x24))(param_1);
        }
        if (iVar2 != 0) {
            FUN_00402f14(iVar2);
        }
    }
    return iVar2;
}

/* =====================================================================
 * FUN_004038d8 @ 0x004038d8 (0x004038d8-0x00403906, 47 B)
 * Byte-buffer append: let n = *param_1 + *param_2 (mod 256). If that
 * sum carries into the buffer limit param_3 without overflow, copy
 * *param_2 bytes from param_2[1..] to param_1[old_len + 1..] and set
 * *param_1 = n; otherwise, if param_3 - *param_1 is a nonzero count
 * within the limit, fill to param_3 bytes instead.
 * ===================================================================== */
void FUN_004038d8(uint8_t *param_1, uint8_t *param_2, uint8_t param_3)
{
    uint8_t bVar1;
    uint8_t bVar2;
    uint8_t bVar3;
    uint32_t uVar4;
    uint8_t *pbVar5;
    uint8_t src0 = *param_1;
    uint8_t add0 = *param_2;

    bVar3 = add0;
    bVar2 = (uint8_t)(src0 + add0);
    if (((src0 + add0 <= 0xff) && (bVar2 <= param_3))
        || (bVar3 = (uint8_t)(param_3 - src0), bVar2 = param_3,
            (src0 <= param_3 && bVar3 != 0))) {
        bVar1 = src0;
        *param_1 = bVar2;
        pbVar5 = param_1 + bVar1 + 1;
        for (uVar4 = (uint32_t)bVar3; param_2 = param_2 + 1, uVar4 != 0;
             uVar4 = uVar4 - 1) {
            *pbVar5 = *param_2;
            pbVar5 = pbVar5 + 1;
        }
    }
    return;
}

/* =====================================================================
 * FUN_0041b1ec @ 0x0041b1ec (0x0041b1ec-0x0041b233, 72 B)
 * Raise the out-of-range error: push the FS try frame, resolve the
 * message string param_2 through FUN_00407b0c, dispatch the extension
 * list through TAppExtensionList__vmt3 under the TList vmt, then tear
 * the frame down through FUN_00405934.
 * ===================================================================== */
void FUN_0041b1ec(uint32_t param_1, uint32_t param_2, uint32_t param_3)
{
    void *pcVar1;
    int32_t fs_parent = 0;
    void **in_FS_OFFSET = (void **)&fs_parent;
    uint32_t uStack_1c;
    void *pcStack_18;
    void *pcStack_14;
    int32_t local_8;

    (void)param_1;
    pcStack_14 = (void *)&pcVar1;        /* decompile: &stack0xfffffffc */
    local_8 = 0;
    pcStack_18 = (void *)thunk_FUN_004051c4;
    uStack_1c = (uint32_t)(uintptr_t)*in_FS_OFFSET;
    *in_FS_OFFSET = (void *)&uStack_1c;
    FUN_00407b0c(P(param_2), &local_8);
    TAppExtensionList__vmt3(PTR_vmt_TList_00418ccc, local_8, param_3);
    pcVar1 = pcStack_14;
    *in_FS_OFFSET = (void *)(uintptr_t)uStack_1c;
    pcStack_14 = (void *)orphan_0041b23b;
    pcStack_18 = (void *)0x0041b233;
    FUN_00405934(&local_8, uStack_1c, pcVar1);
    return;
}

/* =====================================================================
 * FUN_0041b63c @ 0x0041b63c (0x0041b63c-0x0041b67e, 67 B)
 * The list's destructor wrapper: release the lock through
 * FUN_0041b628, push the FS try frame, run the destructor body
 * FUN_0041b3fc on the items at +4, then tear the frame down through
 * FUN_0041b68c.
 * ===================================================================== */
void FUN_0041b63c(int32_t param_1, int32_t param_2)
{
    void *pcVar1;
    int32_t fs_parent = 0;
    void **in_FS_OFFSET = (void **)&fs_parent;
    uint32_t uStack_18;
    void *pcStack_14;
    void *pcStack_10;

    pcStack_10 = (void *)0x0041b64e;     /* the decompile's captured ret */
    FUN_0041b628(param_1);
    pcStack_14 = (void *)thunk_FUN_004051c4;
    uStack_18 = (uint32_t)(uintptr_t)*in_FS_OFFSET;
    *in_FS_OFFSET = (void *)&uStack_18;
    pcStack_10 = (void *)&pcVar1;        /* decompile: &stack0xfffffffc */
    FUN_0041b3fc(*(uint32_t *)P(param_1 + 4), param_2);
    pcVar1 = pcStack_10;
    *in_FS_OFFSET = (void *)(uintptr_t)uStack_18;
    pcStack_10 = (void *)orphan_0041b686;
    pcStack_14 = (void *)0x0041b67e;
    FUN_0041b68c(param_1, uStack_18, pcVar1);
    return;
}

/* =====================================================================
 * FUN_004238b0 @ 0x004238b0 (0x004238b0-0x004238e1, 50 B)
 * Read the base frame count through FUN_004034a4, run the epilogue
 * FUN_004033f4, then add one when the 10-byte x87 stack argument
 * (in_stack_00000004..0c, rendered as a long double) exceeds the
 * constant at 0x004238e4.
 * ===================================================================== */
int32_t FUN_004238b0(long double in_x87)
{
    int32_t iVar1;

    iVar1 = FUN_004034a4();
    FUN_004033f4();
    if (DAT_004238e4 < in_x87) {
        iVar1 = iVar1 + 1;
    }
    return iVar1;
}

/* =====================================================================
 * FUN_004ad610 @ 0x004ad610 (0x004ad610-0x004ad63d, 46 B)
 * Copy the 0x18-dword record at index param_2 of the array at +0x8c
 * (count at +0x88) into param_3; out-of-range indexes copy nothing.
 * ===================================================================== */
void FUN_004ad610(int32_t param_1, int32_t param_2, uint32_t *param_3)
{
    int32_t iVar1;
    uint32_t *puVar2;

    if ((-1 < param_2) && (param_2 < *(int32_t *)P(param_1 + 0x88))) {
        puVar2 = (uint32_t *)P(*(int32_t *)P(param_1 + 0x8c)
                               + param_2 * 0x60);
        for (iVar1 = 0x18; iVar1 != 0; iVar1 = iVar1 + -1) {
            *param_3 = *puVar2;
            puVar2 = puVar2 + 1;
            param_3 = param_3 + 1;
        }
    }
    return;
}

/* =====================================================================
 * FUN_004aeee0 @ 0x004aeee0 (0x004aeee0-0x004aef20, 65 B)
 * Two-dimensional list get: the count list at +0x84 sized through
 * FUN_00406d64 bounds param_2; param_3 is bounded by the count row;
 * the value comes from the item base at +0x80.
 * ===================================================================== */
uint32_t FUN_004aeee0(int32_t param_1, int32_t param_2, int32_t param_3)
{
    int32_t iVar1;
    uint32_t uVar2;

    uVar2 = 0;
    if (-1 < param_2) {
        iVar1 = FUN_00406d64(P(*(int32_t *)P(param_1 + 0x84)));
        if (((param_2 < iVar1) && (-1 < param_3))
            && (param_3 < *(int32_t *)P(*(int32_t *)P(param_1 + 0x84)
                                        + param_2 * 4))) {
            uVar2 = *(uint32_t *)P(*(int32_t *)P(*(int32_t *)P(param_1 + 0x80)
                                                  + param_2 * 4)
                                   + param_3 * 4);
        }
    }
    return uVar2;
}

/* =====================================================================
 * FUN_004afce4 @ 0x004afce4 (0x004afce4-0x004afd1f, 60 B)
 * Write "<undefined>" into the string slot param_2, then overwrite it
 * with the handler table's name for param_1 when the index is in
 * range and its slot (DAT_0058d4c0) is non-null.
 * ===================================================================== */
void FUN_004afce4(int32_t param_1, int32_t param_2)
{
    FUN_00405988((int32_t *)(uintptr_t)param_2,
                 (int32_t)(uintptr_t)"<undefined>");
    if (((-1 < param_1) && (param_1 < DAT_0058d4c8))
        && (*(int32_t *)P((uintptr_t)DAT_0058d4c0 + param_1 * 4) != 0)) {
        FUN_00405988((int32_t *)(uintptr_t)param_2,
                     *(int32_t *)P((uintptr_t)DAT_0058d4c4 + param_1 * 4));
    }
    return;
}
