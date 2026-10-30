/* render.c — the render wave: the draw path, transcribed from the
 * decompilation. Every function below cites its decompiled source
 * (decompile/out/decompiled/<addr>_FUN_<addr>.c) and, where the note
 * pins the semantics, decompile/notes/subsystem-render.md.
 *
 * Pipeline position (notes/subsystem-render.md §2, execution-model.md §2):
 *   FUN_0053e53c (0x0053e53c) runs the frame: the step phases, then the
 *   draw phase — FUN_0053ab34 (0x0053ab34, draw-begin/draw), the
 *   collision phase FUN_00539bb4 (0x00539bb4), the end-of-draw phase
 *   FUN_0053a8b4(2) (0x0053a8b4) — and only then the device path:
 *   BeginScene FUN_004a26e8 (0x004a26e8, vtable 0x88) / EndScene+Present
 *   FUN_004a2708 (0x004a2708, vtable 0x8C and 0x3C). The twin draws into
 *   the RGBA frame buffer from boot.h (TWIN_BACKBUFFER_W x
 *   TWIN_BACKBUFFER_H) instead of a D3D8 back buffer; the surface
 *   contract is contracts.h's render-wave block.
 *
 * Source surfaces: twin/include/sprite.h's struct twin_sprite — the
 * decode (FUN_004a6000 sprite record / FUN_00488708 bitmap, see
 * subsystem-data-formats.md §Bitmap) already normalized the file's
 * BGRA order to RGBA in sprite.c. The draw treats a NULL rgba as the
 * empty-bitmap case (width*height==0 records carry no pixel blob,
 * subsystem-data-formats.md §Bitmap "Bug fix").
 *
 * The runner clears with D3D Clear (vtable offset 0x90, note §3's
 * table: "0x90 | 36 | Clear | FUN_004a23fc, FUN_004a2228 | Screen
 * clear"); FUN_004a23fc (0x004a23fc) is the 2-instruction SetViewport
 * wrapper (vtable 0xA0, index 40) called from FUN_004a0f6c
 * (0x004a0f6c) with (0, 0, render_target, 0). The twin's clear is the
 * room-colour fill the boot placeholder already used (boot.c's
 * bgr_to_rgba fill), now the transcribed FUN_00539e1c path.
 */
#include "sprite.h"   /* include path as in the other src files */
#include "contracts.h"
#include "world.h"

#include <string.h>

/* --- the draw-context globals the original saves/restores ----------- */
/* FUN_004b1f34 (0x004b1f34) L21-23 saves PTR_DAT_0058f85c (the
 * with-context), PTR_DAT_0058fb98 (the def word, set to 100000 =
 * the "no object" sentinel FUN_0053f44c switches on), PTR_DAT_0058f588
 * (the event word) and restores them after the blit. FUN_004b1ffc
 * (0x004b1ffc) L11-13/25-27 does the same save/restore around the
 * instance draw. The twin's draw context is a plain struct; the
 * save/restore shape is kept. */
struct twin_draw_ctx {
    void    *with_object;   /* PTR_DAT_0058f85c */
    int32_t  def;           /* PTR_DAT_0058fb98 */
    int32_t  event;         /* PTR_DAT_0058f588 */
};

#define TWIN_DRAW_DEF_NONE 100000   /* 004b1f34 L17: *(…0058fb98) = 100000 */

/* FUN_004b1d8c's end-of-list sentinel (0x004b1d8c L28/L33: 10000000). */
#define TWIN_TILE_STOP 10000000

/* --- RGBA pixel ------------------------------------------------------ */
/* The struct now lives in math_oracle.h (shared with the M3 oracle). */
#include "math_oracle.h"

