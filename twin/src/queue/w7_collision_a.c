/* w7_collision_a.c — wave 7's collision batch A (twin model).
 *
 * Twelve functions transcribed from decompile/out/decompiled/, each
 * cited to its address and body extent. Handles and list words arrive
 * as int32_t/undefined4 words in the decompile; they are handled as
 * int32_t/uint32_t with explicit casts at every dereference site,
 * matching the w2_collision / w7_collision_b conventions. Ghidra's
 * float10 renders as the double the x87 load carries; the
 * ROUND((float10)(longlong)) wraps in FUN_004030a8 are the compiler's
 * 8-byte load/store representation and move the bits as-is. FS-relative
 * try frames are rendered as locals plus a pointer-to-local
 * in_FS_OFFSET (the w3 engine-wave convention).
 *
 * Batch membership (address, body, bytes):
 *   FUN_004ae4dc  (0x004ae4dc-0x004ae9f7, 1308 B)  room init from stream
 *   FUN_004018a8  (0x004018a8-0x00401c0f,  947 B)  allocator malloc
 *   FUN_00401df0  (0x00401df0-0x00402178,  889 B)  allocator realloc
 *   FUN_00401c10  (0x0040186c-0x00401def,  523 B)  allocator free
 *   FUN_0040360c  (0x0040360c-0x004037b6,  427 B)  file/std-handle open
 *   FUN_004adab4  (0x004adab4-0x004adc47,  404 B)  room record defaults
 *   FUN_004af508  (0x004af508-0x004af600,  249 B)  +0x8c record sort
 *   FUN_004ad930  (0x004ad930-0x004ad9fe,  207 B)  +0x80 bucket file
 *   FUN_004ad898  (0x004ad898-0x004ad92d,  150 B)  +0x80/+0x84 lists
 *   FUN_004ad780  (0x004ad780-0x004ad812,  147 B)  +0x78 bucket file
 *   FUN_004030a8  (0x004030a8-0x0040315d,  144 B)  block move
 *   FUN_004aef24  (0x004aef24-0x004aefaf,  140 B)  +0x6c instance sort
 *
 * Callees outside this batch are declared extern with the decompile's
 * signature and a source-address comment.
 */
#include <stdbool.h>
#include <stdint.h>
#include <string.h>

#ifndef W7_A_P
#define P(w)   ((void *)(uintptr_t)(w))
#define I32(w) (*(int32_t *)P(w))
#define U32(w) (*(uint32_t *)P(w))
#endif

#ifndef _WIN32
/* Non-Windows twin hosts: the Win32 surface FUN_0040360c calls is
 * declared with the decompile's shapes; definitions live with the
 * host seam (win32_seam.c). */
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

/* In-file mutuals: declared here so the earlier batch members may call
 * the later ones exactly as the decompile's intra-section calls do. */
void FUN_004adab4(int32_t param_1);
void FUN_004ad898(int32_t param_1);
int32_t FUN_00401c10(int32_t *param_1);

/* ---- externs (callees outside this batch) -------------------------- */

/* FUN_004812f0 @ 0x004812f0: read u32 from the stream. */
extern uint32_t FUN_004812f0(void *stream);
/* FUN_004813b8 @ 0x004813b8: read u32, truthy = bool. */
extern uint8_t FUN_004813b8(void *stream);
/* FUN_00481304 @ 0x00481304: read an 8-byte double (x87 ST0). */
extern double FUN_00481304(void *stream);
/* FUN_0048132c @ 0x0048132c: read the length-prefixed name/value. */
extern void FUN_0048132c(void *stream, void *dest);
/* FUN_00405988 @ 0x00405988 (defined in strings.c): string set
 * *dest = src with refcounting. */
extern void FUN_00405988(int32_t *dest, int32_t src);
/* FUN_004ab45c @ 0x004ab45c (0x004ab45c-0x004ab66c): construct a
 * runtime object of the vmt at param_1; (vmt, flag, id, p4..p8). */
extern int32_t FUN_004ab45c(int32_t vmt, int8_t flag, int32_t id,
                            int32_t p4, int32_t p5, int32_t p6,
                            int32_t p7, int32_t p8);
/* FUN_004abc98 @ 0x004abc98: load one object's state from the stream. */
extern void FUN_004abc98(int32_t obj, void *stream);

/* FUN_004afcbc @ 0x004afcbc: return the current bucket-id bound. */
extern int32_t FUN_004afcbc(void);
/* FUN_004afcc4 @ 0x004afcc4: bucket-validity flag for one id. */
extern int8_t FUN_004afcc4(int32_t id);
/* FUN_004afdb0 @ 0x004afdb0: bucket-list walk; the caller reads the
 * next id from the returned pointer's +0x14 dword. */
extern int32_t *FUN_004afdb0(int32_t id);
/* FUN_00406d64 @ 0x00406d64 (defined in lists.c): read a list's
 * element capacity. */
extern int32_t FUN_00406d64(void *list);
/* FUN_00406f20 @ 0x00406f20 (defined in lists.c): GML list resize
 * (list slot, filler, flag, n). */
extern void FUN_00406f20(void *list, void *filler, int32_t flag,
                         int32_t n);
