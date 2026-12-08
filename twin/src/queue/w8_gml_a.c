/* w8_gml_a.c — Wave 8 batch A: the GML compiler's escape/lex helpers,
 * the DnD record evaluator FUN_005297ac, the node-tree fixup walkers
 * (0x00541xxx-0x00542xxx), and the string/list primitives around
 * 0x0052xxxx. All 25 functions transcribed from
 * decompile/out/decompiled/, each cited to its address.
 *
 * Conventions (per strings.c / dnd_params.c):
 *   - Delphi AnsiString: a string datum points at its first character;
 *     the length is the int32 at [ptr-4], the refcount at [ptr-8].
 *     A nil string is 0 and reads as length 0.
 *   - Ghidra's SEH frame bookkeeping (in_FS_OFFSET chain, thunk/orphan
 *     stores, the Delphi try/finally epilogues FUN_00405958 and
 *     FUN_00406534 where they only release scratch strings) is compiler
 *     scaffolding and is dropped; value-object releases with semantic
 *     content are kept.
 *   - undefined4 → int32_t for integer/pointer use, per call sites.
 */
#include <stdint.h>
#include <stddef.h>

/* ---- externs (callees outside this batch; signatures per decompile) - */

/* Delphi string layer (strings.c defines FUN_00405988/FUN_00405d44). */
extern void FUN_00405988(int32_t *dest, int32_t src);          /* 0x00405988: string set (refcounted) */
extern void FUN_00405de8(void *str);                            /* 0x00405de8: string deref/refcount touch */
extern void FUN_00405934(int32_t *slot);                        /* 0x00405934: nil-init a string slot */
extern void FUN_00405b1c(int32_t *dest, int32_t src);           /* 0x00405b1c: string set (init form) */
extern void FUN_00405c00(int32_t *slot, int32_t src);           /* 0x00405c00: string assign */
extern void FUN_00405c44(void *dst, int32_t a, int32_t b);      /* 0x00405c44: concat (save.c's shape differs by TU; the decompile passes string ints here) */
extern void FUN_00405cb8(int32_t *slot, int32_t idx);           /* 0x00405cb8: indexed string assign */
extern void FUN_00405e58(int32_t str, int32_t idx, int32_t n);  /* 0x00405e58: substring splice */
extern void FUN_00405b98(int32_t *dst, void *src);              /* 0x00405b98: entry copy */
extern int32_t FUN_00405d44(uint32_t *a, uint32_t *b);          /* 0x00405d44: string compare (strings.c) */

/* Value objects (kind-7 slots; dnd_params.c shapes). */
extern void FUN_00406418(void *slot, void *fmt);                /* 0x00406418 */
extern void FUN_00406448(void *slot, void *fmt, int32_t kind);  /* 0x00406448 */
extern void FUN_004064e8(void *slot, void *fmt);                /* 0x004064e8 */
extern void FUN_00406534(void *slot, void *fmt, int32_t kind, void *dtor, void *tag); /* 0x00406534 */
extern void FUN_0040674c(void *dst, void *src, void *fmt);      /* 0x0040674c: value copy */
extern void *FUN_0040695c(int32_t n, void *fmt);                /* 0x0040695c: list alloc */
extern void FUN_00406970(void *list, void *fmt);                /* 0x00406970: list free */

/* GML list layer (lists.c defines FUN_00406d64/FUN_00406f20). */
extern int32_t FUN_00406d64(void *list);                        /* 0x00406d64: element capacity */
extern void FUN_00406f20(void *list_slot, void *filler, int32_t flag, int32_t n); /* 0x00406f20: resize */

/* Out-of-batch callees. */
extern int32_t FUN_00403498(void);                              /* 0x00403498: step counter (dnd_core.c) */
extern int32_t FUN_00404d54(int32_t *ecx_out, char *dl_out);    /* 0x00404d54: alloc, EAX/ECX/DL return */
extern void FUN_00404dac(int32_t obj);                          /* 0x00404dac */
extern void FUN_004536d0(void *a, void *b);                     /* 0x004536d0 */
extern uint32_t FUN_004812f0(void *stream);                     /* 0x004812f0: read u32 (w7_collision_a.c) */
extern uint8_t FUN_004813b8(void *stream);                      /* 0x004813b8: read u32 as bool */
extern void FUN_004a8da0(void *inst, void *stream);             /* 0x004a8da0 */
extern void FUN_004a8b10(void *inst, int32_t id);               /* 0x004a8b10 */
extern void FUN_0052649c(void *self, void *other, void *ccode, void *out); /* 0x0052649c: unary op eval (vm.c) */
extern void FUN_00528cbc(void *self, void *other, void *ccode, void *out_val); /* 0x00528cbc */
extern void FUN_0053ee54(void *ctx, void *node, const char *msg); /* 0x0053ee54: runner error (runner_error.c) */
extern void FUN_005439d0(uint32_t *node, uint32_t opcode);           /* 0x005439d0: node ctor (vm.h layout) */
extern void FUN_0052c950(void *a, int32_t b, void *c);          /* 0x0052c950 */
extern void FUN_0052c908(int32_t *self, int32_t dst, uint8_t flag, void *extra); /* 0x0052c908 */
extern char FUN_0040f8d8(int32_t str, int32_t idx);             /* 0x0040f8d8: escape check */
extern int32_t FUN_0052a97c(uint8_t ch);                        /* 0x0052a97c: escaped-char -> string */

/* Out-of-batch callees in this batch's family (FUN_0052b84c's own
 * helpers live below; these three are cited but owned elsewhere). */
extern int32_t FUN_00541b88(void *a, void *b, int32_t c);       /* 0x00541b88 */
extern char FUN_00543394(int32_t str);                          /* 0x00543394 */
extern void FUN_0054351c(void *a, void *b);                     /* 0x0054351c */