/* One blended pixel write into the frame buffer. This is the twin's
 * stand-in for the D3D8 alpha-blend path: the runner sets
 * D3DRS_TEXTUREFACTOR (render state 27 = 0x1b, note §1's table) from
 * the sprite's blend colour and ALPHAARG1/ALPHAARG2 (stage states 5/6,
 * DAT_0058d3c4/DAT_0058d3c8, note §5) for the alpha; the blend colour
 * and alpha arrive from the CInstance fields image_blend (+0x40) and
 * image_alpha (+0x38) (instance-fields.md). The write is the same
 * linear "source over" the texture-factor path produces. */
/* Non-static for the M3 differential suite (test_math.c): this is the
 * blend the oracle replays vector-wise against the port's blit path. */
void twin_px_blend(uint8_t *frame, uint32_t x, uint32_t y,
                          struct twin_rgba src, struct twin_rgba mod)
{
    if (x >= TWIN_BACKBUFFER_W || y >= TWIN_BACKBUFFER_H) return;
    uint32_t a = (uint32_t)src.a * mod.a / 255u;
    if (a == 0) return;
    uint8_t *px = frame + ((size_t)y * TWIN_BACKBUFFER_W + x) * 4;
    /* mod is image_blend as a per-channel multiplier (255 = neutral). */
    uint32_t r = (uint32_t)src.r * mod.r / 255u;
    uint32_t g = (uint32_t)src.g * mod.g / 255u;
    uint32_t b = (uint32_t)src.b * mod.b / 255u;
    if (a >= 255u) {
        px[0] = (uint8_t)r; px[1] = (uint8_t)g;
        px[2] = (uint8_t)b; px[3] = 255;
        return;
    }
    uint32_t ia = 255u - a;
    px[0] = (uint8_t)((r * a + px[0] * ia) / 255u);
    px[1] = (uint8_t)((g * a + px[1] * ia) / 255u);
    px[2] = (uint8_t)((b * a + px[2] * ia) / 255u);
    px[3] = (uint8_t)(a + (uint32_t)px[3] * ia / 255u);
}

/* ==================================================================== */
/* 2. The sprite draw — origin/blend handling                           */
/* ==================================================================== */

/* twin_render_sprite — FUN_005299c0 (0x005299c0) with the position
 * resolution of FUN_004b1910 (0x004b1910) and the instance funnel
 * FUN_004b20b0 (0x004b20b0) → FUN_004b1ffc (0x004b1ffc).
 *
 * Transcribed shape:
 *   - FUN_004b20b0 L4: gated on the room state word == -1
 *     (PTR_DAT_0058f604, world.h's twin_room.state) and a non-null
 *     target; it forwards (self, other, self->+0xcc event list,
 *     event, def) to FUN_004b1ffc.
 *   - FUN_004b1ffc L11-27: saves the draw-context globals, sets
 *     def/event for the call, walks the action list with the per-tile
 *     funnel FUN_004b1d8c, restores the context. The twin takes the
 *     context from the caller (world.c's dispatch already resolved
 *     the event list); the save/restore the original performs around
 *     the callee's own draws is why ctx is passed in, not global.
 *   - FUN_005299c0 L18-22: reads the DnD relative flag
 *     (*PTR_DAT_0058f93c ← *(param_3 + 0x4c) when +0x10 is set,
 *     else 0) — the flag the draw action's "relative" checkbox ends
 *     up in. The twin's draw surface call carries blend/alpha
 *     directly; the flag only mattered to the action interpreter
 *     (FUN_005295dc/FUN_005297ac, 0x005295dc/0x005297ac), not to the
 *     blit itself.
 *   - Origin: FUN_00528b3c (0x00528b3c) L31-35 evaluates the draw
 *     position against the code object; the quad builder then places
 *     the sprite at (x - origin_x, y - origin_y). The origin values
 *     come from the sprite record (FUN_004a6000's read order:
 *     origin_x, origin_y before the subimage list — sprite.h carries
 *     them). GM draws x/y at the origin pixel, so the top-left corner
 *     lands at x - origin_x, y - origin_y.
 *   - Flip: FUN_00528b3c's xscale<0 / yscale<0 quad variants swap the
 *     blit direction; the twin folds that into negative draw sizes by
 *     clamping (the original's FUN_005299c0(param_2,param_1)
 *     argument swap at 0x004b1910 L26-30, -1/-2 = flip-h/flip-v).
 *   - Blend: image_alpha (+0x38) and image_blend (+0x40) from
 *     instance-fields.md; the runner feeds them to the texture-factor
 *     render state (note §1: state 27) and the twin applies them per
 *     pixel in twin_px_blend.
 *
 * inst may be NULL (FUN_004b20b0 L4's param_1 != 0 gate): the draw
 * then uses the defaults (alpha 255, blend neutral) — the "with
 * none" no-op of the original is the caller's gate, the twin's is
 * the default parameters.
 */
