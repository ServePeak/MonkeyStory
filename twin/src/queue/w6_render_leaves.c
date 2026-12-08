/* w6_render_leaves.c — wave 6's near note:render leaf batch (twin model).
 *
 * Ten functions transcribed from decompile/out/decompiled/, each cited
 * to its address. Substitutions only (the w5_exec_model conventions):
 *   undefined4 -> uint32_t/int32_t (arithmetic/pointer per use),
 *   undefined1 -> uint8_t, undefined2 -> uint16_t, uint -> uint32_t,
 *   char -> int8_t, code -> the `code` callable typedef, float10 ->
 *   long double; Ghidra paired-undefined4 doubles (CONCAT44/SUB84) are
 *   the marked real double/long double locals; the FS:[0] frame chain
 *   and Ghidra's extraout/spill registers are dropped. The _DAT_ prefix
 *   names are the decompile's own; their values come from the PE image
 *   (decompile/MonkeyStoryv400.pe.bin, .text/.data bytes, cited inline).
 * Multi-shape calls the decompile shows with varying arity (FUN_00403498,
 * the x87 st0 <-> edx:eax conversion helper; the device vtable calls) are
 * extern'd unprototyped, as the binary calls them.
 * Control flow is otherwise the decompile's, exactly.
 */

#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <math.h>

/* Ghidra's `code`: any callable. */
typedef void code;
/* vtable-call forms: Delphi virtual-method slots (the w3_engine_a idiom). */
typedef int32_t (*eax_fn)();
typedef double  (*st_fn)();

/* --- in-batch prototypes (defined below) ---------------------------- */

char FUN_004a3364(int32_t param_1);                    /* 0x004a3364 (out-of-batch, cited) */
void FUN_004a360c(uint32_t param_1, uint32_t param_2,
                  uint32_t param_3, double param_4, double param_5,
                  double param_6, double param_7, double param_8,
                  double param_9, double param_10, double param_11,
                  double param_12, double param_13, double param_14);
void FUN_004a376c(uint32_t param_1, uint32_t param_2,
                  uint32_t param_3, double param_4, double param_5,
                  double param_6, double param_7, double param_8,
                  double param_9, double param_10, double param_11,
                  double param_12, double param_13, double param_14,
                  double param_15, double param_16, double param_17,
                  double param_18);
void FUN_0049b6b4(int32_t param_1, int32_t param_2,
                  uint32_t *param_3, uint32_t *param_4);
int32_t FUN_004a3124(int32_t param_1, int32_t param_2);

/* --- out-of-batch callees (cited addresses/signatures) --------------- */

/* FUN_004a3364 @ 0x004a3364 (34 B): layer-slot validity: -1 < id < DAT_0058d3d0
 * and the +0x14 byte set; returns CONCAT31((id*3)>>8, 1) = 1. */
extern char FUN_004a3364(int32_t param_1);
/* FUN_00403498 @ 0x00403498 (44 B): the x87 edx:eax helper — fild qword[esp],
 * wait, pop eax/edx; returns its 64-bit argument with st0 = (double)arg.
 * The decompile shows it with varying arity; the binary calls it unprototyped. */
extern uint32_t FUN_00403498();
/* FUN_00403454 @ 0x00403454 (13 B): fsin of the pushed tbyte (fld tbyte[ebp+8],
 * fsin, wait, ret 0xC). The decompile renders it as a no-arg call. */
extern void FUN_00403454(void);
/* FUN_00403444 @ 0x00403444 (13 B): fcos of the pushed tbyte. */
extern void FUN_00403444(void);
/* FUN_004069fc @ 0x004069fc (145 B): the 64-bit absolute value
 * (sar/xor/sub pairs, idiv tail); args in edx:eax. */
extern int32_t FUN_004069fc();   /* 0x004069fc: the 64-bit absolute (unprototyped: the decompile's edx:eax shape) */
/* FUN_00407610 @ 0x00407610 (21 B): the Delphi object free (Release). */
extern int32_t *FUN_00407610(int32_t *param_1);
/* FUN_00407684 @ 0x00407684 (11 B): the vtable +4 free (Free/Release). */
extern void FUN_00407684(int32_t *param_1);
/* FUN_00402d98 @ 0x00402d98 (27 B): the memory allocator (GetMem). */
extern int32_t FUN_00402d98(int32_t size, int32_t size_hi);
/* FUN_00402db4 @ 0x00402db4 (23 B): the memory free (FreeMem). */
extern void FUN_00402db4(int32_t ptr);
/* FUN_00406f20 @ 0x00406f20: the dynamic-array resize (list, filler, flag, n). */
extern void FUN_00406f20(void *list, void *filler, int32_t flag, int32_t n);
/* FUN_0045303c @ 0x0045303c (24 B): the surface's width getter
 * (vtable +0x44 into auStack_14, returns uStack_c). */
extern int32_t FUN_0045303c(int32_t *param_1);
/* FUN_00453080 @ 0x00453080 (24 B): the surface's height getter (same shape). */
extern int32_t FUN_00453080(int32_t *param_1);
/* FUN_00469eb4 @ 0x00469eb4: the video-mode select (obj, mode). */
extern void FUN_00469eb4(int32_t *param_1, int8_t param_2);
/* FUN_00469cb4 @ 0x00469cb4 (235 B): the window-style/size apply (obj, flag). */
extern void FUN_00469cb4(int32_t param_1, int8_t param_2);
/* FUN_00468c8c @ 0x00468c8c (31 B): the window width getter. */
extern int32_t FUN_00468c8c(int32_t param_1);
/* FUN_00468cac @ 0x00468cac (28 B): the window height getter. */
extern int32_t FUN_00468cac(int32_t param_1);
/* FUN_00419e08 @ 0x00419e08: the dirty-rect union (l, t, r, b, rect). */
extern void FUN_00419e08(int32_t l, int32_t t, int32_t r, void *rect,
                         int32_t b);
/* FUN_00453000 @ 0x00453000: the rect publish (obj, rect). */
extern void FUN_00453000(int32_t *param_1, void *param_2);
/* FUN_0046e5b4 / FUN_0046e5a8: the Screen surface width/height getters. */
extern uint32_t FUN_0046e5b4(uint32_t screen);
extern uint32_t FUN_0046e5a8(uint32_t screen);
/* orphan_004a3334 @ 0x004a3334 (9 B): the empty frame-chain orphan (ret). */
extern void orphan_004a3334(void);
/* orphan_004a3764 / orphan_004a38c4: FUN_004a360c/FUN_004a376c's frame-chain
 * orphans (the decompile's exception-filter neighbours). */
