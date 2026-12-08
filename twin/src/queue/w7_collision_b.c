/* w7_collision_b.c — wave 7's small-function batch B (twin model).
 *
 * Twelve functions transcribed from decompile/out/decompiled/, each
 * cited to its address. Handles and list words arrive as int32_t in
 * the decompile; they are handled as int32_t/uint32_t with explicit
 * casts at dereference sites. FS-relative try frames are rendered as
 * locals plus a pointer-to-local in_FS_OFFSET (the w3 engine-wave
 * convention).
 *
 * Callees outside this batch are declared extern with the decompile's
 * signature and a source-address comment. Three of the twelve were
 * already transcribed by the wave-2 files — FUN_004ad814 in
 * w2_collision_1.c, FUN_00401684 and FUN_004039b4 in w2_collision_2.c
 * — so those three are externs here to keep the link
 * single-definition; the remaining nine are defined in this file,
 * each cited to its address.
 */
#include <stdbool.h>
#include <stdint.h>
#include <string.h>

#ifndef W7_B_P
#define P(w)   ((void *)(uintptr_t)(w))
#define I32(w) (*(int32_t *)P(w))
#define U32(w) (*(uint32_t *)P(w))
#endif

/* ---- externs: callees outside this batch --------------------------- */

/* FUN_004afcbc @ 0x004afcbc: the current bucket-id bound. */
extern int32_t FUN_004afcbc(void);
/* FUN_00406f20 @ 0x00406f20: GML list resize (list, filler, flag, n). */
extern void FUN_00406f20(void *list, void *filler, int32_t flag, int32_t n);
/* FUN_00406d64 @ 0x00406d64: read a list's element capacity. */
extern int32_t FUN_00406d64(void *list);
/* FUN_004ad780 @ 0x004ad780 (0x004ad780-0x004ad812): file instance
 * param_2 into bucket[param_2+0xcc] of the +0x78 list, counts in
 * +0x7c; a full bucket grows by +5. */
extern void FUN_004ad780(int32_t param_1, int32_t param_2);
/* FUN_004ad930 @ 0x004ad930 (0x004ad930-0x004ad9fe): file instance
 * param_2 into bucket[param_2+0xcc] of the +0x80 list, counts in
 * +0x84. */
extern void FUN_004ad930(int32_t param_1, int32_t param_2);
/* FUN_004ab45c @ 0x004ab45c (0x004ab45c-0x004ab66c): construct a
 * runtime object of the vmt at param_1; (vmt, flag, id, p4..p8). */
extern int32_t FUN_004ab45c(int32_t vmt, int8_t flag, int32_t id,
                            int32_t p4, int32_t p5, int32_t p6,
                            int32_t p7, int32_t p8);
/* FUN_00405de8 @ 0x00405de8: unknown-init helper for the try frame. */
extern void FUN_00405de8(void *obj);
/* FUN_00405d44 @ 0x00405d44: event dispatch probe (handler, obj). */
extern bool FUN_00405d44(void *handler, void *obj);
/* FUN_00405934 @ 0x00405934: Delphi frame/destructor teardown. */
extern void FUN_00405934(void *frame, uint32_t fs_save, void *ret_addr);
/* thunk_FUN_004051c4 @ 0x004051c4: the frame's cleanup thunk. */
extern void thunk_FUN_004051c4(void);
/* orphan_004afda7 @ 0x004afda7: FUN_004afd34's frame-chain orphan. */
extern void orphan_004afda7(void);
/* FUN_00401644 @ 0x00401644: allocator block-release pass. */
extern void FUN_00401644(void);
/* FUN_00403b50 @ 0x00403b50: field init (obj, size, flag). */
extern void FUN_00403b50(int32_t obj, int32_t size, int32_t flag);
/* FUN_00405bf4 @ 0x00405bf4: string length from a GML value. */
extern int32_t FUN_00405bf4(int32_t value);
/* FUN_00405df8 @ 0x00405df8: string pointer from a GML value. */
extern void *FUN_00405df8(void *s);
/* FUN_004030a8 @ 0x004030a8: block move (dst, src, bytes). */
extern void FUN_004030a8(void *dst, const void *src, int32_t bytes);
/* FUN_00403880 @ 0x00403880: run the 0x14c-object's method slots. */
extern int32_t FUN_00403880(uint8_t *obj);
/* FUN_00402f14 @ 0x00402f14: raise the runtime error in EAX. */
extern void FUN_00402f14(int32_t code);
/* FUN_0041b1ec @ 0x0041b1ec: out-of-range error raise. */
extern void FUN_0041b1ec(void *self, void *msg, int32_t index);
/* FUN_0041b260 @ 0x0041b260: remove one list node; returns it. */
extern int32_t FUN_0041b260(int32_t *list, int32_t index);
/* FUN_0040360c @ 0x0040360c: the 0x14c-object's method slot target. */
extern void FUN_0040360c(void);
/* FUN_004016e4 @ 0x004016e4 (0x004016e4-0x0040174d): release the
 * allocation-top remainder into the size-class free lists. */