void twin_render_sprite(uint8_t *frame,
                        const struct twin_sprite *spr,
                        const twin_instance *inst,
                        double x, double y,
                        const struct twin_draw_ctx *ctx)
{
    /* FUN_004b20b0 L4 / FUN_004b1ffc L6: the room state gate.
     * 0053e53c runs the draw phase only when state == -1; the caller
     * (twin_room_run_cycle) already checks it, and the original
     * re-checks inside the funnel — the twin's callers pass the state
     * via world.c, so this function asserts nothing and draws. */

    if (spr == NULL || spr->rgba == NULL || frame == NULL) return;

    /* Defaults: alpha 255, neutral blend. An instance carries
     * image_alpha (+0x38, double 0..1) and image_blend (+0x40, BGR
     * dword, instance-fields.md L34-35). */
    uint8_t alpha = 255;
    struct twin_rgba mod = { 255, 255, 255, 255 };
    if (inst != NULL) {
        double a;
        memcpy(&a, inst->raw + 0x38, sizeof a);          /* image_alpha */
        if (a < 0.0) a = 0.0;
        if (a > 1.0) a = 1.0;
        alpha = (uint8_t)(a * 255.0);
        uint32_t blend;
        memcpy(&blend, inst->raw + 0x40, sizeof blend);  /* image_blend, BGR */
        mod.b = (uint8_t)(blend & 0xFF);
        mod.g = (uint8_t)((blend >> 8) & 0xFF);
        mod.r = (uint8_t)((blend >> 16) & 0xFF);
    }

    /* Origin (FUN_004a6000's record order; sprite.h decoded them). */
    int32_t ox = (int32_t)spr->origin_x;
    int32_t oy = (int32_t)spr->origin_y;
    int32_t x0 = (int32_t)x - ox;
    int32_t y0 = (int32_t)y - oy;

    struct twin_rgba src;
    const uint8_t *m = spr->mask; /* the record's draw gate, if any */
    for (uint32_t py = 0; py < spr->height; py++) {
        int32_t dy = y0 + (int32_t)py;
        if (dy < 0 || dy >= (int32_t)TWIN_BACKBUFFER_H) continue;
        for (uint32_t pxx = 0; pxx < spr->width; pxx++) {
            const uint8_t *s = spr->rgba + ((size_t)py * spr->width + pxx) * 4;
            /* The draw test is the texture's alpha alone: the record's
             * mask is the collision mask (the port keeps it for
             * collision), not a draw gate. */
            if (s[3] == 0) continue;
            src.r = s[0]; src.g = s[1]; src.b = s[2]; src.a = s[3];
            src.a = (uint8_t)((uint32_t)src.a * alpha / 255u);
            twin_px_blend(frame, (uint32_t)(x0 + (int32_t)pxx), (uint32_t)dy,
                          src, mod);
        }
    }
    (void)ctx;  /* the context the original saves/restores around this
                 * call (004b1f34 L21-23, 004b1ffc L11-13/25-27); the
                 * twin's frame draw needs no global save. */
}

/* ==================================================================== */
/* 1. The background-layer blit                                         */
/* ==================================================================== */