/* ---- intra-batch forward declarations ------------------------------ */
void FUN_0052b7d8(void *param_1, void *param_2);   /* 0x0052b7d8 */
uint8_t FUN_0052bb00(int32_t param_1);             /* 0x0052bb00 */
int32_t FUN_0052a750(int32_t param_1, int32_t param_2); /* 0x0052a750 */
uint8_t FUN_0052a8f8(int32_t param_1, int32_t param_2); /* 0x0052a8f8 */
void FUN_0052a218(int32_t param_1);                /* 0x0052a218 */
int32_t FUN_00541f18(void *a, void *b, int32_t c, int32_t *d);  /* 0x00541f18 */
int32_t FUN_00541de8(void *a, void *b, int32_t c, int32_t *d);  /* 0x00541de8 */
int32_t FUN_00541cb8(void *a, void *b, int32_t c, int32_t *d);  /* 0x00541cb8 */
void FUN_00543354(void *a, int32_t *b);            /* 0x00543354 */
void FUN_005433bc(void *a, int32_t *b);            /* 0x005433bc */
void FUN_00543424(void *a, int32_t *b);            /* 0x00543424 */
void FUN_005434a4(void *a, int32_t *b);            /* 0x005434a4 */

/* ---- runner globals (defined in globals.c / owning waves) ----------- */
extern char DAT_0058f158;          /* 0x0058f158: the quote character   */
extern int32_t DAT_0058f1a8;       /* 0x0058f1a8: append cursor         */
extern int32_t DAT_0058f128;       /* 0x0058f128: builtin-name count    */
extern int32_t DAT_0058f144;       /* 0x0058f144: instance-name count   */
extern int32_t *DAT_0058f13c;      /* 0x0058f13c: instance flags        */
extern int32_t *DAT_0058f140;      /* 0x0058f140: instance names        */
extern void *DAT_0058f124;         /* 0x0058f124: the global instance   */
extern int32_t *DAT_0058f134;      /* 0x0058f134: script-name list      */
extern int32_t DAT_0058f138;       /* 0x0058f138: script-name cursor    */
extern int32_t DAT_006d3060[];     /* 0x006d3060: collect buffer        */
extern uint8_t *DAT_006d2a6c;      /* 0x006d2a6c: room-order byte string */
extern uint8_t *DAT_006dce28;      /* 0x006dce28: escape map (lower)    */
extern uint8_t *DAT_006dcf28;      /* 0x006dcf28: escape map (upper)    */
extern uint8_t DAT_0052a978;       /* 0x0052a978: initial escape flags  */
extern uint8_t *PTR_DAT_0058f93c;  /* 0x0058f93c -> relative flag (globals.c: dnd_relative_flag) */
extern void *PTR_DAT_0058f6e4;     /* 0x0058f6e4: scratch value array (dnd_value_scratch) */
extern void *PTR_DAT_005436f0;     /* 0x005436f0: the Delphi empty-string anchor */
extern void *PTR_DAT_0054370c;     /* 0x0054370c: node value-object fmt */
extern void *PTR_DAT_00543728;     /* 0x00543728: node list fmt         */
extern void *PTR_DAT_005259e8;     /* 0x005259e8: byte-list filler      */
extern void *PTR_orphan_00526298_00526294; /* 0x00526294: string-list filler */
extern uint8_t *DAT_0058f71c;      /* 0x0058f71c: the VM error flag (vm.c) */
extern double _DAT_00543418;       /* 0x00543418: comparison constant   */

/* string length: the int32 at [str-4]; nil reads as 0 (FUN_00405bf4's
 * shape, inlined at every decompile site). */
static int32_t s_len(int32_t str)
{
    if (str == 0) {
        return 0;
    }
    return ((int32_t *)(intptr_t)str)[-1];
}

/* ================================================================== */

/* FUN_0052a750 @ 0x0052a750 (423B) — character class of the expression
 * string's position param_2: 0 past the end, 1 escaped/inert, 2
 * separator ('/' ':'), 3 comparison/escape ('!' '<' '>' '\\'), 4
 * leading-digit pair ('0' 'A' 'C' 'L'), 5 trailing pair ('#' '9' 'a'
 * 'c' 'l'), 6 a closing quote, 7 an opening quote (DAT_0058f158). */
int32_t FUN_0052a750(int32_t param_1, int32_t param_2)
{
    char cVar1;
    char cVar2;
    int32_t iVar3;
    int32_t uVar4;
    int32_t bVar5;   /* the decompile's bool chain */

    uVar4 = 1;
    cVar1 = '\0';
    iVar3 = 0;
    if (param_1 != 0) {
        iVar3 = s_len(param_1);
    }
    if (param_2 <= iVar3) {
        cVar1 = *(char *)(param_1 + -1 + param_2);
    }
    iVar3 = 0;
    if (param_1 != 0) {
        iVar3 = s_len(param_1);
    }
    if (iVar3 < param_2) {
        return 0;
    }
    cVar2 = FUN_0040f8d8(param_1, param_2);
    if (cVar2 != '\0') {
        return 1;
    }
    if (((1 < param_2) &&
         (*(char *)(param_1 + -2 + param_2) == '\\')) &&
        ((cVar2 = FUN_0040f8d8(param_1, param_2 + -1), cVar2 == '\0') &&
         (((param_2 < 3 || (*(char *)(param_1 + -3 + param_2) != '\\')) ||
           (cVar2 = FUN_0040f8d8(param_1, param_2 + -2), cVar2 != '\0'))))) {
        return 1;
    }
    if (cVar1 == DAT_0058f158) {
        iVar3 = 0;
        if (param_1 != 0) {
            iVar3 = s_len(param_1);
        }
        bVar5 = 3 < iVar3;
    } else {
        bVar5 = 0;
    }
    if (bVar5) {
        iVar3 = 0;
        if (param_1 != 0) {
            iVar3 = s_len(param_1);
        }
        bVar5 = iVar3 + -4 < param_2;
    }
    if (bVar5) {
        return 6;
    }
    iVar3 = 0;
    if (param_1 != 0) {
        iVar3 = s_len(param_1);
    }
    if (iVar3 < 4) {
        bVar5 = 0;
    } else {
        iVar3 = 0;
        if (param_1 != 0) {
            iVar3 = s_len(param_1);
        }
        bVar5 = iVar3 + -4 < param_2;
    }
    if (bVar5) {
        bVar5 = *(char *)(param_1 + -2 + param_2) == DAT_0058f158;
    } else {
        bVar5 = 0;
    }
    if (bVar5) {
        if (((param_2 < 3) || (*(char *)(param_1 + -3 + param_2) != '\\')) ||
            (cVar2 = FUN_0040f8d8(param_1, param_2 + -2), cVar2 == '\x02')) {
            bVar5 = 1;
        } else {
            bVar5 = 0;
        }
    } else {
        bVar5 = 0;
    }
    if (bVar5) {
        uVar4 = 7;
    } else if ((cVar1 == '/') || (cVar1 == ':')) {
        uVar4 = 2;
    } else if ((((cVar1 == '!') || (cVar1 == '<')) || (cVar1 == '>')) ||
               (cVar1 == '\\')) {
        uVar4 = 3;
    } else if (((cVar1 == '#') || (cVar1 == '9')) ||
               ((cVar1 == 'a' || ((cVar1 == 'c' || (cVar1 == 'l')))))) {
        uVar4 = 5;
    } else if ((((cVar1 == '0') || (cVar1 == 'A')) || (cVar1 == 'C')) ||
               (cVar1 == 'L')) {
        uVar4 = 4;
    }
    return uVar4;
}

