/* w2_collision_2.c — wave 2's allocator/heap batch (twin model).
 *
 * Seven functions transcribed from decompile/out/decompiled/, each
 * cited to its address. This is the runner's heap: a small-object
 * size-class allocator with per-class free lists, a spin lock, and
 * large-block handling via VirtualAlloc. Addresses are 32-bit in the
 * decompile; pointer-sized words here are uintptr_t with explicit
 * casts at every dereference site, matching w2_collision_1.c.
 *
 * The decompile's LOCK()/UNLOCK() interlocked byte swap is rendered
 * as a compare-exchange pair on the lock byte; the spin loops keep
 * the decompile's Sleep(0)/Sleep(10) alternation under DAT_0059004d
 * (the multi-threaded flag).
 *
 * Callees outside this batch are declared extern with the decompile's
 * signature and a source-address comment.
 */
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#ifdef _WIN32
#include <windows.h>
#else
/* Non-Windows twin hosts: the Win32 surface these functions call is
 * declared with the decompile's shapes; definitions live with the
 * host seam (not yet landed). */
typedef uint32_t DWORD;
typedef void *HANDLE;
typedef int32_t BOOL;
typedef int32_t LONG;
typedef void *LPVOID;
typedef const char *LPCSTR;
typedef void *LPSECURITY_ATTRIBUTES;
typedef uint32_t *LPDWORD;
typedef int32_t *PLONG;
typedef void *LPOVERLAPPED;

extern void *VirtualAlloc(LPVOID addr, uint32_t size, uint32_t type,
                          uint32_t protect);
extern BOOL VirtualFree(LPVOID addr, uint32_t size, uint32_t type);
extern HANDLE CreateFileA(LPCSTR name, DWORD access, DWORD share,
                          LPSECURITY_ATTRIBUTES sa, DWORD disposition,
                          DWORD flags, HANDLE tmpl);
extern BOOL CloseHandle(HANDLE h);
extern DWORD GetFileType(HANDLE h);
extern HANDLE GetStdHandle(DWORD which);
extern DWORD GetFileSize(HANDLE h, LPDWORD high);
extern DWORD SetFilePointer(HANDLE h, LONG dist, PLONG high, DWORD whence);
extern BOOL ReadFile(HANDLE h, void *buf, DWORD n, LPDWORD read,
                     LPOVERLAPPED ov);
extern BOOL SetEndOfFile(HANDLE h);
extern DWORD GetLastError(void);
extern void Sleep(uint32_t ms);
#endif

/* ---- externs (callees outside this batch) -------------------------- */

/* FUN_004017c8 @ 0x004017c8: the allocator's heap-entry scan. */
extern void FUN_004017c8(void);
/* FUN_00401750 @ 0x00401750 (this batch's sibling in w2_collision_1.c
 * owns the transcription): carve a block off a fresh arena. */
extern void *FUN_00401750(uint32_t size);
/* FUN_00401628 @ 0x00401628: small-block copy used by realloc. */
extern void FUN_00401628(int32_t *dst, int32_t *src, uint32_t n);
/* FUN_004015f8 @ 0x004015f8: large-block copy used by realloc. */
extern void FUN_004015f8(int32_t *dst, int32_t *src, uint32_t n);

/* ---- runner globals (addresses per decompile) ---------------------- */
extern uint8_t DAT_0059004d;      /* 0x0059004d: multi-threaded flag    */
extern uint8_t DAT_005905c0[];    /* 0x005905c0: size-class map         */
extern uint8_t DAT_0058904c[];    /* 0x0058904c: size-class locks       */
extern uint8_t DAT_0058906c[];    /* 0x0058906c: overflow locks 1       */
extern uint8_t DAT_0058908c[];    /* 0x0058908c: overflow locks 2       */
extern uint8_t DAT_00590718;      /* 0x00590718: heap lock              */
extern uint32_t DAT_0059071c;     /* 0x0059071c: allocation top         */
extern uint32_t DAT_00590720;     /* 0x00590720: remaining arena        */
extern uint32_t DAT_00590724;     /* 0x00590724: bucket-bit word 0      */
extern uint32_t DAT_00590728[64]; /* 0x00590728: bucket-bit words       */
extern void *DAT_005907a8[];      /* 0x005907a8: free-list anchors      */
extern void **DAT_005907ac[];     /* 0x005907ac: free-list head slots   */
extern uint32_t DAT_005927a8;     /* 0x005927a8: large-block in flight  */
extern void **DAT_005927ac;       /* 0x005927ac: large-block anchor     */
extern void **DAT_005927b0;       /* 0x005927b0: large-block head       */

/* In-file mutuals: the free pass (00401c10) and the release pass
 * (004016e4) are declared here so realloc/malloc may call them. */
int32_t FUN_00401c10(int32_t *param_1);
void FUN_004016e4(void);
/* FUN_00401644 @ 0x00401644: allocator block-release pass. Declared
 * extern; its decompile is owned by another wave's file. */
extern void FUN_00401644(int32_t *block);

/* int32_t word -> pointer, as the decompile's int-typed fields. */
#define P(w)   ((void *)(uintptr_t)(w))
#define I32(w) (*(int32_t *)P(w))
#define U32(w) (*(uint32_t *)P(w))

/* LOCK/UNLOCK: the decompile's interlocked test-and-set on one byte. */
static void w2c2_lock(volatile uint8_t *b)
{
    for (;;) {
        uint8_t old = 1, newv = 1;
        __asm__ __volatile__("xchgb %1, %2"
                             : "=a"(old), "+m"(*(volatile uint8_t *)b)
                             : "0"(newv));
        if (old == 0) return;
    }
}
static void w2c2_unlock(volatile uint8_t *b) { *(uint8_t *)b = 0; }

/* The decompile's LOCK(); test-and-set; UNLOCK() block: one interlocked
 * attempt on byte *b. Returns the byte's pre-exchange value; the caller
 * wins the lock when it was 0. */
