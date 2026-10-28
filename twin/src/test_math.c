/* test_math.c - the M3 fixture generator.
 *
 * Emits the differential vectors the Rust port must match bit-exactly
 * (spec milestone M3: "bit-exact vs the twin on adversarial inputs").
 * Rows:
 *
 *   rng    <seed> <range> <out>
 *   blend  <sr> <sg> <sb> <sa> <mr> <mg> <mb> <ma> <dr> <dg> <db> <da>
 *          <outr> <outg> <outb> <outa>
 *
 * The blend rows drive the twin's real twin_px_blend (queue/render.c)
 * over a one-pixel scratch frame; the rng rows drive the real
 * FUN_0040338c transcription (queue/math.c).
 *
 * Usage: test_math OUT_PATH
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "math_oracle.h"
#include "boot.h"       /* TWIN_BACKBUFFER_W/H for the scratch frame */

/* queue/math.c defines the state (DAT_00589008) this suite seeds. */
extern uint32_t twin_rng_state;

int main(int argc, char **argv)
{
    if (argc < 2) {
        fprintf(stderr, "usage: %s OUT_PATH\n", argv[0]);
        return 1;
    }
    FILE *out = fopen(argv[1], "w");
    if (!out) { perror(argv[1]); return 1; }

    /* --- RNG rows: seed sweeps over the adversarial ranges ----------- */
    static const uint32_t seeds[]  = { 0u, 1u, 2u, 0xdeadbeefu, 0xffffffffu };
    static const uint32_t ranges[] = { 0u, 1u, 2u, 255u, 65535u, 0x7fffffffu, 0xffffffffu };
    for (size_t s = 0; s < sizeof(seeds)/sizeof(*seeds); s++)
        for (size_t r = 0; r < sizeof(ranges)/sizeof(*ranges); r++) {
            twin_rng_state = seeds[s];
            uint32_t got = twin_random(ranges[r]);
            fprintf(out, "rng\t%u\t%u\t%u\n", seeds[s], ranges[r], got);
        }
    /* A 100k-row seeded walk over the mid and extreme ranges: the LCG's
     * low bits are weak, so these rows pin the scaling path the builtin
     * `random` actually exercises. */
    twin_rng_state = 1;
    for (uint32_t i = 0; i < 100000u; i++) {
        uint32_t range = ranges[twin_random(6)];
        uint32_t before = twin_rng_state; /* the state the replay seeds */
        uint32_t got = twin_random(range);
        fprintf(out, "rng\t%u\t%u\t%u\n", before, range, got);
    }

    /* --- Blend rows -------------------------------------------------- */
    /* Scratch frame: one pixel at (0,0), pre-set to the destination
     * colour each row, then blended and read back. */
    static uint8_t frame[(size_t)TWIN_BACKBUFFER_W * TWIN_BACKBUFFER_H * 4];

    /* Tier 1: LCG-drawn full-range tuples (deterministic walk). */
    for (uint32_t i = 0; i < 4096u; i++) {
        twin_rng_state = i * 0x9e3779b9u + 7u;
        uint8_t v[12];
        for (int c = 0; c < 12; c++)
            v[c] = (uint8_t)twin_random(256u);
        struct twin_rgba src = { v[0], v[1], v[2], v[3] };
        struct twin_rgba mod = { v[4], v[5], v[6], v[7] };
        struct twin_rgba dst = { v[8], v[9], v[10], v[11] };
        memset(frame, 0, sizeof(frame));
        frame[0] = dst.r; frame[1] = dst.g; frame[2] = dst.b; frame[3] = dst.a;
        twin_px_blend(frame, 0u, 0u, src, mod);
        fprintf(out,
            "blend\t%u %u %u %u\t%u %u %u %u\t%u %u %u %u\t%u %u %u %u\n",
            v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7],
            v[8], v[9], v[10], v[11],
            frame[0], frame[1], frame[2], frame[3]);
    }

    /* Tier 2: colour-corner grid at opaque sprite alpha — every source
     * x mod colour combination at the channel extremes, one fixed
     * destination. 3^6 = 729 rows. */
    static const uint8_t tri[3] = { 0x00, 0x7f, 0xff };
    for (int sr = 0; sr < 3; sr++)
    for (int sg = 0; sg < 3; sg++)
    for (int sb = 0; sb < 3; sb++)
    for (int mr = 0; mr < 3; mr++)
    for (int mg = 0; mg < 3; mg++)
    for (int mb = 0; mb < 3; mb++) {
        struct twin_rgba src = { tri[sr], tri[sg], tri[sb], 255u };
        struct twin_rgba mod = { tri[mr], tri[mg], tri[mb], 255u };
        struct twin_rgba dst = { 0x40, 0x80, 0xc0, 200u };
        memset(frame, 0, sizeof(frame));
        frame[0] = dst.r; frame[1] = dst.g; frame[2] = dst.b; frame[3] = dst.a;
        twin_px_blend(frame, 0u, 0u, src, mod);
        fprintf(out,
            "blend\t%u %u %u %u\t%u %u %u %u\t%u %u %u %u\t%u %u %u %u\n",
            src.r, src.g, src.b, src.a, mod.r, mod.g, mod.b, mod.a,
            dst.r, dst.g, dst.b, dst.a,
            frame[0], frame[1], frame[2], frame[3]);
    }

    /* Tier 3: alpha corners (0/1/127/254/255 source x mod) over one
     * mid-tone tuple — the boundary rows the sweep's random draw may
     * under-sample: 25 rows. */
    static const uint8_t aa[5] = { 0u, 1u, 127u, 254u, 255u };
    for (int i = 0; i < 5; i++)
    for (int j = 0; j < 5; j++) {
        struct twin_rgba src = { 0x40, 0x80, 0xc0, aa[i] };
        struct twin_rgba mod = { 0x40, 0x80, 0xc0, aa[j] };
        struct twin_rgba dst = { 0x40, 0x80, 0xc0, 200u };
        memset(frame, 0, sizeof(frame));
        frame[0] = dst.r; frame[1] = dst.g; frame[2] = dst.b; frame[3] = dst.a;
        twin_px_blend(frame, 0u, 0u, src, mod);
        fprintf(out,
            "blend\t%u %u %u %u\t%u %u %u %u\t%u %u %u %u\t%u %u %u %u\n",
            src.r, src.g, src.b, src.a, mod.r, mod.g, mod.b, mod.a,
            dst.r, dst.g, dst.b, dst.a,
            frame[0], frame[1], frame[2], frame[3]);
    }

    fclose(out);
    return 0;
}