/* FUN_00406f2c @ 0x00406f2c: free every element of the list, leaving
 * it empty (the two-argument list-clear entry). */
extern void FUN_00406f2c(void *list, void *filler);
/* FUN_00404a30 @ 0x00404a30: destroy the stream/object. */
extern void FUN_00404a30(void *stream);

/* Sibling-owned batch bodies (w2_collision_1.c / w7_collision_b.c). */
extern void FUN_004ad67c(int32_t param_1);   /* 0x004ad67c */
extern void FUN_004ad814(int32_t param_1);   /* 0x004ad814 */
extern void FUN_004ad6f4(int32_t param_1);   /* 0x004ad6f4 */

/* Allocator siblings (w2_collision_1.c / w2_collision_2.c own the
 * bodies of FUN_00401750/FUN_00401628/FUN_004015f8/FUN_00401684/
 * FUN_004016e4/FUN_00401644/FUN_004017c8). */
extern void FUN_004017c8(void);                       /* 0x004017c8 */
extern void *FUN_00401750(uint32_t size);             /* 0x00401750 */
extern void FUN_00401628(int32_t *dst, int32_t *src, uint32_t n); /* 0x00401628 */
extern void FUN_004015f8(int32_t *dst, int32_t *src, uint32_t n); /* 0x004015f8 */
extern void FUN_00401684(uint32_t *block, uint32_t size_class);   /* 0x00401684 */
extern void FUN_004016e4(void);                       /* 0x004016e4 */
extern void FUN_00401644(int32_t *block);             /* 0x00401644 */

/* Frame helpers. FUN_00405934/FUN_00405958 are declared unprototyped:
 * the decompile calls FUN_00405934 both with the frame triple
 * (FUN_004ae4dc's epilogue) and with the single object argument
 * (FUN_004adab4's field-init sites). */
extern void FUN_00405934();
extern void FUN_00405958();
extern void thunk_FUN_004051c4(void);   /* 0x004051c4: cleanup thunk */
extern void orphan_004ae9ff(void);      /* 0x004ae9ff: frame orphan  */

/* FUN_0040360c's method-slot anchors: addresses stored, not called. */
extern void orphan_00403560(void);      /* 0x00403560 */
extern void orphan_004035a0(void);      /* 0x004035a0 */
extern void orphan_0040359c(void);      /* 0x0040359c */
extern void FUN_004035ec(void);         /* 0x004035ec */

/* ---- runner globals (addresses per decompile) ---------------------- */
extern void *PTR_DAT_004ad3b4;   /* 0x004ad3b4: +0x6c list filler      */
extern void *PTR_DAT_004ad3d8;   /* 0x004ad3d8: +0x74 list filler      */
extern void *PTR_DAT_004ad3fc;   /* 0x004ad3fc: +0x78 bucket filler    */
extern void *PTR_DAT_004ad420;   /* 0x004ad420: +0x78 list filler      */
extern void *PTR_DAT_004ad444;   /* 0x004ad444: +0x7c list filler      */
extern void *PTR_DAT_004ad468;   /* 0x004ad468: grow filler            */
extern void *PTR_DAT_004ad48c;   /* 0x004ad48c: +0x80 list filler      */
extern void *PTR_DAT_004ad4b0;   /* 0x004ad4b0: +0x84 list filler      */
extern void *PTR_DAT_004ad4d4;   /* 0x004ad4d4: +0x8c list filler      */
extern void *PTR_vmt_CInstance_004aa8c4; /* 0x004aa8c4: CInstance vmt  */

extern uint8_t DAT_0059004d;      /* 0x0059004d: multi-threaded flag    */
extern uint8_t DAT_005905c0[];    /* 0x005905c0: size-class map         */
extern uint8_t DAT_0058904c[];    /* 0x0058904c: size-class locks       */
extern uint8_t DAT_0058906c[];    /* 0x0058906c: overflow locks 1       */
extern uint8_t DAT_0058908c[];    /* 0x0058908c: overflow locks 2       */
extern uint8_t DAT_00590718;      /* 0x00590718: heap lock              */
extern uint32_t DAT_0059071c;     /* 0x0059071c: allocation top         */
extern uint32_t DAT_00590720;     /* 0x00590720: remaining arena        */
extern uint32_t DAT_00590724;     /* 0x00590724: coarse-class bitmap    */
extern uint32_t DAT_00590728[64]; /* 0x00590728: fine-class bitmap words*/
extern void *DAT_005907a8[64];    /* 0x005907a8: free-list anchors      */
extern void **DAT_005907ac[64];   /* 0x005907ac: free-list head slots   */
extern uint32_t DAT_005927a8;     /* 0x005927a8: large-block in flight  */
extern void **DAT_005927ac;       /* 0x005927ac: large-block anchor     */
extern void **DAT_005927b0;       /* 0x005927b0: large-block head       */
extern void *DAT_005903e8;        /* 0x005903e8: the std-console anchor */

/* LOCK/UNLOCK: the decompile's interlocked test-and-set on one byte,
 * rendered as a compare-exchange pair (w2_collision_2.c's rendering). */
static uint8_t w7a_trylock(volatile uint8_t *b)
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
static void w7a_lock_byte(volatile uint8_t *b);