static uint8_t w2c2_trylock(volatile uint8_t *b)
{
    uint8_t old = 1, newv = 1;
    __asm__ __volatile__("xchgb %1, %2"
                         : "=a"(old), "+m"(*(volatile uint8_t *)b)
                         : "0"(newv));
    return old;
}


/* Spin until *lock is 0 and we set it, alternating Sleep(0)/Sleep(10),
 * but only when the multi-threaded flag is set. Mirrors the
 * decompile's repeated while(true){LOCK();...} blocks. */
static void w2c2_spin(volatile uint8_t *lock)
{
    if (DAT_0059004d == 0) return;
    for (;;) {
        w2c2_lock(lock);
        if (*lock == 0) { *lock = 1; return; }
        w2c2_unlock(lock);
        Sleep(0);
        w2c2_lock(lock);
        if (*lock == 0) { *lock = 1; return; }
        w2c2_unlock(lock);
        Sleep(10);
    }
}

/* ---- FUN_00401684 @ 0x00401684 (0x00401684-0x004016e3) --------------
 * List insert: push the freed block param_1 (size class param_2) onto
 * free-list slot uVar2's pair at DAT_005907a8/005907ac, then mark the
 * class's bit in DAT_00590728 and DAT_00590724 when the list was
 * empty. */
void FUN_00401684(uint32_t *param_1, uint32_t param_2)
{
    uint32_t uVar2;
    uint32_t *puVar1;

    uVar2 = (param_2 - 0xb30) >> 8;
    uVar2 = (uVar2 - 0x3ff & (uint32_t)-(int32_t)(uVar2 < 0x3ff)) + 0x3ff;
    puVar1 = (uint32_t *)DAT_005907ac[uVar2 * 2];
    param_1[0] = (uint32_t)(uintptr_t)&DAT_005907a8[uVar2 * 2];
    param_1[1] = (uint32_t)(uintptr_t)puVar1;
    *(uint32_t **)P(puVar1) = param_1;
    DAT_005907ac[uVar2 * 2] = (void **)param_1;
    if (puVar1 == (uint32_t *)P(&DAT_005907a8[uVar2 * 2])) {
        DAT_00590728[(uVar2 & 0x1fffffff) >> 5 & 0xff] =
            DAT_00590728[(uVar2 & 0x1fffffff) >> 5 & 0xff]
            | 1u << (uVar2 & 0x1f);
        DAT_00590724 = DAT_00590724
            | 1u << (((uVar2 * 8) >> 8) & 0x1f);
    }
    return;
}

/* ---- FUN_004039b4 @ 0x004039b4 (0x004039b4-0x00403a22) --------------
 * memcmp-like: compare param_3 bytes at param_1/param_2 four dwords at
 * a time, then the remaining <=3 bytes; return param_1 (non-NULL) on a
 * mismatch, NULL on equality. */
void *FUN_004039b4(int32_t *param_1, int32_t *param_2, uint32_t param_3)
{
    uint32_t uVar1;

    uVar1 = param_3 >> 2;
    do {
        if (uVar1 == 0) {
            param_3 = param_3 & 3;
            if (param_3 != 0 && *(int8_t *)P(param_1) == *(int8_t *)P(param_2)) {
                if (param_3 == 1) return (void *)0;
                if (*(int8_t *)((uint8_t *)param_1 + 1)
                    == *(int8_t *)((uint8_t *)param_2 + 1)) {
                    if (param_3 == 2) return (void *)0;
                    if (*(int8_t *)((uint8_t *)param_1 + 2)
                        == *(int8_t *)((uint8_t *)param_2 + 2))
                        return (void *)0;
                }
            }
            return param_1;
        }
        if (*param_1 != *param_2) return param_1;
        if (uVar1 == 1) {
            param_1 = param_1 + 1;
            param_2 = param_2 + 1;
            uVar1 = 0;
            param_3 = param_3 & 3;
            if (param_3 != 0 && *(int8_t *)P(param_1) == *(int8_t *)P(param_2)) {
                if (param_3 == 1) return (void *)0;
                if (*(int8_t *)((uint8_t *)param_1 + 1)
                    == *(int8_t *)((uint8_t *)param_2 + 1)) {
                    if (param_3 == 2) return (void *)0;
                    if (*(int8_t *)((uint8_t *)param_1 + 2)
                        == *(int8_t *)((uint8_t *)param_2 + 2))
                        return (void *)0;
                }
            }
            return param_1;
        }
        if (param_1[1] != param_2[1]) return param_1;
        param_1 = param_1 + 2;
        param_2 = param_2 + 2;
        uVar1 = uVar1 - 2;
    } while (true);
}

/* ---- FUN_004030a8 @ 0x004030a8 (0x004030a8-0x0040315d) --------------
 * The runner's block move (the decompiled version of memmove with a
 * longlong-sized fast path and byte/half/word slow paths for 1..8).
 * The decompile's ROUND((float10)...) wrapping is the compiler's
 * 8-byte load/store representation; the twin stores the bits as-is
 * through uint64_t, which is what the fast paths do. */
