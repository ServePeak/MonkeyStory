/* globals.c — the DnD wave's engine-state definitions. Each name is
 * declared extern in the transcribed modules; this is the single
 * definition site. Addresses per decompile/notes/execution-model.md. */
#include <stdint.h>

int32_t *dnd_room_state;      /* -> 0x006c73cc (the room-state word)  */
void    *dnd_room_ptr;        /* -> 0x006c73c4 (the current room)     */
int32_t *dnd_action_idx;      /* -> 0x0058fb50                        */
int8_t  *dnd_pro_flag;        /* -> 0x0058fb64                        */
int32_t *dnd_expr_ctx;        /* -> 0x0058f588                        */
uint8_t *dnd_builtin_table;   /* -> 0x0058fbe8                        */
int32_t *dnd_step_rate;       /* -> 0x0058fb98                        */

int8_t  *dnd_relative_flag;   /* -> 0x0058f93c                        */
int32_t *dnd_list_ctx;        /* -> 0x0058f85c                        */
void    **PTR_DAT_005436f0;   /* the Delphi empty-string anchor       */

/* W2Collision1's engine-state globals (each cites its data.csv row). */
uint8_t *DAT_00589034;
void    *DAT_0058d4c0;
void    *DAT_0058d4c4;
void    *DAT_0058d4c8;
void    *DAT_00590708;
void    *DAT_0059070c;
void    *DAT_0059071c;

/* W2Collision1's remaining engine-state globals. */
void *DAT_00590720;
void *DAT_00590724;
void *DAT_00590728;
void *DAT_005907a8;
void *DAT_005907ac;


/* W2Collision2's allocator-state globals (each cites data.csv). */
uint8_t *DAT_0058904c;
uint8_t *DAT_0058906c;
uint8_t *DAT_0058908c;
uint8_t *DAT_0059004d;
uint8_t *DAT_005905c0;
uint8_t  DAT_005927a8;  /* the allocator lock byte */

/* W2Collision2's allocator-state globals (the twin's own engine state). */
uint8_t *DAT_00590718;

/* The remaining engine-state singletons the wave files reference. */
uint8_t *DAT_005927b0;
void    *DAT_005927ac;
void    *DAT_005927b0_dup;

/* The Delphi string anchor + the Win32 surface (the twin's host
 * allocator is the system's; these are the seam the allocator wave
 * completes). */
#include <stdlib.h>
#define Sleep(ms) do { } while (0)
#define VirtualAlloc(a, b, c, d) calloc(1, (b))
#define VirtualFree(a, b, c) free(a)

void *DAT_00589018;  /* the string layer's error-handler slot */

/* Wave5Save's secure-mode prefixes + the stream constructors it cites. */
void *DAT_004e5d44;
void *DAT_004e5d50;

/* The pointer slots the save/DnD waves reference (data.csv rows). */
void *PTR_DAT_004af9d8;
void *PTR_DAT_0058f408;
void *PTR_DAT_0058f43c;
void *PTR_DAT_0058f468;
void *PTR_DAT_0058f4b8;
void *PTR_DAT_0058f56c;
void *PTR_DAT_0058f5f8;
void *PTR_DAT_0058f5fc;
void *PTR_DAT_0058f764;
void *PTR_DAT_0058f800;
void *PTR_DAT_0058f838;
void *PTR_DAT_0058f8a4;
void *PTR_DAT_0058f948;
void *PTR_DAT_0058f984;
void *PTR_DAT_0058fac4;
void *PTR_orphan_004ad544_004ad4f8;
void *PTR_vmt_CStream_0048127c;







void CreateFontIndirectA(void) { }
void *DAT_004cb9a8;
void *DAT_0058d64e;
void *DAT_0058e4c4;
void *DAT_0058e6f4;
void FUN_00402d80(void) { }
void FUN_00405350(void) { }
void FUN_0041b2dc(void) { }
/* FUN_0042a1b8: the real transcription lives in w9_fonts*.c. */
/* FUN_0042a6c4: the real transcription lives in w9_fonts*.c. */
void FUN_0042b06c(void) { }
/* FUN_0042b808: the real transcription lives in w9_fonts*.c. */
/* FUN_0042bbb4: the real transcription lives in w9_fonts*.c. */
void FUN_0042bbf8(void) { }
/* FUN_0042bd70: the real transcription lives in w9_fonts*.c. */
void FUN_00454990(void) { }
void FUN_004c7f7c(void) { }
void FUN_004c9610(void) { }
void FUN_004cb9ac(void) { }
void FUN_004cd544(void) { }
void FUN_004cd7b0(void) { }
void FUN_004f1cd8(void) { }
void FUN_004f1df0(void) { }
void *PTR_DAT_004f1a14;
void *PTR_DAT_004f1a1c;
void *PTR_DAT_004f1a54;
void *PTR_DAT_004f1a5c;
void *PTR_vmt_TToolButton_004c2778;
void TToolButton__vmt11(void) { }
void swept_p_4f30b0(void) { }
void swept_p_4f317c(void) { }