/* FUN_0052a8f8 @ 0x0052a8f8 (126B) — scan param_1's characters up to
 * param_2, accumulating escape flags over DAT_0052a978: bit0 '!', bit1
 * a bare '>', bit2 a '<' pair member, bit3 position param_2 is a
 * string-start class (FUN_0052a750 == 1). */
uint8_t FUN_0052a8f8(int32_t param_1, int32_t param_2)
{
    char cVar1;
    uint8_t bVar2;
    int32_t iVar3;
    int32_t iVar4;

    iVar4 = 0;
    if (param_1 != 0) {
        iVar4 = s_len(param_1);
    }
    bVar2 = DAT_0052a978;
    if (0 < iVar4) {
        iVar3 = 1;
        do {
            cVar1 = *(char *)(param_1 + -1 + iVar3);
            if (cVar1 == '!') {
                bVar2 = bVar2 | 1;
            } else if ((cVar1 == '>') && (iVar3 < param_2)) {
                bVar2 = bVar2 & 0xfb;
                if ((iVar3 < 2) || (*(char *)(param_1 + -2 + iVar3) != '<')) {
                    bVar2 = bVar2 | 2;
                }
            } else if ((cVar1 == '<') && (iVar3 < param_2)) {
                bVar2 = bVar2 & 0xfd | 4;
            }
            iVar3 = iVar3 + 1;
            iVar4 = iVar4 + -1;
        } while (iVar4 != 0);
    }
    cVar1 = FUN_0052a750(param_1, param_2);
    if (cVar1 == '\x01') {
        bVar2 = bVar2 | 8;
    }
    return bVar2;
}

/* FUN_0052a9a0 @ 0x0052a9a0 (578B) — expand the escapes in expression
 * string param_1 into *param_4 (initialised to param_2). Bit0 of
 * FUN_0052a8f8(param_1,1) selects the forward pass (left-to-right,
 * cursor iVar7 from 1) or the backward pass (right-to-left, cursor
 * iVar7 from the end). Class 1/2 characters are replaced by
 * FUN_0052a97c's escape expansion; class 4/5 characters pad the
 * result with empty strings so the cursor stays in range. */
void FUN_0052a9a0(int32_t param_1, int32_t param_2, int32_t param_3,
                  int32_t *param_4)
{
    uint8_t bVar2;
    char cVar3;
    int32_t uVar4;
    int32_t iVar5;
    int32_t iVar6;
    int32_t iVar7;
    int32_t iVar8;
    int32_t local_28;
    int32_t local_30;
    int32_t local_38;
    int32_t local_40;

    FUN_00405988(param_4, param_2);
    bVar2 = FUN_0052a8f8(param_1, 1);
    if ((bVar2 & 1) == 0) {
        iVar7 = 1;
        iVar6 = 0;
        if (param_1 != 0) {
            iVar6 = s_len(param_1);
        }
        if (0 < iVar6) {
            iVar8 = 1;
            do {
                cVar3 = FUN_0052a750(param_1, iVar8);
                if ((uint8_t)(cVar3 - 1) < 2) {
                    iVar5 = s_len(*param_4);
                    FUN_00405e58(*param_4, 1, iVar7 + -1);
                    uVar4 = FUN_0052a97c(*(uint8_t *)(param_1 + -1 + iVar8));
                    FUN_00405b1c(&local_28, uVar4);
                    local_30 = local_28;
                    FUN_00405e58(*param_4, iVar7, (iVar5 - iVar7) + 1);
                    FUN_00405cb8(param_4, 3);
                    iVar7 = iVar7 + 1;
                } else if ((uint8_t)(cVar3 - 4) < 2) {
                    iVar5 = s_len(*param_4);
                    if (iVar5 < iVar7) {
                        FUN_00405b1c(&local_30, 0);
                        FUN_00405c00(param_4, local_30);
                    }
                    iVar7 = iVar7 + 1;
                }
                iVar8 = iVar8 + 1;
                iVar6 = iVar6 + -1;
            } while (iVar6 != 0);
        }
    } else {
        iVar7 = s_len(*param_4);
        iVar6 = 0;
        if (param_1 != 0) {
            iVar6 = s_len(param_1);
        }
        if (-1 < iVar6 + -1) {
            int32_t local_10 = 0;
            do {
                iVar8 = 0;
                if (param_1 != 0) {
                    iVar8 = s_len(param_1);
                }
                cVar3 = FUN_0052a750(param_1, iVar8 - local_10);
                if ((uint8_t)(cVar3 - 1) < 2) {
                    iVar5 = s_len(*param_4);
                    FUN_00405e58(*param_4, 1, iVar7);
                    uVar4 = FUN_0052a97c(*(uint8_t *)(param_1 + -1 + (iVar8 - local_10)));
                    FUN_00405b1c(&local_38, uVar4);
                    FUN_00405e58(*param_4, iVar7 + 1, iVar5 - iVar7);
                    FUN_00405cb8(param_4, 3);
                } else if ((uint8_t)(cVar3 - 4) < 2) {
                    if (iVar7 < 1) {
                        FUN_00405b1c(&local_40, 0);
                        FUN_00405c44(param_4, local_40, *param_4);
                    } else {
                        iVar7 = iVar7 + -1;
                    }
                }
                local_10 = local_10 + 1;
                iVar6 = iVar6 + -1;
            } while (iVar6 != 0);
        }
    }
    return;
}