extern void orphan_004a3764(void);
extern void orphan_004a38c4(void);
/* thunk_FUN_004051c4 @ 0x004051c4: the frame's cleanup thunk. */
extern void thunk_FUN_004051c4(void);

/* Ghidra's CONCAT44(hi, lo): the 64-bit word whose high dword is `hi`
 * and low dword is `lo` (rendered as a helper, not a Ghidra primitive). */
static uint64_t CONCAT44(uint32_t hi, uint32_t lo) {
    return ((uint64_t)hi << 32) | (uint64_t)lo;
}

/* --- engine-state globals (each cites its data.csv row) -------------- */

extern void *DAT_006c7320;   /* 0x006c7320: the layer-table pointer (0x18-byte slots) */
extern uint32_t DAT_006c7324;   /* 0x006c7324: the vertex stream (6 x 0x10 bytes) */
extern uint32_t DAT_006c7328;
extern uint32_t DAT_006c732c;
extern uint32_t DAT_006c7330;
extern uint32_t DAT_006c7334;
extern uint32_t DAT_006c7338;
extern uint32_t DAT_006c733c;
extern uint32_t DAT_006c7340;
extern uint32_t DAT_006c7344;
extern uint32_t DAT_006c7348;
extern uint32_t DAT_006c734c;
extern uint32_t DAT_006c7350;
extern uint32_t DAT_006c7354;
extern uint32_t DAT_006c7358;
extern uint32_t DAT_006c735c;
extern uint32_t DAT_006c7360;
extern uint32_t DAT_006c7364;
extern uint32_t DAT_006c7368;
extern uint32_t DAT_006c736c;
extern uint32_t DAT_006c7370;
extern uint32_t DAT_006c7374;
extern uint32_t DAT_006c7378;
extern uint32_t DAT_006c737c;
extern uint32_t DAT_006c7380;
extern void *PTR_DAT_0058fbe4;   /* 0x0058fbe4 -> 0x0058d388 (the D3D device) */
extern void *PTR_DAT_0058f820;   /* 0x0058f820 -> 0x00593894 (D3DXCheckTextureRequirements) */
extern void *PTR_DAT_0058fc14;   /* 0x0058fc14 -> 0x00593898 (D3DXCreateTexture) */
extern void *PTR_DAT_0058f904;   /* 0x0058f904 -> 0x0058d360 (the z value, 0.0) */
extern void *PTR_DAT_0058f580;   /* 0x0058f580 -> 0x0059389c (D3DXLoadSurfaceFromMemory) */
extern void *PTR_DAT_0058fc50;   /* 0x0058fc50 (the Screen object) */
extern void *PTR_DAT_004a2f88;   /* 0x004a2f88 -> 0x004a2f8c (the layer-table nil filler) */
extern int32_t DAT_0058d300;     /* 0x0058d300 (video-mode flag, init 1) */
extern int32_t DAT_0058d308;     /* 0x0058d308 (the fullscreen override, init 0) */
extern int32_t DAT_0058d30c;     /* 0x0058d30c (the windowed flag, init 1) */
extern int32_t DAT_0058d304;     /* 0x0058d304 (the resize flag, init 1) */
extern int32_t DAT_0058d310;     /* 0x0058d310 (the x indent) */
extern int32_t DAT_0058d314;     /* 0x0058d314 (the y indent) */
extern int32_t DAT_0058d318;     /* 0x0058d318: 640 (the max page width) */
extern int32_t DAT_0058d31c;     /* 0x0058d31c: 480 (the max page height) */
extern int32_t *DAT_0058d2fc;    /* 0x0058d2fc: the texture-page object */
extern int32_t DAT_0058d320;     /* 0x0058d320: 640 (the page width) */
extern int32_t DAT_0058d324;     /* 0x0058d324: 480 (the page height) */
extern uint32_t DAT_0058d328;    /* 0x0058d328: 0 (the last page ratio, low dword) */
extern uint32_t DAT_0058d32c;    /* 0x0058d32c: 0x3ff00000 (the ratio high dword) */
extern int32_t DAT_0058d330;     /* 0x0058d330 (the video-mode-busy flag) */
extern int32_t DAT_0058d3d0;     /* 0x0058d3d0 (the layer count) */
extern uint8_t DAT_00593904[];    /* 0x00593904: the drawing-surface table (0x50-byte entries) */

/* Ghidra's extraout_EDX: the high half of FUN_00403498's 64-bit return. */
static int32_t extraout_EDX = 0;

/* --- image constants (byte-verified in .text; cited) ----------------- */
/* _DAT_004a4040 / _DAT_004a3d6c: 255.0f (bytes 00 00 7f 43). */
#define _DAT_004a4040  (255.0f)
#define _DAT_004a3d6c  (255.0f)
/* _DAT_004a4044 / _DAT_004a3d70: 0.0f (dwords 00000000). */
#define _DAT_004a4044  (0.0f)
#define _DAT_004a3d70  (0.0f)
/* _DAT_004a4048 / _DAT_004a3d78: 0.001 as an x87 tbyte
 * (bytes 3b df 4f 8d 97 6e 12 83 f5 3f). */
#define _DAT_004a4048  (0.001L)
#define _DAT_004a3d78  (0.001L)
/* _DAT_004a3d74: 0.5f (bytes 00 00 00 3f). */
#define _DAT_004a3d74  (0.5f)
/* _DAT_0049b8b0: the float dword the 49b6b4 prologue fcomp's
 * (d81d b0b84900 at 0x0049b6eb; bytes 00000000 = 0.0f). */
#define _DAT_0049b8b0  (0.0f)
/* _DAT_0049bb9c: the float dword the 49b9cc prologue fcomp's
 * (d81d 9cbb4900 at 0x0049ba17; bytes 00000000 = 0.0f). */
#define _DAT_0049bb9c  (0.0f)
/* _DAT_0049bba0: 0.01 as an x87 tbyte (db2d a0bb4900 at 0x0049ba8c;
 * bytes 0a d7 a3 70 3d 0a d7 a3 f8 3f). */