static void w7a_spin(volatile uint8_t *lock)
{
    if (DAT_0059004d == 0) return;
    for (;;) {
        w7a_lock_byte(lock);
        if (*lock == 0) { *lock = 1; return; }
        *lock = 0;
        Sleep(0);
        w7a_lock_byte(lock);
        if (*lock == 0) { *lock = 1; return; }
        *lock = 0;
        Sleep(10);
    }
}

static void w7a_lock_byte(volatile uint8_t *b)
{
    for (;;) {
        if (w7a_trylock(b) == 0) return;
    }
}

/* =====================================================================
 * FUN_004ae4dc @ 0x004ae4dc (0x004ae4dc-0x004ae9f7, 1308 B)
 * Init room param_1 from stream param_2: FUN_004adab4 lays the record
 * defaults, then the 0x21c magic gate reads the name string, the
 * +0x8/+0xc/+0x10/+0x18 scalars, the two bools, and the +0x64 name;
 * then the +0x20 record table (two records per entry, the second at
 * +0x24 of the table), the +0x40 flag, the +0x44 record table, the
 * +0x6c/+0x74 instance lists (each slot constructed through
 * FUN_004ab45c and loaded through FUN_004abc98) and the +0x8c
 * 0x60-byte record table; finally FUN_004ad67c/FUN_004ad814 refile
 * the buckets. The FS try frame's cleanup thunk is
 * thunk_FUN_004051c4; orphan_004ae9ff is the frame-chain orphan and
 * 0x004ae9f7 the captured return address.
 * ===================================================================== */
