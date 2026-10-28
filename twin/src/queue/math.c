/* math.c - the M3 oracle's RNG: FUN_0040338c, transcribed.
 *
 * The decompile:
 *
 *   undefined4 FUN_0040338c(uint param_1)
 *   {
 *     DAT_00589008 = DAT_00589008 * 0x8088405 + 1;
 *     return (int)((ulonglong)param_1 * (ulonglong)DAT_00589008 >> 0x20);
 *   }
 *
 * DAT_00589008 is the runner's RNG state (one dword in the engine's
 * globals); the builtin `random(range)` and the DnD random actions all
 * funnel through this one LCG. The Rust port's World::random cites the
 * same address; test_math.c replays both against each other.
 */
#include "math_oracle.h"

uint32_t twin_rng_state; /* DAT_00589008 */

uint32_t twin_random(uint32_t range)
{
    twin_rng_state = twin_rng_state * 0x8088405u + 1u;
    return (uint32_t)((uint64_t)range * (uint64_t)twin_rng_state >> 32);
}