#define _DAT_0049bba0  (0.01L)
/* _DAT_0049bbac / _DAT_0049bbbc: 2.0f / 180.0f (the 49b9cc tail's
 * d835 acbb4900 / d835 bcbb4900). */
#define _DAT_0049bbac  (2.0f)
#define _DAT_0049bbbc  (180.0f)
/* _DAT_0049bbb0: pi as an x87 tbyte (db2d b0bb4900; bytes
 * 35 c2 68 21 a2 da 0f c9 00 40). */
#define _DAT_0049bbb0  (3.14159265358979323846L)

/* ==================================================================== */
/* FUN_004a2e18 @ 0x004a2e18  body 004a2e18-004a2f66  (335 B)           */
/* The tile layer's mask fill: for every cell whose +3 mask byte is     */
/* clear, copy the pixel from the first set neighbour (left, up, down,  */
/* right) and clear the mask byte. The record: +4 width, +8 height,     */
/* +0xc the cell pointer; each cell is 4 bytes, its +3 byte the mask.   */
/* ==================================================================== */
void FUN_004a2e18(int32_t param_1)
{
  int32_t iVar1;
  int32_t iVar2;
  int32_t iVar3;
  int32_t local_14;

  if ((param_1 != 0) && (local_14 = *(int32_t *)(param_1 + 8), -1 < local_14 + -1)) {
    iVar2 = 0;
    do {
      iVar3 = *(int32_t *)(param_1 + 4);
      if (-1 < iVar3 + -1) {
        iVar1 = 0;
        do {
          if (*(int8_t *)(*(int32_t *)(param_1 + 0xc) + 3 + (iVar2 * *(int32_t *)(param_1 + 4) + iVar1) * 4)
              == '\0') {
            if ((iVar1 < 1) ||
               (*(int8_t *)(*(int32_t *)(param_1 + 0xc) + -1 + (iVar2 * *(int32_t *)(param_1 + 4) + iVar1) * 4
                         ) == '\0')) {
              if ((iVar1 < *(int32_t *)(param_1 + 4) + -1) &&
                 (*(int8_t *)(*(int32_t *)(param_1 + 0xc) + 7 +
                           (iVar2 * *(int32_t *)(param_1 + 4) + iVar1) * 4) != '\0')) {
                *(uint32_t *)
                 (*(int32_t *)(param_1 + 0xc) + (iVar2 * *(int32_t *)(param_1 + 4) + iVar1) * 4) =
                     *(uint32_t *)
                      (*(int32_t *)(param_1 + 0xc) + 4 + (iVar2 * *(int32_t *)(param_1 + 4) + iVar1) * 4);
              }
              else if ((iVar2 < 1) ||
                      (*(int8_t *)(*(int32_t *)(param_1 + 0xc) + 3 +
                                ((iVar2 + -1) * *(int32_t *)(param_1 + 4) + iVar1) * 4) == '\0')) {
                if ((iVar2 < *(int32_t *)(param_1 + 8) + -1) &&
                   (*(int8_t *)(*(int32_t *)(param_1 + 0xc) + 3 +
                             ((iVar2 + 1) * *(int32_t *)(param_1 + 4) + iVar1) * 4) != '\0')) {
                  *(uint32_t *)
                   (*(int32_t *)(param_1 + 0xc) + (iVar2 * *(int32_t *)(param_1 + 4) + iVar1) * 4) =
                       *(uint32_t *)
                        (*(int32_t *)(param_1 + 0xc) + ((iVar2 + 1) * *(int32_t *)(param_1 + 4) + iVar1) * 4
                        );
                }
              }
              else {
                *(uint32_t *)
                 (*(int32_t *)(param_1 + 0xc) + (iVar2 * *(int32_t *)(param_1 + 4) + iVar1) * 4) =
                     *(uint32_t *)
                      (*(int32_t *)(param_1 + 0xc) + ((iVar2 + -1) * *(int32_t *)(param_1 + 4) + iVar1) * 4);
              }
            }
            else {
              *(uint32_t *)(*(int32_t *)(param_1 + 0xc) + (iVar2 * *(int32_t *)(param_1 + 4) + iVar1) * 4)
                   = *(uint32_t *)
                      (*(int32_t *)(param_1 + 0xc) + -4 + (iVar2 * *(int32_t *)(param_1 + 4) + iVar1) * 4);
            }
            *(uint8_t *)
             (*(int32_t *)(param_1 + 0xc) + 3 + (iVar2 * *(int32_t *)(param_1 + 4) + iVar1) * 4) = 0;
          }
          iVar1 = iVar1 + 1;
          iVar3 = iVar3 + -1;
        } while (iVar3 != 0);
      }
      iVar2 = iVar2 + 1;
      local_14 = local_14 + -1;
    } while (local_14 != 0);
  }
  return;
}

