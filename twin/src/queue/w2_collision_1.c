/* w2_collision_1.c — wave 2's collision-support batch (twin model).
 *
 * Eight functions transcribed from decompile/out/decompiled/, each
 * cited to its address. Object handles and list pointers arrive as
 * int32_t words in the decompile; they are handled as int32_t with
 * explicit casts at dereference sites, matching the runner's
 * pointer-as-int pairs.
 *
 * Callees outside this batch are declared extern with the
 * decompile's signature and a source-address comment.
 */
#include <stdbool.h>
#include <stdint.h>
#include <string.h>

/* ---- externs (callees outside this batch) -------------------------- */

/* FUN_004afcbc @ 0x004afcbc: returns the current bucket-id bound. */
extern int32_t FUN_004afcbc(void);
/* FUN_004afcc4 @ 0x004afcc4: bucket-validity flag for one id. */
extern int8_t FUN_004afcc4(int32_t id);
/* FUN_004afdb0 @ 0x004afdb0: bucket-list walk; the caller reads the
 * next id from the returned pointer's +0x14 dword. */
extern int32_t *FUN_004afdb0(int32_t id);
/* FUN_00406d64 @ 0x00406d64: read a list's element capacity. */
extern int32_t FUN_00406d64(void *list);
/* FUN_00406f20 @ 0x00406f20: GML list resize (list, filler, flag, n). */
extern void FUN_00406f20(void *list, void *filler, int32_t flag, int32_t n);
/* FUN_00405de8 @ 0x00405de8: unknown-init helper for the try frame. */
extern void FUN_00405de8(void *obj);
/* FUN_00405d44 @ 0x00405d44: event dispatch probe. */
extern bool FUN_00405d44(void *handler, void *obj);
/* FUN_00405934 @ 0x00405934: Delphi frame/destructor teardown. */
extern void FUN_00405934(void *frame, uint32_t fs_save, void *ret_addr);
/* thunk_FUN_004051c4 @ 0x004051c4: the frame's cleanup thunk. */
extern void thunk_FUN_004051c4(void);
/* FUN_00401644 @ 0x00401644: allocator block-release pass. */
extern void FUN_00401644(void);
/* FUN_00403b50 @ 0x00403b50: field init (obj, size, flag). */
extern void FUN_00403b50(int32_t obj, int32_t size, int32_t flag);
/* FUN_00405bf4 @ 0x00405bf4: string length from a GML value. */
extern int32_t FUN_00405bf4(int32_t value);
/* FUN_00405df8 @ 0x00405df8: string pointer from a GML value. */
extern void *FUN_00405df8(int32_t value);
/* FUN_004030a8 @ 0x004030a8: block move (dst, src, bytes). */
extern void FUN_004030a8(void *dst, const void *src, int32_t bytes);
/* FUN_0041b1ec @ 0x0041b1ec: out-of-range error raise. */
extern void FUN_0041b1ec(void *self, void *msg, int32_t index);
/* FUN_0041b260 @ 0x0041b260: remove one list node; returns it. */
extern int32_t FUN_0041b260(int32_t *list, int32_t index);
/* FUN_0040360c @ 0x0040360c: the 0x14c-object's method slot target. */
extern void FUN_0040360c(void);

/* ---- runner globals (addresses per decompile) ---------------------- */
extern void *PTR_DAT_004ad48c;   /* 0x004ad48c: count-list filler     */
extern void *PTR_DAT_004ad4b0;   /* 0x004ad4b0: bucket-list filler    */
extern void *PTR_DAT_004ad468;   /* 0x004ad468: grow filler           */
extern void *DAT_0058d4c0;       /* 0x0058d4c0: handler-slot array    */
extern void *DAT_0058d4c4;       /* 0x0058d4c4: handler-object array  */
extern int32_t DAT_0058d4c8;     /* 0x0058d4c8: handler count         */
extern void **DAT_0059070c;      /* 0x0059070c: free-block head       */
extern void *DAT_00590708;       /* 0x00590708: block-list anchor     */
extern int32_t DAT_0059071c;     /* 0x0059071c: allocation top        */
extern int32_t DAT_00590720;     /* 0x00590720: remaining arena       */
extern int32_t DAT_00590724;     /* 0x00590724: bucket-bit word 0     */
extern uint32_t DAT_00590728[64];/* 0x00590728: bucket-bit words      */
extern void *DAT_005907a8[64];   /* 0x005907a8: free-list anchors     */
extern void **DAT_005907ac[64];  /* 0x005907ac: free-list head slots  */
extern int32_t DAT_00589034;     /* 0x00589034: sub-opcode word       */
extern void *PTR_PTR_0058fa78;   /* 0x0058fa78: range-error message   */