void FUN_004ae4dc(int32_t param_1, void *param_2)
{
    void *pcVar1;
    uint32_t uVar8;
    uint8_t uVar6;
    int32_t iVar7;
    int32_t iVar9;
    int32_t local_14;
    int32_t local_10;
    int32_t local_c;
    int32_t local_18;
    int32_t local_1c;
    uint8_t local_5;
    int32_t fs_parent = 0;
    void **in_FS_OFFSET = (void **)&fs_parent;
    uint32_t uStack_34;
    void *pcStack_30;
    void *pcStack_2c;

    pcStack_2c = (void *)&pcVar1;      /* decompile: &stack0xfffffffc */
    local_1c = 0;
    local_18 = 0;
    pcStack_30 = (void *)thunk_FUN_004051c4;
    uStack_34 = (uint32_t)(uintptr_t)*in_FS_OFFSET;
    *in_FS_OFFSET = (void *)&uStack_34;
    local_5 = 0;
    FUN_004adab4(param_1);
    iVar7 = (int32_t)FUN_004812f0(param_2);
    if (iVar7 == 0x21c) {
        FUN_0048132c(param_2, &local_18);
        FUN_00405988((int32_t *)P(param_1 + 4), local_18);
        uVar8 = FUN_004812f0(param_2);
        I32(param_1 + 0xc) = (int32_t)uVar8;
        uVar8 = FUN_004812f0(param_2);
        I32(param_1 + 0x10) = (int32_t)uVar8;
        uVar8 = FUN_004812f0(param_2);
        I32(param_1 + 8) = (int32_t)uVar8;
        uVar6 = FUN_004813b8(param_2);
        *(uint8_t *)P(param_1 + 0x14) = uVar6;
        uVar8 = FUN_004812f0(param_2);
        I32(param_1 + 0x18) = (int32_t)uVar8;
        uVar6 = FUN_004813b8(param_2);
        *(uint8_t *)P(param_1 + 0x1c) = uVar6;
        FUN_0048132c(param_2, &local_1c);
        FUN_00405988((int32_t *)P(param_1 + 100), local_1c);
        iVar7 = (int32_t)FUN_004812f0(param_2);
        if (-1 < iVar7 - 1) {
            iVar9 = 0;
            local_c = iVar7;
            do {
                local_10 = I32(param_1 + 0x20 + iVar9 * 4);
                uVar6 = FUN_004813b8(param_2);
                *(uint8_t *)P(local_10 + 4) = uVar6;
                uVar6 = FUN_004813b8(param_2);
                *(uint8_t *)P(local_10 + 5) = uVar6;
                uVar8 = FUN_004812f0(param_2);
                I32(local_10 + 8) = (int32_t)uVar8;
                *(double *)P(local_10 + 0x10) = FUN_00481304(param_2);
                *(double *)P(local_10 + 0x18) = FUN_00481304(param_2);
                uVar6 = FUN_004813b8(param_2);
                *(uint8_t *)P(local_10 + 0x20) = uVar6;
                uVar6 = FUN_004813b8(param_2);
                *(uint8_t *)P(local_10 + 0x21) = uVar6;
                *(double *)P(local_10 + 0x38) = FUN_00481304(param_2);
                *(double *)P(local_10 + 0x40) = FUN_00481304(param_2);
                *(double *)P(local_10 + 0x28) = FUN_00481304(param_2);
                *(double *)P(local_10 + 0x30) = FUN_00481304(param_2);
                uVar8 = FUN_004812f0(param_2);
                I32(local_10 + 0x48) = (int32_t)uVar8;
                *(double *)P(local_10 + 0x50) = FUN_00481304(param_2);
                iVar9 = iVar9 + 1;
                local_c = local_c + -1;
            } while (local_c != 0);
        }
        uVar6 = FUN_004813b8(param_2);
        *(uint8_t *)P(param_1 + 0x40) = uVar6;
        iVar7 = (int32_t)FUN_004812f0(param_2);
        if (-1 < iVar7 - 1) {
            iVar9 = 0;
            local_c = iVar7;
            do {
                local_14 = I32(param_1 + 0x44 + iVar9 * 4);
                uVar6 = FUN_004813b8(param_2);
                *(uint8_t *)P(local_14 + 4) = uVar6;
                uVar8 = FUN_004812f0(param_2);
                I32(local_14 + 8) = (int32_t)uVar8;
                uVar8 = FUN_004812f0(param_2);
                I32(local_14 + 0xc) = (int32_t)uVar8;
                uVar8 = FUN_004812f0(param_2);
                I32(local_14 + 0x10) = (int32_t)uVar8;
                uVar8 = FUN_004812f0(param_2);
                I32(local_14 + 0x14) = (int32_t)uVar8;
                uVar8 = FUN_004812f0(param_2);
                I32(local_14 + 0x18) = (int32_t)uVar8;
                uVar8 = FUN_004812f0(param_2);
                I32(local_14 + 0x1c) = (int32_t)uVar8;
                uVar8 = FUN_004812f0(param_2);
                I32(local_14 + 0x20) = (int32_t)uVar8;
                uVar8 = FUN_004812f0(param_2);
                I32(local_14 + 0x24) = (int32_t)uVar8;
                *(double *)P(local_14 + 0x28) = FUN_00481304(param_2);
                uVar8 = FUN_004812f0(param_2);
                I32(local_14 + 0x30) = (int32_t)uVar8;
                uVar8 = FUN_004812f0(param_2);
                I32(local_14 + 0x34) = (int32_t)uVar8;
                uVar8 = FUN_004812f0(param_2);
                I32(local_14 + 0x38) = (int32_t)uVar8;
                uVar8 = FUN_004812f0(param_2);
                I32(local_14 + 0x3c) = (int32_t)uVar8;
                uVar8 = FUN_004812f0(param_2);
                I32(local_14 + 0x40) = (int32_t)uVar8;
                iVar9 = iVar9 + 1;
                local_c = local_c + -1;
            } while (local_c != 0);
        }
        uVar8 = FUN_004812f0(param_2);
        I32(param_1 + 0x68) = (int32_t)uVar8;
        FUN_00406f20(P(param_1 + 0x6c), PTR_DAT_004ad3b4, 1, (int32_t)uVar8);
        if (-1 < I32(param_1 + 0x68) - 1) {
            iVar7 = 0;
            local_c = I32(param_1 + 0x68);
            do {
                uVar8 = (uint32_t)FUN_004ab45c(
                    (int32_t)(uintptr_t)PTR_vmt_CInstance_004aa8c4,
                    1, 0, 0, 0, 0, 0, 0);
                I32(I32(param_1 + 0x6c) + iVar7 * 4) = (int32_t)uVar8;
                FUN_004abc98((int32_t)uVar8, param_2);
                iVar7 = iVar7 + 1;
                local_c = local_c + -1;
            } while (local_c != 0);
        }
        uVar8 = FUN_004812f0(param_2);
        I32(param_1 + 0x70) = (int32_t)uVar8;
        FUN_00406f20(P(param_1 + 0x74), PTR_DAT_004ad3d8, 1, (int32_t)uVar8);
        if (-1 < I32(param_1 + 0x70) - 1) {
            iVar7 = 0;
            local_c = I32(param_1 + 0x70);
            do {
                uVar8 = (uint32_t)FUN_004ab45c(
                    (int32_t)(uintptr_t)PTR_vmt_CInstance_004aa8c4,
                    1, 0, 0, 0, 0, 0, 0);
                I32(I32(param_1 + 0x74) + iVar7 * 4) = (int32_t)uVar8;
                FUN_004abc98((int32_t)uVar8, param_2);
                iVar7 = iVar7 + 1;
                local_c = local_c + -1;
            } while (local_c != 0);
        }
        uVar8 = FUN_004812f0(param_2);
        I32(param_1 + 0x88) = (int32_t)uVar8;
        FUN_00406f20(P(param_1 + 0x8c), PTR_DAT_004ad4d4, 1, (int32_t)uVar8);
        if (-1 < I32(param_1 + 0x88) - 1) {
            iVar7 = 0;
            local_c = I32(param_1 + 0x88);
            do {
                local_10 = I32(I32(param_1 + 0x8c) + iVar7 * 4);
                *(double *)P(local_10 + 0x00) = FUN_00481304(param_2);
                *(double *)P(local_10 + 0x08) = FUN_00481304(param_2);
                uVar8 = FUN_004812f0(param_2);
                I32(local_10 + 0x10) = (int32_t)uVar8;
                uVar8 = FUN_004812f0(param_2);
                I32(local_10 + 0x14) = (int32_t)uVar8;
                uVar8 = FUN_004812f0(param_2);
                I32(local_10 + 0x18) = (int32_t)uVar8;
                uVar8 = FUN_004812f0(param_2);
                I32(local_10 + 0x1c) = (int32_t)uVar8;
                uVar8 = FUN_004812f0(param_2);
                I32(local_10 + 0x20) = (int32_t)uVar8;
                *(double *)P(local_10 + 0x28) = FUN_00481304(param_2);
                uVar8 = FUN_004812f0(param_2);
                I32(local_10 + 0x30) = (int32_t)uVar8;
                *(double *)P(local_10 + 0x38) = FUN_00481304(param_2);
                *(double *)P(local_10 + 0x40) = FUN_00481304(param_2);
                uVar8 = FUN_004812f0(param_2);
                I32(local_10 + 0x48) = (int32_t)uVar8;
                *(double *)P(local_10 + 0x50) = FUN_00481304(param_2);
                uVar6 = FUN_004813b8(param_2);
                *(uint8_t *)P(local_10 + 0x58) = uVar6;
                iVar7 = iVar7 + 1;
                local_c = local_c + -1;
            } while (local_c != 0);
        }
        FUN_004ad67c(param_1);
        FUN_004ad814(param_1);
        local_5 = 1;
    }
    pcVar1 = pcStack_2c;
    *in_FS_OFFSET = (void *)(uintptr_t)uStack_34;
    pcStack_2c = (void *)orphan_004ae9ff;
    pcStack_30 = (void *)(uintptr_t)0x004ae9f7;
    FUN_00405958(&local_1c, 2, pcVar1);
    (void)local_5;
    return;
}

