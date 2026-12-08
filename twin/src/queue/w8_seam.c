/* w8_seam.c — the data-formats/gml wave's engine-state seam.
 *
 * The globals are the runner's live state (each cites its decompile
 * data row); the callees are out-of-batch functions with cited
 * addresses, linked as the owning waves land.
 */
#include <stdint.h>

/* Engine-state globals (decompile data rows). */
void *DAT_0052a978;
void *DAT_0058f124;
void *DAT_0058f128;
void *DAT_0058f134;
void *DAT_0058f138;
void *DAT_0058f13c;
void *DAT_0058f140;
void *DAT_0058f144;
void *DAT_0058f158;
int32_t DAT_0058f1a8; /* append cursor into DAT_006d3060 */
void *DAT_0058f71c;
void *DAT_006d2a6c;
int32_t DAT_006d3060[1024]; /* collected instance ids */
void *DAT_006dce28;
void *DAT_006dcf28;
double _DAT_00543418 = 0.0;

/* Pointer anchors. */
void *PTR_DAT_005259e8;
void *PTR_DAT_0054370c;
void *PTR_DAT_00543728;
void *PTR_DAT_0058f6e4;
void *PTR_DAT_0058f93c;
void *PTR_orphan_00526298_00526294;

/* Out-of-batch callees (each cites its decompile address). */
void FUN_00404d54(void) {}
void FUN_00404dac(void) {}
/* FUN_00405b1c @ 0x00405b1c (15 B): set a one-character string. */
extern void FUN_00405a24(int32_t *dst, int32_t src, int32_t n);
void FUN_00405b1c(int32_t *dst, int32_t ch) {
    FUN_00405a24(dst, (int32_t)(intptr_t)&ch, 1);
}
/* FUN_00405b98 @ 0x00405b98 (10 B): move a Pascal-style counted entry
 * through FUN_00405a24 (destination, source bytes, count byte). */
extern void FUN_00405a24(int32_t *dst, int32_t src, int32_t n);
void FUN_00405b98(int32_t *dst, uint8_t *src) {
    FUN_00405a24(dst, (int32_t)(intptr_t)(src + 1), (int32_t)*src);
}
/* FUN_00405c00 @ 0x00405c00 (68 B): assign/copy a string slot with the
 * runner's reference-count and copy-on-write rules. LOCK/UNLOCK are implicit
 * in the single-threaded twin. */
extern void FUN_00406080(int32_t *slot, int32_t total);
extern void FUN_004030a8(void *src, void *dst, uint32_t n);
extern void *FUN_004059f8(int32_t len);
extern void FUN_00402db4(void *block);
void FUN_00405c00(int32_t *slot, int32_t src) {
    if (src == 0) return;
    int32_t *old = (int32_t *)(intptr_t)*slot;
    if (old != 0) {
        int32_t old_len = *(int32_t *)((uint8_t *)old - 4);
        int32_t total = *(int32_t *)((uint8_t *)(intptr_t)src - 4) + old_len;
        int32_t copy_len;
        if (src == (intptr_t)old) {
            FUN_00406080(slot, total);
            src = *slot;
            copy_len = old_len;
        } else {
            FUN_00406080(slot, total);
            copy_len = *(int32_t *)((uint8_t *)(intptr_t)src - 4);
        }
        FUN_004030a8((void *)(intptr_t)src,
                     (uint8_t *)(intptr_t)*slot + old_len,
                     (uint32_t)copy_len);
        return;
    }
    if (*(uint32_t *)((uint8_t *)(intptr_t)src - 8) < 0x80000000u) {
        uint32_t *refs = (uint32_t *)((uint8_t *)(intptr_t)src - 8);
        *refs += 1;
    } else {
        int32_t len = *(int32_t *)((uint8_t *)(intptr_t)src - 4);
        void *copy = FUN_004059f8(len);
        FUN_004030a8((void *)(intptr_t)src, copy, (uint32_t)len);
        src = (int32_t)(intptr_t)copy;
    }
    int32_t *previous = (int32_t *)(intptr_t)*slot;
    *slot = src;
    if (previous != 0 && *(int32_t *)((uint8_t *)previous - 8) > 0) {
        int32_t *refs = (int32_t *)((uint8_t *)previous - 8);
        if (--*refs == 0) FUN_00402db4(refs);
    }
}
void FUN_00405cb8(void) {}
/* FUN_00405e58 @ 0x00405e58 (63 B): splice `n` bytes out of a counted
 * string starting at `idx`, clamped to the string's length. */