/* ==================================================================== */
/* FUN_0049ad1c @ 0x0049ad1c  body 0049ad1c-0049ae9b  (384 B)           */
/* The video-mode apply: select the mode (DAT_0058d300/0c/08 pick 0/1/2)*/
/* and the window style (DAT_0058d304/0c pick DAT_0049ae9c/aea4/aea0 —  */
/* the byte constants 0x0/0x7/0x3), read the window rect, union it with */
/* the indents (DAT_0058d310..31c), and publish (FUN_00453000). The     */
/* override path (DAT_0058d308) BeginScene's (vtable +0x88) instead.    */
/* ==================================================================== */
void FUN_0049ad1c(void)
{
  uint32_t uVar1;
  uint32_t uVar2;
  int32_t iVar3;
  int32_t iVar4;
  int32_t iVar5;
  int32_t iVar6;
  int32_t iStack_28;
  int32_t iStack_24;
  uint8_t auStack_20[16];

  DAT_0058d330 = 1;
  if (DAT_0058d308 == '\0') {
    if (DAT_0058d300 == '\0') {
      FUN_00469eb4((int32_t *)(intptr_t)DAT_0058d2fc,0);
    }
    else if (DAT_0058d30c == '\0') {
      FUN_00469eb4((int32_t *)(intptr_t)DAT_0058d2fc,1);
    }
    else {
      FUN_00469eb4((int32_t *)(intptr_t)DAT_0058d2fc,2);
    }
    if (DAT_0058d304 == '\0') {
      FUN_00469cb4((int32_t)(intptr_t)DAT_0058d2fc,0 /* DAT_0049ae9c = 0x0 */);
    }
    else if (DAT_0058d30c == '\0') {
      FUN_00469cb4((int32_t)(intptr_t)DAT_0058d2fc,3 /* DAT_0049aea4 = 0x3 */);
    }
    else {
      FUN_00469cb4((int32_t)(intptr_t)DAT_0058d2fc,7 /* DAT_0049aea0 = 0x7 */);
    }
    (*(eax_fn *)(*(int32_t *)DAT_0058d2fc + 0x40))(DAT_0058d2fc,&iStack_28);
    iVar3 = FUN_00468c8c((int32_t)(intptr_t)DAT_0058d2fc);
    iVar4 = (iVar3 - iStack_28) + DAT_0058d310;
    (*(eax_fn *)(*(int32_t *)DAT_0058d2fc + 0x40))(DAT_0058d2fc,&iStack_28);
    iVar3 = FUN_00468cac((int32_t)(intptr_t)DAT_0058d2fc);
    iVar5 = (iVar3 - iStack_24) + DAT_0058d314;
    iVar3 = FUN_0045303c(DAT_0058d2fc);
    iVar6 = (((int32_t *)DAT_0058d2fc)[0x12] - iVar3) + DAT_0058d318;
    iVar3 = FUN_00453080(DAT_0058d2fc);
    FUN_00419e08(iVar4,iVar5,iVar6 + iVar4,auStack_20,
                 (((int32_t *)DAT_0058d2fc)[0x13] - iVar3) + DAT_0058d31c + iVar5);
    FUN_00453000(DAT_0058d2fc,auStack_20);
  }
  else {
    FUN_00469eb4((int32_t *)(intptr_t)DAT_0058d2fc,0);
    uVar1 = FUN_0046e5b4(*(uint32_t *)PTR_DAT_0058fc50);
    uVar2 = FUN_0046e5a8(*(uint32_t *)PTR_DAT_0058fc50);
    (*(eax_fn *)(*(int32_t *)DAT_0058d2fc + 0x88))(DAT_0058d2fc,0,0,uVar2,uVar1);
  }
  DAT_0058d330 = 0;
  return;
}

/* ==================================================================== */
/* FUN_0049b6b4 @ 0x0049b6b4  body 0049b6b4-0049b8ad  (506 B)           */
/* The scaled-page draw offset: through the surface object's vtable     */
/* +0x40 twice (x then y), branch on the last-page ratio                */
/* (CONCAT44(DAT_0058d32c, DAT_0058d328)) against _DAT_0049b8b0.        */
/* ==================================================================== */
void FUN_0049b6b4(int32_t param_1,int32_t param_2,uint32_t *param_3,
                  uint32_t *param_4)
{
  int64_t lVar1;
  uint32_t uVar2;
  int32_t iVar3;
  uint32_t uVar4;
  uint32_t uVar5;
  double local_14;
  int32_t local_18;
  uint32_t local_44;
  int32_t local_48;   /* decompile: the second vtable call's y output */
  uint32_t uStack_40;
  uint16_t uStack_3c;
  long double local_24;   /* decompile: _local_24 (tbyte) */
  long double local_34;   /* decompile: _local_34 (tbyte) */
  uint32_t local_8;
  uint32_t local_c;

  (*(eax_fn *)(*(int32_t *)DAT_0058d2fc + 0x40))(DAT_0058d2fc,&local_44);
  (*(eax_fn *)(*(int32_t *)DAT_0058d2fc + 0x40))(DAT_0058d2fc,&local_44);
  if ((double)CONCAT44(DAT_0058d32c,DAT_0058d328) == (double)_DAT_0049b8b0) {
    local_18 = FUN_0045303c(DAT_0058d2fc);
    if (local_18 < 1) {
      local_18 = 1;
    }
    lVar1 = (int64_t)DAT_0058d320 * (int64_t)(param_1 - (int32_t)local_44);
    uVar2 = FUN_00403498((int32_t)lVar1,(int32_t)((uint64_t)lVar1 >> 0x20));
    *param_3 = uVar2;
    FUN_00453080(DAT_0058d2fc);
    lVar1 = (int64_t)DAT_0058d324 * (int64_t)(param_2 - (int32_t)local_48);
    uVar2 = FUN_00403498((int32_t)lVar1,(int32_t)((uint64_t)lVar1 >> 0x20));
    *param_4 = uVar2;
  }
  else {
    local_14 = (double)CONCAT44(DAT_0058d32c,DAT_0058d328);
    if (local_14 < (double)_DAT_0049b8b0) {
      iVar3 = FUN_0045303c(DAT_0058d2fc);
      local_24 = (long double)iVar3 / (long double)DAT_0058d320;
      iVar3 = FUN_00453080(DAT_0058d2fc);
      local_34 = (long double)iVar3 / (long double)DAT_0058d324;
      if (local_34 <= local_24) {
        local_44 = (uint32_t)local_34;
        uStack_40 = (uint32_t)((uint64_t)local_34 >> 0x20);
        uStack_3c = (uint16_t)((uint32_t)((uint64_t)local_34 >> 0x20) >> 0x20 >> 0x20);  /* bytes 8..9 */
      }
      else {
        local_44 = (uint32_t)local_24;
        uStack_40 = (uint32_t)((uint64_t)local_24 >> 0x20);
        uStack_3c = (uint16_t)((uint32_t)((uint64_t)local_24 >> 0x20) >> 0x20 >> 0x20);  /* bytes 8..9 */
      }
      local_14 = (double)local_34;
    }
    if (local_14 == (double)_DAT_0049b8b0) {
      *param_3 = 0;
      *param_4 = 0;
    }
    else {
      uVar4 = FUN_0045303c(DAT_0058d2fc);
      uVar5 = FUN_00403498();
      local_8 = FUN_004069fc(uVar4 - uVar5,
                             (((int32_t)uVar4 >> 0x1f) - extraout_EDX) - (uint32_t)(uVar4 < uVar5));
      uVar4 = FUN_00453080(DAT_0058d2fc);
      uVar5 = FUN_00403498();
      local_c = FUN_004069fc(uVar4 - uVar5,
                             (((int32_t)uVar4 >> 0x1f) - extraout_EDX) - (uint32_t)(uVar4 < uVar5));
      uVar2 = FUN_00403498();
      *param_3 = uVar2;
      uVar2 = FUN_00403498();
      *param_4 = uVar2;
    }
  }
  return;
}

