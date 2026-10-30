/* sprite.c — the twin's sprite decode, transcribed from FUN_004a6000
 * (the sprite loader) and FUN_00488708 (the bitmap loader). The field
 * order is the one crates/gmdata/src/sprite.rs verifies byte-for-byte
 * against the real file:
 *
 *   version 800, origin_x, origin_y, subimage_count
 *   subimage_count × bitmap: version 800, width, height, blob
 *   transparent_flag (1 byte)
 *   masks...
 *
 * The twin decodes the FIRST frame's bitmap into an RGBA buffer for
 * the draw phase. The pixel order in the file is not settled in the
 * Rust port either ("both stay raw"), so the twin's draw treats the
 * bitmap as BGRA until the render wave settles it — recorded, not
 * hidden.
 */
#include "sprite.h"

#include <stdlib.h>
#include <string.h>

/* FUN_004812f0's cursor reads over the twin's record body. Exported:
 * background.c's decode shares it. */
uint32_t rd32(const uint8_t **c, const uint8_t *end) {
    uint32_t v = 0;
    if (*c + 4 > end) return 0;
    memcpy(&v, *c, 4);
    *c += 4;
    return v;
}

twin_status twin_sprite_decode(const uint8_t *body, uint32_t len,
                               struct twin_sprite *out) {
    const uint8_t *c = body;
    const uint8_t *end = body + len;
    memset(out, 0, sizeof *out);

    uint32_t version = rd32(&c, end);
    if (version != 800) return TWIN_E_BAD_MAGIC;
    out->origin_x = rd32(&c, end);
    out->origin_y = rd32(&c, end);
    uint32_t nframes = rd32(&c, end);
    if (nframes == 0 || nframes > 4096) return TWIN_E_BAD_MAGIC;

    /* The first frame's bitmap: version 800, width, height, blob. */
    uint32_t bver = rd32(&c, end);
    if (bver != 800) return TWIN_E_BAD_MAGIC;
    uint32_t w = rd32(&c, end);
    uint32_t h = rd32(&c, end);
    uint32_t blob_len = rd32(&c, end);
    (void)blob_len;
    if (w == 0 || h == 0 || w > 8192 || h > 8192) return TWIN_E_BAD_MAGIC;
    uint64_t need = (uint64_t)w * h * 4;
    if ((uint64_t)(end - c) < need) return TWIN_E_SHORT_READ;

    out->width = w;
    out->height = h;
    out->rgba = malloc((size_t)need);
    if (!out->rgba) return TWIN_E_ALLOC;
    /* The file's pixel order is raw; the draw phase treats it as BGRA
     * (recorded in the header comment). Swap to RGBA here. */
    for (uint32_t p = 0; p < w * h; p++) {
        uint8_t b0 = c[p * 4 + 0], b1 = c[p * 4 + 1];
        uint8_t b2 = c[p * 4 + 2], b3 = c[p * 4 + 3];
        out->rgba[p * 4 + 0] = b2;
        out->rgba[p * 4 + 1] = b1;
        out->rgba[p * 4 + 2] = b0;
        out->rgba[p * 4 + 3] = b3;
    }
    return TWIN_OK;
}

void twin_sprite_free(struct twin_sprite *s) {
    free(s->rgba);
    s->rgba = NULL;
}