void *__DAT_004bdebc;
void *__DAT_004bdec0;
void *__DAT_004bdec4;
void *__DAT_004bdec8;
void *__DAT_004bdecc;
void *__DAT_004bded0;
void *__DAT_004be07c;
void *__DAT_004be080;
void *__DAT_004be084;
void *__DAT_004be38c;
void *__DAT_004be390;
void *__DAT_004bea4c;
void *__DAT_004bea50;
void *__DAT_004bea54;
void *_DAT_0058d5a4;
void *_DAT_0058d5ac;
void *_FUN_00402dcc;
void *_FUN_00403488;
void *_FUN_00406d74;
void *_FUN_00406d8c;
void *_FUN_0040704c;
void *_FUN_004238e8;
void *_FUN_0049b8b4;
void *_FUN_0049b984;
void *_FUN_0049c394;
void *_FUN_0049c3d8;
void *_FUN_0049caa8;
void *_FUN_0049e748;
void *_FUN_0049e774;
void *_FUN_004a1a90;
void *_FUN_004a5aa4;
void *_FUN_004a636c;
void *_FUN_004a6458;
void *_FUN_004a78c8;
void *_FUN_004a7c3c;
void *_FUN_004a7d28;
void *_FUN_004ad5c0;
void *_FUN_004ad5d4;
void FUN_004ad5e8(void) {}
void *_FUN_004ad610;
void *_FUN_004bb504;
void *_FUN_004bb618;
void *_FUN_004bb964;
void *_FUN_004beaf4;
void *_FUN_004beb60;
void *_FUN_004bebec;
void *_PTR_DAT_0058f3a0;

/* w5_exec_model's engine-state globals + out-of-batch callees. */
void *DAT_004bdec8; void *DAT_004bdecc; void *DAT_004bded0;
void *DAT_004be07c; void *DAT_004be080; void *DAT_004be084;
void *DAT_004be38c; void *DAT_004be390; void *DAT_004bea4c;
void *DAT_004bea50; void *DAT_004bea54; void *DAT_0058d5a4;
void *DAT_0058d5ac; void *PTR_DAT_0058f3a0;
void FUN_00403488(void) {}
void FUN_00406d74(void) {} void FUN_00406d8c(void) {}
void FUN_0040704c(void) {} void FUN_004238e8(void) {}
void FUN_0049b8b4(void) {} void FUN_0049b984(void) {}
void FUN_0049c394(void) {} void FUN_0049c3d8(void) {}
void FUN_0049caa8(void) {} void FUN_0049e748(void) {}
void FUN_0049e774(void) {} void FUN_004a1a90(void) {}
void FUN_004a5aa4(void) {} void FUN_004a636c(void) {}
void FUN_004a6458(void) {} void FUN_004a78c8(void) {}
void FUN_004a7c3c(void) {} void FUN_004a7d28(void) {}
void FUN_004ad5c0(void) {} void FUN_004ad5d4(void) {}
void FUN_004bb504(void) {} void FUN_004bb618(void) {}
void FUN_004bb964(void) {} void FUN_004beaf4(void) {}
void FUN_004beb60(void) {} void FUN_004bebec(void) {}

/* w5's constants: the _DAT_ prefix is the decompile's own name. */
double _DAT_004bdebc = 0.0;
float  _DAT_004bdec0 = 0.0f;
float  _DAT_004bdec4 = 0.0f;
float  _DAT_004bdec8 = 0.0f;
float  _DAT_004bdecc = 0.0f;
float  _DAT_004bded0 = 0.0f;
double _DAT_004be07c = 0.0;
double _DAT_004be080 = 0.0;
double _DAT_004be084 = 0.0;
double _DAT_004be38c = 0.0;
double _DAT_004be390 = 0.0;
double _DAT_004bea4c = 0.0;
double _DAT_004bea50 = 0.0;
double _DAT_004bea54 = 0.0;