/* ==================================================================== */
/* FUN_0049b9cc @ 0x0049b9cc  body 0049b9cc-0049bb9b  (464 B)           */
/* The drawing-surface offset fix-up: FUN_0049b6b4 first, then the      */
/* 0x50-byte entry table at DAT_00593904 (the +0x38/+0x40 doubles and   */
/* the |*+0x4c| >= 0.01 scale branch).                                  */
/* ==================================================================== */
void FUN_0049b9cc(int32_t param_1,uint32_t param_2,uint32_t param_3,
                  uint32_t *param_4,uint32_t *param_5)
{
  uint32_t uVar1;

  FUN_0049b6b4(param_2,param_3,param_5,param_4);
  if (((-1 < param_1) && (param_1 < 0x20)) &&
     ((*(int8_t *)(DAT_00593904 + param_1 * 0x50) != '\0')) &&
     ((*(double *)(DAT_00593904 + param_1 * 0x50 + 0x38) != (double)_DAT_0049bb9c &&
      (*(double *)(DAT_00593904 + param_1 * 0x50 + 0x40) != (double)_DAT_0049bb9c)))) {
    if (_DAT_0049bba0 <= fabsl((long double)*(double *)(DAT_00593904 + param_1 * 0x50 + 0x4c))) {
      FUN_00403444();
      FUN_00403454();
      uVar1 = FUN_00403498();
      *param_5 = uVar1;
      FUN_00403454();
      FUN_00403444();
      uVar1 = FUN_00403498();
      *param_4 = uVar1;
    }
    else {
      uVar1 = FUN_00403498();
      *param_5 = uVar1;
      uVar1 = FUN_00403498();
      *param_4 = uVar1;
    }
  }
  return;
}

/* ==================================================================== */
/* FUN_004a2fb4 @ 0x004a2fb4  body 004a2fb4-004a3123  (368 B)           */
/* The layer create: find a free 0x18-byte slot in the DAT_006c7320     */
/* table (grow it through FUN_00406f20 with PTR_DAT_004a2f88's filler), */
/* call the two D3DX texture hooks (PTR_DAT_0058f820's and              */
/* PTR_DAT_0058fc14's), and fill the slot: +4 device, +8 &local_20,     */
/* +0xc the "in use" flag (param_3), +0x10 &local_14. Returns the slot  */
/* index or -1.                                                         */
/* ==================================================================== */
int32_t FUN_004a2fb4(uint32_t param_1,uint32_t param_2,int8_t param_3)
{
  uint32_t uVar1;
  uint32_t uVar2;
  int32_t iVar3;
  int32_t iStackY_40;
  uint32_t local_20;
  uint32_t local_1c;
  int32_t local_18;
  int32_t local_14;

  for (iVar3 = 0; (iVar3 < DAT_0058d3d0 &&
                 (*(int8_t *)((uint8_t *)DAT_006c7320 + 0x14 + iVar3 * 0x18) != '\0'));
      iVar3 = iVar3 + 1) {
  }
  if (iVar3 == DAT_0058d3d0) {
    FUN_00406f20(&DAT_006c7320,PTR_DAT_004a2f88,1,DAT_0058d3d0 + 1);
    DAT_0058d3d0 = DAT_0058d3d0 + 1;
  }
  local_18 = 1;
  local_14 = 0x15;
  uVar1 = *(uint32_t *)PTR_DAT_0058fbe4;
  local_20 = param_1;
  local_1c = param_2;
  uVar2 = (*(eax_fn *)PTR_DAT_0058f820)();
  if ((uVar2 & 0x80000000) == 0) {
    iStackY_40 = -1;
    FUN_00407610((int32_t *)((uint8_t *)DAT_006c7320 + iVar3 * 0x18));
    FUN_00407610((int32_t *)((uint8_t *)DAT_006c7320 + iVar3 * 0x18));
    uVar2 = (*(eax_fn *)PTR_DAT_0058fc14)();
    if ((uVar2 & 0x80000000) == 0) {
      *(int8_t *)((uint8_t *)DAT_006c7320 + 0x14 + iVar3 * 0x18) = 1;
      *(uint32_t *)((uint8_t *)DAT_006c7320 + 4 + iVar3 * 0x18) = uVar1;
      *(void **)((uint8_t *)DAT_006c7320 + 8 + iVar3 * 0x18) = &local_20;
      *(uint32_t *)((uint8_t *)DAT_006c7320 + 0xc + iVar3 * 0x18) = (uint32_t)(param_3 != '\0');
      *(void **)((uint8_t *)DAT_006c7320 + 0x10 + iVar3 * 0x18) = &local_14;
      iStackY_40 = iVar3;
    }
  }
  else {
    iStackY_40 = -1;
  }
  return iStackY_40;
}

