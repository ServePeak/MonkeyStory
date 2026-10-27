/* strings.c — string/value cell helpers.
 *
 * Transcribed from monkeystory-rust/decompile/out/decompiled/. These
 * are the Delphi refcounted-string and VM value-cell primitives the
 * interpreter runs on: a string datum points at its first character;
 * the length lives at [ptr-4] and the refcount at [ptr-8] (both
 * int-sized, per FUN_004059f8's allocation shape). Pseudotypes are
 * translated by observed use: undefined4 → int32_t for integer use,
 * pointers where the decompile takes a pointer.
 */
#include <stdint.h>

/* Callees outside this batch: signatures are the decompile's, bodies
 * belong to the waves that own them (FUN_004030a8 is defined in
 * w2_collision_2.c with the same (void*, const void*, uint32) shape). */
extern void *FUN_004059f8(int32_t len);                                    /* 0x004059f8 */
extern void FUN_004030a8(void *dst, const void *src, uint32_t size);       /* 0x004030a8 */
extern void FUN_00402db4(int32_t *rec);                                    /* 0x00402db4 */
extern void FUN_004061a4(int32_t *dst, const uint16_t *wstr);              /* 0x004061a4 (BSTR set) */
extern void FUN_00406734(void);                                            /* 0x00406734 */
extern void FUN_00406868(int32_t dst, int32_t *src, char *desc, int32_t b);/* 0x00406868 */
extern void FUN_00407628(int32_t *dst, int32_t *src);                      /* 0x00407628 */
extern void FUN_00406f68(int32_t *dst, int32_t src, int32_t desc);         /* 0x00406f68 */
extern void FUN_00402ee8(uint32_t code);                                   /* 0x00402ee8 */

/* FUN_00405988 @ 0x00405988 — string set: *dest = src with refcounting.
 * src's refcount (at src-8) is bumped unless the high bit is set
 * (constant/refcount-immune string), in which case a private copy is
 * made via FUN_004059f8 + FUN_004030a8. The old value in *dest is
 * released, freeing the record when its count drops to zero. The
 * LOCK/UNLOCK pairs are single-threaded no-ops in the twin. */
void FUN_00405988(int32_t *dest, int32_t src)
{
    int32_t *rec;
    int32_t old;

    if (src != 0) {
        if (((uint32_t *)(intptr_t)src)[-2] < 0x80000000U) {
            ((int32_t *)(intptr_t)src)[-2] = ((int32_t *)(intptr_t)src)[-2] + 1;
        } else {
            rec = (int32_t *)FUN_004059f8(((int32_t *)(intptr_t)src)[-1]);
            FUN_004030a8(rec, (const void *)(intptr_t)src,
                         (uint32_t)((int32_t *)(intptr_t)src)[-1]);
            src = (int32_t)(intptr_t)rec;
        }
    }
    old = *dest;
    *dest = src;
    if ((old != 0) && (0 < ((int32_t *)(intptr_t)old)[-2])) {
        ((int32_t *)(intptr_t)old)[-2] = ((int32_t *)(intptr_t)old)[-2] - 1;
        rec = (int32_t *)(intptr_t)old - 2;
        if (*rec == 0) {
            FUN_00402db4(rec);
        }
    }
}

/* FUN_00405bf4 @ 0x00405bf4 — string length: the int at [str-4],
 * or 0 for a nil string. */
int32_t FUN_00405bf4(int32_t str)
{
    if (str == 0) {
        return 0;
    }
    return ((int32_t *)(intptr_t)str)[-1];
}

/* FUN_00405d44 @ 0x00405d44 — string compare. Returns the length
 * difference (len_a - len_b) when the common prefix matches and on a
 * byte mismatch (the caller turns the raw result into the sign
 * convention), and -len / +len for nil-versus-non-nil. Word-at-a-time
 * loop with a byte-wise tail, exactly as decompiled. */