/* FUN_005297ac @ 0x005297ac (505B) — evaluate a DnD action record's
 * argument list (record kind 2 at +0x14). The 0x18-byte value slots
 * are built in the PTR_DAT_0058f6e4 scratch array, the relative flag
 * (PTR_DAT_0058f93c) is taken from +0x10/+0x4c, each argument's code
 * slot at +0x28 (==-1: a literal copied from +0x70) or +0x130 (an
 * expression evaluated by FUN_00528cbc), the +0x20 result through
 * local_1c, then the scratch array is copied back and the flag
 * restored. */
void FUN_005297ac(void *param_1, void *param_2, void *param_3)
{
    uint8_t uVar1;
    int32_t iVar2;
    uint8_t *puVar3;
    uint8_t *puVar5;
    uint8_t local_c4[168];
    uint8_t local_1c[24];

    FUN_00406448(local_c4, PTR_DAT_005436f0, 7);
    FUN_00406418(local_1c, PTR_DAT_005436f0);
    if (*(int32_t *)((uint8_t *)param_3 + 0x14) == 2) {
        iVar2 = *(int32_t *)((uint8_t *)param_3 + 0x24);
        if (-1 < iVar2 + -1) {
            puVar5 = local_c4;
            puVar3 = (uint8_t *)PTR_DAT_0058f6e4;
            do {
                FUN_0040674c(puVar5, puVar3, PTR_DAT_005436f0);
                puVar5 = puVar5 + 0x18;
                puVar3 = puVar3 + 0x18;
                iVar2 = iVar2 + -1;
            } while (iVar2 != 0);
        }
        uVar1 = *(uint8_t *)PTR_DAT_0058f93c;
        if (*(int8_t *)((uint8_t *)param_3 + 0x10) == '\0') {
            *PTR_DAT_0058f93c = 0;
        } else {
            *PTR_DAT_0058f93c = *(uint8_t *)((uint8_t *)param_3 + 0x4c);
        }
        iVar2 = *(int32_t *)((uint8_t *)param_3 + 0x24);
        if (-1 < iVar2 + -1) {
            int32_t iVar4 = 0;
            puVar3 = (uint8_t *)PTR_DAT_0058f6e4;
            do {
                if (*(int32_t *)((uint8_t *)param_3 + 0x28 + iVar4 * 4) == -1) {
                    FUN_0040674c(puVar3, (uint8_t *)param_3 + 0x70 + iVar4 * 0x18,
                                 PTR_DAT_005436f0);
                } else {
                    FUN_00528cbc(param_1, param_2,
                                 *(void **)((uint8_t *)param_3 + 0x130 + iVar4 * 4),
                                 puVar3);
                }
                iVar4 = iVar4 + 1;
                puVar3 = puVar3 + 0x18;
                iVar2 = iVar2 + -1;
            } while (iVar2 != 0);
        }
        FUN_00528cbc(param_1, param_2,
                     *(void **)((uint8_t *)param_3 + 0x20), local_1c);
        iVar2 = *(int32_t *)((uint8_t *)param_3 + 0x24);
        if (-1 < iVar2 + -1) {
            puVar5 = local_c4;
            puVar3 = (uint8_t *)PTR_DAT_0058f6e4;
            do {
                FUN_0040674c(puVar3, puVar5, PTR_DAT_005436f0);
                puVar3 = puVar3 + 0x18;
                puVar5 = puVar5 + 0x18;
                iVar2 = iVar2 + -1;
            } while (iVar2 != 0);
        }
        *PTR_DAT_0058f93c = uVar1;
    }
    FUN_00406534(local_c4, PTR_DAT_005436f0, 7, 0, 0);
    FUN_004064e8(local_1c, PTR_DAT_005436f0);
    return;
}

/* ---- node-tree fixup walkers (0x00541xxx-0x00542xxx) ---------------- */
/* Shared shape: build param_4 from the token at token_index (param_3)
 * of the token list at *(param_2+4) (+0x20 = the opcode dword), then,
 * while the next token's opcode is in this walker's class, wrap the
 * node in a 0x3f3 prefix node (kind 2 at +0x28, a fresh 1-element list
 * at +0x2c holding a copy) and continue from the next token. The
 * shared prologue/epilogue are FUN_00406418/FUN_004064e8 on the
 * local_3c value object. */