/* ==================================================================== */
/* FUN_004a3124 @ 0x004a3124  body 004a3124-004a332c  (521 B)           */
/* The layer resize: through the layer object's vtable +0x3c, grow the  */
/* cell grid (+4 width / +8 height toward +0xc/+0x10 bounds) by one     */
/* cell, copy row-wise from param_2's pixels, edge-fill the new row and */
/* column, then re-issue the +0x3c call and free the scratch            */
/* (FUN_00402db4).                                                      */
/* ==================================================================== */
int32_t FUN_004a3124(int32_t param_1,int32_t param_2)
{
  int32_t iVar1;

  int8_t cVar3;
  uint32_t uVar4;
  int32_t iVar5;
  int32_t iVar6;
  int32_t iVar7;
  int32_t iVar8;
  int32_t iVar9;
  int32_t local_20;
  int32_t local_1c;

  cVar3 = FUN_004a3364(param_1);
  if (cVar3 != '\0') {
    FUN_00407610((int32_t *)((uint8_t *)DAT_006c7320 + param_1 * 0x18));
    uVar4 = (uint32_t)(*(eax_fn *)(**(int32_t **)((uint8_t *)DAT_006c7320 + param_1 * 0x18) + 0x3c))();
    if ((uVar4 & 0x80000000) == 0) {
      iVar1 = (int32_t)((uint8_t *)DAT_006c7320 + param_1 * 0x18);
      iVar5 = *(int32_t *)(iVar1 + 4) + 1;
      if (*(int32_t *)(iVar1 + 0xc) <= iVar5) {
        iVar5 = *(int32_t *)(iVar1 + 0xc);
      }
      iVar6 = *(int32_t *)(iVar1 + 8) + 1;
      if (*(int32_t *)(iVar1 + 0x10) <= iVar6) {
        iVar6 = *(int32_t *)(iVar1 + 0x10);
      }
      if ((*(int32_t *)(iVar1 + 4) == *(int32_t *)(iVar1 + 0xc)) &&
         (*(int32_t *)(iVar1 + 8) == *(int32_t *)(iVar1 + 0x10))) {
        (*(eax_fn *)PTR_DAT_0058f580)();
      }
      else {
        iVar7 = FUN_00402d98((int32_t)((int64_t)iVar5 * (int64_t)iVar6) * 4,
                             (int32_t)((uint64_t)((int64_t)iVar5 * (int64_t)iVar6) >> 0x20));
        local_1c = *(int32_t *)(iVar1 + 8);
        if (-1 < local_1c + -1) {
          iVar9 = 0;
          do {
            local_20 = *(int32_t *)(iVar1 + 4);
            if (-1 < local_20 + -1) {
              iVar8 = 0;
              do {
                *(uint32_t *)(iVar7 + (iVar9 * iVar5 + iVar8) * 4) =
                     *(uint32_t *)(param_2 + (iVar9 * *(int32_t *)(iVar1 + 4) + iVar8) * 4);
                iVar8 = iVar8 + 1;
                local_20 = local_20 + -1;
              } while (local_20 != 0);
            }
            if (*(int32_t *)(iVar1 + 4) < iVar5) {
              *(uint32_t *)(iVar7 + (iVar9 * iVar5 + *(int32_t *)(iVar1 + 4)) * 4) =
                   *(uint32_t *)(iVar7 + -4 + (iVar9 * iVar5 + *(int32_t *)(iVar1 + 4)) * 4);
            }
            iVar9 = iVar9 + 1;
            local_1c = local_1c + -1;
          } while (local_1c != 0);
        }
        if ((*(int32_t *)(iVar1 + 8) < iVar6) && (-1 < iVar5 + -1)) {
          iVar6 = 0;
          local_1c = iVar5;
          do {
            *(uint32_t *)(iVar7 + (*(int32_t *)(iVar1 + 8) * iVar5 + iVar6) * 4) =
                 *(uint32_t *)(iVar7 + ((*(int32_t *)(iVar1 + 8) + -1) * iVar5 + iVar6) * 4);
            iVar6 = iVar6 + 1;
            local_1c = local_1c + -1;
          } while (local_1c != 0);
        }
        (*(eax_fn *)PTR_DAT_0058f580)();
        FUN_00402db4(iVar7);
      }
    }
  }
  /* decompile: the frame pop leaves the last FUN_00407610 return in eax
   * (the caller FUN_004a3388's cVar3 == '\0' check reads it). */
  return (int32_t)(intptr_t)FUN_00407610((int32_t *)((uint8_t *)DAT_006c7320 + param_1 * 0x18));
}

/* ==================================================================== */
/* FUN_004a360c @ 0x004a360c  body 004a360c-004a375c  (337 B)           */
/* The untextured quad submit: free the incoming record (FUN_00407684), */
/* lay out six D3DXYZ-color vertices (x,y,z,color — z from              */
/* *PTR_DAT_0058f904 = 0.0) into DAT_006c7324.., then drive the device  */
/* vtable chain: +0xfc x2, +0xf4, +0x130, +0x120 (the primitive submit  */
/* with the &DAT_006c7324 vertex pointer).                              */
/* ==================================================================== */
void FUN_004a360c(uint32_t param_1,uint32_t param_2,uint32_t param_3,
                  double param_4,double param_5,double param_6,
                  double param_7,double param_8,double param_9,
                  double param_10,double param_11,double param_12,
                  double param_13,double param_14)
{
  (void)param_12;(void)param_13;(void)param_14;
      /* the uv stack words: the vertex table reads only param_4..param_11 */
  int32_t *piVar1;

  FUN_00407684((int32_t *)(intptr_t)param_1);
  DAT_006c7324 = (uint32_t)(float)param_11;
  DAT_006c7328 = (uint32_t)(float)param_10;
  DAT_006c732c = (uint32_t)(float)*(double *)PTR_DAT_0058f904;
  DAT_006c7330 = param_2;
  DAT_006c7334 = (uint32_t)(float)param_7;
  DAT_006c7338 = (uint32_t)(float)param_6;
  DAT_006c733c = (uint32_t)(float)param_9;
  DAT_006c7340 = (uint32_t)(float)param_10;
  DAT_006c7344 = (uint32_t)(float)*(double *)PTR_DAT_0058f904;
  DAT_006c7348 = param_2;
  DAT_006c734c = (uint32_t)(float)param_5;
  DAT_006c7350 = (uint32_t)(float)param_6;
  DAT_006c7354 = (uint32_t)(float)param_9;
  DAT_006c7358 = (uint32_t)(float)param_8;
  DAT_006c735c = (uint32_t)(float)*(double *)PTR_DAT_0058f904;
  DAT_006c7360 = param_2;
  DAT_006c7364 = (uint32_t)(float)param_5;
  DAT_006c7368 = (uint32_t)(float)param_4;
  DAT_006c736c = (uint32_t)(float)param_11;
  DAT_006c7370 = (uint32_t)(float)param_8;
  DAT_006c7374 = (uint32_t)(float)*(double *)PTR_DAT_0058f904;
  DAT_006c7378 = param_2;
  DAT_006c737c = (uint32_t)(float)param_7;
  DAT_006c7380 = (uint32_t)(float)param_4;
  (*(eax_fn *)(**(int32_t **)PTR_DAT_0058fbe4 + 0xfc))();
  piVar1 = *(int32_t **)PTR_DAT_0058fbe4;
  (*(eax_fn *)(*piVar1 + 0xfc))();
  piVar1 = *(int32_t **)PTR_DAT_0058fbe4;
  (*(eax_fn *)(*piVar1 + 0xf4))();
  piVar1 = *(int32_t **)PTR_DAT_0058fbe4;
  (*(eax_fn *)(*piVar1 + 0x130))();
  piVar1 = *(int32_t **)PTR_DAT_0058fbe4;
  (*(eax_fn *)(*piVar1 + 0x120))(&DAT_006c7324);
  return;
}