/* VirtualAlloc (kernel32): (addr, size, type, protect). */
extern void *VirtualAlloc(void *addr, uint32_t size, uint32_t type,
                          uint32_t protect);

#define MEM_COMMIT     0x1000u
#define PAGE_READWRITE 4u

/* int32_t word -> pointer, as the decompile's int-typed fields. */
#define P(w) ((void *)(uintptr_t)(w))
#define I32(w) (*(int32_t *)P(w))
#define U32(w) (*(uint32_t *)P(w))

/* FUN_004ad930 @ 0x004ad930 (0x004ad930-0x004ad9fe): file instance
 * param_2 into bucket[param_2+0xcc] of the +0x80 bucket list, keeping
 * per-bucket counts in the +0x84 list; a full bucket grows by +5. */
void FUN_004ad930(int32_t param_1, int32_t param_2)
{
    int32_t *piVar1;
    int8_t cVar2;
    int32_t uVar3;
    int32_t iVar4;
    int32_t iVar5;
    int32_t iVar6;

    uVar3 = FUN_004afcbc();
    FUN_00406f20(P(param_1 + 0x80), PTR_DAT_004ad48c, 1, uVar3);
    uVar3 = FUN_004afcbc();
    FUN_00406f20(P(param_1 + 0x84), PTR_DAT_004ad4b0, 1, uVar3);
    iVar5 = I32(param_2 + 0xcc);
    for (;;) {
        if (iVar5 < 0) {
            return;
        }
        iVar6 = FUN_004afcbc();
        if (iVar6 <= iVar5) break;
        cVar2 = FUN_004afcc4(iVar5);
        if (cVar2 == '\0') {
            return;
        }
        piVar1 = (int32_t *)P(I32(param_1 + 0x84) + iVar5 * 4);
        *piVar1 = *piVar1 + 1;
        iVar4 = FUN_00406d64(P(I32(I32(param_1 + 0x80) + iVar5 * 4)));
        iVar6 = I32(I32(param_1 + 0x84) + iVar5 * 4);
        if (iVar4 < iVar6) {
            FUN_00406f20(P(I32(param_1 + 0x80) + iVar5 * 4),
                         PTR_DAT_004ad468, 1, iVar6 + 5);
        }
        I32(I32(I32(param_1 + 0x80) + iVar5 * 4) + -4
            + I32(I32(param_1 + 0x84) + iVar5 * 4) * 4) = param_2;
        iVar5 = I32((uintptr_t)FUN_004afdb0(iVar5) + 0x14);
    }
    return;
}

/* FUN_004ad814 @ 0x004ad814 (0x004ad814-0x004ad894): (re)size the
 * +0x80/+0x84 lists to the current bucket bound, zero the counts,
 * then file every instance of the +0x6c list through FUN_004ad930. */
void FUN_004ad814(int32_t param_1)
{
    int32_t uVar1;
    int32_t iVar2;
    int32_t iVar3;

    uVar1 = FUN_004afcbc();
    FUN_00406f20(P(param_1 + 0x80), PTR_DAT_004ad48c, 1, uVar1);
    uVar1 = FUN_004afcbc();
    FUN_00406f20(P(param_1 + 0x84), PTR_DAT_004ad4b0, 1, uVar1);
    iVar2 = FUN_004afcbc();
    if (-1 < iVar2 - 1) {
        iVar3 = 0;
        do {
            I32(I32(param_1 + 0x84) + iVar3 * 4) = 0;
            iVar3 = iVar3 + 1;
            iVar2 = iVar2 - 1;
        } while (iVar2 != 0);
    }
    iVar2 = I32(param_1 + 0x68);
    if (-1 < iVar2 - 1) {
        iVar3 = 0;
        do {
            FUN_004ad930(param_1, I32(I32(param_1 + 0x6c) + iVar3 * 4));
            iVar3 = iVar3 + 1;
            iVar2 = iVar2 - 1;
        } while (iVar2 != 0);
    }
    return;
}

/* FUN_004aef24 @ 0x004aef24 (0x004aef24-0x004aefaf): insertion-sort
 * the instance list at +0x6c by the double each record holds at +0x48
 * (descending): an already-ordered pass, then a gapped swap pass. */
