/* w7_seam.c — the collision wave's platform/seam layer.
 *
 * The file-object path (FUN_0040360c in w7_collision_a.c) calls the
 * Win32 file API directly. On the twin host these are the boundary:
 * the game data lives in the embedded store, so the handles are the
 * runner's own. Each cites its decompile call site.
 */
#include <stdint.h>

/* Win32 file API (FUN_0040360c's direct imports, 0x0040360c). */
void *CreateFileA(uint32_t a, uint32_t b, uint32_t c, void *d,
                  uint32_t e, uint32_t f, void *g) {
    (void)a;(void)b;(void)c;(void)d;(void)e;(void)f;(void)g;
    return (void *)-1;                       /* invalid handle value */
}
int CloseHandle(void *h) { (void)h; return 1; }
int GetFileType(void *h) { (void)h; return 0; }
uint32_t GetFileSize(void *h, uint32_t *hi) { (void)h; if (hi) *hi = 0; return 0; }
uint32_t GetTickCount_w7(void) { return 0; }    /* unused; kept local */
uint32_t GetLastError(void) { return 0; }
void *GetStdHandle(uint32_t which) { (void)which; return 0; }
int ReadFile(void *h, void *buf, uint32_t n, uint32_t *got, void *ov) {
    (void)h;(void)buf;(void)n;(void)ov; if (got) *got = 0; return 0;
}
int SetFilePointer(void *h, long d, long *dh, uint32_t how) {
    (void)h;(void)dh;(void)how; return (int)d;
}
int SetEndOfFile(void *h) { (void)h; return 1; }

/* The engine-state globals the collision batches read/write. */
uint32_t DAT_004238e4;                      /* 0x004238e4: x87 compare rhs */
uint32_t DAT_00589744;                      /* 0x00589744: the arena top */
uint32_t DAT_00590008;                      /* 0x00590008: the error hook */
uint32_t DAT_00590050;                      /* 0x00590050: the error code */
uint32_t DAT_0059021c;                      /* 0x0059021c: the map base */
uint32_t DAT_005903e8;                      /* 0x005903e8: the file mode */
uint32_t DAT_006c739c;                      /* 0x006c739c: the instance count */
void *PTR_DAT_004ad3b4;                     /* 0x004ad3b4: the free-list head */
void *PTR_DAT_004ad3d8;                     /* 0x004ad3d8: the record tail */
void *PTR_DAT_004ad3fc;                     /* 0x004ad3fc: the file's mode */
void *PTR_DAT_004ad420;                     /* 0x004ad420: the list head */
void *PTR_DAT_004ad444;                     /* 0x004ad444: the record table */
void *PTR_DAT_004ad4d4;                     /* 0x004ad4d4: the map root */
void *PTR_FUN_0058972c;                     /* 0x0058972c: alloc dispatch */
void *PTR_FUN_00589730;                     /* 0x00589730: realloc dispatch */
void *PTR_FUN_00589734;                     /* 0x00589734: free dispatch */
void *PTR_vmt_CInstance_004aa8c4;           /* 0x004aa8c4: instance vmt */
void *PTR_vmt_TList_00418ccc;               /* 0x00418ccc: list vmt */
void *TAppExtensionList__vmt3;              /* the extension-list vmt */

/* Out-of-batch callees (each cites its decompile address). */
void ffree(void *p) { (void)p; }
/* FUN_004014b8 @ 0x004014b8 (5 B): interlocked compare-and-swap on a
 * byte lock. The twin is single-threaded, so LOCK/UNLOCK are implicit;
 * the compare, conditional store and returned old value are the same. */
char FUN_004014b8(char want, char set, char *lock) {
    char old = *lock;
    if (want == old) {
        *lock = set;
        old = want;
    }
    return old;
}
/* FUN_00402e90 @ 0x00402e90 (12 B): dispatch a mapped runner error code;
 * pass the code on to the error-id set / raise helper. */
extern void *DAT_00589004;
extern void FUN_00405868(uint32_t code);
void FUN_00402e90(uint32_t code, int32_t value) {
    DAT_00589004 = (void *)(intptr_t)value;
    FUN_00405868((uint32_t)value);
}
/* FUN_00402f14 @ 0x00402f14 (16 B): store a code in the thread context. */
int32_t FUN_00407c44(void);
void FUN_00402f14(int32_t code) {
    int32_t *ctx = (int32_t *)(intptr_t)FUN_00407c44();
    if (ctx != 0) ctx[1] = code;
}
void FUN_004034a4(void) {}
void FUN_004035ec(void) {}
/* FUN_00406f2c @ 0x00406f2c: the twin's list slots do not use the runner's
 * refcounted block layout, so callers use their own release path. */
void FUN_00406f2c(void) {}
/* FUN_00407c44 @ 0x00407c44: the runner's thread-context pointer. A real
 * address instead of a void stub keeps the callers' `+4` writes in range. */
static int32_t twin_thread_context[16];
int32_t FUN_00407c44(void) { return (int32_t)(intptr_t)twin_thread_context; }
/* FUN_0041b3fc: the real transcription lives in w10_tail_b.c. */
/* FUN_0041b628 @ 0x0041b628 (17 B): enter the critical section and
 * return the count at +4. */
extern void EnterCriticalSection(void *cs);
uint32_t FUN_0041b628(uint8_t *self) {
    EnterCriticalSection(self + 8);
    return *(uint32_t *)(self + 4);
}
/* FUN_0041b68c @ 0x0041b68c (10 B): leave the critical section at +8. */
extern void LeaveCriticalSection(void *cs);
void FUN_0041b68c(uint8_t *self) { LeaveCriticalSection(self + 8); }
void FUN_0048132c(void) {}
void FUN_004ab45c(void) {}
void FUN_004abc98(void) {}
void orphan_00403560(void) {}
void orphan_0040359c(void) {}
void orphan_004035a0(void) {}
void orphan_004afda7(void) {}
void thunk_FUN_004051c4(void) {}