/* ==================================================================== */
/* FUN_004a376c @ 0x004a376c  body 004a376c-004a38bc  (337 B)           */
/* The textured quad submit: FUN_004a360c's layout with the four uv     */
/* pairs in the extra param_10..param_15 positions and the same device  */
/* vtable chain.                                                        */
/* ==================================================================== */
void FUN_004a376c(uint32_t param_1,uint32_t param_2,uint32_t param_3,
                  double param_4,double param_5,double param_6,
                  double param_7,double param_8,double param_9,
                  double param_10,double param_11,double param_12,
                  double param_13,double param_14,double param_15,
                  double param_16,double param_17,double param_18)
{
  (void)param_12;(void)param_16;(void)param_17;(void)param_18;
      /* the uv stack words: the vertex table reads only param_4..param_11,
       * param_13..param_15 (cited: the decompile's stores) */
  int32_t *piVar1;

  FUN_00407684((int32_t *)(intptr_t)param_1);
  DAT_006c7324 = (uint32_t)(float)param_15;
  DAT_006c7328 = (uint32_t)(float)param_14;
  DAT_006c732c = (uint32_t)(float)*(double *)PTR_DAT_0058f904;
  DAT_006c7330 = param_2;
  DAT_006c7334 = (uint32_t)(float)param_7;
  DAT_006c7338 = (uint32_t)(float)param_6;
  DAT_006c733c = (uint32_t)(float)param_13;
  DAT_006c7340 = (uint32_t)(float)param_12;
  DAT_006c7344 = (uint32_t)(float)*(double *)PTR_DAT_0058f904;
  DAT_006c7348 = param_2;
  DAT_006c734c = (uint32_t)(float)param_5;
  DAT_006c7350 = (uint32_t)(float)param_6;
  DAT_006c7354 = (uint32_t)(float)param_11;
  DAT_006c7358 = (uint32_t)(float)param_10;
  DAT_006c735c = (uint32_t)(float)*(double *)PTR_DAT_0058f904;
  DAT_006c7360 = param_2;
  DAT_006c7364 = (uint32_t)(float)param_5;
  DAT_006c7368 = (uint32_t)(float)param_4;
  DAT_006c736c = (uint32_t)(float)param_9;
  DAT_006c7370 = (uint32_t)(float)param_8;
  DAT_006c7374 = (uint32_t)(float)*(double *)PTR_DAT_0058f904;
  DAT_006c7378 = param_2;
  DAT_006c737c = (uint32_t)(float)param_7;
  DAT_006c7380 = (uint32_t)(float)param_4;
  (*(eax_fn *)(**(int32_t **)PTR_DAT_0058fbe4 + 0xfc))();
  piVar1 = *(int32_t **)PTR_DAT_0058fbe4;
  (*(eax_fn *)(*piVar1 + 0xfc))();
  piVar1 = *(int32_t **)PTR_DAT_0058fbe4;
  (*(eax_fn *)(*piVar1 + 0xf4))();
  piVar1 = *(int32_t **)PTR_DAT_0058fbe4;
  (*(eax_fn *)(*piVar1 + 0x130))();
  piVar1 = *(int32_t **)PTR_DAT_0058fbe4;
  (*(eax_fn *)(*piVar1 + 0x120))(&DAT_006c7324);
  return;
}

/* ==================================================================== */
/* FUN_004a3ad8 @ 0x004a3ad8  body 004a3ad8-004a3d6a  (659 B)           */
/* The sprite draw (unrotated-texture variant): alpha-clamp             */
/* (255.0f * param_4 to [0,255]), pack the colour word                  */
/* (alpha<<24 | r<<16 | g | b), then through the layer slot's +0 dword  */
/* call either FUN_004a376c (|param_5| > 0.001: the rotated path with   */
/* sin/cos via FUN_00403454/FUN_00403444) or FUN_004a360c.              */
/* ==================================================================== */
void FUN_004a3ad8(int32_t param_1,uint32_t param_2,uint32_t param_3,
                  double param_4,double param_5,double param_6,
                  double param_7,double param_8,double param_9,
                  double param_10,double param_11)
{
  uint32_t *puVar1;
  double dVar2;
  double dVar3;
  double dVar4;
  double dVar5;
  double dVar6;
  double dVar7;
  double dVar8;
  int8_t cVar9;
  uint32_t uVar11;
  long double fVar12;
  long double alpha;
  uint32_t local_54;
  uint32_t uStack_50;
  uint16_t uStack_4c;

  cVar9 = FUN_004a3364(param_1);
  if (cVar9 != '\0') {
    /* decompile: if (_DAT_004a3d70 <= _DAT_004a3d6c * (float)param_4)
     *   tbyte = 255.0f * param_4  else tbyte = 0;
     * then if (tbyte > 255.0) tbyte = the saturated 255.0 constant
     * (the {0, 0xff000000, 0x4006} tbyte = 255.0 exactly). */
    if (_DAT_004a3d70 <= _DAT_004a3d6c * (float)param_4) {
      alpha = (long double)_DAT_004a3d6c * (long double)param_4;
    }
    else {
      alpha = 0.0L;
    }
    if (alpha <= (long double)_DAT_004a3d6c) {
      local_54 = (uint32_t)alpha;
      uStack_50 = (uint32_t)((uint64_t)alpha >> 0x20);
      uStack_4c = (uint16_t)(((uint64_t)(uint64_t)alpha >> 0x20) >> 0x20 >> 0x20);  /* bytes 8..9 */
    }
    else {
      local_54 = 0;
      uStack_50 = 0xff000000;
      uStack_4c = 0x4006;   /* the tbyte 255.0 */
    }
    fVar12 = (long double)alpha;
    uVar11 = FUN_00403498() << 0x18 | (param_2 & 0xff) << 0x10 | param_2 & 0xff00 |
             param_2 >> 0x10 & 0xff;
    puVar1 = (uint32_t *)((uint8_t *)DAT_006c7320 + param_1 * 0x18);
    dVar7 = -param_7 * param_11 - (double)_DAT_004a3d74;
    dVar8 = -param_6 * param_10 - (double)_DAT_004a3d74;
    dVar4 = (double)(int32_t)puVar1[1] * param_7 + dVar7;
    dVar5 = (double)(int32_t)puVar1[2] * param_6 + dVar8;
    if (_DAT_004a3d78 <= fabsl((long double)param_5)) {
      FUN_00403454();
      dVar2 = (double)param_5;   /* decompile: (double)fVar12 — the sin result */
      FUN_00403444();
      dVar3 = (double)param_5;   /* decompile: (double)in_ST0 — the cos result */
      dVar6 = dVar8 * dVar2 + dVar7 * dVar3 + param_9;
      FUN_004a376c(*puVar1,uVar11,0 /* extraout_ECX_00 */,
                   (double)(int32_t)puVar1[2] / (double)(int32_t)puVar1[4],
                   (double)(int32_t)puVar1[1] / (double)(int32_t)puVar1[3],0,0,0,0,
                   dVar5 * dVar3 + (param_8 - dVar7 * dVar2),
                   dVar5 * dVar2 + dVar7 * dVar3 + param_9,
                   dVar5 * dVar3 + (param_8 - dVar4 * dVar2),
                   dVar5 * dVar2 + dVar4 * dVar3 + param_9,
                   dVar8 * dVar3 + (param_8 - dVar4 * dVar2),
                   dVar8 * dVar2 + dVar4 * dVar3 + param_9,
                   dVar8 * dVar3 + (param_8 - dVar7 * dVar2),
                   dVar6,0.0);
      /* the trailing word: the decompile's SUB84(dVar6,0),(short)(dVar6>>0x20)
       * pair — folded as one marked double */
    }
    else {
      FUN_004a360c(*puVar1,uVar11,0 /* extraout_ECX */,
                   (double)(int32_t)puVar1[2] / (double)(int32_t)puVar1[4],
                   (double)(int32_t)puVar1[1] / (double)(int32_t)puVar1[3],0,0,0,0,
                   param_8 + dVar5,param_9 + dVar4,param_8 + dVar8,
                   param_9 + dVar7,0.0);
      /* the trailing word: the decompile's SUB84/short pair */
    }
  }
  return;
}