/* =====================================================================
 * FUN_004018a8 @ 0x004018a8 (0x004018a8-0x00401c0f body; the
 * decompile's header spans 0x00401808) — the allocator's malloc.
 * Requests >= 0x40a2d go to VirtualAlloc rounds and the large-block
 * anchor chain (DAT_005927ac/005927b0); requests above 0xa2c round up
 * to a 0x100 class and carve off the arena top (DAT_0059071c/00590720)
 * or pop a free list through the DAT_00590728/00590724 bitmaps and the
 * DAT_005907a8/005907ac anchor table; small requests walk the
 * DAT_005905c0 size-class map under the class's three-lock cascade.
 * ===================================================================== */
/* FUN_004018a8: transcribed in w2_collision_2.c (the owning wave); this copy removed. */

/* =====================================================================
 * FUN_00401df0 @ 0x00401df0 (0x00401df0-0x00402178) — the allocator's
 * realloc. param_1 is the block's user pointer (the decompile walks
 * its header at -4/-8); param_2 is the new size. The null/flagged
 * header cases mirror the decompile's ((uint)&header & 7) /
 * ((uint)&header & 5) / ((uint)&header & 3) probes; the tail pass
 * tries to grow in place (next-block merge through FUN_00401644 when
 * the next block is free), otherwise reallocates through FUN_004018a8
 * and copies through FUN_00401628/FUN_004015f8.
 * ===================================================================== */
/* FUN_00401df0: transcribed in w2_collision_*.c (the owning wave); this copy removed. */

/* =====================================================================
 * FUN_00401c10 @ 0x00401c10 (0x0040186c-0x00401def body; the decompile
 * labels it from the entry) — the allocator's free. param_1 is the
 * block's user pointer; the header-word probes route VirtualAlloc
 * blocks (0x1a00000-class headers) to VirtualFree, live-object blocks
 * to the refcount path, and freeable blocks to the size-class free
 * lists through FUN_00401684, coalescing backward/forward through
 * FUN_00401644 when the neighbors are free (0xb2f threshold).
 * ===================================================================== */
/* FUN_00401c10: transcribed in w2_collision_*.c (the owning wave); this copy removed. */

/* =====================================================================
 * FUN_0040360c @ 0x0040360c (0x0040360c-0x004037b6) — open the
 * 0x14c-byte file/std-handle object. param_1+2's 0xd7b0/0xd7b1/0xd7b2
 * sub-opcode selects the console std handle (GetStdHandle through the
 * DAT_005903e8 anchor), CreateFileA, or reopen; the +0x14c name is
 * read through SetFilePointer/ReadFile and the 0x0e record mark
 * truncates the file. Error exits store 0xd7b0 at +2 and return
 * GetLastError().
 * ===================================================================== */