/* FUN_00542050 @ 0x00542050 (295B) — token opcodes 0xc9/0xca/0xd8. */
void FUN_00542050(void *param_1, void *param_2, int32_t param_3,
                  int32_t *param_4)
{
    uint8_t cVar1;
    int32_t iVar2;
    int32_t iVar4;
    uint8_t local_3c[56];

    FUN_00406418(local_3c, PTR_DAT_0054370c);
    FUN_005439d0(param_4,
                 *(int32_t *)(*(int32_t *)((uint8_t *)param_2 + 4) + 0x20 +
                              param_3 * 0x28));
    iVar4 = FUN_00541f18(param_1, param_2, param_3, 0);
    cVar1 = *DAT_0058f71c;
    while ((cVar1 == '\0') &&
           ((iVar2 = *(int32_t *)(*(int32_t *)((uint8_t *)param_2 + 4) +
                                  iVar4 * 0x28),
             (uint32_t)(iVar2 - 0xc9) < 2 || (iVar2 == 0xd8)))) {
        FUN_0040674c(local_3c, param_4, PTR_DAT_0054370c);
        *param_4 = 0x3f3;
        param_4[10] = 2;
        param_4[11] = (int32_t)(intptr_t)FUN_0040695c(4, PTR_DAT_00543728);
        FUN_00406f20((void *)(intptr_t)param_4[11], PTR_DAT_00543728, 1, 2);
        FUN_0040674c(*(void **)(intptr_t)param_4[11], local_3c, PTR_DAT_0054370c);
        param_4[1] = *(int32_t *)(*(int32_t *)((uint8_t *)param_2 + 4) +
                                  iVar4 * 0x28);
        iVar4 = FUN_00541f18(param_1, param_2, iVar4 + 1, 0);
        cVar1 = *DAT_0058f71c;
    }
    FUN_004064e8(local_3c, PTR_DAT_0054370c);
    return;
}

/* FUN_00541f18 @ 0x00541f18 (293B) — token opcodes 0x65/0xcc-0xd1. */
int32_t FUN_00541f18(void *param_1, void *param_2, int32_t param_3,
                  int32_t *param_4)
{
    uint8_t cVar1;
    int32_t iVar2;
    int32_t iVar4;
    uint8_t local_3c[56];

    FUN_00406418(local_3c, PTR_DAT_0054370c);
    FUN_005439d0(param_4,
                 *(int32_t *)(*(int32_t *)((uint8_t *)param_2 + 4) + 0x20 +
                              param_3 * 0x28));
    iVar4 = FUN_00541de8(param_1, param_2, param_3, 0);
    cVar1 = *DAT_0058f71c;
    while ((cVar1 == '\0') &&
           ((iVar2 = *(int32_t *)(*(int32_t *)((uint8_t *)param_2 + 4) +
                                  iVar4 * 0x28),
             (iVar2 == 0x65) || (uint32_t)(iVar2 - 0xcc) < 6))) {
        FUN_0040674c(local_3c, param_4, PTR_DAT_0054370c);
        *param_4 = 0x3f3;
        param_4[10] = 2;
        param_4[11] = (int32_t)(intptr_t)FUN_0040695c(4, PTR_DAT_00543728);
        FUN_00406f20((void *)(intptr_t)param_4[11], PTR_DAT_00543728, 1, 2);
        FUN_0040674c(*(void **)(intptr_t)param_4[11], local_3c, PTR_DAT_0054370c);
        param_4[1] = *(int32_t *)(*(int32_t *)((uint8_t *)param_2 + 4) +
                                  iVar4 * 0x28);
        iVar4 = FUN_00541de8(param_1, param_2, iVar4 + 1, 0);
        cVar1 = *DAT_0058f71c;
    }
    FUN_004064e8(local_3c, PTR_DAT_0054370c);
    return iVar4;
}

/* FUN_00541de8 @ 0x00541de8 (286B) — token opcodes 0xd9-0xdb. */
int32_t FUN_00541de8(void *param_1, void *param_2, int32_t param_3,
                  int32_t *param_4)
{
    uint8_t cVar1;
    int32_t iVar3;
    uint8_t local_3c[56];

    FUN_00406418(local_3c, PTR_DAT_0054370c);
    FUN_005439d0(param_4,
                 *(int32_t *)(*(int32_t *)((uint8_t *)param_2 + 4) + 0x20 +
                              param_3 * 0x28));
    iVar3 = FUN_00541cb8(param_1, param_2, param_3, 0);
    cVar1 = *DAT_0058f71c;
    while ((cVar1 == '\0') &&
           ((uint32_t)(*(int32_t *)(*(int32_t *)((uint8_t *)param_2 + 4) +
                                     iVar3 * 0x28) - 0xd9) < 3)) {
        FUN_0040674c(local_3c, param_4, PTR_DAT_0054370c);
        *param_4 = 0x3f3;
        param_4[10] = 2;
        param_4[11] = (int32_t)(intptr_t)FUN_0040695c(4, PTR_DAT_00543728);
        FUN_00406f20((void *)(intptr_t)param_4[11], PTR_DAT_00543728, 1, 2);
        FUN_0040674c(*(void **)(intptr_t)param_4[11], local_3c, PTR_DAT_0054370c);
        param_4[1] = *(int32_t *)(*(int32_t *)((uint8_t *)param_2 + 4) +
                                  iVar3 * 0x28);
        iVar3 = FUN_00541cb8(param_1, param_2, iVar3 + 1, 0);
        cVar1 = *DAT_0058f71c;
    }
    FUN_004064e8(local_3c, PTR_DAT_0054370c);
    return iVar3;
}

/* FUN_00541cb8 @ 0x00541cb8 (286B) — token opcodes 0xdd/0xde. */
int32_t FUN_00541cb8(void *param_1, void *param_2, int32_t param_3,
                  int32_t *param_4)
{
    uint8_t cVar1;
    int32_t iVar3;
    uint8_t local_3c[56];

    FUN_00406418(local_3c, PTR_DAT_0054370c);
    FUN_005439d0(param_4,
                 *(int32_t *)(*(int32_t *)((uint8_t *)param_2 + 4) + 0x20 +
                              param_3 * 0x28));
        iVar3 = FUN_00541b88(param_1, param_2, param_3);
    cVar1 = *DAT_0058f71c;
    while ((cVar1 == '\0') &&
           ((uint32_t)(*(int32_t *)(*(int32_t *)((uint8_t *)param_2 + 4) +
                                     iVar3 * 0x28) - 0xdd) < 2)) {
        FUN_0040674c(local_3c, param_4, PTR_DAT_0054370c);
        *param_4 = 0x3f3;
        param_4[10] = 2;
        param_4[11] = (int32_t)(intptr_t)FUN_0040695c(4, PTR_DAT_00543728);
        FUN_00406f20((void *)(intptr_t)param_4[11], PTR_DAT_00543728, 1, 2);
        FUN_0040674c(*(void **)(intptr_t)param_4[11], local_3c, PTR_DAT_0054370c);
        param_4[1] = *(int32_t *)(*(int32_t *)((uint8_t *)param_2 + 4) +
                                  iVar3 * 0x28);
        iVar3 = FUN_00541b88(param_1, param_2, iVar3 + 1);
        cVar1 = *DAT_0058f71c;
    }
    FUN_004064e8(local_3c, PTR_DAT_0054370c);
    return iVar3;
}