int32_t FUN_00405d44(uint32_t *a, uint32_t *b)
{
    uint32_t ca;
    uint32_t cb;
    int32_t diff;
    uint32_t n;
    uint32_t i;

    if (a != b) {
        if (a == (uint32_t *)0) {
            return -(int32_t)b[-1];
        } else if (b == (uint32_t *)0) {
            return (int32_t)a[-1];
        } else {
            n = b[-1];
            diff = (int32_t)a[-1] - (int32_t)n;
            if (a[-1] < n || diff == 0) {
                n = n + (uint32_t)diff;
            }
            for (i = n >> 2; i != 0; i = i - 2) {
                if (*a != *b) {
                    return diff;
                }
                if (i == 1) {
                    a = a + 1;
                    b = b + 1;
                    break;
                }
                if (a[1] != b[1]) {
                    return diff;
                }
                a = a + 2;
                b = b + 2;
            }
            n = n & 3;
            if (n != 0) {
                ca = *a;
                cb = *b;
                if ((char)ca != (char)cb) {
                    return diff;
                }
                if (n != 1) {
                    if ((char)(ca >> 8) != (char)(cb >> 8)) {
                        return diff;
                    }
                    if ((n != 2) && ((ca & 0xff0000U) != (cb & 0xff0000U))) {
                        return diff;
                    }
                }
            }
            return diff * 2;
        }
    }
    return (int32_t)(intptr_t)a;
}

/* FUN_0040674c @ 0x0040674c — value copy: copies a code object's local
 * slots from src (param_2) to dst (param_1) following the layout block
 * at param_3. The block header is [size, count] at layout+2; each
 * entry is a {char *desc; int32_t offset} pair whose descriptor's
 * first byte is the slot kind ('\n' string set, '\v' BSTR set,
 * '\f' variant copy via function pointer, '\r' dispatch variant,
 * '\x0e' nested layout recursion, '\x0f' typed set, '\x11' tagged
 * string set). The leading partial region before the first entry and
 * the trailing region after the last entry are copied raw via
 * FUN_004030a8; an unknown kind raises error 2 through FUN_00402ee8
 * with the offset in the upper bytes of the argument (the decompile's
 * CONCAT31). */
void FUN_0040674c(int32_t dst, int32_t src, int32_t layout)
{
    char kind;
    int32_t total;
    int32_t count;
    char *desc;
    int32_t off;
    uint32_t u;
    int32_t *entry;

    entry = (int32_t *)(intptr_t)(*(uint8_t *)(intptr_t)layout + 10 + layout);
    count = entry[-1];
    off = 0;
    total = entry[-2];
    do {
        if (off < (int32_t)entry[1]) {
            FUN_004030a8((void *)(intptr_t)(off + src),
                         (const void *)(intptr_t)(off + dst),
                         (uint32_t)(entry[1] - off));
        }
        off = entry[1];
        desc = *(char **)(intptr_t)entry[0];
        kind = *desc;
        if (kind == '\n') {
            FUN_00405988((int32_t *)(intptr_t)(off + dst),
                         *(int32_t *)(intptr_t)(off + src));
            off = 4;
        } else if (kind == '\v') {
            FUN_004061a4((int32_t *)(intptr_t)(off + dst),
                         (const uint16_t *)(intptr_t)*(int32_t *)(intptr_t)(off + src));
            off = 4;
        } else if (kind == '\f') {
            FUN_00406734();
            off = 0x10;
        } else if (kind == '\r') {
            u = (uint32_t)(uint8_t)desc[1];
            off = *(int32_t *)(intptr_t)(desc + u + 2);
            FUN_00406868(off + dst,
                         (int32_t *)(intptr_t)(off + src),
                         *(char **)(intptr_t)*(int32_t *)(intptr_t)(desc + u + 10),
                         *(int32_t *)(intptr_t)(desc + u + 6));
        } else if (kind == '\x0e') {
            off = *(int32_t *)(intptr_t)(desc + (uint8_t)desc[1] + 2);
            FUN_0040674c(off + dst, off + src, (int32_t)(intptr_t)desc);
        } else if (kind == '\x0f') {
            FUN_00407628((int32_t *)(intptr_t)(off + dst),
                         (int32_t *)(intptr_t)(off + src));
            off = 4;
        } else {
            if (kind != '\x11') {
                FUN_00402ee8((uint32_t)((off & 0x00FFFF00) | 2));
                return;
            }
            FUN_00406f68((int32_t *)(intptr_t)(off + dst),
                         *(int32_t *)(intptr_t)(off + src),
                         (int32_t)(intptr_t)desc);
            off = 4;
        }
        off = off + entry[1];
        entry = entry + 2;
        count = count - 1;
    } while (count != 0);
    if (off < total) {
        FUN_004030a8((void *)(intptr_t)(off + src),
                     (const void *)(intptr_t)(off + dst),
                     (uint32_t)(total - off));
    }
}