extern void FUN_00405a24(int32_t *dst, int32_t src, int32_t n);
extern void FUN_00405934(void *slot);
static uint8_t splice_scratch[512];
void FUN_00405e58(int32_t str, int32_t idx, int32_t n) {
    int32_t *bytes = (int32_t *)(intptr_t)str;
    int32_t len = bytes[-1];
    void *dst = splice_scratch;
    if (bytes != 0 && len != 0) {
        int32_t from = idx > 0 ? idx - 1 : 0;
        if (len > from && n >= 0) {
            if (len - from < n) n = len - from;
            FUN_00405a24((int32_t *)dst, (int32_t)(intptr_t)((uint8_t *)bytes + from), n);
            return;
        }
    }
    FUN_00405934(dst);
}
/* FUN_0040695c @ 0x0040695c (19 B): allocate a scratch value and
 * initialise one typed slot. The old void stub returned whatever happened to
 * be in EAX, and callers stored that as a list pointer (param_4[11]). The
 * runner allocates through GetMem and calls FUN_004064dc, which is the
 * one-slot wrapper over FUN_00406448; the twin's typed-init bridge is a no-op,
 * so the observable behaviour is a zeroed, writable block. */
extern void *FUN_00402d98(int32_t n);
extern void FUN_00406448(void *block, void *fmt, int32_t count);
void FUN_004064dc(void *block, void *fmt) { FUN_00406448(block, fmt, 1); }
void *FUN_0040695c(int32_t n, void *fmt) {
    void *block = FUN_00402d98(n);
    if (block != 0) FUN_004064dc(block, fmt);
    return block;
}
void FUN_00406970(void) {}
/* FUN_0040f8d8 @ 0x0040f8d8 (35 B): when the runner's case-sensitive
 * path flag is set, pass the non-null path to FUN_0040f864. */
extern void *DAT_005928d4;
extern uint32_t FUN_0040f864(const uint8_t *path, int32_t n);
extern void *FUN_00405df8(void *s);
uint32_t FUN_0040f8d8(void *path, int32_t n) {
    if (*(const uint8_t *)&DAT_005928d4 != 0) {
        const uint8_t *s = FUN_00405df8(path);
        return FUN_0040f864(s, n - 1);
    }
    return 0;
}
/* FUN_0041dd40 @ 0x0041dd40 / FUN_0041dd60 @ 0x0041dd60: the runner's
 * TStream vtable "save position" and "seek" wrappers. The twin's stream is an
 * append-only memory buffer (bridge.c's `twin_stream`) with no seek cursor,
 * so both calls are intentionally inert: all writes land in record order. */
void FUN_0041dd40(void) {}
void FUN_0041dd60(void) {}
void FUN_0041df6c(void) {}
/* FUN_0041dfa4: the real transcription lives in bridge.c (the M7 stream). */
void FUN_004536d0(void) {}
void FUN_0047b0cc(void) {}
/* FUN_00480fd8 @ 0x00480fd8 (116 B): emit the pending one or two-byte
 * value to the stream, or shift a wide pending value down by a byte. */
void FUN_00480fd8(uint8_t *self) {
    int32_t *at = (int32_t *)(self + 0x14);
    uint8_t **buf = (uint8_t **)(self + 8);
    if (*(int32_t *)(self + 0x16b4) == 0x10) {
        (*buf)[(*at)++] = *(uint8_t *)(self + 0x16b0);
        (*buf)[(*at)++] = (uint8_t)(*(uint16_t *)(self + 0x16b0) >> 8);
        *(uint16_t *)(self + 0x16b0) = 0;
        *(int32_t *)(self + 0x16b4) = 0;
        return;
    }
    if (*(int32_t *)(self + 0x16b4) > 7) {
        (*buf)[(*at)++] = *(uint8_t *)(self + 0x16b0);
        *(uint16_t *)(self + 0x16b0) >>= 8;
        *(int32_t *)(self + 0x16b4) -= 8;
    }
}
/* FUN_0048104c @ 0x0048104c (101 B): append the pending byte to the
 * stream one or more times according to its repeat count. */
