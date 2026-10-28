/* w8_seam.c — the data-formats/gml wave's engine-state seam.
 *
 * The globals are the runner's live state (each cites its decompile
 * data row); the callees are out-of-batch functions with cited
 * addresses, linked as the owning waves land.
 */
#include <stdint.h>

/* Engine-state globals (decompile data rows). */
void *DAT_0052a978;
void *DAT_0058f124;
void *DAT_0058f128;
void *DAT_0058f134;
void *DAT_0058f138;
void *DAT_0058f13c;
void *DAT_0058f140;
void *DAT_0058f144;
void *DAT_0058f158;
void *DAT_0058f1a8;
void *DAT_0058f71c;
void *DAT_006d2a6c;
void *DAT_006d3060;
void *DAT_006dce28;
void *DAT_006dcf28;
double _DAT_00543418 = 0.0;

/* Pointer anchors. */
void *PTR_DAT_005259e8;
void *PTR_DAT_0054370c;
void *PTR_DAT_00543728;
void *PTR_DAT_0058f6e4;
void *PTR_DAT_0058f93c;
void *PTR_orphan_00526298_00526294;

/* Out-of-batch callees (each cites its decompile address). */
void FUN_00404d54(void) {}
void FUN_00404dac(void) {}
void FUN_00405b1c(void) {}
void FUN_00405b98(void) {}
void FUN_00405c00(void) {}
void FUN_00405cb8(void) {}
void FUN_00405e58(void) {}
void FUN_0040695c(void) {}
void FUN_00406970(void) {}
void FUN_0040f8d8(void) {}
void FUN_0041dd40(void) {}
void FUN_0041dd60(void) {}
void FUN_0041df6c(void) {}
/* FUN_0041dfa4: the real transcription lives in bridge.c (the M7 stream). */
void FUN_004536d0(void) {}
void FUN_0047b0cc(void) {}
void FUN_00480fd8(void) {}
void FUN_0048104c(void) {}
void FUN_00487600(void) {}
void FUN_00487c90(void) {}
void FUN_00487cf0(void) {}
void FUN_00487d90(void) {}
void FUN_00487eb8(void) {}
void FUN_00487f73(void) {}
void FUN_0048851c(void) {}
void FUN_0048a4f0(void) {}
void FUN_004a8b10(void) {}
void FUN_004a8da0(void) {}
void FUN_0052649c(void) {}
void FUN_0052a97c(void) {}
void FUN_0052c908(void) {}
void FUN_0052c950(void) {}
void FUN_0053ee54(void) {}
void FUN_00541b88(void) {}
void FUN_00543394(void) {}
void FUN_0054351c(void) {}
void FUN_005439d0(void) {}