/* FUN_00543638 @ 0x00543638 (139B) — recursive node walker: descend the
 * 0x38-stride child list at +0x2c (count at +0x28, aborting on the VM
 * error flag), then dispatch the per-opcode fixups. */
void FUN_00543638(void *param_1, int32_t *param_2)
{
    int32_t iVar1;
    int32_t iVar2;

    iVar1 = param_2[10];
    if (-1 < iVar1 + -1) {
        iVar2 = 0;
        do {
            FUN_00543638(param_1,
                         (int32_t *)(intptr_t)(*(int32_t *)(intptr_t)param_2[0xb] +
                                               iVar2 * 0x38));
            if (*DAT_0058f71c != '\0') {
                return;
            }
            iVar2 = iVar2 + 1;
            iVar1 = iVar1 + -1;
        } while (iVar1 != 0);
    }
    if (*param_2 == 0x1d) {
        FUN_00543354(param_1, param_2);
    }
    if (*param_2 == 7) {
        FUN_005433bc(param_1, param_2);
    }
    if (*param_2 == 7) {
        FUN_00543424(param_1, param_2);
    }
    if (*param_2 == 0x3f2) {
        FUN_005434a4(param_1, param_2);
    }
    if (*param_2 == 0x3f3) {
        FUN_0054351c(param_1, param_2);
    }
    return;
}

/* FUN_00543938 @ 0x00543938 (135B) — map param_1's bytes through the
 * DAT_006dcf28 escape table into the string at param_2. */
void FUN_00543938(int32_t param_1, int32_t *param_2)
{
    int32_t iVar2;
    int32_t iVar3;
    int32_t local_c;

    local_c = 0;
    FUN_00405de8((void *)(intptr_t)param_1);
    FUN_00405934(param_2);
    iVar2 = 0;
    if (param_1 != 0) {
        iVar2 = s_len(param_1);
    }
    if (0 < iVar2) {
        iVar3 = 1;
        do {
            FUN_00405b1c(&local_c,
                         (int32_t)(intptr_t)DAT_006dcf28
                             [*(uint8_t *)(param_1 + -1 + iVar3)]);
            FUN_00405c00(param_2, local_c);
            iVar3 = iVar3 + 1;
            iVar2 = iVar2 + -1;
        } while (iVar2 != 0);
    }
    return;
}

/* FUN_005438a0 @ 0x005438a0 (135B) — FUN_00543938 through the
 * DAT_006dce28 table instead. */
void FUN_005438a0(int32_t param_1, int32_t *param_2)
{
    int32_t iVar2;
    int32_t iVar3;
    int32_t local_c;

    local_c = 0;
    FUN_00405de8((void *)(intptr_t)param_1);
    FUN_00405934(param_2);
    iVar2 = 0;
    if (param_1 != 0) {
        iVar2 = s_len(param_1);
    }
    if (0 < iVar2) {
        iVar3 = 1;
        do {
            FUN_00405b1c(&local_c,
                         (int32_t)(intptr_t)(&DAT_006dce28)
                             [*(uint8_t *)(param_1 + -1 + iVar3)]);
            FUN_00405c00(param_2, local_c);
            iVar3 = iVar3 + 1;
            iVar2 = iVar2 + -1;
        } while (iVar2 != 0);
    }
    return;
}

/* FUN_005433bc @ 0x005433bc (90B) — a string-literal node (7) whose
 * value cell is the type-5 real zero cell equal to _DAT_00543418 and
 * whose source (param_2[1]) passes FUN_00543394 is rewritten to the
 * constant -7.0 (0xc01c0000_00000000). */
void FUN_005433bc(void *param_1, int32_t *param_2)
{
    int32_t iVar1;
    char cVar2;
    int32_t cell;

    if (((*param_2 == 7) &&
         ((*(int32_t *)(intptr_t)*(int32_t *)(intptr_t)param_2[0xb] == 5) &&
          (*(int32_t *)(*(int32_t *)(intptr_t)param_2[0xb] + 0x10) == 0))) &&
        (*(double *)(*(int32_t *)(intptr_t)param_2[0xb] + 0x18) ==
         (double)_DAT_00543418)) {
        cVar2 = FUN_00543394(param_2[1]);
        if (cVar2 != '\0') {
            cell = *(int32_t *)(intptr_t)param_2[0xb];
            *(int32_t *)(cell + 0x10) = 0;
            *(int32_t *)(cell + 0x18) = 0;
            *(int32_t *)(cell + 0x1c) = (int32_t)0xc01c0000;
        }
    }
    return;
}

/* FUN_005434a4 @ 0x005434a4 (120B) — a code node (0x3f2) holding a
 * type-5 cell is folded back to a constant node (5): the cell's value
 * (+0x10) moves into param_2+4, FUN_0052649c re-evaluates it, and the
 * cell's list is trimmed to one element and released. */
void FUN_005434a4(void *param_1, int32_t *param_2)
{
    if ((*param_2 == 0x3f2) &&
        (*(int32_t *)(intptr_t)*(int32_t *)(intptr_t)param_2[0xb] == 5)) {
        *param_2 = 5;
        FUN_0040674c(param_2 + 4,
                     (void *)(*(int32_t *)(intptr_t)param_2[0xb] + 0x10),
                     PTR_DAT_005436f0);
        FUN_0052649c(param_1,
                     *(void **)(*(int32_t *)(intptr_t)param_2[0xb] + 0x30),
                     (void *)(intptr_t)param_2[1], param_2 + 4);
        FUN_00406f20((void *)(intptr_t)param_2[0xb], PTR_DAT_00543728, 1, 0);
        FUN_00406970((void *)(intptr_t)param_2[0xb], PTR_DAT_00543728);
        param_2[10] = 0;
    }
    return;
}