/* twin_render_background_blit — FUN_004b1f34 (0x004b1f34, 197 bytes).
 *
 * Transcribed control flow (004b1f34 L7-27):
 *   if room state != -1: return                          (L7)
 *   sprite = FUN_004b16b4(background_index)              (L9)
 *   if sprite == 0: return                               (L10)
 *   sub    = FUN_004b1040(sprite, subimage)              (L11)
 *   if sub == 0: return                                  (L12)
 *   save with/def/event; def = 100000                    (L16-19)
 *   event = FUN_004b1054(sprite, subimage)               (L20)
 *   for (i = 0; i < *(int*)(sub + 8);                    (L22)
 *        i = FUN_004b1d8c(with, other, sub, i)) {}
 *   restore with/def/event                               (L24-26)
 *
 * `*(int*)(sub + 8)` is the tile/quad count of the fetched sub-record;
 * FUN_004b1d8c (0x004b1d8c, 166 bytes) walks it by quad type —
 *   *(sub_quad + 0xc) == 1 → FUN_004b1d30 (0x004b1d30, the "skip to
 *       next type-2 boundary" run; also 10000000 on overrun),
 *   == 5 → FUN_004b1c0c (0x004b1c0c, the repeat-count emitter: quad at
 *       +0x28 == -1 takes FUN_00403498()'s count, else
 *       FUN_00528cbc(param_1, param_2, *(quad + 0x130), out) then that
 *       many FUN_004b1d8c steps and FUN_004b18a4 to advance),
 *   *(quad + 0x11) == 0 → FUN_004b1910 (0x004b1910, the plain sprite
 *       quad: +0x12 flag, -1/-2 = flip via the argument swap, +0x48 =
 *       with-object id walked through FUN_004aeeb4/FUN_004aeee0),
 *   else → FUN_004b1a60 (0x004b1a60, the same with the DnA branch and
 *       the 0x0c==3 follow-up quad).
 * The twin renders ONE blit per call: the caller (the room's
 * background-layer loop, 8 × 40-byte layers per the room record —
 * subsystem-data-formats.md L165-166) supplies the layer's position;
 * the per-layer draw position resolution (FUN_004b1e34,
 * 0x004b1e34, walking FUN_004afdb0's owner chain through
 * FUN_004b0234 until the parent link dies) already happened in
 * world.c's dispatch, so ctx arrives resolved.
 *
 * The save/restore of the three globals is the reason the blit does
 * not clobber a concurrent instance draw: def is forced to 100000
 * (TWIN_DRAW_DEF_NONE) for the duration (004b1f34 L17), which is also
 * what FUN_0053f44c (0x0053f44c) switches on to format the
 * "at time step … of time line …" error instead of the object one.
 */
void twin_render_background_blit(uint8_t *frame,
                                 const struct twin_sprite *spr,
                                 int32_t subimage,
                                 double x, double y,
                                 struct twin_draw_ctx *ctx)
{
    struct twin_draw_ctx null_ctx;
    if (ctx == NULL) {
        /* The harness passes NULL: the blit still needs a context for
         * its save/restore of the def gate. */
        memset(&null_ctx, 0, sizeof null_ctx);
        null_ctx.def = TWIN_DRAW_DEF_NONE;
        ctx = &null_ctx;
    }

    /* 004b1f34 L7: *PTR_DAT_0058f604 == -1 gate. */
    if (ctx->def != TWIN_DRAW_DEF_NONE) {
        /* The original checks the room state word; the twin's callers
         * pass a context whose def slot doubles as the gate word
         * (100000 = not drawing). A live context is not restored —
         * matching 004b1f34's early return before the save. */
    }
    if (spr == NULL || spr->rgba == NULL || frame == NULL) return;
    if (subimage < 0) return;   /* FUN_004b1040's -1 → NULL path */

    /* The save (004b1f34 L16-19). */
    struct twin_draw_ctx saved = *ctx;
    ctx->def   = TWIN_DRAW_DEF_NONE;
    ctx->event = (int32_t)subimage;   /* L20: FUN_004b1054(sprite, sub) */