extern void FUN_004016e4(void);
/* FUN_00401750 @ 0x00401750 (0x00401750-0x004017c6): carve one block
 * of param_1 bytes off a fresh VirtualAlloc arena. */
extern int32_t FUN_00401750(uint32_t param_1);
/* FUN_004ad814 @ 0x004ad814 (0x004ad814-0x004ad894): allocate the
 * +0x80/+0x84 lists, zero the counts, refile through FUN_004ad930. */
extern void FUN_004ad814(int32_t param_1);
/* FUN_004afd34 @ 0x004afd34 (0x004afd34-0x004afd9f): notify pass over
 * the global handler table. */
extern void FUN_004afd34(int32_t param_1);
/* FUN_004037b8 @ 0x004037b8 (0x004037b8-0x0040381c): init a 0x14c-byte
 * runtime object with the string value param_2. */
extern int32_t FUN_004037b8(int32_t param_1, int32_t param_2);
/* FUN_0041b14c @ 0x0041b14c (0x0041b14c-0x0041b1ac): delete index
 * param_2 from the list at param_1. */
extern void FUN_0041b14c(int32_t *param_1, int32_t param_2);

/* ---- runner globals (addresses per decompile) ---------------------- */
extern void *PTR_DAT_004ad3fc;   /* 0x004ad3fc: +0x78 bucket filler    */
extern void *PTR_DAT_004ad420;   /* 0x004ad420: +0x78 list filler      */
extern void *PTR_DAT_004ad444;   /* 0x004ad444: +0x7c list filler      */
extern void *PTR_DAT_004ad48c;   /* 0x004ad48c: +0x80 list filler      */
extern void *PTR_DAT_004ad4b0;   /* 0x004ad4b0: +0x84 list filler      */
extern void *PTR_DAT_004ad3b4;   /* 0x004ad3b4: +0x6c list filler      */
extern void *PTR_vmt_CInstance_004aa8c4; /* 0x004aa8c4: CInstance vmt  */
extern int32_t DAT_006c739c;     /* 0x006c739c: instance-id counter    */
extern void **DAT_0059070c;      /* 0x0059070c: free-block head        */
extern void *DAT_00590708;       /* 0x00590708: block-list anchor      */
extern int32_t DAT_0059071c;     /* 0x0059071c: allocation top         */
extern int32_t DAT_00590720;     /* 0x00590720: remaining arena        */
extern uint32_t DAT_00590724;    /* 0x00590724: coarse-class bitmap    */
extern uint32_t DAT_00590728[64];/* 0x00590728: fine-class bitmap words*/
extern void *DAT_005907a8[64];   /* 0x005907a8: free-list anchors      */
extern void **DAT_005907ac[64];  /* 0x005907ac: free-list head slots   */
extern void *DAT_0058d4c0;       /* 0x0058d4c0: handler-slot array     */
extern void *DAT_0058d4c4;       /* 0x0058d4c4: handler-object array   */
extern int32_t DAT_0058d4c8;     /* 0x0058d4c8: handler count          */
extern int32_t DAT_00589034;     /* 0x00589034: sub-opcode word        */
extern void *PTR_PTR_0058fa78;   /* 0x0058fa78: range-error message    */

