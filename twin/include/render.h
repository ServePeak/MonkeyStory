/* render.h — the twin's draw phase (the render wave's transcription).
 *
 * The wave transcribed FUN_005299c0 (the sprite funnel), FUN_004b1f34
 * (the background-layer blit) and FUN_00539e1c (the room clear). The
 * byte order and the draw-gate semantics were settled against the
 * oracle capture (docs/screenshots/oracle-title-crop.bmp): the file's
 * pixel bytes are the draw order; the draw test is the texture's
 * alpha alone; the record's mask is the collision state. */
#ifndef TWIN_RENDER_H
#define TWIN_RENDER_H

#include "sprite.h"

struct twin_draw_ctx; /* opaque; defined in render.c's users */

void twin_render_sprite(uint8_t *frame, const struct twin_sprite *spr,
                        const void *inst, double x, double y,
                        const void *ctx);
void twin_render_background_blit(uint8_t *frame, const struct twin_sprite *spr,
                                 int32_t subimage, double x, double y,
                                 void *ctx);
void twin_render_room_clear(uint8_t *frame, uint32_t room_colour_bgr);

#endif