DWORD FUN_0040360c(uint32_t *param_1)
{
    DWORD DVar1;
    HANDLE pvVar2;
    LONG lDistanceToMove;
    BOOL BVar3;
    uint32_t uVar4;
    DWORD dwCreationDisposition;
    uint32_t uVar5;

    param_1[3] = 0;
    param_1[4] = 0;
    uVar5 = (uint32_t)*(uint16_t *)P(param_1 + 1);
    if (uVar5 == 0xd7b1) {
        DVar1 = 0x80000000;
        dwCreationDisposition = 3;
        param_1[7] = (uint32_t)(uintptr_t)orphan_00403560;
    }
    else {
        if (uVar5 == 0xd7b2) {
            DVar1 = 0x40000000;
            dwCreationDisposition = 2;
        }
        else {
            if (uVar5 - 0xd7b3 != 0) {
                return uVar5 - 0xd7b3;
            }
            DVar1 = 0xc0000000;
            dwCreationDisposition = 3;
        }
        param_1[7] = (uint32_t)(uintptr_t)orphan_004035a0;
    }
    param_1[9] = (uint32_t)(uintptr_t)FUN_004035ec;
    param_1[8] = (uint32_t)(uintptr_t)orphan_0040359c;
    if (*(char *)P(param_1 + 0x12) == '\0') {
        param_1[2] = 0x80;
        param_1[9] = (uint32_t)(uintptr_t)orphan_0040359c;
        param_1[5] = (uint32_t)(uintptr_t)(param_1 + 0x53);
        if (*(int16_t *)P(param_1 + 1) == -0x284e) {
            if (param_1 == (uint32_t *)(uintptr_t)&DAT_005903e8) {
                DVar1 = 0xfffffff4;
            }
            else {
                DVar1 = 0xfffffff5;
            }
        }
        else {
            DVar1 = 0xfffffff6;
        }
        pvVar2 = GetStdHandle(DVar1);
        if (pvVar2 != (HANDLE)0xffffffff) {
            param_1[0] = (uint32_t)(uintptr_t)pvVar2;
LAB_00403773:
            if (*(int16_t *)P(param_1 + 1) != -0x284f) {
                DVar1 = GetFileType((HANDLE)param_1[0]);
                if (DVar1 == 0) {
                    CloseHandle((HANDLE)param_1[0]);
                    *(uint16_t *)P(param_1 + 1) = 0xd7b0;
                    return 0x69;
                }
                if (DVar1 == 2) {
                    param_1[8] = (uint32_t)(uintptr_t)orphan_004035a0;
                }
            }
            return 0;
        }
    }
    else {
        pvVar2 = CreateFileA((LPCSTR)(param_1 + 0x12), DVar1, 1,
                             (LPSECURITY_ATTRIBUTES)0,
                             dwCreationDisposition, 0x80, (HANDLE)0);
        if (pvVar2 != (HANDLE)0xffffffff) {
            param_1[0] = (uint32_t)(uintptr_t)pvVar2;
            if (*(int16_t *)P(param_1 + 1) == -0x284d) goto LAB_00403773;
            *(int16_t *)P(param_1 + 1) = *(int16_t *)P(param_1 + 1) + -1;
            DVar1 = GetFileSize((HANDLE)param_1[0], (LPDWORD)0);
            if (DVar1 != 0xffffffff) {
                lDistanceToMove = (LONG)(DVar1 - 0x80);
                if (DVar1 + 1 < 0x81) {
                    lDistanceToMove = 0;
                }
                DVar1 = SetFilePointer((HANDLE)param_1[0], lDistanceToMove,
                                       (PLONG)0, 0);
                if (DVar1 != 0xffffffff) {
                    uVar5 = 0;
                    BVar3 = ReadFile((HANDLE)param_1[0], param_1 + 0x53, 0x80,
                                     (LPDWORD)&uVar4, (LPOVERLAPPED)0);
                    if (BVar3 == 1) {
                        for (uVar4 = 0; uVar4 < uVar5; uVar4 = uVar4 + 1) {
                            if (*(char *)P((int32_t)(uintptr_t)param_1
                                           + (int32_t)uVar4 + 0x14c) == '\x0e') {
                                DVar1 = SetFilePointer((HANDLE)param_1[0],
                                                       (LONG)((int32_t)uVar4
                                                              - (int32_t)uVar5),
                                                       (PLONG)0, 2);
                                if (DVar1 == 0xffffffff) goto LAB_004037aa;
                                BVar3 = SetEndOfFile((HANDLE)param_1[0]);
                                if (BVar3 != 1) goto LAB_004037aa;
                                break;
                            }
                        }
                        goto LAB_00403773;
                    }
                }
            }
        }
    }
LAB_004037aa:
    *(uint16_t *)P(param_1 + 1) = 0xd7b0;
    DVar1 = GetLastError();
    return DVar1;
}

/* =====================================================================
 * FUN_004adab4 @ 0x004adab4 (0x004adab4-0x004adc47, 404 B) — lay the
 * room record's defaults: field-init param_1+4 through FUN_00405934,
 * the +0xc/+0x10/+0x8/0x18/0x1c scalars, the +0x20 record table (8
 * entries) and the +0x44 view table (8 entries), then release every
 * +0x6c/+0x74 instance through FUN_00404a30, clear both lists through
 * FUN_00406f2c, zero +0x68/+0x70/+0x88, and refile through
 * FUN_004ad6f4/FUN_004ad898.
 * ===================================================================== */
