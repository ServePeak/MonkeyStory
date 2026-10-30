/* background.c — the twin's background decode (one record, no origin
 * or frame header: version 0x2c6, then the raw BGRA bitmap blob).
 * Raw copy: the file's pixel order is already the draw phase's BGRA. */
#include "sprite.h"
#include <stdlib.h>
#include <string.h>

twin_status twin_background_decode(const uint8_t *body, uint32_t len,
                                   struct twin_sprite *out) {
    const uint8_t *c = body;
    const uint8_t *end = body + len;

    uint32_t version = rd32(&c, end);
    if (version != 0x2c6) return TWIN_E_BAD_MAGIC;  /* record version */
    uint32_t bver = rd32(&c, end);
    if (bver != 800) return TWIN_E_BAD_MAGIC;       /* bitmap version */
    uint32_t w = rd32(&c, end);
    uint32_t h = rd32(&c, end);
    (void)rd32(&c, end);                            /* blob length */
    uint64_t need = (uint64_t)w * h * 4;
    if ((uint64_t)(end - c) < (int64_t)need) return TWIN_E_SHORT_READ;

    out->width = w;
    out->height = h;
    out->rgba = malloc((size_t)need);
    if (!out->rgba) return TWIN_E_ALLOC;
    memcpy(out->rgba, c, need); /* raw: file order == draw order */
    return TWIN_OK;
}
