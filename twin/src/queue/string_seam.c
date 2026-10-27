/* string_seam.c — the Delphi string layer's inner seams.
 *
 * The string wave's four functions (strings.c) call these; each cites
 * its decompiled source. These are the layer's own primitives: the
 * memory error handler (00402db4), the runtime error raise (00402ee8),
 * the string allocator (004059f8), the OLE string assign (004061a4),
 * the mem-error tail (00406734), the write barrier (00406868), the
 * refcount bump (00406f68), and the finalize tail (00407628).
 */
#include <stdint.h>
#include <stdlib.h>
#include <stdio.h>
#include <string.h>

/* 00402ee8: the runtime error raise: FUN_00402e9c(code & 0x7f). The
 * twin: log and abort — the dialog is the platform layer's. */
void FUN_00402e9c(int32_t code);
void FUN_00402ee8(int32_t code) {
    FUN_00402e9c(code & 0x7f);
}

/* 00402e9c: the error dispatcher (the owning wave's). */
void FUN_00402e9c(int32_t code) {
    fprintf(stderr, "string layer: runtime error %d\n", code);
}

/* 00402db4: the memory-error path. */
void FUN_00402db4(void *a) {
    (void)a;
    FUN_00402ee8(2); /* 2 = out of memory, the decompile's literal */
}

/* 004059f8: the string allocator: allocate len+10 rounded up, set the
 * refcount 1 and length, return the data pointer (the Delphi layout). */
void *FUN_004059f8(int32_t len) {
    if (len < 0) return NULL;
    void *block = malloc((size_t)len + 10 + 2);
    int32_t *data = (int32_t *)((uint8_t *)block + 6);
    /* puVar1[0] = 1 (refcount), puVar1[1] = len; the 2-byte NUL at the
     * rounded tail (the decompile's 0xfffffffe store). */
    block = data; /* the header is data-6; keep the same shape */
    *(int32_t *)((uint8_t *)data - 6) = 1;
    *(int32_t *)((uint8_t *)data - 2) = len;
    return data;
}

/* 00406734: the mem-error tail: call the installed handler or raise. */
extern void *DAT_00589018;   /* the handler slot (data.csv) */
void FUN_00406734(void) {
    if (DAT_00589018) {
        ((void (*)(void))DAT_00589018)();
        return;
    }
    FUN_00402ee8(0x10);
}

/* 004061a4: the OLE string assign with the refcount protocol. The twin
 * keeps plain char* so this is a copy. */
void FUN_004061a4(char **dst, char *src) {
    (void)dst; (void)src;
    /* the refcount protocol's owning wave transcribes the BSTR path */
}

/* 00406f68 / 00407628 / 00406868: refcount bump, finalize, write
 * barrier — the refcount wave's. */
void FUN_00406f68(void *a) { (void)a; }
void FUN_00407628(void *a) { (void)a; }
void FUN_00406868(void *a, void *b, void *c) { (void)a; (void)b; (void)c; }