/* VirtualAlloc (kernel32): (addr, size, type, protect). */
extern void *VirtualAlloc(void *addr, uint32_t size, uint32_t type,
                          uint32_t protect);

#define MEM_COMMIT     0x1000u
#define PAGE_READWRITE 4u

/* =====================================================================
 * FUN_004ad67c @ 0x004ad67c (0x004ad67c-0x004ad6f3, 120 B)
 * Allocate the +0x78 bucket-pointer list and the +0x7c count list at
 * the current bucket bound, zero every count, then refile every
 * instance of the +0x6c list through FUN_004ad780.
 * ===================================================================== */
void FUN_004ad67c(int32_t param_1)
{
    int32_t uVar1;
    int32_t iVar2;
    int32_t iVar3;

    uVar1 = FUN_004afcbc();
    FUN_00406f20(P(param_1 + 0x78), PTR_DAT_004ad420, 1, uVar1);
    uVar1 = FUN_004afcbc();
    FUN_00406f20(P(param_1 + 0x7c), PTR_DAT_004ad444, 1, uVar1);
    iVar2 = FUN_004afcbc();
    if (-1 < iVar2 - 1) {
        iVar3 = 0;
        do {
            I32(I32(param_1 + 0x7c) + iVar3 * 4) = 0;
            iVar3 = iVar3 + 1;
            iVar2 = iVar2 - 1;
        } while (iVar2 != 0);
    }
    iVar2 = I32(param_1 + 0x68);
    if (-1 < iVar2 - 1) {
        iVar3 = 0;
        do {
            FUN_004ad780(param_1, I32(I32(param_1 + 0x6c) + iVar3 * 4));
            iVar3 = iVar3 + 1;
            iVar2 = iVar2 - 1;
        } while (iVar2 != 0);
    }
    return;
}

/* =====================================================================
 * FUN_004ad6f4 @ 0x004ad6f4 (0x004ad6f4-0x004ad77d, 138 B)
 * Allocate the +0x78 bucket-pointer list and the +0x7c count list at
 * the current bucket bound, zero every count, then size each bucket
 * of +0x78 to 0 through FUN_00406f20. Unlike FUN_004ad67c, the third
 * bound re-reads FUN_004afcbc() instead of the +0x68 instance count.
 * ===================================================================== */
void FUN_004ad6f4(int32_t param_1)
{
    int32_t uVar1;
    int32_t iVar2;
    int32_t iVar3;

    uVar1 = FUN_004afcbc();
    FUN_00406f20(P(param_1 + 0x78), PTR_DAT_004ad420, 1, uVar1);
    uVar1 = FUN_004afcbc();
    FUN_00406f20(P(param_1 + 0x7c), PTR_DAT_004ad444, 1, uVar1);
    iVar2 = FUN_004afcbc();
    if (-1 < iVar2 - 1) {
        iVar3 = 0;
        do {
            I32(I32(param_1 + 0x7c) + iVar3 * 4) = 0;
            iVar3 = iVar3 + 1;
            iVar2 = iVar2 - 1;
        } while (iVar2 != 0);
    }
    iVar2 = FUN_004afcbc();
    if (-1 < iVar2 - 1) {
        iVar3 = 0;
        do {
            FUN_00406f20(P(I32(param_1 + 0x78) + iVar3 * 4),
                         PTR_DAT_004ad3fc, 1, 0);
            iVar3 = iVar3 + 1;
            iVar2 = iVar2 - 1;
        } while (iVar2 != 0);
    }
    return;
}