void FUN_0048104c(uint8_t *self) {
    int32_t repeat = *(int32_t *)(self + 0x16b4);
    if (0 < repeat && repeat < 9) {
        int32_t at = *(int32_t *)(self + 0x14);
        *(int32_t *)(self + 0x14) = at + 1;
        ((uint8_t *)(*(uint8_t **)(self + 8)))[at] = *(uint8_t *)(self + 0x16b0);
    }
}
/* FUN_00487600 @ 0x00487600 (30 B): reverse the three low bytes of a
 * colour dword (the runner's BGR/GMR transformations). */
uint32_t FUN_00487600(uint32_t colour) {
    return ((colour & 0xffu) << 16) | ((colour >> 8 & 0xffu) << 8) | (colour >> 16 & 0xffu);
}
/* FUN_00487c90 @ 0x00487c90 (20 B): write one byte through the stream's
 * WriteBuffer (FUN_0041dfa4). Ghidra's third parameter is the leftover
 * high bytes of the value; only the low byte reaches the stream. */
extern void FUN_0041dfa4(void *stream, const void *buf, int32_t n);
void FUN_00487c90(void **stream, uint32_t byte) {
    uint8_t value = (uint8_t)byte;
    FUN_0041dfa4(*stream, &value, 1);
}
/* FUN_00487cf0 @ 0x00487cf0 (29 B): write the PNG signature in two
 * dwords through FUN_00487ca4. */
extern void FUN_00487ca4(void *stream, uint32_t dword);
void FUN_00487cf0(void *stream) {
    FUN_00487ca4(stream, 0x89504e47u);
    FUN_00487ca4(stream, 0x0d0a1a0au);
}
void FUN_00487d90(void) {}
/* FUN_00487eb8 @ 0x00487eb8 (38 B): finish the PNG with an empty IEND
 * chunk. FUN_00487ca4 writes each dword as four bytes. */
extern void FUN_00487ca4(void *stream, uint32_t dword);
void FUN_00487eb8(void *stream) {
    FUN_00487ca4(stream, 0);
    FUN_00487ca4(stream, 0x49454e44u);
    FUN_00487ca4(stream, 0xae426082u);
}
void FUN_00487f73(void) {}
void FUN_0048851c(void) {}
void FUN_0048a4f0(void) {}
void FUN_004a8b10(void) {}
void FUN_004a8da0(void) {}
void FUN_0052649c(void) {}
void FUN_0052a97c(void) {}
/* FUN_0052c908 @ 0x0052c908 (70 B): expand an expression with the
 * instance's own separator, or the default 0x20 when none was set. */
extern void FUN_0052a9a0(int32_t dst, int32_t src, int32_t sep, int32_t extra);
void FUN_0052c908(int32_t *self, int32_t dst, uint8_t flag, void *extra) {
    int32_t sep = flag != 0 ? *(int8_t *)((uint8_t *)self + 0x274) : 0x20;
    FUN_0052a9a0(self[0x270 / 4], dst, sep, (int32_t)(intptr_t)extra);
}
void FUN_0052c950(void) {}
void FUN_0053ee54(void) {}
void FUN_00541b88(void) {}
/* FUN_00543394 @ 0x00543394 (38 B): is this id in the collected list? */
char FUN_00543394(int32_t id) {
    int32_t remaining = DAT_0058f1a8;
    if (remaining - 1 >= 0) {
        int32_t *item = DAT_006d3060;
        do {
            if (id == *item) return 1;
            ++item;
            --remaining;
        } while (remaining != 0);
    }
    return 0;
}
void FUN_0054351c(void) {}
/* FUN_005439d0 @ 0x005439d0 (20 B): initialise a VM node. */
void FUN_005439d0(uint32_t *node, uint32_t opcode) {
    node[0] = 0xffffffffu;
    node[10] = 0;
    node[11] = 0;
    node[12] = opcode;
}
