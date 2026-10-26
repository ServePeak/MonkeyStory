/* unshuffle.c — FUN_00481884, transcribed.
 *
 * The runner's asset decoder. From the decompiled C:
 *   skip_a = read_dword(); skip_b = read_dword();  // both words first
 *   skip skip_a dwords; key[256] = read(256); skip skip_b dwords;
 *   inv[key[i]] = i for all i;
 *   length = stream.read_dword();
 *   payload = stream.read(length)   (via a TMemoryStream, FUN_0041dfdc);
 *   backward pass 1: for i = len-1 down to 1:
 *       payload[i] = (inv[payload[i]] - payload[i-1] - i) mod 256
 *     (the C's signed modulo dance is byte arithmetic mod 256; the
 *     decompiled loop is `iVar3 = len-1; if (0 < iVar3) do {...}
 *     while (iVar3 != 0)` — index 0 is never rewritten)
 *   backward pass 2: for i = len-1 down to 0:
 *       j = max(0, i - key[i & 0xFF]); swap(payload[i], payload[j]);
 *   the caller receives the TMemoryStream.
 *
 * The stream abstraction here mirrors the original's vtable calls
 * (read_dword = FUN_004812f0, read_bytes = vtable+0xc) so the twin can
 * drive it over either the mapped file or an in-memory buffer.
 */
#include <stdio.h>
#include "unshuffle.h"
#include "stream.h"
#include "mem.h"

#include <string.h>

uint32_t twin_unshuffle_read_dword(struct twin_stream *s) {
    return s->vt->read_dword(s);
}

static void read_bytes(struct twin_stream *s, uint8_t *dst, uint32_t n) {
    s->vt->read_bytes(s, dst, n);
}

struct twin_stream *twin_unshuffle(struct twin_stream *s) {
    /* FUN_00481884's verbatim sequence: BOTH control words are read
     * before any skipping — skip_a, then skip_b, then skip skip_a
     * dwords, then the key. The notes' original prose had skip_b after
     * the key; the decompiled C is the authority and this order is what
     * makes the key land at 0x22cb2f on the real file. */
    uint32_t skip_a = s->vt->read_dword(s);
    uint32_t skip_b = s->vt->read_dword(s);
    s->vt->skip(s, skip_a);   /* skip counts DWORDS */
    uint8_t key[256];
    read_bytes(s, key, 256);
    s->vt->skip(s, skip_b);   /* skip counts DWORDS */

    uint8_t inv[256];
    for (uint32_t i = 0; i < 256; i++) {
        inv[key[i]] = (uint8_t)i;
    }

    #ifdef UNSHUFFLE_DEBUG
    fprintf(stderr, "unshuffle: pre-length pos=%zu\n", s->pos);
#endif
    uint32_t length = s->vt->read_dword(s);
#ifdef UNSHUFFLE_DEBUG
    fprintf(stderr, "unshuffle: length=%u\n", length);
#endif
    struct twin_stream *out = s->vt->create_memory_stream(s, length);
    s->vt->copy_into(s, out, length); /* FUN_0041dfdc: stream-to-stream copy */

    uint8_t *p = out->vt->data(out);
    /* Backward pass 1 (the C's signed-mod arithmetic reduces to this).
     * FUN_00481884's loop counter starts at length-1 and stops at 1:
     * `iVar3 = length-1; if (0 < iVar3) do {...} while (iVar3 != 0);`
     * — index 0 is never rewritten, a zero- or one-byte payload skips
     * the pass entirely, and the unsigned counter must not wrap. */
    if (length > 1) {
        for (uint32_t i = length - 1; i >= 1; i--) {
            uint32_t v = (uint32_t)(inv[p[i]] - p[i - 1] - i) & 0xFFu;
            p[i] = (uint8_t)v;
        }
    }
    /* Backward pass 2. */
    for (uint32_t i = length - 1; i != 0xFFFFFFFFu; i--) {
        uint32_t j = i - key[i & 0xFFu];
        if ((int32_t)j < 0) j = 0;
        uint8_t t = p[i];
        p[i] = p[j];
        p[j] = t;
    }
    return out;
}