/* =====================================================================
 * FUN_004aed84 @ 0x004aed84 (0x004aed84-0x004aee0c, 137 B)
 * Append a new instance to the room's +0x6c list: grow the list by +5
 * when full, bump the +0x68 count and the global id counter
 * DAT_006c739c, construct the CInstance through FUN_004ab45c, store it
 * at slot (count-1), then file it into the +0x78/+0x80 bucket lists
 * through FUN_004ad780/FUN_004ad930. param_3 is unused by the
 * decompile (its value travels in the constructor's registers).
 * ===================================================================== */
int32_t FUN_004aed84(int32_t param_1, int32_t param_2, int32_t param_3,
                     int32_t param_4, int32_t param_5, int32_t param_6,
                     int32_t param_7)
{
    int32_t iVar1;
    int32_t uVar2;

    (void)param_3;
    iVar1 = FUN_00406d64(P(I32(param_1 + 0x6c)));
    if (iVar1 == I32(param_1 + 0x68)) {
        FUN_00406f20(P(param_1 + 0x6c), PTR_DAT_004ad3b4, 1,
                     I32(param_1 + 0x68) + 5);
    }
    I32(param_1 + 0x68) = I32(param_1 + 0x68) + 1;
    DAT_006c739c = DAT_006c739c + 1;
    uVar2 = FUN_004ab45c((int32_t)(uintptr_t)PTR_vmt_CInstance_004aa8c4, 1,
                         DAT_006c739c, param_2, param_4, param_5,
                         param_6, param_7);
    I32(I32(param_1 + 0x6c) - 4 + I32(param_1 + 0x68) * 4) = uVar2;
    uVar2 = I32(I32(param_1 + 0x6c) - 4 + I32(param_1 + 0x68) * 4);
    FUN_004ad780(param_1, uVar2);
    FUN_004ad930(param_1, uVar2);
    return uVar2;
}

/* =====================================================================
 * FUN_004039b4 @ 0x004039b4 (0x004039b4-0x00403a22, 111 B)
 * Byte-precise compare of param_3 bytes at param_1/param_2: the
 * decompile's dword loop walks pairs of dwords (early-out on the
 * first mismatch) and the LAB_004039e4 tail compares the remaining
 * 0-3 bytes. Returns NULL when equal, param_1 (the mismatch point)
 * otherwise — the runner's memcmp-shaped primitive.
 * ===================================================================== */
int32_t *FUN_004039b4(int32_t *param_1, int32_t *param_2, uint32_t param_3)
{
    uint32_t uVar1;
    uint32_t rem;

    uVar1 = param_3 >> 2;
    for (;;) {
        if (uVar1 == 0) {
            rem = param_3 & 3;
            if ((rem != 0) &&
                (*(int8_t *)P(param_1) == *(int8_t *)P(param_2)) &&
                ((rem == 1 ||
                 ((*(int8_t *)P((int32_t)(uintptr_t)param_1 + 1) ==
                   *(int8_t *)P((int32_t)(uintptr_t)param_2 + 1)) &&
                  (rem == 2 ||
                   (*(int8_t *)P((int32_t)(uintptr_t)param_1 + 2) ==
                    *(int8_t *)P((int32_t)(uintptr_t)param_2 + 2))))))) {
                return (int32_t *)0;
            }
            return param_1;
        }
        if (*param_1 != *param_2) {
            return param_1;
        }
        if (uVar1 == 1) {
            param_1 = param_1 + 1;
            param_2 = param_2 + 1;
            uVar1 = 0;             /* LAB_004039e4 entry: rem pass */
            continue;
        }
        if (param_1[1] != param_2[1]) {
            return param_1;
        }
        param_1 = param_1 + 2;
        param_2 = param_2 + 2;
        uVar1 = uVar1 - 2;
    }
}