void FUN_004030a8(uint64_t *param_1, uint64_t *param_2, uint32_t param_3)
{
    uint64_t lVar1;
    uint64_t lVar2;
    uint64_t lVar3;
    uint8_t uVar4;
    uint16_t uVar5;
    uint32_t uVar6;
    bool bVar7;
    int32_t iVar8;
    int32_t iVar9;
    int32_t iVar10;
    uint64_t *plVar11;

    if (param_1 == param_2) return;
    if (param_3 <= 0x20) {
        iVar8 = (int32_t)param_3 - 8;
        if (iVar8 == 0 || (int32_t)param_3 < 8) {
            switch (param_3) {
            case 1:
                *(uint8_t *)P(param_2) = *(uint8_t *)P(param_1);
                return;
            case 2:
                *(uint16_t *)P(param_2) = *(uint16_t *)P(param_1);
                return;
            case 3:
                uVar4 = *(uint8_t *)P(((uint8_t *)param_1) + 2);
                *(uint16_t *)P(param_2) = *(uint16_t *)P(param_1);
                *(uint8_t *)P(((uint8_t *)param_2) + 2) = uVar4;
                return;
            case 4:
                *(uint32_t *)P(param_2) = *(uint32_t *)P(param_1);
                return;
            case 5:
                uVar4 = *(uint8_t *)P(((uint8_t *)param_1) + 4);
                *(uint32_t *)P(param_2) = *(uint32_t *)P(param_1);
                *(uint8_t *)P(((uint8_t *)param_2) + 4) = uVar4;
                return;
            case 6:
                uVar5 = *(uint16_t *)P(((uint8_t *)param_1) + 4);
                *(uint32_t *)P(param_2) = *(uint32_t *)P(param_1);
                *(uint16_t *)P(((uint8_t *)param_2) + 4) = uVar5;
                return;
            case 7:
                uVar6 = *(uint32_t *)P(((uint8_t *)param_1) + 3);
                *(uint32_t *)P(param_2) = *(uint32_t *)P(param_1);
                *(uint32_t *)P(((uint8_t *)param_2) + 3) = uVar6;
                return;
            case 8:
                *param_2 = *param_1;
                return;
            }
            return;
        }
        lVar1 = *((uint64_t *)(void *)((uint8_t *)param_1 + iVar8));
        lVar2 = *param_1;
        iVar8 = ((int32_t)iVar8 + (int32_t)(uintptr_t)param_2 & 0xfffffff8)
                - (int32_t)(uintptr_t)param_2;
        do {
            *((uint64_t *)(void *)((uint8_t *)param_2 + iVar8))
                = *((uint64_t *)(void *)((uint8_t *)param_1 + iVar8));
            iVar10 = iVar8 + -8;
            bVar7 = 7 < iVar8;
            iVar8 = iVar10;
        } while (iVar10 != 0 && bVar7);
        *param_2 = lVar2;
        *((uint64_t *)(void *)((uint8_t *)param_2 + iVar8)) = lVar1;
        return;
    }
    if ((param_2 < param_1)
        || (plVar11 = (uint64_t *)(uintptr_t)((int32_t)(uintptr_t)param_2 - (int32_t)param_3),
            param_2 = (uint64_t *)(uintptr_t)((int32_t)param_3 + (int32_t)(uintptr_t)plVar11),
            param_1 <= plVar11)) {
        lVar1 = *param_1;
        param_1 = (uint64_t *)(uintptr_t)
            (((int32_t)param_3 - 8) + (int32_t)(uintptr_t)param_1);
        plVar11 = (uint64_t *)(uintptr_t)
            ((int32_t)(uintptr_t)param_2 + ((int32_t)param_3 - 8));
        lVar2 = *param_1;
        iVar8 = (((uint32_t)(uintptr_t)param_2 & 0xfffffff8) + 8)
                - (int32_t)(uintptr_t)plVar11;
        do {
            *((uint64_t *)(void *)((uint8_t *)plVar11 + iVar8))
                = *((uint64_t *)(void *)((uint8_t *)param_1 + iVar8));
            bVar7 = iVar8 < -8;
            iVar8 = iVar8 + 8;
        } while (bVar7);
        *plVar11 = lVar2;
        *param_2 = lVar1;
        return;
    }
    iVar9 = (int32_t)param_3 - 8;
    lVar1 = *(uint64_t *)(void *)((uint8_t *)param_1 + iVar9);
    lVar2 = *param_1;
    iVar8 = (iVar9 + (int32_t)(uintptr_t)param_2 & 0xfffffff8)
            - (int32_t)(uintptr_t)param_2;
    do {
        *((uint64_t *)(void *)((uint8_t *)param_2 + iVar8))
            = *((uint64_t *)(void *)((uint8_t *)param_1 + iVar8));
        iVar10 = iVar8 + -8;
        bVar7 = 7 < iVar8;
        iVar8 = iVar10;
    } while (iVar10 != 0 && bVar7);
    *param_2 = lVar2;
    *((uint64_t *)(void *)((uint8_t *)param_2 + iVar9)) = lVar1;
    (void)lVar3;
}

/* ---- FUN_004018a8 @ 0x004018a8 (0x004018a8-0x00401c0f body; the
 * decompile's header spans 0x00401808) --------------------------------
 * The allocator's malloc. Small requests walk the per-class free
 * lists; the arena top (DAT_00590720/0059071c) satisfies mid-size
 * requests; everything >= 0x40a2d goes to VirtualAlloc. */
