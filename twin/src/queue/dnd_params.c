/*
 * dnd_params.c — DnD parameter evaluator.
 *
 * Transcribed 1:1 from decompile/out/decompiled/ (MonkeyStoryv400.exe, PE32,
 * image base 0x400000):
 *   FUN_005299c0 @ 0x005299c0 (471B) — evaluate an action record's parameter
 *       list and invoke the action's registered handler (format kind 7).
 *   FUN_00529be4 @ 0x00529be4 (501B) — same evaluator, but the handler is a
 *       condition: returns the condition result as int8 (0 = false).
 *
 * Record fields read (offsets from the CAction record):
 *   +0x10  relative flag (byte)          +0x14  kind (int32; 1 = args, 2 = expr)
 *   +0x18  builtin id (int32)            +0x24  arg count (int32)
 *   +0x28  arg code slots (int32 each; -1 = literal, else CCode blob id)
 *   +0x4c  relative-flag source byte
 *   +0x70  literal arg values, 0x18-byte stride
 *   +0x130 arg CCode blobs, 4-byte stride
 *
 * A builtin id < 100000 dispatches through the registered-handler table at
 * PTR_DAT_0058fbe8 (0x50-stride entries; +0x44 = handler fn, +0x4c =
 * Pro-Edition flag); 100000..499999 routes to FUN_005290fc (Pro builtins,
 * id-100000); >= 500000 routes to FUN_0051da48 (GML function call,
 * id-500000). The Pro gate shows the "only available in the Pro Edition."
 * dialog (string at 0x0053f44c's caller) when the flag is clear.
 *
 * The kind==2 records (expression params) evaluate a GML expression into a
 * 24-byte value slot with a saved/restored relative flag and a scratch
 * buffer of `arg count` 0x18-stride value slots backed by PTR_DAT_0058f6e4.
 */

#include <stdint.h>
#include <stddef.h>

/* ------------------------------------------------------------------ */
/* Engine state. Addresses from decompile/out/data.csv.                */
/* ------------------------------------------------------------------ */
extern int32_t *dnd_room_state;    /* PTR_DAT_0058f604 -> 0x006c73cc     */
extern int8_t  *dnd_pro_flag;      /* PTR_DAT_0058fb64                   */
extern int8_t  *dnd_relative_flag; /* PTR_DAT_0058f93c                   */
extern void   **dnd_builtin_table; /* PTR_DAT_0058fbe8 (0x50-stride)     */
extern void    *dnd_value_scratch; /* PTR_DAT_0058f6e4 (0x18-stride)     */

/* Helper seam — engine-side helpers owned by sibling modules. */
extern void    FUN_00406448(void *slot, void *fmt, int32_t kind);  /* 0x00406448 */
extern void    FUN_00406418(void *slot, void *fmt);                /* 0x00406418 */
extern void    FUN_00406534(void *slot, void *fmt, int32_t kind,
                            void *dtor, void *tag);                /* 0x00406534 */
extern void    FUN_004064e8(void *slot, void *fmt);                /* 0x004064e8 */
extern void    FUN_0040674c(void *dst, void *src, void *fmt);      /* 0x0040674c */
extern int32_t FUN_00403498(void);                                 /* 0x00403498 */
extern void    FUN_0053f44c(const char *msg, int32_t kind);        /* 0x0053f44c */
extern void    FUN_00528cbc(void *self, void *other,
                            void *ccode, void *out_val);           /* 0x00528cbc */
extern void    FUN_005290fc(int32_t builtin_id, void *self, void *other,
                            void *args, int32_t argc,
                            void *scratch, void *ret);             /* 0x005290fc */
extern void    FUN_0051da48(int32_t fn_id, void *self, void *other,
                            void *args, int32_t argc,
                            void *scratch, void *ret);             /* 0x0051da48 */
extern void    FUN_005295dc(void *self, void *other, void *rec);   /* 0x005295dc */
extern void    FUN_005297ac(void *self, void *other, void *rec);   /* 0x005297ac */