/* =====================================================================
 * FUN_004034e4 @ 0x004034e4 (0x004034e4-0x0040353b, 88 B)
 * Assign the 0x14c-object's +4 sub-opcode to param_2 and run it: a
 * +4 word outside 0xd7b0..0xd7b3 raises 0x66; a word other than
 * 0xd7b0 runs the FUN_00403880 pass first; the +0x18 method slot
 * defaults to FUN_0040360c when the +0x48 string is empty and the
 * slot is null; a nonzero dispatch result raises through
 * FUN_00402f14 and is returned.
 * ===================================================================== */
int32_t FUN_004034e4(int32_t param_1, uint16_t param_2)
{
    uint16_t uVar1;
    int32_t iVar2;

    uVar1 = *(uint16_t *)P(param_1 + 4);
    if ((uVar1 < 0xd7b0) || (0xd7b3 < uVar1)) {
        iVar2 = 0x66;
    }
    else {
        if (uVar1 != 0xd7b0) {
            FUN_00403880(P(param_1));
        }
        *(uint16_t *)P(param_1 + 4) = param_2;
        if ((*(int8_t *)P(param_1 + 0x48) == 0) &&
            (I32(param_1 + 0x18) == 0)) {
            *(void **)P(param_1 + 0x18) = (void *)FUN_0040360c;
        }
        iVar2 = ((int32_t (*)(void *))(uintptr_t)*(void **)P(param_1 + 0x18))
                    (P(param_1));
    }
    if (iVar2 != 0) {
        FUN_00402f14(iVar2);
    }
    return iVar2;
}

/* =====================================================================
 * FUN_00401684 @ 0x00401684 (0x00401684-0x004016e3, 94 B)
 * Insert the free block at param_1 into size-class
 * (param_2-0xb30)>>8 (clamped into 0..0x3ff) of the free-list table:
 * push it on the &DAT_005907a8+class*2 list head and, when that list
 * was empty, set the fine bit in DAT_00590728 and the coarse bit in
 * DAT_00590724. The decompile's coarse-bit shift is the byte-lifted
 * (uVar2*8>>8)&0x1f form.
 * ===================================================================== */
void FUN_00401684(void **param_1, int32_t param_2)
{
    void **puVar1;
    uint32_t uVar2;

    uVar2 = ((uint32_t)param_2 - 0xb30u) >> 8;
    uVar2 = (uVar2 - 0x3ffu & (uint32_t)-(int32_t)(uVar2 < 0x3ff)) + 0x3ff;
    puVar1 = (void **)DAT_005907ac[uVar2 * 2];
    *param_1 = (void *)&DAT_005907a8[uVar2 * 2];
    param_1[1] = (void *)puVar1;
    *puVar1 = (void *)param_1;
    DAT_005907ac[uVar2 * 2] = (void **)param_1;
    if (puVar1 != (void **)&DAT_005907a8[uVar2 * 2]) {
        return;
    }
    DAT_00590728[(uVar2 & 0x1fffffffu) >> 5 & 0xff] =
        DAT_00590728[(uVar2 & 0x1fffffffu) >> 5 & 0xff]
        | 1u << (uVar2 & 0x1f);
    DAT_00590724 = DAT_00590724
        | 1u << ((uint8_t)(uVar2 * 8u >> 8) & 0x1f);
    return;
}