/* ==================================================================== */
/* FUN_004a3d84 @ 0x004a3d84  body 004a3d84-004a403e  (699 B)           */
/* The sprite draw (scaled-texture variant): the same alpha clamp       */
/* against _DAT_004a4040/4044, the same colour pack, then the same      */
/* branch — FUN_004a376c with the six rotated corners when              */
/* |param_5| > _DAT_004a4048, else FUN_004a360c.                        */
/* ==================================================================== */
void FUN_004a3d84(int32_t param_1,uint32_t param_2,uint32_t param_3,
                  double param_4,double param_5,double param_6,
                  double param_7,double param_8,double param_9,
                  double param_10,double param_11,double param_12,
                  double param_13)
{
  uint32_t *puVar1;
  double dVar2;
  double dVar3;
  double dVar4;
  double dVar5;
  double dVar6;
  int8_t cVar7;
  uint32_t uVar9;
  long double fVar10;
  long double alpha;
  uint32_t local_54;
  uint32_t uStack_50;
  uint16_t uStack_4c;

  cVar7 = FUN_004a3364(param_1);
  if (cVar7 != '\0') {
    /* the alpha clamp: 0 <= 255.0f * param_4 <= 255.0f (else 255.0). */
    if (_DAT_004a4044 <= _DAT_004a4040 * (float)param_4) {
      alpha = (long double)_DAT_004a4040 * (long double)param_4;
    }
    else {
      alpha = 0.0L;
    }
    if (alpha <= (long double)_DAT_004a4040) {
      local_54 = (uint32_t)alpha;
      uStack_50 = (uint32_t)((uint64_t)alpha >> 0x20);
      uStack_4c = (uint16_t)(((uint64_t)(uint64_t)alpha >> 0x20) >> 0x20 >> 0x20);  /* bytes 8..9 */
    }
    else {
      local_54 = 0;
      uStack_50 = 0xff000000;
      uStack_4c = 0x4006;   /* the tbyte 255.0 */
    }
    fVar10 = (long double)alpha;
    uVar9 = FUN_00403498() << 0x18 | (param_2 & 0xff) << 0x10 | param_2 & 0xff00 |
            param_2 >> 0x10 & 0xff;
    puVar1 = (uint32_t *)((uint8_t *)DAT_006c7320 + param_1 * 0x18);
    dVar4 = param_7 * param_11 + -0.5;
    dVar5 = param_6 * param_10 + -0.5;
    if (_DAT_004a4048 <= fabsl((long double)param_5)) {
      FUN_00403454();
      dVar2 = (double)param_5;   /* decompile: (double)fVar10 — the sin result */
      FUN_00403444();
      dVar3 = (double)param_5;   /* decompile: (double)in_ST0 — the cos result */
      dVar6 = dVar2 * -0.5 + dVar3 * -0.5 + param_9;
      FUN_004a376c(*puVar1,uVar9,0 /* extraout_ECX_00 */,
                   (param_12 + param_10) / (double)(int32_t)puVar1[4],
                   (param_13 + param_11) / (double)(int32_t)puVar1[3],
                   param_12 / (double)(int32_t)puVar1[4],
                   param_13 / (double)(int32_t)puVar1[3],
                   dVar5 * dVar3 + (param_8 - dVar2 * -0.5),
                   dVar5 * dVar2 + dVar3 * -0.5 + param_9,
                   dVar5 * dVar3 + (param_8 - dVar4 * dVar2),
                   dVar5 * dVar2 + dVar4 * dVar3 + param_9,
                   dVar3 * -0.5 + (param_8 - dVar4 * dVar2),
                   dVar2 * -0.5 + dVar4 * dVar3 + param_9,
                   dVar3 * -0.5 + (param_8 - dVar2 * -0.5),
                   dVar6,0.0,0.0,0.0);
      /* the trailing words: the decompile's SUB84(dVar6,0),(short)(dVar6>>0x20)
       * pair plus the uv slots — folded as marked doubles */
    }
    else {
      FUN_004a360c(*puVar1,uVar9,0 /* extraout_ECX */,
                   (param_12 + param_10) / (double)(int32_t)puVar1[4],
                   (param_13 + param_11) / (double)(int32_t)puVar1[3],
                   param_12 / (double)(int32_t)puVar1[4],
                   param_13 / (double)(int32_t)puVar1[3],
                   param_8 + dVar5,param_9 + dVar4,param_8 + -0.5,
                   param_9 + -0.5,0.0,0.0,0.0);
      /* the trailing words: the decompile's SUB84/short pair plus uv slots */
    }
  }
  return;
}
