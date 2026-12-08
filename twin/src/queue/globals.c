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
/* FUN_0042b06c @ 0x0042b06c (7 B): field +0x14 of the object at +0x10. */
uint32_t FUN_0042b06c(uint8_t *obj) {
    return *(uint32_t *)(*(uint8_t **)(obj + 0x10) + 0x14);
}
/* FUN_0042b808: the real transcription lives in w9_fonts*.c. */
/* FUN_0042bbb4: the real transcription lives in w9_fonts*.c. */
void FUN_0042bbf8(void) { }
/* FUN_0042bd70: the real transcription lives in w9_fonts*.c. */
void FUN_00454990(void) { }
void FUN_004c7f7c(void) { }
/* FUN_004c9610 @ 0x004c9610 (22 B): forward the +0x268 child. */
extern int FUN_0041b260(void *list, int32_t value);
int32_t FUN_004c9610(uint8_t *self, int32_t value) {
    FUN_0041b260(*(void **)(self + 0x268), value);
    return 0;
}
void FUN_004cb9ac(void) { }
void FUN_004cd544(void) { }
/* FUN_004cd7b0 @ 0x004cd7b0 (77 B): send the runner's WM_APP+0x1a
 * message with the two window names packed into the LPARAM. */
extern void *FUN_00405df8(void *s);
extern uint32_t FUN_0045b3f4(uint32_t obj);
extern intptr_t SendMessageA(void *wnd, uint32_t msg, uintptr_t wp, intptr_t lp);
void FUN_004cd7b0(uint8_t *self, uint32_t code) {
    uint32_t payload[3];
    payload[0] = 0x80000001u;
    payload[1] = (uint32_t)(uintptr_t)FUN_00405df8(*(void **)(self + 0x348));
    payload[2] = (uint32_t)(uintptr_t)FUN_00405df8(*(void **)(self + 0x34c));
    SendMessageA((void *)(uintptr_t)FUN_0045b3f4((uint32_t)(uintptr_t)self),
                 0x41au, code & 0xffu, (intptr_t)payload);
}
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
/* FUN_004ad5e8 @ 0x004ad5e8 (20 B): the room's instance array: count at
 * +0x68, pointer at +0x6c. */
uint32_t FUN_004ad5e8(uint8_t *room, int32_t idx) {
    int32_t count = *(int32_t *)(room + 0x68);
    return (idx >= 0 && idx < count)
        ? *(uint32_t *)(*(uint8_t **)(room + 0x6c) + idx * 4) : 0;
}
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
/* FUN_00403488 @ 0x00403488 (13 B): the decompiled body is a bare return. */
void FUN_00403488(void) { (void)0; }
/* FUN_00406d74 @ 0x00406d74 (15 B): forward to the string-slot helper. */
extern void FUN_00406868(int32_t dst, int32_t *src, char *desc, int32_t b);
void FUN_00406d74(void) { FUN_00406868(0, 0, 0, 0); }
/* FUN_00406d8c @ 0x00406d8c (6 B): forward to the list-release helper. */
extern void FUN_00406f2c(void *list, void *filler);
void FUN_00406d8c(void) { FUN_00406f2c(0, 0); }
/* FUN_0040704c @ 0x0040704c (31 B): advance to the next backslash or the
 * terminating NUL (CharNextA is one byte for the twin's ASCII strings). */
char *FUN_0040704c(char *s) {
    while (*s != '\0' && *s != '\\') {
        ++s;
    }
    return s;
}
void FUN_004238e8(void) {}
/* FUN_0049b8b4 @ 0x0049b8b4 (206 B): register one drawing surface. The
 * runner's remaining parameters are GDI pixel formats; the twin's software
 * surface does not model them, so its caller passes zeros for those fields. */
extern uint8_t DAT_00593904[];
extern int32_t DAT_0058d33c;
void FUN_0049b8b4(int32_t index,
                  uint32_t p2, uint32_t p3, uint32_t p4, uint32_t p5,
                  uint32_t p6, uint32_t p7, uint32_t p8, uint32_t p9,
                  uint32_t p10, uint32_t p11, uint32_t p12, uint32_t p13,
                  uint32_t p14, uint32_t p15, uint32_t p16, uint32_t p17,
                  uint32_t p18, uint32_t p19, uint32_t p20, uint32_t p21) {
    (void)p2; (void)p3;
    if (index < 0 || index >= 0x20) return;
    uint8_t *entry = DAT_00593904 + index * 0x50;
    if (*entry == 0) DAT_0058d33c += 1;
    *entry = 1;
    *(uint32_t *)(entry + 0x28) = p20;
    *(uint32_t *)(entry + 0x2c) = p21;
    *(uint32_t *)(entry + 0x30) = p18;
    *(uint32_t *)(entry + 0x34) = p19;
    *(uint32_t *)(entry + 0x38) = p16;
    *(uint32_t *)(entry + 0x3c) = p17;
    *(uint32_t *)(entry + 0x40) = p14;
    *(uint32_t *)(entry + 0x44) = p15;
    *(uint32_t *)(entry + 0x08) = p12;
    *(uint32_t *)(entry + 0x0c) = p13;
    *(uint32_t *)(entry + 0x10) = p10;
    *(uint32_t *)(entry + 0x14) = p11;
    *(uint32_t *)(entry + 0x18) = p8;
    *(uint32_t *)(entry + 0x1c) = p9;
    *(uint32_t *)(entry + 0x20) = p6;
    *(uint32_t *)(entry + 0x24) = p7;
    *(uint32_t *)(entry + 0x48) = p4;
    *(uint32_t *)(entry + 0x4c) = p5;
}
/* FUN_0049b9b0 @ 0x0049b9b0 (27 B): clear the whole drawing-surface table
 * and its registered count. The runner walks all 32 entries at 0x50-byte
 * stride; the twin's table is a real array now, so this is byte-for-byte the
 * decompiled loop. */