/* The value-object destructor strings the decompile shows for the
 * scratch buffers (they are value-array format slots of kind 7). */
extern char *PTR_DAT_005436f0;

/* ================================================================== */
/* Shared prologue/epilogue of 0x005299c0 and 0x00529be4:              */
/*   - scratch slot 0 is a kind-7 value object (FUN_00406448),         */
/*   - local_1c is a 24-byte value object (FUN_00406418),              */
/*   - both are released at exit (FUN_00406534 / FUN_004064e8).        */
/* The evaluator itself:                                               */
/*   kind == 1:  set the relative flag from record+0x10/0x4c, evaluate */
/*               each argument (literal copy from record+0x70 via      */
/*               FUN_0040674c when the arg's code slot is -1, else a   */
/*               GML CCode eval via FUN_00528cbc), then invoke the     */
/*               builtin's registered handler (or the Pro / GML        */
/*               function route for ids >= 100000).                    */
/*   kind == 2:  delegate to FUN_005295dc / FUN_005297ac (the          */
/*               expression-parameter evaluators, which evaluate a     */
/*               GML expression into local_1c with a saved/restored    */
/*               relative flag).                                       */
/* ================================================================== */

/* FUN_005299c0 @ 0x005299c0 (471B) — statement (action) parameter eval. */
void FUN_005299c0(void *param_1, void *param_2, void *param_3)
{
    int32_t iVar1;
    void *puVar2;
    int32_t local_d0;
    uint8_t local_c4[168];
    uint8_t local_1c[24];

    FUN_00406448(local_c4, PTR_DAT_005436f0, 7);
    FUN_00406418(local_1c, PTR_DAT_005436f0);
    if (*(int32_t *)((uint8_t *)param_3 + 0x14) == 1) {
        if (*(int8_t *)((uint8_t *)param_3 + 0x10) == '\0') {
            *dnd_relative_flag = 0;
        } else {
            *dnd_relative_flag = *(int8_t *)((uint8_t *)param_3 + 0x4c);
        }
        local_d0 = *(int32_t *)((uint8_t *)param_3 + 0x24);
        if (-1 < local_d0 - 1) {
            iVar1 = 0;
            puVar2 = local_c4;
            do {
                if (*(int32_t *)((uint8_t *)param_3 + 0x28 + iVar1 * 4) == -1) {
                    FUN_0040674c(puVar2, (uint8_t *)param_3 + 0x70 + iVar1 * 0x18,
                                 PTR_DAT_005436f0);
                } else {
                    FUN_00528cbc(param_1, param_2,
                                 *(void **)((uint8_t *)param_3 + 0x130 + iVar1 * 4),
                                 puVar2);
                }
                iVar1 = iVar1 + 1;
                puVar2 = (uint8_t *)puVar2 + 0x18;
                local_d0 = local_d0 - 1;
            } while (local_d0 != 0);
        }
        iVar1 = *(int32_t *)((uint8_t *)param_3 + 0x18);
        if (iVar1 < 500000) {
            if (iVar1 < 100000) {
                if ((*dnd_pro_flag == '\0') &&
                    (*(int8_t *)((uint8_t *)dnd_builtin_table + 0x4c + iVar1 * 0x50) != '\0')) {
                    FUN_0053f44c("This action is only available in the Pro Edition.", 0);
                } else {
                    {
                        void (**handler)(void *, void *, void *, void *, int32_t, void *) =
                            (void (**)(void *, void *, void *, void *, int32_t, void *))
                            ((uint8_t *)dnd_builtin_table + 0x44 + iVar1 * 0x50);
                        (*handler)(param_1, param_2,
                                *(void **)((uint8_t *)param_3 + 0x24), local_1c, 6, local_c4);
                    }
                }
            } else {
                FUN_005290fc(iVar1 - 100000, param_1, param_2, local_1c, 6,
                             local_c4, *(void **)((uint8_t *)param_3 + 0x24));
            }
        } else {
            FUN_0051da48(iVar1 - 500000, param_1, param_2, local_1c, 6,
                         local_c4, *(void **)((uint8_t *)param_3 + 0x24));
        }
    } else {
        FUN_005295dc(param_1, param_2, param_3);
    }
    FUN_00406534(local_c4, PTR_DAT_005436f0, 7, 0, 0);
    FUN_004064e8(local_1c, PTR_DAT_005436f0);
}