void FUN_004aef24(int32_t param_1)
{
    int32_t iVar1;
    bool bVar2;
    int32_t iVar3;
    int32_t iVar4;
    int32_t iVar5;

    bVar2 = true;
    if (-1 < I32(param_1 + 0x68) - 2) {
        iVar5 = I32(param_1 + 0x68) - 1;
        iVar4 = 0;
        do {
            if (*(double *)P(I32(I32(param_1 + 0x6c) + iVar4 * 4) + 0x48) <
                *(double *)P(I32(I32(param_1 + 0x6c) + 4 + iVar4 * 4) + 0x48)) {
                bVar2 = false;
                break;
            }
            iVar4 = iVar4 + 1;
            iVar5 = iVar5 - 1;
        } while (iVar5 != 0);
    }
    if ((!bVar2) && (iVar4 = I32(param_1 + 0x68) - 1, 0 < iVar4)) {
        iVar5 = 1;
        do {
            iVar3 = iVar5;
            if (0 < iVar5) {
                do {
                    iVar1 = I32(I32(param_1 + 0x6c) + iVar3 * 4);
                    if (*(double *)P(iVar1 + 0x48) <=
                        *(double *)P(I32(I32(param_1 + 0x6c) - 4 + iVar3 * 4) + 0x48))
                        break;
                    I32(I32(param_1 + 0x6c) + iVar3 * 4) =
                        I32(I32(param_1 + 0x6c) - 4 + iVar3 * 4);
                    I32(I32(param_1 + 0x6c) - 4 + iVar3 * 4) = iVar1;
                    iVar3 = iVar3 - 1;
                } while (iVar3 != 0);
            }
            iVar5 = iVar5 + 1;
            iVar4 = iVar4 - 1;
        } while (iVar4 != 0);
    }
    return;
}

/* FUN_004afd34 @ 0x004afd34 (0x004afd34-0x004afd9f): notify pass over
 * the global handler table (DAT_0058d4c0/DAT_0058d4c4/DAT_0058d4c8):
 * init param_1's frame, then for each non-null slot dispatch
 * FUN_00405d44; the decompile's FS-based try frame is rendered as a
 * straight teardown call with the captured return address. */
void FUN_004afd34(void *param_1)
{
    void *pcVar1;
    int32_t iVar2;
    int32_t iVar3;
    bool bVar4;

    FUN_00405de8(param_1);
    if (-1 < DAT_0058d4c8 - 1) {
        iVar2 = 0;
        iVar3 = DAT_0058d4c8;
        do {
            bVar4 = I32((uintptr_t)DAT_0058d4c0 + iVar2 * 4) == 0;
            if ((!bVar4) && (FUN_00405d44(P(I32((uintptr_t)DAT_0058d4c4 + iVar2 * 4)),
                                          param_1), bVar4))
                break;
            iVar2 = iVar2 + 1;
            iVar3 = iVar3 - 1;
        } while (iVar3 != 0);
    }
    pcVar1 = (void *)0x004afd46; /* the decompile's captured ret addr */
    FUN_00405934(&param_1, 0u, pcVar1);
    return;
}

/* FUN_004016e4 @ 0x004016e4 (0x004016e4-0x0040174d): release the block
 * below the allocation top back into the size-class free lists, using
 * the 0xb30 threshold and the &DAT_005907a8/005907ac bucket table. */
void FUN_004016e4(void)
{
    void **puVar1;
    int32_t iVar2;
    void **puVar3;
    uint32_t uVar4;

    iVar2 = DAT_0059071c;
    if (DAT_00590720 == 0) {
        return;
    }
    if ((*(uint8_t *)P(DAT_0059071c + -4) & 1) == 0) {
        U32(DAT_0059071c + -4) = U32(DAT_0059071c + -4) | 8;
        puVar3 = (void **)(uintptr_t)(iVar2 - DAT_00590720);
        uVar4 = (uint32_t)DAT_00590720;
    }
    else {
        uVar4 = U32(DAT_0059071c + -4) & 0xfffffff0;
        if (0xb2f < uVar4) {
            FUN_00401644();
            uVar4 = U32(DAT_0059071c + -4) & 0xfffffff0;
        }
        puVar3 = (void **)(uintptr_t)(DAT_0059071c - DAT_00590720);
        uVar4 = uVar4 + (uint32_t)DAT_00590720;
    }
    puVar3[-1] = (void *)(uVar4 + 3);
    U32((uVar4 - 8) + (int32_t)puVar3) = uVar4;
    if (uVar4 < 0xb30) {
        return;
    }
    uVar4 = (uVar4 - 0xb30) >> 8;
    uVar4 = (uVar4 - 0x3ff & (uint32_t)-(int32_t)(uVar4 < 0x3ff)) + 0x3ff;
    puVar1 = (void **)DAT_005907ac[uVar4 * 2];
    *puVar3 = (void *)&DAT_005907a8[uVar4 * 2];
    puVar3[1] = (void *)puVar1;
    *puVar1 = (void *)puVar3;
    DAT_005907ac[uVar4 * 2] = puVar3;
    if (puVar1 != (void **)&DAT_005907a8[uVar4 * 2]) {
        return;
    }
    DAT_00590728[(uVar4 & 0x1fffffff) >> 5 & 0xff] =
        DAT_00590728[(uVar4 & 0x1fffffff) >> 5 & 0xff] | 1u << (uVar4 & 0x1f);
    DAT_00590724 = DAT_00590724 | 1 << ((uVar4 * 8 >> 8) & 0x1f);
    return;
}