void *FUN_004018a8(uint32_t param_1)
{
    int32_t *piVar1;
    uint8_t *pcVar2;
    uint32_t *puVar3;
    uint8_t *pbVar4;
    uint8_t cVar5;
    uint16_t uVar6;
    uint32_t *puVar7;
    uint32_t *puVar9;
    uint32_t *puVar10;
    uint32_t uVar11;
    uint32_t uVar12;
    uint32_t bVar8;
    int32_t iVar13;
    uint32_t uVar14;
    uint32_t uVar15;
    uint8_t *pcVar16;
    uint32_t uVar17;
    uint32_t uVar18;

    if (0xa2c < param_1) {
        if (0x40a2c < param_1) {
            if (-1 < (int32_t)param_1) {
                uVar17 = param_1 + 0x10013 & 0xffff0000;
                puVar10 = VirtualAlloc((void *)0, uVar17, 0x101000, 4);
                if (puVar10 != (uint32_t *)0) {
                    puVar10[2] = param_1;
                    puVar10[3] = uVar17 | 4;
                    FUN_004017c8();
                    puVar7 = (uint32_t *)DAT_005927b0;
                    puVar10[0] = (uint32_t)(uintptr_t)&DAT_005927ac;
                    puVar9 = puVar10;
                    puVar10[1] = (uint32_t)(uintptr_t)DAT_005927b0;
                    DAT_005927b0 = (void **)puVar9;
                    puVar7[0] = (uint32_t)(uintptr_t)puVar10;
                    DAT_005927a8 = 0;
                    puVar10 = puVar10 + 4;
                }
                return puVar10;
            }
            return (uint32_t *)0;
        }
        uVar17 = param_1 + 0xd3 & 0xffffff00;
        uVar18 = uVar17 + 0x30;
        w2c2_spin(&DAT_00590718);
        uVar15 = uVar17 - 0xb00;
        uVar14 = uVar15 >> 0xd;
        uVar11 = (uint32_t)(0u - 1u) << ((uVar15 >> 8) & 0x1f)
                 & DAT_00590728[uVar14];
        if (uVar11 == 0) {
            uVar15 = (uint32_t)(0u - 2u) << (uVar14 & 0x1f) & DAT_00590724;
            if (uVar15 == 0) {
                if (DAT_00590720 < uVar18) {
                    puVar10 = FUN_00401750(uVar18);
                }
                else {
                    puVar10 = (uint32_t *)(uintptr_t)((int32_t)DAT_0059071c
                                                      - (int32_t)uVar18);
                    DAT_0059071c = (uint32_t)(uintptr_t)puVar10;
                    DAT_00590720 = DAT_00590720 - uVar18;
                    puVar10[-1] = uVar18 | 2;
                }
                DAT_00590718 = 0;
                return puVar10;
            }
            uVar14 = 0;
            if (uVar15 != 0) {
                for (; (uVar15 >> uVar14 & 1) == 0; uVar14 = uVar14 + 1) {}
            }
            uVar12 = 0;
            if (DAT_00590728[uVar14] != 0) {
                for (; (DAT_00590728[uVar14] >> uVar12 & 1) == 0;
                     uVar12 = uVar12 + 1) {}
            }
            uVar12 = uVar12 | uVar14 << 5;
        }
        else {
            uVar12 = 0;
            if (uVar11 != 0) {
                for (; (uVar11 >> uVar12 & 1) == 0; uVar12 = uVar12 + 1) {}
            }
            uVar12 = (uVar15 >> 8 & 0xffffffe0) | uVar12;
        }
        puVar10 = (uint32_t *)DAT_005907ac[uVar12 * 2];
        puVar7 = (uint32_t *)(uintptr_t)puVar10[1];
        DAT_005907ac[uVar12 * 2] = (void **)puVar7;
        *(uint32_t **)P(puVar7) = (uint32_t *)(uintptr_t)&DAT_005907a8[uVar12 * 2];
        if ((uint32_t *)(uintptr_t)&DAT_005907a8[uVar12 * 2] == puVar7) {
            bVar8 = uVar12 & 0x1f;
            puVar3 = &DAT_00590728[uVar14];
            *puVar3 = *puVar3
                & ((uint32_t)(0u - 2u) << bVar8
                   | 0xfffffffeu >> (0x20 - bVar8));
            if (*puVar3 == 0) {
                ((uint8_t *)&DAT_00590724)[(int32_t)uVar14 >> 3] =
                    ((uint8_t *)&DAT_00590724)[(int32_t)uVar14 >> 3]
                    & (uint8_t)~(1u << (uVar14 & 7));
            }
        }
        uVar15 = (puVar10[-1] & 0xfffffff0) - uVar18;
        if (uVar15 == 0) {
            pbVar4 = (uint8_t *)(uintptr_t)(((puVar10[-1] & 0xfffffff0) - 4)
                                            + (int32_t)(uintptr_t)puVar10);
            *pbVar4 = *pbVar4 & 0xf7;
        }
        else {
            *(uint32_t *)P((int32_t)(uintptr_t)puVar10 + (int32_t)uVar17 + 0x2c)
                = uVar15 + 3;
            *(uint32_t *)P((int32_t)(uintptr_t)puVar10 + (int32_t)(uVar15 - 8)
                           + (int32_t)uVar18) = uVar15;
            if (0xb2f < uVar15) {
                FUN_00401684((uint32_t *)(uintptr_t)
                             ((int32_t)(uintptr_t)puVar10 + (int32_t)uVar18 + 4),
                             uVar15 + 3);
            }
        }
        puVar10[-1] = uVar17 + 0x32;
        DAT_00590718 = 0;
        return puVar10;
    }
    /* Small request: size-class map, then the class's free list. */
    iVar13 = (uint32_t)(uint8_t)DAT_005905c0[(param_1 + 3) >> 3] * 8;
    pcVar2 = &DAT_0058904c[iVar13];
    pcVar16 = pcVar2;
    if (DAT_0059004d != 0) {
        for (;;) {
            cVar5 = w2c2_trylock(pcVar2);
            pcVar16 = pcVar2;
            if (cVar5 == 0) break;
            pcVar16 = &DAT_0058906c[iVar13];
            cVar5 = w2c2_trylock(pcVar16);
            if (cVar5 == 0) break;
            pcVar16 = &DAT_0058908c[iVar13];
            cVar5 = w2c2_trylock(pcVar16);
            if (cVar5 == 0) break;
            Sleep(0);
            cVar5 = w2c2_trylock(pcVar2);
            pcVar16 = pcVar2;
            if (cVar5 == 0) break;
            Sleep(10);
        }
    }
    pcVar2 = *(uint8_t **)P(*(uint32_t *)(uintptr_t)(pcVar16 + 4));
    puVar10 = *(uint32_t **)P(*(uint32_t *)(uintptr_t)(pcVar2 + 8));
    if (pcVar2 != pcVar16) {
        *(int32_t *)P((int32_t)(uintptr_t)pcVar2 + 0xc)
            = *(int32_t *)P((int32_t)(uintptr_t)pcVar2 + 0xc) + 1;
        uVar17 = puVar10[-1];
        *(uint32_t *)P((int32_t)(uintptr_t)pcVar2 + 8) = uVar17 & 0xfffffff8;
        puVar10[-1] = (uint32_t)(uintptr_t)pcVar2;
        if ((uVar17 & 0xfffffff8) == 0) {
            iVar13 = *(int32_t *)P((int32_t)(uintptr_t)pcVar2 + 4);
            *(uint8_t **)P(iVar13 + 0x14) = pcVar16;
            *(int32_t *)P((int32_t)(uintptr_t)pcVar16 + 4) = iVar13;
            *pcVar16 = 0;
            return puVar10;
        }
        *pcVar16 = 0;
        return puVar10;
    }
    iVar13 = *(int32_t *)P((int32_t)(uintptr_t)pcVar16 + 0x10);
    uVar6 = *(uint16_t *)P((int32_t)(uintptr_t)pcVar16 + 2);
    if ((uint32_t *)(uintptr_t)puVar10
        <= *(uint32_t **)P((int32_t)(uintptr_t)pcVar16 + 0xc)) {
        piVar1 = (int32_t *)P(iVar13 + 0xc);
        *piVar1 = *piVar1 + 1;
        *(uint32_t *)P((int32_t)(uintptr_t)pcVar16 + 8)
            = (uint32_t)uVar6 + (int32_t)(uintptr_t)puVar10;
        *pcVar16 = 0;
        puVar10[-1] = (uint32_t)iVar13;
        return puVar10;
    }
    w2c2_spin(&DAT_00590718);
    uVar17 = (int32_t)(uintptr_t)*(uint32_t *)(uintptr_t)(pcVar16 + 4)
             & DAT_00590724;
    if (uVar17 == 0) {
        if (DAT_00590720 < *(uint16_t *)P((int32_t)(uintptr_t)pcVar16 + 0x18)) {
            uVar17 = (uint32_t)*(uint16_t *)P((int32_t)(uintptr_t)pcVar16 + 0x1a);
            puVar10 = FUN_00401750(uVar17);
            if (puVar10 == (uint32_t *)0) {
                DAT_00590718 = 0;
                *pcVar16 = 0;
                return (uint32_t *)0;
            }
        }
        else {
            uVar17 = DAT_00590720;
            if ((uint32_t)*(uint16_t *)P((int32_t)(uintptr_t)pcVar16 + 0x1a)
                + 0xb30 <= DAT_00590720) {
                uVar17 = (uint32_t)*(uint16_t *)P((int32_t)(uintptr_t)pcVar16 + 0x1a);
            }
            puVar10 = (uint32_t *)(uintptr_t)((int32_t)DAT_0059071c
                                              - (int32_t)uVar17);
            DAT_00590720 = DAT_00590720 - uVar17;
            DAT_0059071c = (uint32_t)(uintptr_t)puVar10;
        }
    }
    else {
        uVar18 = 0;
        if (uVar17 != 0) {
            for (; (uVar17 >> uVar18 & 1) == 0; uVar18 = uVar18 + 1) {}
        }
        iVar13 = 0;
        if (DAT_00590728[uVar18] != 0) {
            for (; (DAT_00590728[uVar18] >> iVar13 & 1) == 0;
                 iVar13 = iVar13 + 1) {}
        }
        iVar13 = iVar13 + uVar18 * 0x20;
        puVar10 = (uint32_t *)DAT_005907ac[iVar13 * 2];
        puVar7 = (uint32_t *)(uintptr_t)puVar10[1];
        DAT_005907ac[iVar13 * 2] = (void **)puVar7;
        *(uint32_t **)P(puVar7)
            = (uint32_t *)(uintptr_t)&DAT_005907a8[iVar13 * 2];
        if ((uint32_t *)(uintptr_t)&DAT_005907a8[iVar13 * 2] == puVar7) {
            bVar8 = iVar13 & 0x1f;
            puVar3 = &DAT_00590728[uVar18];
            *puVar3 = *puVar3
                & ((uint32_t)(0u - 2u) << bVar8
                   | 0xfffffffeu >> (0x20 - bVar8));
            if (*puVar3 == 0) {
                ((uint8_t *)&DAT_00590724)[(int32_t)uVar18 >> 3] =
                    ((uint8_t *)&DAT_00590724)[(int32_t)uVar18 >> 3]
                    & (uint8_t)~(1u << (uVar18 & 7));
            }
        }
        uVar17 = puVar10[-1] & 0xfffffff0;
        if (uVar17 < 0x10a60) {
            pbVar4 = (uint8_t *)(uintptr_t)((uVar17 - 4) + (int32_t)(uintptr_t)puVar10);
            *pbVar4 = *pbVar4 & 0xf7;
        }
        else {
            uVar18 = (uint32_t)*(uint16_t *)P((int32_t)(uintptr_t)pcVar16 + 0x1a);
            iVar13 = (int32_t)uVar17 - (int32_t)uVar18;
            *(int32_t *)P((int32_t)(uintptr_t)puVar10 + (int32_t)(uVar18 - 4))
                = iVar13 + 3;
            *(int32_t *)P((int32_t)(uintptr_t)puVar10 + iVar13 - 8
                          + (int32_t)uVar18) = iVar13;
            FUN_00401684((uint32_t *)(uintptr_t)
                         ((int32_t)(uintptr_t)puVar10 + iVar13 - 4),
                         (uint32_t)iVar13 + 3);
            uVar17 = uVar18;
        }
    }
    puVar10[-1] = uVar17 + 6;
    DAT_00590718 = 0;
    *(uint32_t **)P(puVar10) = (uint32_t *)(uintptr_t)pcVar16;
    puVar10[2] = 0;
    puVar10[3] = 1;
    *(uint32_t **)P((int32_t)(uintptr_t)pcVar16 + 0x10) = puVar10;
    *(uint32_t *)P((int32_t)(uintptr_t)pcVar16 + 8)
        = (uint32_t)*(uint16_t *)P((int32_t)(uintptr_t)pcVar16 + 2)
          + (int32_t)(uintptr_t)(puVar10 + 8);
    *(uint32_t *)P((int32_t)(uintptr_t)pcVar16 + 0xc)
        = (int32_t)(uintptr_t)puVar10 + (uVar17 - *(uint16_t *)P((int32_t)(uintptr_t)pcVar16 + 2));
    *pcVar16 = 0;
    puVar10[7] = (uint32_t)(uintptr_t)puVar10;
    return puVar10 + 8;
}

