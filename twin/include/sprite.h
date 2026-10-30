/* sprite.h — the twin's sprite decode (FUN_004a6000/FUN_00488708). */
#ifndef TWIN_SPRITE_H
#define TWIN_SPRITE_H

#include "contracts.h"

struct twin_sprite {
    uint32_t width;
    uint32_t height;
    uint32_t origin_x;
    uint32_t origin_y;
    uint8_t *rgba;   /* width*height*4, decoded first frame */
    uint8_t *mask;   /* width*height, per-pixel visibility (the
                      * record's first mask; NULL when the record has
                      * none — the draw then tests the raw alpha) */
};

twin_status twin_sprite_decode(const uint8_t *body, uint32_t len,
                               struct twin_sprite *out);
uint32_t rd32(const uint8_t **c, const uint8_t *end);
twin_status twin_background_decode(const uint8_t *body, uint32_t len,
                                   struct twin_sprite *out);
void twin_sprite_free(struct twin_sprite *s);

#endif