/* FUN_00401750 @ 0x00401750 (0x00401750-0x004017c6): carve one block
 * of param_1 bytes off the top of the fresh 0x13fff0-byte arena
 * obtained from VirtualAlloc; wire the block into the free list at
 * DAT_0059070c and return its user pointer. */
int32_t FUN_00401750(uint32_t param_1)
{
    void **puVar1;
    void **puVar2;
    void **puVar3;
    int32_t iVar4;

    FUN_004016e4();
    puVar3 = VirtualAlloc((void *)0, 0x13fff0, MEM_COMMIT, PAGE_READWRITE);
    puVar1 = DAT_0059070c;
    if (puVar3 != (void **)0) {
        *puVar3 = &DAT_00590708;
        puVar2 = puVar3;
        puVar3[1] = (void *)DAT_0059070c;
        DAT_0059070c = puVar2;
        *puVar1 = puVar3;
        puVar3[0x4fffb] = (void *)2;
        DAT_00590720 = 0x13ffe0 - param_1;
        DAT_0059071c = (int32_t)puVar3 + (0x13fff0 - param_1);
        iVar4 = DAT_0059071c;
        U32(DAT_0059071c + -4) = param_1 | 2;
        return iVar4;
    }
    DAT_00590720 = 0;
    return 0;
}

/* FUN_004037b8 @ 0x004037b8 (0x004037b8-0x0040381c): init a 0x14c-byte
 * runtime object: lay out header/method slots, copy the string value
 * param_2 into the +0x48 buffer, and NUL-terminate it. */
int32_t FUN_004037b8(int32_t param_1, int32_t param_2)
{
    int32_t uVar1;
    void *uVar2;
    int32_t iVar3;

    FUN_00403b50(param_1, 0x14c, 0);
    I32(param_1 + 0x14) = param_1 + 0x14c;
    *(uint16_t *)P(param_1 + 4) = 0xd7b0;
    *(uint16_t *)P(param_1 + 6) = (uint16_t)DAT_00589034;
    U32(param_1 + 8) = 0x80;
    *(void **)P(param_1 + 0x18) = (void *)FUN_0040360c;
    uVar1 = FUN_00405bf4(param_2);
    uVar2 = FUN_00405df8(param_2);
    FUN_004030a8(P(param_1 + 0x48), uVar2, uVar1);
    iVar3 = FUN_00405bf4(param_2);
    *(uint8_t *)P(param_1 + 0x48 + iVar3) = 0;
    return 0;
}

/* FUN_0041b14c @ 0x0041b14c (0x0041b1ac-0x0041b1ec body at param_1):
 * delete index param_2 from the list whose header param_1 points at
 * ([0]=class vtable, [1]=item base, [2]=count); range errors go
 * through FUN_0041b1ec, removed nodes are freed via the vtable's
 * slot 4 with mode 2, and the tail items shift down by one. */
void FUN_0041b14c(int32_t *param_1, int32_t param_2)
{
    int32_t iVar1;

    if ((param_2 < 0) || (param_1[2] <= param_2)) {
        FUN_0041b1ec((void *)(uintptr_t)param_1[0], PTR_PTR_0058fa78, param_2);
    }
    iVar1 = FUN_0041b260(param_1, param_2);
    param_1[2] = param_1[2] - 1;
    if (param_2 < param_1[2]) {
        FUN_004030a8(P(param_1[1] + 4 + param_2 * 4),
                     P(param_1[1] + param_2 * 4),
                     (param_1[2] - param_2) * 4);
    }
    if (iVar1 != 0) {
        /* vtable slot at byte offset 4: free(self, node, 2). */
        ((void (*)(int32_t *, int32_t, int32_t))
             (*(uintptr_t *)(uintptr_t)param_1[0] + 4))(param_1, iVar1, 2);
    }
    return;
}