/* ---- FUN_00401df0 @ 0x00401df0 (0x00401df0-0x00402178) --------------
 * The allocator's realloc. param_1 is the block's user pointer (the
 * decompile walks its header at -4/-8); param_2 is the new size. */
int32_t FUN_00401df0(int32_t param_1, int32_t *param_2)
{
    int32_t iVar1;
    int32_t iVar2;
    int32_t *piVar3;
    uint32_t uVar4;
    int32_t *piVar5;
    uint32_t uVar6;
    uint32_t uVar7;

    piVar3 = *(int32_t **)P(param_1 - 4);
    if (((uint32_t)(uintptr_t)piVar3 & 7) == 0) {
        iVar1 = *piVar3;
        piVar3 = (int32_t *)(uintptr_t)(*(uint16_t *)P(iVar1 + 2) - 4);
        if (piVar3 < param_2) {
            piVar3 = (int32_t *)(uintptr_t)
                (*(uint16_t *)P(iVar1 + 2) + 0x1c + (int32_t)(uintptr_t)piVar3);
            iVar2 = (int32_t)(intptr_t)FUN_004018a8(
                ((piVar3 < param_2) - 1 & (int32_t)(uintptr_t)piVar3
                 - (int32_t)(uintptr_t)param_2) + (int32_t)(uintptr_t)param_2);
            if (iVar2 != 0) {
                if ((int32_t *)0x40a2c < param_2) {
                    *(int32_t **)P(iVar2 - 8) = param_2;
                }
                ((void (*)(int32_t, int32_t *, uint32_t))
                     *(uintptr_t *)P(iVar1 + 0x1c))
                    (param_1, (int32_t *)(uintptr_t)iVar2,
                     *(uint16_t *)P(iVar1 + 2) - 4);
                FUN_00401c10((int32_t *)(uintptr_t)param_1);
            }
            return iVar2;
        }
        if (piVar3 <= (int32_t *)(uintptr_t)((int32_t)(uintptr_t)param_2 * 4 + 0x40)) {
            return param_1;
        }
        iVar1 = (int32_t)(intptr_t)FUN_004018a8((uint32_t)(uintptr_t)param_2);
        if (iVar1 != 0) {
            FUN_00401628((int32_t *)(uintptr_t)param_1,
                         (int32_t *)(uintptr_t)iVar1,
                         (uint32_t)(uintptr_t)param_2);
            FUN_00401c10((int32_t *)(uintptr_t)param_1);
        }
        return iVar1;
    }
    if (((uint32_t)(uintptr_t)piVar3 & 5) != 0) {
        if (((uint32_t)(uintptr_t)piVar3 & 3) != 0) {
            return 0;
        }
        piVar3 = piVar3 + -6;
        if (piVar3 < param_2) {
            piVar3 = (int32_t *)(uintptr_t)
                (((uint32_t)(uintptr_t)piVar3 >> 2) + (int32_t)(uintptr_t)piVar3);
            iVar1 = (int32_t)(intptr_t)FUN_004018a8(
                ((piVar3 < param_2) - 1 & (int32_t)(uintptr_t)piVar3
                 - (int32_t)(uintptr_t)param_2) + (int32_t)(uintptr_t)param_2);
            if (iVar1 != 0) {
                if ((int32_t *)0x40a2c < param_2) {
                    *(int32_t **)P(iVar1 - 8) = param_2;
                }
                FUN_004015f8((int32_t *)(uintptr_t)param_1,
                             (int32_t *)(uintptr_t)iVar1,
                             *(uint32_t *)P(param_1 - 8));
                FUN_00401c10((int32_t *)(uintptr_t)param_1);
            }
        }
        else {
            if ((int32_t *)(uintptr_t)((uint32_t)(uintptr_t)piVar3 >> 1) <= param_2) {
                *(int32_t **)P(param_1 - 8) = param_2;
                return param_1;
            }
            iVar2 = (int32_t)(intptr_t)FUN_004018a8((uint32_t)(uintptr_t)param_2);
            iVar1 = 0;
            if (iVar2 != 0) {
                if ((int32_t *)0x40a2c < param_2) {
                    *(int32_t **)P(iVar2 - 8) = param_2;
                }
                FUN_00401628((int32_t *)(uintptr_t)param_1,
                             (int32_t *)(uintptr_t)iVar2,
                             (uint32_t)(uintptr_t)param_2);
                FUN_00401c10((int32_t *)(uintptr_t)param_1);
                return iVar2;
            }
        }
        return iVar1;
    }
    uVar4 = (uint32_t)(uintptr_t)piVar3 & 0xfffffff0;
    iVar1 = uVar4 + param_1;
    piVar5 = (int32_t *)(uintptr_t)(uVar4 - 4);
    uVar6 = (uint32_t)(uintptr_t)piVar3 & 0xf;
    if (param_2 <= piVar5) {
        if (piVar5 <= (int32_t *)(uintptr_t)((int32_t)(uintptr_t)param_2 * 2)) {
            return param_1;
        }
        if (param_2 < (int32_t *)0xb2c) {
            if (param_2 < (int32_t *)0x2cc) {
                iVar1 = (int32_t)(intptr_t)FUN_004018a8((uint32_t)(uintptr_t)param_2);
                if (iVar1 != 0) {
                    FUN_00401628((int32_t *)(uintptr_t)param_1,
                                 (int32_t *)(uintptr_t)iVar1,
                                 (uint32_t)(uintptr_t)param_2);
                    FUN_00401c10((int32_t *)(uintptr_t)param_1);
                }
                return iVar1;
            }
            param_2 = (int32_t *)0xb2c;
            if (piVar5 < (int32_t *)0xb2d) {
                return param_1;
            }
        }
        uVar7 = ((int32_t)(uintptr_t)param_2 + 0xd3 & 0xffffff00) + 0x30;
        uVar4 = uVar4 - uVar7;
        w2c2_spin(&DAT_00590718);
        uVar6 = *(uint32_t *)P(param_1 - 4) & 0xf;
        *(uint32_t *)P(param_1 - 4) = uVar6 | uVar7;
        uVar6 = *(uint32_t *)P(iVar1 - 4);
        if ((uVar6 & 1) == 0) {
            *(uint32_t *)P(iVar1 - 4) = uVar6 | 8;
            iVar2 = iVar1;
        }
        else {
            uVar6 = uVar6 & 0xfffffff0;
            uVar4 = uVar4 + uVar6;
            iVar2 = iVar1 + uVar6;
            if (0xb2f < uVar6) {
                FUN_00401644((int32_t *)(uintptr_t)iVar1);
            }
        }
        *(uint32_t *)P(iVar2 - 8) = uVar4;
        *(uint32_t *)P(param_1 - 4 + uVar7) = uVar4 + 3;
        if (0xb2f < uVar4) {
            FUN_00401684((uint32_t *)(uintptr_t)(param_1 + uVar7), uVar4 + 3);
        }
        DAT_00590718 = 0;
        return param_1;
    }
    if ((*(uint32_t *)P(iVar1 - 4) & 1) != 0) {
        uVar4 = *(uint32_t *)P(iVar1 - 4) & 0xfffffff0;
        piVar3 = (int32_t *)(uintptr_t)((int32_t)(uintptr_t)piVar5 + (int32_t)uVar4);
        if (param_2 <= piVar3) {
            if (DAT_0059004d == 0) {
LAB_0040201d:
                if (0xb2f < uVar4) {
                    FUN_00401644((int32_t *)(uintptr_t)iVar1);
                }
                piVar5 = (int32_t *)(uintptr_t)
                    (((uint32_t)(uintptr_t)piVar5 >> 2)
                     + (int32_t)(uintptr_t)piVar5);
                uVar4 = (int32_t)(uintptr_t)param_2
                    + ((int32_t)(uintptr_t)piVar5 - (int32_t)(uintptr_t)param_2
                       & (piVar5 < param_2) - 1) + 0xd3 & 0xffffff00;
                piVar5 = (int32_t *)(uintptr_t)(uVar4 + 0x30);
                uVar7 = (int32_t)((int32_t)(uintptr_t)piVar3 + 1) - (int32_t)(uintptr_t)piVar5;
                if (piVar3 + 1 < piVar5 || uVar7 == 0) {
                    *(uint32_t *)P(param_1 + (int32_t)(uintptr_t)piVar3)
                        = *(uint32_t *)P(param_1 + (int32_t)(uintptr_t)piVar3)
                          & 0xfffffff7;
                    piVar5 = piVar3 + 1;
                }
                else {
                    *(uint32_t *)P(param_1 - 4 + (int32_t)(uintptr_t)piVar3) = uVar7;
                    *(uint32_t *)P(uVar4 + 0x2c + param_1) = uVar7 + 3;
                    if (0xb2f < uVar7) {
                        FUN_00401684((uint32_t *)(uintptr_t)
                                     ((int32_t *)(uintptr_t)piVar5 + param_1),
                                     (uint32_t)uVar7 + 3);
                    }
                }
                *(uint32_t *)P(param_1 - 4) = (uint32_t)(uintptr_t)piVar5 | uVar6;
                DAT_00590718 = 0;
                return param_1;
            }
            for (;;) {
                w2c2_spin(&DAT_00590718);
                uVar6 = *(uint32_t *)P(param_1 - 4) & 0xf;
                if ((*(uint32_t *)P(iVar1 - 4) & 1) != 0) {
                    uVar4 = *(uint32_t *)P(iVar1 - 4) & 0xfffffff0;
                    piVar3 = (int32_t *)(uintptr_t)
                        ((int32_t)(uintptr_t)piVar5 + (int32_t)uVar4);
                    if (param_2 <= piVar3) goto LAB_0040201d;
                }
                DAT_00590718 = 0;
                break;
            }
        }
    }
    piVar3 = (int32_t *)(uintptr_t)
        (((uint32_t)(uintptr_t)piVar5 >> 2) + (int32_t)(uintptr_t)piVar5);
    iVar1 = (int32_t)(intptr_t)FUN_004018a8(
        ((piVar3 < param_2) - 1 & (int32_t)(uintptr_t)piVar3
         - (int32_t)(uintptr_t)param_2) + (int32_t)(uintptr_t)param_2);
    if (iVar1 == 0) {
        return 0;
    }
    if ((int32_t *)0x40a2c < (int32_t *)(uintptr_t)
        (((int32_t)(uintptr_t)piVar3 - (int32_t)(uintptr_t)param_2
          & (piVar3 < param_2) - 1) + (int32_t)(uintptr_t)param_2)) {
        *(int32_t **)P(iVar1 - 8) = param_2;
    }
    FUN_004015f8((int32_t *)(uintptr_t)param_1, (int32_t *)(uintptr_t)iVar1,
                 (uint32_t)(uintptr_t)piVar5);
    FUN_00401c10((int32_t *)(uintptr_t)param_1);
    return iVar1;
}