/* FUN_00529be4 @ 0x00529be4 (501B) — condition (if-action) parameter eval.
 * Same argument-evaluation as FUN_005299c0; the registered handler returns
 * the condition result, which this function propagates to its caller as
 * int8 (0 = false). The condition callee is FUN_00529be4's own tail: it
 * returns the handler's result directly.
 */
int8_t FUN_00529be4(void *param_1, void *param_2, void *param_3)
{
    int8_t result = 1;
    int32_t iVar1;
    void *puVar2;
    int32_t local_d0;
    uint8_t local_c4[168];
    uint8_t local_1c[24];

    FUN_00406448(local_c4, PTR_DAT_005436f0, 7);
    FUN_00406418(local_1c, PTR_DAT_005436f0);
    if (*(int32_t *)((uint8_t *)param_3 + 0x14) == 1) {
        if (*(int8_t *)((uint8_t *)param_3 + 0x10) == '\0') {
            *dnd_relative_flag = 0;
        } else {
            *dnd_relative_flag = *(int8_t *)((uint8_t *)param_3 + 0x4c);
        }
        local_d0 = *(int32_t *)((uint8_t *)param_3 + 0x24);
        if (-1 < local_d0 - 1) {
            iVar1 = 0;
            puVar2 = local_c4;
            do {
                if (*(int32_t *)((uint8_t *)param_3 + 0x28 + iVar1 * 4) == -1) {
                    FUN_0040674c(puVar2, (uint8_t *)param_3 + 0x70 + iVar1 * 0x18,
                                 PTR_DAT_005436f0);
                } else {
                    FUN_00528cbc(param_1, param_2,
                                 *(void **)((uint8_t *)param_3 + 0x130 + iVar1 * 4),
                                 puVar2);
                }
                iVar1 = iVar1 + 1;
                puVar2 = (uint8_t *)puVar2 + 0x18;
                local_d0 = local_d0 - 1;
            } while (local_d0 != 0);
        }
        iVar1 = *(int32_t *)((uint8_t *)param_3 + 0x18);
        if (iVar1 < 500000) {
            if (iVar1 < 100000) {
                if ((*dnd_pro_flag == '\0') &&
                    (*(int8_t *)((uint8_t *)dnd_builtin_table + 0x4c + iVar1 * 0x50) != '\0')) {
                    FUN_0053f44c("This action is only available in the Pro Edition.", 0);
                } else {
                    {
                        int8_t (**handler)(void *, void *, void *, void *, int32_t, void *) =
                            (int8_t (**)(void *, void *, void *, void *, int32_t, void *))
                            ((uint8_t *)dnd_builtin_table + 0x44 + iVar1 * 0x50);
                        result = (*handler)(
                            param_1, param_2,
                            *(void **)((uint8_t *)param_3 + 0x24), local_1c, 6, local_c4);
                    }
                }
            } else {
                FUN_005290fc(iVar1 - 100000, param_1, param_2, local_1c, 6,
                             local_c4, *(void **)((uint8_t *)param_3 + 0x24));
                result = 0;   /* [INFERENCE] Pro-route return not observed */
            }
        } else {
            FUN_0051da48(iVar1 - 500000, param_1, param_2, local_1c, 6,
                         local_c4, *(void **)((uint8_t *)param_3 + 0x24));
            result = 0;       /* [INFERENCE] GML-route return not observed */
        }
    } else {
        FUN_005297ac(param_1, param_2, param_3);
        result = 0;
    }
    FUN_00406534(local_c4, PTR_DAT_005436f0, 7, 0, 0);
    FUN_004064e8(local_1c, PTR_DAT_005436f0);
    return result;
}