/* FUN_00543354 @ 0x00543354 (62B) — collect a node (0x1d) argument
 * list's +4 dwords into DAT_006d3060 at the DAT_0058f1a8 cursor. */
void FUN_00543354(void *param_1, int32_t *param_2)
{
    int32_t iVar1;
    int32_t iVar2;

    if ((*param_2 == 0x1d) && (iVar1 = param_2[10], -1 < iVar1 + -1)) {
        iVar2 = 0;
        do {
            DAT_006d3060[DAT_0058f1a8] =
                *(int32_t *)(*(int32_t *)(intptr_t)param_2[0xb] + 4 +
                             iVar2 * 0x38);
            DAT_0058f1a8 = DAT_0058f1a8 + 1;
            iVar2 = iVar2 + 1;
            iVar1 = iVar1 + -1;
        } while (iVar1 != 0);
    }
    return;
}

/* FUN_00543424 @ 0x00543424 (79B) — a node (7) holding a type-5 cell
 * with at most one argument demands a real left-hand side, then
 * becomes node 8 carrying FUN_00403498's step counter. */
void FUN_00543424(void *param_1, int32_t *param_2)
{
    int32_t iVar1;

    if (((*param_2 == 7) &&
         (*(int32_t *)(intptr_t)*(int32_t *)(intptr_t)param_2[0xb] == 5)) &&
        (param_2[10] < 2)) {
        if (*(int32_t *)(*(int32_t *)(intptr_t)param_2[0xb] + 0x10) != 0) {
            FUN_0053ee54(param_1,
                         *(void **)(*(int32_t *)(intptr_t)param_2[0xb] + 0x30),
                         "Left hand side must be a real value.");
            return;
        }
        *param_2 = 8;
        iVar1 = FUN_00403498();
        param_2[2] = iVar1;
    }
    return;
}

/* ---- script-name / room-order primitives (0x0052xxxx, 0x00525xxx) --- */

/* FUN_005262bc @ 0x005262bc (184B) — push the current script's name:
 * the table's entry 0 (FUN_00405d44'd against param_1) becomes the new
 * DAT_0058f134 slot at the DAT_0058f138 cursor, growing the list five
 * past the cursor when needed. The decompile's single-iteration do
 * loop (bVar4 true on entry) is preserved. */
void FUN_005262bc(int32_t param_1)
{
    int32_t iVar2;
    int32_t iVar3;
    int32_t local_8;

    local_8 = param_1;
    FUN_00405de8((void *)(intptr_t)param_1);
    if (-1 < DAT_0058f138 + -1) {
        iVar2 = 0;
        iVar3 = DAT_0058f138;
        do {
            FUN_00405d44((uint32_t *)(intptr_t)DAT_0058f134[iVar2],
                         (uint32_t *)(intptr_t)local_8);
            goto LAB_0052635e;
        } while (iVar3 != 0);   /* unreachable past the goto, per decompile */
    }
    iVar3 = FUN_00406d64(DAT_0058f134);
    if (iVar3 <= DAT_0058f138) {
        FUN_00406f20(&DAT_0058f134,
                     PTR_orphan_00526298_00526294, 1, DAT_0058f138 + 5);
    }
    DAT_0058f138 = DAT_0058f138 + 1;
    FUN_00405988(DAT_0058f134 + (DAT_0058f138 - 1), local_8);
LAB_0052635e:
    FUN_00405934(&local_8);
    return;
}

/* FUN_00525cf4 @ 0x00525cf4 (130B) — probe the builtin-name table's
 * entry 0 (DAT_006c8dd8, 0x50-stride) against param_1; the decompile's
 * single-iteration do loop (uVar6 true on entry) leaves local_c at 0. */
void FUN_00525cf4(int32_t param_1)
{
    int32_t iVar2;
    int32_t iVar4;
    int32_t iVar5;
    uint8_t *puVar3;
    uint8_t uVar6;
    int32_t local_10;
    int32_t local_c;
    int32_t local_8;

    local_10 = 0;
    local_8 = param_1;
    FUN_00405de8((void *)(intptr_t)param_1);
    local_c = -1;
    iVar2 = local_c;
    if (-1 < DAT_0058f128 + -1) {
        iVar5 = 0;
        uVar6 = 1;
        puVar3 = (uint8_t *)0x006c8dd8;   /* DAT_006c8dd8 */
        iVar4 = DAT_0058f128;
        do {
            FUN_00405b98(&local_10, puVar3);
            FUN_00405d44((uint32_t *)(intptr_t)local_10,
                         (uint32_t *)(intptr_t)local_8);
            iVar2 = iVar5;
            if (uVar6) break;
            iVar5 = iVar5 + 1;
            puVar3 = puVar3 + 0x50;
            iVar4 = iVar4 + -1;
            uVar6 = (uint8_t)(iVar4 == 0);
            iVar2 = local_c;
        } while (!uVar6);
    }
    local_c = iVar2;
    FUN_00405934(&local_10);
    FUN_00405934(&local_8);
    return;
}

/* FUN_00525ba4 @ 0x00525ba4 (97B) — read a room-order section (magic
 * 700) from the stream: register it with FUN_004a8da0, grow the
 * DAT_006d2a6c byte list to the declared count (filler
 * PTR_DAT_005259e8), then read the bytes. */