extern uint8_t DAT_00593904[];
extern int32_t DAT_0058d33c;
void FUN_0049b9b0(void) {
    for (uint8_t *entry = DAT_00593904; entry < DAT_00593904 + 32 * 0x50; entry += 0x50) {
        *entry = 0;
    }
    DAT_0058d33c = 0;
}

/* FUN_0049b984 @ 0x0049b984 (41 B): clear one surface slot and drop the
 * registered-surface count when it had been set. */
extern uint8_t DAT_00593904[];
extern int32_t DAT_0058d33c;
void FUN_0049b984(int32_t index) {
    if (index >= 0 && index < 0x20) {
        uint8_t *entry = DAT_00593904 + index * 0x50;
        if (*entry != 0) {
            DAT_0058d33c -= 1;
        }
        *entry = 0;
    }
}
void FUN_0049c394(void) {} void FUN_0049c3d8(void) {}
void FUN_0049caa8(void) {} void FUN_0049e748(void) {}
/* FUN_0049e774 @ 0x0049e774 (132 B, ret 8): set the layer z value. Raw
 * disassembly reads the two f32 constants at 0x49e7f8/0x49e7fc as
 * -16000.0/16000.0 and stores a clamped double when the z flag is set, or
 * zero when it is clear. The decompiler had dropped the stdcall double arg. */
extern uint8_t DAT_0058d35c;
extern double DAT_0058d360;
void FUN_0049e774(double value) {
    if (DAT_0058d35c == 0) {
        DAT_0058d360 = 0.0;
        return;
    }
    if (value < -16000.0) value = -16000.0;
    if (value > 16000.0) value = 16000.0;
    DAT_0058d360 = value;
}
void FUN_004a1a90(void) {}
void FUN_004a5aa4(void) {} void FUN_004a636c(void) {}
/* FUN_004a6458 @ 0x004a6458 (26 B): the runner's mask-descriptor lookup.
 * DAT_0058d3d4/dc are the descriptor table and its length. The twin decodes
 * masks in its own sprite path, so this table stays empty here; callers
 * already treat a zero descriptor as "use the sprite's own mask". */
void *DAT_0058d3d4[907];
uint32_t DAT_0058d3dc;
void *FUN_004a6458(int32_t index) {
    if (index >= 0 && (uint32_t)index < DAT_0058d3dc) {
        return DAT_0058d3d4[index];
    }
    return 0;
}
void FUN_004a78c8(void) {}
/* FUN_004a7c3c @ 0x004a7c3c (30 B): sprite exists check against the
 * runner's sprite table (DAT_0058d3e0, length DAT_0058d3e8). */
void *DAT_0058d3e0[1000];
uint32_t DAT_0058d3e8;
uint32_t FUN_004a7c3c(int32_t index) {
    return (index >= 0 && (uint32_t)index < DAT_0058d3e8
            && DAT_0058d3e0[index] != 0) ? 1u : 0u;
}
/* FUN_004a7d28 @ 0x004a7d28 (26 B): the sprite-table entry itself. */
void *FUN_004a7d28(int32_t index) {
    if (index >= 0 && (uint32_t)index < DAT_0058d3e8) {
        return DAT_0058d3e0[index];
    }
    return 0;
}
/* FUN_004ad5c0 @ 0x004ad5c0 (18 B): the eight-entry field array at +0x20. */
uint32_t FUN_004ad5c0(uint8_t *list, int32_t idx) {
    return (idx >= 0 && idx < 8) ? *(uint32_t *)(list + 0x20 + idx * 4) : 0;
}
/* FUN_004ad5d4 @ 0x004ad5d4 (18 B): the eight-entry field array at +0x44. */
uint32_t FUN_004ad5d4(uint8_t *list, int32_t idx) {
    return (idx >= 0 && idx < 8) ? *(uint32_t *)(list + 0x44 + idx * 4) : 0;
}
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