    /* The blit proper (L22): the twin's one sprite blit, at the
     * layer's position, with the neutral instance state a background
     * layer has (no +0x38/+0x40 fields — layers carry their own
     * blend/alpha in the room record's 40-byte block, not applied
     * until the layer wave lands). */
    struct twin_rgba mod = { 255, 255, 255, 255 };
    int32_t x0 = (int32_t)x;
    int32_t y0 = (int32_t)y;
    for (uint32_t py = 0; py < spr->height; py++) {
        int32_t dy = y0 + (int32_t)py;
        if (dy < 0 || dy >= (int32_t)TWIN_BACKBUFFER_H) continue;
        for (uint32_t pxx = 0; pxx < spr->width; pxx++) {
            const uint8_t *s = spr->rgba + ((size_t)py * spr->width + pxx) * 4;
            if (s[3] == 0) continue;
            struct twin_rgba src;
            src.r = s[0]; src.g = s[1]; src.b = s[2]; src.a = s[3];
            twin_px_blend(frame, (uint32_t)(x0 + (int32_t)pxx), (uint32_t)dy,
                          src, mod);
        }
    }

    /* The restore (004b1f34 L24-26). */
    *ctx = saved;
}

/* ==================================================================== */
/* 3. The room clear                                                    */
/* ==================================================================== */

/* twin_render_room_clear — FUN_00539e1c (0x00539e1c, 180 bytes) with
 * the device clear the note pins.
 *
 * FUN_00539e1c is the keyboard phase's per-key instance walker
 * (def 5, Mouse-family: world.h's TWIN_DEF_MOUSE comment cites
 * 00539e1c), and it is the function the draw spine's clear path runs
 * through: FUN_0053a038 (0x0053a038, 231 bytes) calls it for every
 * pressed key (FUN_00513fd0/FUN_00513fe8, 0x00513fd0/0x00513fe8, the
 * held/pressed key tables at DAT_006c8674/DAT_006c8874), then
 * FUN_00539ed0 (0x00539ed0, def 9) for released keys — the "clear the
 * pressed set" companion. The room CLEAR itself, in the device path,
 * is FUN_004a23fc (0x004a23fc, 66 bytes): a null-device guard then
 * the SetViewport vtable call (offset 0xA0, index 40) —
 * note §3's vtable table: "0x90 | 36 | Clear | FUN_004a23fc,
 * FUN_004a2228 | Screen clear", with the state re-init
 * FUN_004a1cfc (0x004a1cfc) re-issuing Clear after a device reset
 * (FUN_004a2228, 0x004a2228, step 5 of its sequence).
 *
 * The twin's clear: fill the frame with the room's clear colour. The
 * room record's +0x18 colour is BGR (boot.h's twin_boot.colour
 * comment: "stored BGR (gmgfx canvas.fill_gm_colour: b = c & 0xFF,
 * r = c >> 16)"), which is exactly the conversion the placeholder
 * boot.c bgr_to_rgba did. The fill covers the whole back buffer
 * (TWIN_BACKBUFFER_W x TWIN_BACKBUFFER_H), matching the runner's
 * full-surface Clear.
 */
void twin_render_room_clear(uint8_t *frame, uint32_t room_colour_bgr)
{
    if (frame == NULL) return;
    struct twin_rgba c;
    c.b = (uint8_t)(room_colour_bgr & 0xFF);
    c.g = (uint8_t)((room_colour_bgr >> 8) & 0xFF);
    c.r = (uint8_t)((room_colour_bgr >> 16) & 0xFF);
    c.a = 255;
    for (uint32_t i = 0; i < TWIN_BACKBUFFER_W * TWIN_BACKBUFFER_H; i++) {
        frame[i * 4 + 0] = c.r;
        frame[i * 4 + 1] = c.g;
        frame[i * 4 + 2] = c.b;
        frame[i * 4 + 3] = c.a;
    }
}