void FUN_00525ba4(void *param_1)
{
    uint8_t uVar1;
    uint32_t iVar2;
    uint32_t iVar3;

    iVar2 = FUN_004812f0(param_1);
    if (iVar2 == 700) {
        FUN_004a8da0(DAT_0058f124, param_1);
        iVar2 = FUN_004812f0(param_1);
        FUN_00406f20(&DAT_006d2a6c, PTR_DAT_005259e8, 1, (int32_t)iVar2);
        if (-1 < (int32_t)iVar2 + -1) {
            iVar3 = 0;
            do {
                uVar1 = FUN_004813b8(param_1);
                *(uint8_t *)(DAT_006d2a6c + iVar3) = uVar1;
                iVar3 = iVar3 + 1;
                iVar2 = iVar2 + -1;
            } while (iVar2 != 0);
        }
    }
    return;
}

/* FUN_00525a70 @ 0x00525a70 (133B) — mark room-order slot
 * (param_1 - 100000): grow DAT_006d2a6c when the slot is past the
 * capacity (filler PTR_DAT_005259e8, new size param_1 - 99000),
 * zero-fill the gap, set the byte, register with FUN_004a8b10. */
void FUN_00525a70(int32_t param_1)
{
    int32_t iVar1;
    int32_t iVar2;
    int32_t iVar3;

    iVar3 = param_1 + -100000;
    if (-1 < iVar3) {
        iVar1 = FUN_00406d64((void *)(intptr_t)DAT_006d2a6c);
        if (iVar1 <= iVar3) {
            iVar1 = FUN_00406d64((void *)(intptr_t)DAT_006d2a6c);
            FUN_00406f20(&DAT_006d2a6c, PTR_DAT_005259e8, 1,
                         param_1 + -99000);
            iVar2 = FUN_00406d64((void *)(intptr_t)DAT_006d2a6c);
            if (iVar1 <= iVar2 + -1) {
                iVar2 = ((iVar2 + -1) - iVar1) + 1;
                do {
                    *(uint8_t *)(DAT_006d2a6c + iVar1) = 0;
                    iVar1 = iVar1 + 1;
                    iVar2 = iVar2 + -1;
                } while (iVar2 != 0);
            }
        }
        *(uint8_t *)(DAT_006d2a6c + iVar3) = 1;
        FUN_004a8b10(DAT_0058f124, param_1);
    }
    return;
}

/* ---- DnD-code evaluation seam (0x0052bxxx) -------------------------- */

/* FUN_0052b84c @ 0x0052b84c (132B) — evaluate the object at param_1:
 * plain records go through FUN_004536d0; code records (FUN_0052bb00)
 * take the script-id from FUN_0052b7d8, FUN_0052c950 the body, and,
 * when +0x27c is set, FUN_0052c908's result string replaces the
 * output. */
void FUN_0052b84c(int32_t param_1, int32_t *param_2)
{
    char cVar2;
    int32_t local_c;
    int32_t local_8;

    local_8 = 0;
    local_c = 0;
    cVar2 = (char)FUN_0052bb00(param_1);
    if (cVar2 == '\0') {
        FUN_004536d0((void *)(intptr_t)param_1, param_2);
    } else {
        FUN_0052b7d8((void *)(intptr_t)param_1, &local_8);
        FUN_0052c950((void *)(intptr_t)param_1, local_8, param_2);
        if (*(int8_t *)(param_1 + 0x27c) != '\0') {
            FUN_0052c908((void *)(intptr_t)param_1, *param_2, 0, &local_c);
            FUN_00405988(param_2, local_c);
        }
    }
    return;
}

/* FUN_0052b7d8 @ 0x0052b7d8 (18B) — plain forwarder to FUN_004536d0. */
void FUN_0052b7d8(void *param_1, void *param_2)
{
    FUN_004536d0(param_1, param_2);
    return;
}

/* FUN_0052bb00 @ 0x0052bb00 (15B) — record holds code (+0x270 != 0). */
uint8_t FUN_0052bb00(int32_t param_1)
{
    return *(int32_t *)(param_1 + 0x270) != 0;
}

/* FUN_0052a144 @ 0x0052a144 (54B) — create an instance record
 * (FUN_00404d54's EAX/ECX/DL register triple when param_2 says so),
 * store param_3 at +0xc, initialise (FUN_0052a218), and release
 * (FUN_00404dac) when the DL flag came back set. */
int32_t FUN_0052a144(int32_t param_1, char param_2, int32_t param_3)
{
    char cVar1;
    int32_t ecx_out;
    char dl_out;

    cVar1 = '\0';
    if (param_2 != '\0') {
        param_1 = FUN_00404d54(&ecx_out, &dl_out);
        param_3 = ecx_out;
        cVar1 = dl_out;
    }
    *(int32_t *)(param_1 + 0xc) = param_3;
    FUN_0052a218(param_1);
    if (cVar1 != '\0') {
        FUN_00404dac(param_1);
    }
    return param_1;
}

/* FUN_0052a218 @ 0x0052a218 (40B) — nil-init an instance's eight
 * value slots (+0x50 stride 4, +0x130 flags) and set +0x18 to -1. */
void FUN_0052a218(int32_t param_1)
{
    int32_t iVar1;

    iVar1 = 0;
    do {
        FUN_00405934((int32_t *)(param_1 + 0x50 + iVar1 * 4));
        *(int32_t *)(param_1 + 0x130 + iVar1 * 4) = 0;
        iVar1 = iVar1 + 1;
    } while (iVar1 != 8);
    *(int32_t *)(param_1 + 0x18) = 0xffffffff;
    return;
}

/* FUN_00529014 @ 0x00529014 (60B) — a variable's name: "<undefined>"
 * unless param_1 is a live instance index, in which case the name from
 * the DAT_0058f140 table (flagged by DAT_0058f13c, count
 * DAT_0058f144). */
void FUN_00529014(int32_t param_1, int32_t *param_2)
{
    FUN_00405988(param_2, (int32_t)(intptr_t)"<undefined>");
    if (((-1 < param_1) && (param_1 < DAT_0058f144)) &&
        (*(int32_t *)(DAT_0058f13c + param_1) != 0)) {
        FUN_00405988(param_2,
                     *(int32_t *)(intptr_t)(DAT_0058f140 + param_1));
    }
    return;
}
