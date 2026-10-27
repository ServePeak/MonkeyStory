/* vm.h — the twin's GML bytecode VM: value, scope, program, machine.
 *
 * Transcription contract (docs/identical-port-spec.md): every construct
 * cites its decompiled source. The original has no bytecode buffers or
 * program streams — a CCode node IS an instruction (56 B, 14 ints), and
 * interpretation is the CCode-tree walk in FUN_00528b3c/00528ae8/
 * 0052882c/005288ac/0052786c. The twin transcribes that shape.
 *
 * Value (24 B) from FUN_005265a4 / FUN_0052649c / FUN_00526fc0:
 *   [0x00] type tag (0 = real, 1 = string); [0x04] reserved;
 *   [0x08..0x0F] double; [0x10..0x13] string ptr.
 * Program (CCode node) from FUN_005439d0: [0x00] opcode, [0x04]
 * sub-opcode/func_id, [0x08] literal, [0x0c] source position,
 * [0x28] child_count, [0x2c] child ptr (56-byte stride).
 */
#ifndef TWIN_VM_H
#define TWIN_VM_H

#include "contracts.h"

/* --- the 24-byte Value (§2, FUN_005265a4 et al.) ------------------- */
typedef struct twin_value {
    uint32_t type;    /* [0x00] 0 = real, 1 = string */
    uint32_t reserved;/* [0x04] */
    double   real;    /* [0x08] */
    char    *str;     /* [0x10] PAnsiChar */
} twin_value;

#define TWIN_V_REAL   0u  /* tag 0 (FUN_005265a4 tests) */
#define TWIN_V_STRING 1u  /* tag 1 */

/* 2D array index encoding: row * 32000 + col (§5, FUN_00527280). */
#define TWIN_ARRAY_STRIDE 32000

/* --- opcodes ------------------------------------------------------- */
/* Keyword/operator opcodes from FUN_0053fa60 / FUN_005400d0 /
 * FUN_00540504 (subsystem-gml.md §1). */
typedef enum {
    TWIN_OP_NUMBER      = 0x01, /* number literal (FUN_0053f860) */
    TWIN_OP_STRING      = 0x02, /* string literal (FUN_0053f994) */
    TWIN_OP_CALL        = 0x06, /* function/script call (FUN_00526fc0) */
    TWIN_OP_VAR_SELF    = 0x07, /* variable reference, self (FUN_00527530) */
    TWIN_OP_VAR_OTHER   = 0x08, /* variable reference, other (FUN_00527530) */
    TWIN_OP_IF          = 0x0d, /* if / then / else (FUN_00527f28) */
    TWIN_OP_WHILE       = 0x10,
    TWIN_OP_DOUNTIL     = 0x11,
    TWIN_OP_FOR         = 0x12,
    TWIN_OP_REPEAT      = 0x14,
    TWIN_OP_EXIT        = 0x15,
    TWIN_OP_BREAK       = 0x16,
    TWIN_OP_CONTINUE    = 0x17,
    TWIN_OP_WITH        = 0x18,
    TWIN_OP_RETURN      = 0x19,
    TWIN_OP_SWITCH      = 0x1a,
    TWIN_OP_CASE        = 0x1b,
    TWIN_OP_DEFAULT     = 0x1c,
    TWIN_OP_VARDECL     = 0x1d,
    TWIN_OP_GLOBALVAR   = 0x1e,
    TWIN_OP_ASSIGN      = 0x65, /* '=' / ':=' (FUN_00527920) */
    TWIN_OP_PLUSEQ      = 0x66, /* '+=' (FUN_00527920) */
    TWIN_OP_MINUSEQ     = 0x67, /* '-=' */
    TWIN_OP_MULEQ       = 0x68, /* '*=' */
    TWIN_OP_DIVEQ       = 0x69, /* '/=' */
    TWIN_OP_OREQ        = 0x72, /* '|=' */
    TWIN_OP_ANDEQ       = 0x73, /* '&=' */
    TWIN_OP_XOREQ       = 0x74, /* '^=' */
    TWIN_OP_AND         = 0xc9, /* '&&' */
    TWIN_OP_OR          = 0xca, /* '||' */
    TWIN_OP_NOT         = 0xcb, /* '!' (unary, FUN_0052649c) */
    TWIN_OP_LT          = 0xcc, /* '<' */
    TWIN_OP_LE          = 0xcd, /* '<=' */
    TWIN_OP_EQ          = 0xce, /* '==' (FUN_005265a4) */
    TWIN_OP_NE          = 0xcf, /* '!=' / '<>' */
    TWIN_OP_GT          = 0xd0, /* '>' */
    TWIN_OP_GE          = 0xd1, /* '>=' */
    TWIN_OP_ADD         = 0xd2, /* '+' (also unary identity) */
    TWIN_OP_SUB         = 0xd3, /* '-' (also unary negate) */
    TWIN_OP_MUL         = 0xd4, /* '*' */
    TWIN_OP_DIV         = 0xd5, /* '/' */
    TWIN_OP_IDIV        = 0xd6, /* div */
    TWIN_OP_MOD         = 0xd7, /* mod */
    TWIN_OP_XOR         = 0xd8, /* xor (logical) */
    TWIN_OP_BOR         = 0xd9, /* '|' */
    TWIN_OP_BAND        = 0xda, /* '&' */
    TWIN_OP_BXOR        = 0xdb, /* '^' */
    TWIN_OP_BNOT        = 0xdc, /* '~' (unary) */
    TWIN_OP_SHL         = 0xdd, /* '<<' */
    TWIN_OP_SHR         = 0xde, /* '>>' */
    TWIN_OP_UNARY       = 0x3f2,/* unary operator node (FUN_0052777c) */
    TWIN_OP_BINARY      = 0x3f3,/* binary operator node (FUN_005277c0) */
    TWIN_OP_STMTLIST    = 1000, /* statement list (FUN_0052882c) */
} twin_opcode;