void FUN_004adab4(int32_t param_1)
{
    int32_t iVar1;
    int32_t iVar2;

    FUN_00405934(P(param_1 + 4));
    I32(param_1 + 0xc) = 0x280;
    I32(param_1 + 0x10) = 0x1e0;
    I32(param_1 + 8) = 0x1e;
    *(uint8_t *)P(param_1 + 0x14) = 0;
    I32(param_1 + 0x18) = 0xc0c0c0;
    *(uint8_t *)P(param_1 + 0x1c) = 1;
    FUN_00405934(P(param_1 + 100));
    iVar1 = 0;
    do {
        iVar2 = I32(param_1 + 0x20 + iVar1 * 4);
        *(uint8_t *)P(iVar2 + 4) = 0;
        *(uint8_t *)P(iVar2 + 5) = 0;
        I32(iVar2 + 8) = -1;
        I32(iVar2 + 0x10) = 0;
        I32(iVar2 + 0x14) = 0;
        I32(iVar2 + 0x18) = 0;
        I32(iVar2 + 0x1c) = 0;
        *(uint8_t *)P(iVar2 + 0x20) = 1;
        *(uint8_t *)P(iVar2 + 0x21) = 1;
        I32(iVar2 + 0x38) = 0;
        I32(iVar2 + 0x3c) = 0x3ff00000;
        I32(iVar2 + 0x40) = 0;
        I32(iVar2 + 0x44) = 0x3ff00000;
        I32(iVar2 + 0x28) = 0;
        I32(iVar2 + 0x2c) = 0;
        I32(iVar2 + 0x30) = 0;
        I32(iVar2 + 0x34) = 0;
        I32(iVar2 + 0x48) = 0xffffff;
        I32(iVar2 + 0x50) = 0;
        I32(iVar2 + 0x54) = 0x3ff00000;
        iVar1 = iVar1 + 1;
    } while (iVar1 != 8);
    *(uint8_t *)P(param_1 + 0x40) = 0;
    iVar1 = 0;
    do {
        iVar2 = I32(param_1 + 0x44 + iVar1 * 4);
        *(uint8_t *)P(iVar2 + 4) = 0;
        I32(iVar2 + 8) = 0;
        I32(iVar2 + 0xc) = 0;
        I32(iVar2 + 0x10) = 0x280;
        I32(iVar2 + 0x14) = 0x1e0;
        I32(iVar2 + 0x18) = 0;
        I32(iVar2 + 0x1c) = 0;
        I32(iVar2 + 0x20) = 0x280;
        I32(iVar2 + 0x24) = 0x1e0;
        I32(iVar2 + 0x28) = 0;
        I32(iVar2 + 0x2c) = 0;
        I32(iVar2 + 0x30) = 0x20;
        I32(iVar2 + 0x34) = 0x20;
        I32(iVar2 + 0x38) = -1;
        I32(iVar2 + 0x3c) = -1;
        I32(iVar2 + 0x40) = -1;
        iVar1 = iVar1 + 1;
    } while (iVar1 != 8);
    iVar1 = I32(param_1 + 0x68);
    if (-1 < iVar1 - 1) {
        iVar2 = 0;
        do {
            FUN_00404a30(P(I32(I32(param_1 + 0x6c) + iVar2 * 4)));
            iVar2 = iVar2 + 1;
            iVar1 = iVar1 + -1;
        } while (iVar1 != 0);
    }
    FUN_00406f2c(P(param_1 + 0x6c), PTR_DAT_004ad3b4);
    I32(param_1 + 0x68) = 0;
    iVar1 = I32(param_1 + 0x70);
    if (-1 < iVar1 - 1) {
        iVar2 = 0;
        do {
            FUN_00404a30(P(I32(I32(param_1 + 0x74) + iVar2 * 4)));
            iVar2 = iVar2 + 1;
            iVar1 = iVar1 + -1;
        } while (iVar1 != 0);
    }
    FUN_00406f2c(P(param_1 + 0x74), PTR_DAT_004ad3d8);
    I32(param_1 + 0x70) = 0;
    I32(param_1 + 0x88) = 0;
    I32(param_1 + 0x90) = -1;
    FUN_004ad6f4(param_1);
    FUN_004ad898(param_1);
    return;
}

/* =====================================================================
 * FUN_004af508 @ 0x004af508 (0x004af508-0x004af600, 249 B) —
 * insertion-sort the 0x60-byte record array at param_1+0x8c by the
 * double each record holds at +0x28 (checked) against +0x88 (key):
 * an already-ordered pass, then a descending bubble pass that swaps
 * 0x60-byte records through a 0x18-dword temporary (local_6c).
 * ===================================================================== */