/* ---- FUN_00401c10 @ 0x00401c10 (0x0040186c-0x00401def body; the
 * decompile labels it from the entry) ---------------------------------
 * The allocator's free. param_1 is the block's user pointer. */
int32_t FUN_00401c10(int32_t *param_1)
{
    int8_t cVar1;
    uint8_t *pcVar2;
    int32_t iVar3;
    int32_t *piVar4;
    int32_t iVar5;
    BOOL BVar6;
    uint32_t uVar7;
    uint32_t *puVar8;
    uint32_t uVar9;

    puVar8 = (uint32_t *)(uintptr_t)*(uint32_t *)P(param_1 - 1);
    if (((uint32_t)(uintptr_t)puVar8 & 7) != 0) {
        if (((uint32_t)(uintptr_t)puVar8 & 5) != 0) {
            if (((uint32_t)(uintptr_t)puVar8 & 3) == 0) {
                FUN_004017c8();
                iVar5 = *(int32_t *)P(param_1 - 4);
                piVar4 = *(int32_t **)P(param_1 - 3);
                BVar6 = VirtualFree(P(param_1 - 4), 0, 0x8000);
                if (BVar6 == 0) {
                    iVar5 = -1;
                }
                else {
                    *piVar4 = iVar5;
                    *(int32_t **)P(iVar5 + 4) = piVar4;
                    iVar5 = 0;
                }
                DAT_005927a8 = 0;
                return iVar5;
            }
            return -1;
        }
        goto LAB_00401cf9;
    }
    pcVar2 = (uint8_t *)(uintptr_t)*(uint32_t *)P(puVar8);
    if (DAT_0059004d != 0) {
        for (;;) {
            cVar1 = (int8_t)w2c2_trylock(pcVar2);
            if (cVar1 == 0) break;
            Sleep(0);
            cVar1 = (int8_t)w2c2_trylock(pcVar2);
            if (cVar1 == 0) break;
            Sleep(10);
        }
    }
    piVar4 = (int32_t *)(uintptr_t)(puVar8 + 3);
    *piVar4 = *piVar4 + -1;
    iVar5 = (int32_t)puVar8[2];
    if (*piVar4 != 0) {
        puVar8[2] = (uint32_t)(uintptr_t)param_1;
        *(uint32_t *)P(param_1 - 1) = iVar5 + 1;
        if (iVar5 == 0) {
            iVar5 = *(int32_t *)P((int32_t)(uintptr_t)pcVar2 + 4);
            puVar8[5] = (uint32_t)(uintptr_t)pcVar2;
            puVar8[1] = (uint32_t)iVar5;
            *(uint32_t **)P(iVar5 + 0x14) = puVar8;
            *(uint32_t **)P((int32_t)(uintptr_t)pcVar2 + 4) = puVar8;
            *pcVar2 = 0;
            return 0;
        }
        *pcVar2 = 0;
        return 0;
    }
    if (iVar5 == 0) {
LAB_00401c77:
        *(uint8_t *)P((int32_t)(uintptr_t)pcVar2 + 0xc) = 0;
        *(uint8_t *)P((int32_t)(uintptr_t)pcVar2 + 0xd) = 0;
        *(uint8_t *)P((int32_t)(uintptr_t)pcVar2 + 0xe) = 0;
        *(uint8_t *)P((int32_t)(uintptr_t)pcVar2 + 0xf) = 0;
    }
    else {
        iVar5 = (int32_t)puVar8[5];
        iVar3 = (int32_t)puVar8[1];
        *(int32_t *)P(iVar5 + 4) = iVar3;
        *(int32_t *)P(iVar3 + 0x14) = iVar5;
        if (*(uint32_t **)P((int32_t)(uintptr_t)pcVar2 + 0x10) == puVar8)
            goto LAB_00401c77;
    }
    *pcVar2 = 0;
    param_1 = (int32_t *)(uintptr_t)puVar8;
    puVar8 = (uint32_t *)(uintptr_t)*(uint32_t *)P((int32_t *)(uintptr_t)puVar8 - 1);
LAB_00401cf9:
    uVar9 = (uint32_t)(uintptr_t)puVar8 & 0xfffffff0;
    w2c2_spin(&DAT_00590718);
    uVar7 = *(uint32_t *)P((uVar9 - 4) + (int32_t)(uintptr_t)param_1);
    if ((uVar7 & 1) == 0) {
        *(uint32_t *)P((uVar9 - 4) + (int32_t)(uintptr_t)param_1) = uVar7 | 8;
    }
    else {
        iVar5 = uVar9 + (int32_t)(uintptr_t)param_1;
        uVar7 = uVar7 & 0xfffffff0;
        uVar9 = uVar9 + uVar7;
        if (0xb2f < uVar7) {
            FUN_00401644((int32_t *)(uintptr_t)iVar5);
        }
    }
    if ((*(uint8_t *)P(param_1 - 1) & 8) != 0) {
        uVar7 = *(uint32_t *)P(param_1 - 2);
        param_1 = (int32_t *)(uintptr_t)
            ((int32_t)(uintptr_t)param_1 - (int32_t)uVar7);
        uVar9 = uVar9 + uVar7;
        if (0xb2f < uVar7) {
            FUN_00401644((int32_t *)(uintptr_t)param_1);
        }
    }
    if (uVar9 == 0x13ffe0) {
        if (DAT_00590720 != 0x13ffe0) {
            FUN_004016e4();
            *(uint32_t *)P(param_1 + 0x4fff7) = 2;
            DAT_00590720 = 0x13ffe0;
            DAT_0059071c = (uint32_t)(uintptr_t)(param_1 + 0x4fff8);
            DAT_00590718 = 0;
            return 0;
        }
        iVar5 = *(int32_t *)P(param_1 - 4);
        piVar4 = *(int32_t **)P(param_1 - 3);
        *(int32_t **)P(iVar5 + 4) = piVar4;
        *piVar4 = iVar5;
        DAT_00590718 = 0;
        BVar6 = VirtualFree(P(param_1 - 4), 0, 0x8000);
        return -(int32_t)(BVar6 == 0);
    }
    *(uint32_t *)P(param_1 - 1) = uVar9 + 3;
    *(uint32_t *)P((uVar9 - 8) + (int32_t)(uintptr_t)param_1) = uVar9;
    FUN_00401684((uint32_t *)(uintptr_t)param_1, uVar9);
    DAT_00590718 = 0;
    return 0;
}