/* Signal return values (FUN_005288ac / FUN_0052882c). */
#define TWIN_SIG_OK       0
#define TWIN_SIG_ERROR  (-1)  /* 0xffffffff */
#define TWIN_SIG_EXIT   (-2)  /* 0xfffffffe: exit / return done */
#define TWIN_SIG_BREAK  (-3)  /* 0xfffffffd */
#define TWIN_SIG_CONTINUE (-4)/* 0xfffffffc */

/* --- bytecode instruction (56 B, 14 ints; FUN_005439d0) ------------- */
#define TWIN_INSTR_INTS 14
typedef struct twin_instr {
    int32_t f[TWIN_INSTR_INTS];
    /* [0x00] opcode; [0x01] sub-opcode/func_id; [0x02] literal;
     * [0x03] source position; [0x0a] child_count; [0x0b] child index */
} twin_instr;
#define TWIN_I_OP(i)     ((i)->f[0x00])
#define TWIN_I_FUNCID(i) ((i)->f[0x01])
#define TWIN_I_LITERAL(i)((i)->f[0x02])
#define TWIN_I_POS(i)    ((i)->f[0x03])
#define TWIN_I_COUNT(i)  ((i)->f[0x0a])   /* [0x28] */
#define TWIN_I_CHILD(i)  ((i)->f[0x0b])   /* [0x2c] */

/* --- variable scope (§5) -------------------------------------------- */
/* CVariableList (vmt 0x004a8708, 12 B): [0x00] vmt, [0x04] var array
 * ptr, [0x08] count. Entries are 40 B: [0x00] var_id, then the 24-byte
 * Value at [0x08]. FUN_004a8a30 reads, FUN_004a88d4 writes. */
typedef struct twin_varentry {
    int32_t    var_id;   /* [0x00] */
    uint32_t   pad;      /* [0x04] */
    twin_value value;    /* [0x08..0x17] */
    void      *array;    /* [0x20] 2D array (row-major, 32000 cols) */
} twin_varentry;

typedef struct twin_varlist {
    uint32_t       vmt;      /* [0x00] 0x004a8708 */
    twin_varentry *vars;     /* [0x04] var_array_ptr */
    int32_t        count;    /* [0x08] */
} twin_varlist;

/* CInstance[0x104] = the instance's CVariableList; CInstance[0x108] =
 * deleted flag (execution-model.md §5). The twin scopes to the
 * instance list (self) and the global list (DAT_0058f124). */
typedef struct twin_scope {
    twin_varlist *self;    /* CInstance[0x104] (FUN_00525de8/FUN_00525e20) */
    twin_varlist *global;  /* DAT_0058f124 (FUN_00525b34/FUN_00525b24) */
} twin_scope;

/* --- program / machine ---------------------------------------------- */
/* The twin keeps the CCode tree as a flat instruction array (56-byte
 * nodes, children contiguous), then interprets it with the FUN_005288ac
 * dispatch table — the same walk FUN_0052882c does over CCode children. */
typedef struct twin_program {
    twin_instr   *code;   /* flat array of 56-byte instruction nodes */
    int32_t       count;
    twin_value   *consts; /* literal pool (opcode 5 copies from here;
                              the original copies CCode+0x10 via
                              FUN_0040674c in FUN_00528b3c) */
    int32_t       nconsts;
} twin_program;

typedef struct twin_vm {
    twin_program  prog;
    twin_scope    scope;
    twin_value   *stack;      /* FUN_00526fc0's 16-slot arg buffer */
    int32_t       sp;
    int32_t      *error_flag; /* PTR_DAT_0058f71c (FUN_00528b3c) */
    int32_t       error;      /* last TWIN_E_* error, or TWIN_OK */
    char          error_msg[128];
} twin_vm;

/* Lifecycle. */
int  twin_vm_init(twin_vm *vm);
void twin_vm_free(twin_vm *vm);

/* FUN_00528b3c: entry — reset the error flag, check the compiled flag
 * and the instance, then dispatch on CCode[0x04] type (2 = expression,
 * else statement program). */
int twin_vm_exec(twin_vm *vm, const twin_instr *code, twin_value *out);

/* FUN_005288ac / FUN_0052786c: statement / expression dispatch. */
int twin_vm_statement(twin_vm *vm, const twin_instr *instr, twin_value *out);
int twin_vm_expression(twin_vm *vm, const twin_instr *instr, twin_value *out);

/* FUN_005265a4: binary op; FUN_0052649c: unary op. */
int twin_vm_binary_op(twin_vm *vm, int op, twin_value *lhs, twin_value *rhs);
int twin_vm_unary_op(twin_vm *vm, int op, twin_value *v);

/* FUN_004a8a30 (read) / FUN_004a88d4 (write) on a variable list. */
int twin_varlist_read(twin_varlist *list, int32_t var_id, twin_value *out);
int twin_varlist_write(twin_varlist *list, int32_t var_id, const twin_value *v);

/* Stack (the machine's value buffer; FUN_00526fc0's discipline). */
int twin_vm_push(twin_vm *vm, const twin_value *v);
int twin_vm_pop(twin_vm *vm, twin_value *v);

#endif /* TWIN_VM_H */