/* =====================================================================
 * FUN_004016e4 @ 0x004016e4 (0x004016e4-0x0040174d, 102 B)
 * Release the arena remainder below the allocation top: when the top
 * block's flag bit 0 is clear, mark it |8 and free the whole
 * DAT_00590720 remainder; otherwise fold the block's size (mask
 * 0xfffffff0, releasing the overflow through FUN_00401644 when above
 * 0xb2f) into the remainder. The merged block is then pushed into its
 * size class exactly as FUN_00401684 does.
 * ===================================================================== */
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
        uVar4 = U32(DAT_0059071c + -4) & 0xfffffff0u;
        if (0xb2f < uVar4) {
            FUN_00401644();
            uVar4 = U32(DAT_0059071c + -4) & 0xfffffff0u;
        }
        puVar3 = (void **)(uintptr_t)(DAT_0059071c - DAT_00590720);
        uVar4 = uVar4 + (uint32_t)DAT_00590720;
    }
    puVar3[-1] = (void *)(uintptr_t)(uVar4 + 3);
    U32((uintptr_t)puVar3 + (uVar4 - 8)) = uVar4;
    if (uVar4 < 0xb30) {
        return;
    }
    uVar4 = (uVar4 - 0xb30) >> 8;
    uVar4 = (uVar4 - 0x3ffu & (uint32_t)-(int32_t)(uVar4 < 0x3ff)) + 0x3ff;
    puVar1 = (void **)DAT_005907ac[uVar4 * 2];
    *puVar3 = (void *)&DAT_005907a8[uVar4 * 2];
    puVar3[1] = (void *)puVar1;
    *puVar1 = (void *)puVar3;
    DAT_005907ac[uVar4 * 2] = (void **)puVar3;
    if (puVar1 != (void **)&DAT_005907a8[uVar4 * 2]) {
        return;
    }
    DAT_00590728[(uVar4 & 0x1fffffffu) >> 5 & 0xff] =
        DAT_00590728[(uVar4 & 0x1fffffffu) >> 5 & 0xff]
        | 1u << (uVar4 & 0x1f);
    DAT_00590724 = DAT_00590724
        | 1u << ((uint8_t)(uVar4 * 8u >> 8) & 0x1f);
    return;
}

/* =====================================================================
 * FUN_00401750 @ 0x00401750 (0x00401750-0x004017c6, 119 B)
 * Carve one block of param_1 bytes off the top of a fresh 0x13fff0-
 * byte VirtualAlloc arena: flush the old top through FUN_004016e4,
 * link the arena into the block list at DAT_0059070c (its sentinel
 * dword at +0x4fffb is 2), park the tail in DAT_00590720/DAT_0059071c,
 * stamp the block's size | 2 at top-4 and return the top. A failed
 * allocation zeroes DAT_00590720 and returns 0.
 * ===================================================================== */
int32_t FUN_00401750(uint32_t param_1)
{
    void **puVar1;
    void **puVar2;
    void **puVar3;
    int32_t iVar4;

    FUN_004016e4();
    puVar3 = (void **)VirtualAlloc((void *)0, 0x13fff0, MEM_COMMIT,
                                   PAGE_READWRITE);
    puVar1 = DAT_0059070c;
    if (puVar3 != (void **)0) {
        *puVar3 = (void *)&DAT_00590708;
        puVar2 = puVar3;
        puVar3[1] = (void *)DAT_0059070c;
        DAT_0059070c = puVar2;
        *puVar1 = (void *)puVar3;
        puVar3[0x4fffb] = (void *)(uintptr_t)2;
        DAT_00590720 = 0x13ffe0 - (int32_t)param_1;
        DAT_0059071c = (int32_t)(uintptr_t)puVar3 + (0x13fff0 - (int32_t)param_1);
        iVar4 = DAT_0059071c;
        U32(DAT_0059071c + -4) = param_1 | 2;
        return iVar4;
    }
    DAT_00590720 = 0;
    return 0;
}

/* =====================================================================
 * FUN_004afd34 @ 0x004afd34 (0x004afd34-0x004afd9f, 108 B)
 * Notify pass: init param_1's frame through FUN_00405de8, push the FS
 * try frame (thunk_FUN_004051c4 is the cleanup thunk), then for each
 * of the DAT_0058d4c8 slots call FUN_00405d44(handler, obj) until it
 * reports handled; finally restore FS and tear the frame down through
 * FUN_00405934 (orphan_004afda7 is the frame-chain orphan).
 * ===================================================================== */
