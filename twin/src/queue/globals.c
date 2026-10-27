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
void FUN_0042a1b8(void) { }
void FUN_0042a6c4(void) { }
void FUN_0042b06c(void) { }
void FUN_0042b808(void) { }
void FUN_0042bbb4(void) { }
void FUN_0042bbf8(void) { }
void FUN_0042bd70(void) { }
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