void FUN_004af508(int32_t param_1)
{
    bool bVar1;
    int32_t iVar2;
    int32_t iVar3;
    uint32_t *puVar4;
    int32_t iVar5;
    uint32_t *puVar6;
    int32_t local_74;
    uint32_t local_6c[24];

    bVar1 = true;
    if (-1 < I32(param_1 + 0x88) - 2) {
        local_74 = I32(param_1 + 0x88) - 1;
        iVar5 = 0;
        do {
            if (*(double *)P(I32(I32(param_1 + 0x8c) + 0x28 + iVar5 * 0x60)) <
                *(double *)P(I32(I32(param_1 + 0x8c) + 0x88 + iVar5 * 0x60))) {
                bVar1 = false;
                break;
            }
            iVar5 = iVar5 + 1;
            local_74 = local_74 + -1;
        } while (local_74 != 0);
    }
    if ((!bVar1) && (local_74 = I32(param_1 + 0x88) - 1, 0 < local_74)) {
        iVar5 = 1;
        do {
            iVar3 = iVar5;
            if (0 < iVar5) {
                do {
                    if (*(double *)P(I32(I32(param_1 + 0x8c) + 0x28 + iVar3 * 0x60)) <=
                        *(double *)P(I32(I32(param_1 + 0x8c) - 0x38 + iVar3 * 0x60)))
                        break;
                    puVar4 = (uint32_t *)(uintptr_t)
                        (I32(param_1 + 0x8c) + iVar3 * 0x60);
                    puVar6 = local_6c;
                    for (iVar2 = 0x18; iVar2 != 0; iVar2 = iVar2 + -1) {
                        *puVar6 = *puVar4;
                        puVar4 = puVar4 + 1;
                        puVar6 = puVar6 + 1;
                    }
                    puVar4 = (uint32_t *)(uintptr_t)
                        (I32(param_1 + 0x8c) - 0x60 + iVar3 * 0x60);
                    puVar6 = (uint32_t *)(uintptr_t)
                        (I32(param_1 + 0x8c) + iVar3 * 0x60);
                    for (iVar2 = 0x18; iVar2 != 0; iVar2 = iVar2 + -1) {
                        *puVar6 = *puVar4;
                        puVar4 = puVar4 + 1;
                        puVar6 = puVar6 + 1;
                    }
                    puVar4 = local_6c;
                    puVar6 = (uint32_t *)(uintptr_t)
                        (I32(param_1 + 0x8c) - 0x60 + iVar3 * 0x60);
                    for (iVar2 = 0x18; iVar2 != 0; iVar2 = iVar2 + -1) {
                        *puVar6 = *puVar4;
                        puVar4 = puVar4 + 1;
                        puVar6 = puVar6 + 1;
                    }
                    iVar3 = iVar3 + -1;
                } while (iVar3 != 0);
            }
            iVar5 = iVar5 + 1;
            local_74 = local_74 + -1;
        } while (local_74 != 0);
    }
    return;
}

/* =====================================================================
 * FUN_004ad930 @ 0x004ad930 (0x004ad930-0x004ad9fe, 207 B) — file
 * instance param_2 into bucket[I32(param_2 + 0xcc)] of the +0x80
 * bucket list, keeping per-bucket counts in the +0x84 list; a full
 * bucket grows by +5 (FUN_00406f20). The id walk follows
 * FUN_004afdb0's +0x14 chain; invalid ids return.
 * ===================================================================== */
/* FUN_004ad930: transcribed in w2_collision_*.c (the owning wave); this copy removed. */

/* =====================================================================
 * FUN_004ad898 @ 0x004ad898 (0x004ad898-0x004ad92d, 150 B) — (re)size
 * the +0x80/+0x84 lists to the current bucket bound and zero the
 * counts.
 * ===================================================================== */
void FUN_004ad898(int32_t param_1)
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
            iVar2 = iVar2 + -1;
        } while (iVar2 != 0);
    }
    return;
}

/* =====================================================================
 * FUN_004ad780 @ 0x004ad780 (0x004ad780-0x004ad812, 147 B) — file
 * instance param_2 into bucket[I32(param_2 + 0xcc)] of the +0x78
 * bucket list, keeping per-bucket counts in the +0x7c list; a full
 * bucket grows by +5 (FUN_00406f20).
 * ===================================================================== */
void FUN_004ad780(int32_t param_1, int32_t param_2)
{
    int32_t *piVar1;
    int32_t iVar2;
    int32_t iVar3;
    int32_t uVar4;
    int32_t iVar5;

    uVar4 = FUN_004afcbc();
    FUN_00406f20(P(param_1 + 0x78), PTR_DAT_004ad420, 1, uVar4);
    uVar4 = FUN_004afcbc();
    FUN_00406f20(P(param_1 + 0x7c), PTR_DAT_004ad444, 1, uVar4);
    iVar2 = I32(param_2 + 0xcc);
    piVar1 = (int32_t *)P(I32(I32(param_1 + 0x7c) + iVar2 * 4));
    *piVar1 = *piVar1 + 1;
    iVar5 = FUN_00406d64(P(I32(I32(param_1 + 0x78) + iVar2 * 4)));
    iVar3 = I32(I32(param_1 + 0x7c) + iVar2 * 4);
    if (iVar5 < iVar3) {
        FUN_00406f20(P(I32(param_1 + 0x78) + iVar2 * 4),
                     PTR_DAT_004ad3fc, 1, iVar3 + 5);
    }
    I32(I32(I32(param_1 + 0x78) + iVar2 * 4) + -4
        + I32(I32(param_1 + 0x7c) + iVar2 * 4) * 4) = param_2;
    return;
}

/* =====================================================================
 * FUN_004030a8 @ 0x004030a8 (0x004030a8-0x0040315d, 144 B) — the
 * runner's block move (the decompiled memmove with a longlong-sized
 * fast path and byte/half/word slow paths for 1..8). The decompile's
 * ROUND((float10)...) wrapping is the compiler's 8-byte load/store
 * representation; the bits move as-is through uint64_t.
 * ===================================================================== */
/* FUN_004030a8: transcribed in w2_collision_*.c (the owning wave); this copy removed. */

/* =====================================================================
 * FUN_004aef24 @ 0x004aef24 (0x004aef24-0x004aefaf, 140 B) —
 * insertion-sort the instance list at +0x6c by the double each record
 * holds at +0x48 (descending): an already-ordered pass, then a gapped
 * swap pass.
 * ===================================================================== */
/* FUN_004aef24: transcribed in w2_collision_*.c (the owning wave); this copy removed. */