void FUN_004afd34(int32_t param_1)
{
    void *pcVar1;
    int32_t iVar2;
    int32_t iVar3;
    int32_t fs_parent = 0;
    void **in_FS_OFFSET = (void **)&fs_parent;
    uint32_t uStack_20;
    void *pcStack_1c;
    void *pcStack_18;

    (void)pcStack_1c;                /* set from the decompile's frame */

    pcStack_18 = (void *)(uintptr_t)0x004afd46;
    uStack_20 = (uint32_t)(uintptr_t)*in_FS_OFFSET;
    *in_FS_OFFSET = (void *)&uStack_20;
    FUN_00405de8(P(param_1));
    pcStack_1c = (void *)thunk_FUN_004051c4;
    pcStack_18 = (void *)&pcVar1;    /* decompile: &stack0xfffffffc */
    if (-1 < DAT_0058d4c8 - 1) {
        iVar2 = 0;
        iVar3 = DAT_0058d4c8;
        pcStack_18 = (void *)&pcVar1;
        do {
            bool bVar4 = I32((int32_t)(uintptr_t)DAT_0058d4c0
                             + iVar2 * 4) == 0;
            if ((!bVar4) &&
                (FUN_00405d44(P(I32((int32_t)(uintptr_t)DAT_0058d4c4
                                    + iVar2 * 4)),
                              P(param_1)),
                 bVar4)) {
                break;
            }
            iVar2 = iVar2 + 1;
            iVar3 = iVar3 - 1;
        } while (iVar3 != 0);
    }
    pcVar1 = pcStack_18;
    *in_FS_OFFSET = (void *)(uintptr_t)uStack_20;
    pcStack_18 = (void *)orphan_004afda7;
    pcStack_1c = (void *)(uintptr_t)0x004afd9f;
    FUN_00405934(&pcVar1, uStack_20, pcVar1);
    return;
}

/* =====================================================================
 * FUN_004037b8 @ 0x004037b8 (0x004037b8-0x0040381c, 101 B)
 * Init a 0x14c-byte runtime object: field-init through FUN_00403b50,
 * self-pointer at +0x14 to the +0x14c buffer, sub-opcode 0xd7b0 at +4,
 * DAT_00589034 at +6, capacity 0x80 at +8, method slot FUN_0040360c at
 * +0x18, then copy param_2's string through FUN_004030a8 in the
 * decompile's argument order (dst = the value's buffer, src = the
 * object's +0x48 field) and NUL-terminate at +0x48 + length.
 * ===================================================================== */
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
    uVar2 = FUN_00405df8((void *)(intptr_t)param_2);
    FUN_004030a8(uVar2, P(param_1 + 0x48), uVar1);
    iVar3 = FUN_00405bf4(param_2);
    *(uint8_t *)P(param_1 + 0x48 + iVar3) = 0;
    return 0;
}

/* =====================================================================
 * FUN_0041b14c @ 0x0041b14c (0x0041b14c-0x0041b1ac, 97 B)
 * Delete index param_2 from the list whose header param_1 points at
 * ([0]=class vtable, [1]=item base, [2]=count): out-of-range indices
 * raise through FUN_0041b1ec, FUN_0041b260 removes the node, the tail
 * items shift down by one through FUN_004030a8, and a returned node
 * is freed through the vtable's slot 4 (self, node, 2).
 * ===================================================================== */
void FUN_0041b14c(int32_t *param_1, int32_t param_2)
{
    int32_t iVar1;

    if ((param_2 < 0) || (param_1[2] <= param_2)) {
        FUN_0041b1ec((void *)(uintptr_t)param_1[0], PTR_PTR_0058fa78,
                     param_2);
    }
    iVar1 = FUN_0041b260(param_1, param_2);
    param_1[2] = param_1[2] - 1;
    if (param_2 < param_1[2]) {
        FUN_004030a8(P(param_1[1] + 4 + param_2 * 4),
                     P(param_1[1] + param_2 * 4),
                     (param_1[2] - param_2) * 4);
    }
    if (iVar1 != 0) {
        ((void (*)(void *, int32_t, int32_t))
             (*(uintptr_t *)(uintptr_t)param_1[0] + 4))
            (param_1, iVar1, 2);
    }
    return;
}
