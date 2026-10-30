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
    const uint8_t *blob = c;  /* the pixel copy below reads here */
    c += need;  /* advance past the blob to the transparent flag */
    /* After the blob: the transparent flag dword, then the mask
     * header + the mask's w*h*4 dword pixels (FUN_004813b8's boolean
     * per dword, kept as one visibility byte each). */
    uint32_t tflag = rd32(&c, end);
    if (tflag == 0) {
        uint32_t mw = rd32(&c, end), mh = rd32(&c, end);
        if (mw == w && mh == h && (uint64_t)(end - c) >= (uint64_t)mw * mh * 4) {
            out->mask = malloc((size_t)mw * mh);
            if (!out->mask) return TWIN_E_ALLOC;
            for (uint32_t p = 0; p < mw * mh; p++) {
                const uint8_t *d = c + (size_t)p * 4;
                out->mask[p] = (d[0] | (d[1] << 8) | (d[2] << 16) |
                                ((uint32_t)d[3] << 24)) != 0;
            }
            c += (size_t)mw * mh * 4;
        }
    }

    out->width = w;
    out->height = h;
    out->rgba = malloc((size_t)need);
    if (!out->rgba) return TWIN_E_ALLOC;
    /* Raw copy: the render wave settled the byte order against the
     * oracle capture (oracle-title-crop.bmp vs the boot render) — the
     * file's bytes are already the draw order (R,G,B,A); the earlier
     * BGRA swap inverted the sprites' red/blue. */
    memcpy(out->rgba, blob, (size_t)need);
    return TWIN_OK;
}

void twin_sprite_free(struct twin_sprite *s) {
    free(s->rgba);
    s->rgba = NULL;
}
