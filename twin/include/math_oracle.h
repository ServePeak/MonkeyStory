/* math_oracle.h - the M3 differential suite's oracle surface.
 *
 * The twin is the oracle; the port must match it bit-exactly. These two
 * functions are the surface the fixture generator replays.
 */
#ifndef TWIN_MATH_ORACLE_H
#define TWIN_MATH_ORACLE_H

#include <stdint.h>

/* The twin's RGBA pixel. */
struct twin_rgba { uint8_t r, g, b, a; };

/* FUN_0040338c: the runner's LCG. state = state * 0x8088405 + 1;
 * returns (range * state) >> 32. */
uint32_t twin_random(uint32_t range);

/* One blended pixel write into the frame buffer (queue/render.c).
 * The exact arithmetic the port's blit path must reproduce. */
void twin_px_blend(uint8_t *frame, uint32_t x, uint32_t y,
                   struct twin_rgba src, struct twin_rgba mod);

#endif /* TWIN_MATH_ORACLE_H */
