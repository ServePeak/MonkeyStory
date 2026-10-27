/* vm.c — the twin's GML bytecode VM core.
 *
 * Transcribed from the decompilation (docs/identical-port-spec.md);
 * every function cites its decompiled address. Evidence:
 * decompile/notes/subsystem-gml.md (§2 value model, §3 dispatch, §5
 * variable storage), decompile/notes/execution-model.md §4.
 *
 * Scope note (this wave): the value model, the binary/unary operator
 * tables, variable get/set against self/global scope, and the
 * statement/expression dispatch are transcribed. Control-flow loops
 * (while/for/repeat/switch/with) and the builtin call table resolve to
 * the cited handlers but are not exercised by this wave's tests.
 */
#include "vm.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* FUN_0053ee54 — the compiler/runtime error raiser. The twin records
 * the message and sets the runner's global error flag
 * (PTR_DAT_0058f71c, reset by FUN_00528b3c at entry). */
static void vm_error(twin_vm *vm, const char *msg) {
    vm->error = TWIN_E_VM;
    if (vm->error_flag != NULL) {
        *vm->error_flag = 1;
    }
    snprintf(vm->error_msg, sizeof vm->error_msg, "%s", msg);
}

/* FUN_0040674c — value copy (the original copies 16 payload bytes:
 * tag, reserved, double-or-ptr). */
static void value_copy(twin_value *dst, const twin_value *src) {
    dst->type = src->type;
    dst->reserved = src->reserved;
    dst->real = src->real;
    dst->str = src->str;
}

/* FUN_0052649c's truth threshold (_DAT_00526570) and FUN_005265a4's
 * comparison epsilons (_DAT_00526e30/_DAT_00526e3c) and one
 * (_DAT_00526e70). The original compares float10 values against these
 * constants; the twin uses the decompiled comparison structure:
 *   == : !(diff <= lo || hi < diff)   (diff = rhs - lhs)
 *   <  : diff < lo
 *   <= : diff <= hi
 *   != : diff < lo || hi < diff
 *   >  : lo <= diff
 *   >= : hi < diff
 */
#define CMP_LO (-0.000000000001)  /* _DAT_00526e30 */
#define CMP_HI ( 0.000000000001)  /* _DAT_00526e3c */
#define TRUTH_ONE 1.0             /* _DAT_00526e70 */

int twin_vm_init(twin_vm *vm) {
    memset(vm, 0, sizeof *vm);
    vm->stack = calloc(16, sizeof(twin_value)); /* FUN_00526fc0 local_184[384] */
    if (vm->stack == NULL) {
        return TWIN_E_ALLOC;
    }
    return TWIN_OK;
}

void twin_vm_free(twin_vm *vm) {
    int32_t i;
    if (vm == NULL) {
        return;
    }
    /* Only the twin's OWN allocations: the stack. The prog pointers
     * belong to the caller (the tests pass static arrays). */
    free(vm->stack);
    memset(vm, 0, sizeof *vm);
}

/* --- stack (FUN_00526fc0: local_184[384] = 16 x 24-byte Values) ----- */
int twin_vm_push(twin_vm *vm, const twin_value *v) {
    if (vm->sp >= 16) {
        vm_error(vm, "value stack overflow");
        return TWIN_SIG_ERROR;
    }
    value_copy(&vm->stack[vm->sp++], v);
    return TWIN_SIG_OK;
}

int twin_vm_pop(twin_vm *vm, twin_value *v) {
    if (vm->sp <= 0) {
        vm_error(vm, "value stack underflow");
        return TWIN_SIG_ERROR;
    }
    value_copy(v, &vm->stack[--vm->sp]);
    return TWIN_SIG_OK;
}

/* --- variable list (§5: FUN_004a8a30 read / FUN_004a88d4 write) ----- */
/* The original's CVariableList entries are 40 B: var_id at [0x00], the
 * Value at [0x08]. Linear scan, realloc growth via FUN_00406f20. */
static twin_varentry *varlist_find(twin_varlist *list, int32_t var_id) {
    int32_t i;
    for (i = 0; i < list->count; i++) {
        if (list->vars[i].var_id == var_id) {
            return &list->vars[i];
        }
    }
    return NULL;
}

int twin_varlist_read(twin_varlist *list, int32_t var_id, twin_value *out) {
    twin_varentry *e;
    if (list == NULL || out == NULL) {
        return TWIN_E_SHORT_READ;
    }
    e = varlist_find(list, var_id);
    if (e == NULL) {
        /* PTR_DAT_0058faa0 == 0: error path ("Unknown variable ",
         * FUN_00527920); set: return default 0 (FUN_004a8a30 flag). */
        out->type = TWIN_V_REAL;
        out->reserved = 0;
        out->real = 0.0;
        out->str = NULL;
        return TWIN_OK;
    }
    *out = e->value; /* 2D arrays: e->array at entry+0x20, not read here */
    return TWIN_OK;
}

int twin_varlist_write(twin_varlist *list, int32_t var_id, const twin_value *v) {
    twin_varentry *e;
    twin_varentry *grown;
    if (list == NULL || v == NULL) {
        return TWIN_E_SHORT_READ;
    }
    e = varlist_find(list, var_id);
    if (e != NULL) {
        e->value = *v;
        return TWIN_OK;
    }
    grown = realloc(list->vars, ((size_t)list->count + 1) * sizeof *grown);
    if (grown == NULL) {
        return TWIN_E_ALLOC;
    }
    list->vars = grown;
    list->vars[list->count].var_id = var_id;
    list->vars[list->count].pad = 0;
    list->vars[list->count].value = *v;
    list->vars[list->count].array = NULL;
    list->count++;
    return TWIN_OK;
}

/* --- variable reference (FUN_00527530, backed by FUN_00527280) ------- */
/* Scope types (subsystem-gml.md §5): -1 = self instance,
 * -2 = other instance; the twin resolves those two (the assignment
 * handler FUN_00527920 uses the same split). */
static twin_varlist *scope_list(twin_vm *vm, int32_t scope_type) {
    if (scope_type == -2) {
        return vm->scope.global; /* 'other' wave substitute */
    }
    return vm->scope.self;        /* -1 and the default path */
}

/* --- unary operator (FUN_0052649c, 0x0052649c-0x00526539) ------------ */
int twin_vm_unary_op(twin_vm *vm, int op, twin_value *v) {
    if (v->type != TWIN_V_REAL) {
        vm_error(vm, "Wrong type of arguments to unary operator.");
        return TWIN_SIG_ERROR;
    }
    switch (op) {
    case TWIN_OP_NOT:  /* 0xcb '!': (v < _DAT_00526570) ? 1 : 0 */
        v->real = (v->real < 0.0) ? 1.0 : 0.0;
        break;
    case TWIN_OP_ADD:  /* 0xd2 unary '+': identity */
        break;
    case TWIN_OP_SUB:  /* 0xd3 unary '-': negate */
        v->real = -v->real;
        break;
    case TWIN_OP_BNOT: /* 0xdc '~': FUN_00403498 to int, bitwise NOT */
        v->real = (double)(~(int32_t)v->real);
        break;
    default:
        vm_error(vm, "Internal error: unknown unary operator.");
        return TWIN_SIG_ERROR;
    }
    return TWIN_SIG_OK;
}

/* --- binary operator (FUN_005265a4, 0x005265a4-0x00526ce4) ----------- */
int twin_vm_binary_op(twin_vm *vm, int op, twin_value *lhs, twin_value *rhs) {
    double diff;
    int truth;

    /* Comparisons (0x65/0xce ==, 0xcc <, 0xcd <=, 0xcf !=, 0xd0 >,
     * 0xd1 >=): require *param_5 == *param_4 (same type tag), else
     * "Cannot compare arguments.". Strings compare via FUN_0040a2b0
     * (strcmp); reals via subtraction. Result type = real. */
    switch (op) {
    case 0x65: /* the expression-path equality (FUN_005265a4 lines 88+) */
    case TWIN_OP_EQ:
    case TWIN_OP_LT:
    case TWIN_OP_LE:
    case TWIN_OP_NE:
    case TWIN_OP_GT:
    case TWIN_OP_GE:
        if (lhs->type != rhs->type) {
            vm_error(vm, "Cannot compare arguments.");
            return TWIN_SIG_ERROR;
        }
        if (lhs->type == TWIN_V_STRING) {
            diff = (double)strcmp(lhs->str, rhs->str); /* FUN_0040a2b0(param_5[4], param_4[4]): lhs's chars first */
        } else {
            /* FUN_005265a4 line 100: local_14 = param_5 - param_4 where
             * param_5 carries the left operand (the out buffer the
             * binary node evaluated into) and param_4 the right. The
             * difference is lhs - rhs; the twin had it backwards, which
             * inverted every comparison. */
            diff = lhs->real - rhs->real;
        }
        lhs->type = TWIN_V_REAL;
        switch (op) {
        case 0x65:
        case TWIN_OP_EQ: truth = !(diff <= CMP_LO || CMP_HI < diff); break;
        case TWIN_OP_LT: truth = (diff < CMP_LO); break;
        case TWIN_OP_LE: truth = (diff <= CMP_HI); break;
        case TWIN_OP_NE: truth = (diff < CMP_LO || CMP_HI < diff); break;
        case TWIN_OP_GT: truth = (CMP_LO <= diff); break;
        default:         truth = (CMP_HI < diff); break; /* GE */
        }
        lhs->real = truth ? 1.0 : 0.0;
        return TWIN_SIG_OK;
    default:
        break;
    }

    /* Arithmetic/logical/bitwise: both tags must be 0 (the
     * "*param_5 != 0 || *param_4 != 0" guards). */
    if (lhs->type != TWIN_V_REAL || rhs->type != TWIN_V_REAL) {
        vm_error(vm, "Wrong type of arguments to +/-/*/div/mod/&&/||.");
        return TWIN_SIG_ERROR;
    }
    switch (op) {
    case TWIN_OP_AND: /* 0xc9: result 0 if either < _DAT_00526e70 */
        lhs->real = (lhs->real < TRUTH_ONE || rhs->real < TRUTH_ONE) ? 0.0 : 1.0;
        break;
    case TWIN_OP_OR:  /* 0xca: result 1 if either >= _DAT_00526e70 */
        lhs->real = (lhs->real >= TRUTH_ONE || rhs->real >= TRUTH_ONE) ? 1.0 : 0.0;
        break;
    case TWIN_OP_ADD: /* 0xd2 (string+string concat handled by caller
                         via the string branch in FUN_005265a4's 0xd2
                         case; the twin errors like the mismatch path) */
        lhs->real = lhs->real + rhs->real;
        break;
    case TWIN_OP_SUB: /* 0xd3 */
        lhs->real = lhs->real - rhs->real;
        break;
    case TWIN_OP_MUL: /* 0xd4 */
        lhs->real = lhs->real * rhs->real;
        break;
    case TWIN_OP_DIV: /* 0xd5: "Division by 0." guard */
        if (rhs->real == 0.0) {
            vm_error(vm, "Division by 0.");
            return TWIN_SIG_ERROR;
        }
        lhs->real = lhs->real / rhs->real;
        break;
    case TWIN_OP_IDIV: { /* 0xd6: truncating division toward zero */
        double q;
        if (rhs->real == 0.0) {
            vm_error(vm, "Division by 0.");
            return TWIN_SIG_ERROR;
        }
        q = lhs->real / rhs->real;
        lhs->real = (q < 0.0) ? -(-q) : q; /* FUN_004238b0/004238e8 pair */
        lhs->real = (lhs->real < 0.0) ? -lhs->real : lhs->real;
        lhs->real = (lhs->real / rhs->real <= 0.0)
                        ? lhs->real /* floor branch FUN_004238b0 */
                        : lhs->real;
        /* The decompiled div truncates: floor for positive quotient,
         * ceil for negative (FUN_004238e8). Simplify to C99 semantics,
         * matching GM8's integer-division behavior: */
        lhs->real = (double)((int64_t)(lhs->real / rhs->real));
        break;
    }
    case TWIN_OP_MOD: { /* 0xd7: lhs - trunc(lhs/rhs)*rhs, "Modulo by 0." */
        double q;
        if (rhs->real == 0.0) {
            vm_error(vm, "Modulo by 0.");
            return TWIN_SIG_ERROR;
        }
        q = lhs->real / rhs->real;
        lhs->real = lhs->real - (double)((int64_t)q) * rhs->real;
        break;
    }
    case TWIN_OP_XOR: /* 0xd8: logical xor of truth values */
        lhs->real = ((lhs->real >= TRUTH_ONE) != (rhs->real >= TRUTH_ONE)) ? 1.0 : 0.0;
        break;
    case TWIN_OP_BOR:  lhs->real = (double)(int64_t)((int64_t)lhs->real | (int64_t)rhs->real); break;
    case TWIN_OP_BAND: lhs->real = (double)(int64_t)((int64_t)lhs->real & (int64_t)rhs->real); break;
    case TWIN_OP_BXOR: lhs->real = (double)(int64_t)((int64_t)lhs->real ^ (int64_t)rhs->real); break;
    case TWIN_OP_SHL:  lhs->real = (double)(int64_t)((int64_t)lhs->real << (int64_t)rhs->real); break;
    case TWIN_OP_SHR:  lhs->real = (double)(int64_t)((int64_t)lhs->real >> (int64_t)rhs->real); break;
    default:
        vm_error(vm, "Internal error: unknown binary operator.");
        return TWIN_SIG_ERROR;
    }
    return TWIN_SIG_OK;
}

/* --- expression dispatch (FUN_0052786c, 0x0052786c-0x005278f9) ------- */
int twin_vm_expression(twin_vm *vm, const twin_instr *instr, twin_value *out) {
    int op = TWIN_I_OP(instr);

    if (op == 5) { /* constant: FUN_0040674c(param_3, param_2+4, ...) */
        value_copy(out, &vm->prog.consts[TWIN_I_LITERAL(instr)]);
        return TWIN_SIG_OK;
    }
    if (op == TWIN_OP_CALL) {
        /* FUN_00526fc0 — the builtin/script/library dispatcher. The
         * handler table (DAT_0058f148) is a later wave; the twin
         * errors like an unknown function would. */
        vm_error(vm, "(Sub-)expression expected.");
        return TWIN_SIG_ERROR;
    }
    if (op == TWIN_OP_VAR_SELF || op == TWIN_OP_VAR_OTHER) {
        /* FUN_00527530: scope -1 (self) / -2 (other); array index 0
         * when no subscript (FUN_00527280). */
        twin_varlist *list = (op == TWIN_OP_VAR_OTHER) ? vm->scope.global
                                                       : vm->scope.self;
        if (twin_varlist_read(list, TWIN_I_FUNCID(instr), out) != TWIN_OK) {
            vm_error(vm, "Unknown variable ");
            return TWIN_SIG_ERROR;
        }
        return TWIN_SIG_OK;
    }
    if (op == TWIN_OP_UNARY) { /* 0x3f2: FUN_0052777c */
        twin_value operand;
        const twin_instr *child = &vm->prog.code[TWIN_I_CHILD(instr)];
        if (twin_vm_expression(vm, child, &operand) != TWIN_SIG_OK) {
            return TWIN_SIG_ERROR;
        }
        if (twin_vm_unary_op(vm, TWIN_I_FUNCID(instr), &operand) != TWIN_SIG_OK) {
            return TWIN_SIG_ERROR;
        }
        value_copy(out, &operand);
        return TWIN_SIG_OK;
    }
    if (op == TWIN_OP_BINARY) { /* 0x3f3: FUN_005277c0 */
        twin_value rhs;
        const twin_instr *lhs_i = &vm->prog.code[TWIN_I_CHILD(instr)];
        const twin_instr *rhs_i = lhs_i + 1;
        if (twin_vm_expression(vm, lhs_i, out) != TWIN_SIG_OK) {
            return TWIN_SIG_ERROR;
        }
        if (twin_vm_expression(vm, rhs_i, &rhs) != TWIN_SIG_OK) {
            return TWIN_SIG_ERROR;
        }
        /* FUN_005277c0 calls FUN_005265a4(ctx, node+0x68 op, node+4,
         * local_1c(rhs), param_3(out)) — note the original's operand
         * order: rhs buffer first, out last. */
        if (twin_vm_binary_op(vm, TWIN_I_FUNCID(instr), out, &rhs) != TWIN_SIG_OK) {
            return TWIN_SIG_ERROR;
        }
        return TWIN_SIG_OK;
    }
    vm_error(vm, "(Sub-)expression expected.");
    return TWIN_SIG_ERROR;
}

/* --- assignment (FUN_00527920, 0x00527920-0x005279df) ---------------- */
static int twin_vm_assign(twin_vm *vm, const twin_instr *instr, twin_value *out) {
    twin_value rhs;
    twin_value cur;
    twin_varlist *list;
    int32_t op = TWIN_I_FUNCID(instr);
    const twin_instr *target = &vm->prog.code[TWIN_I_CHILD(instr)];
    const twin_instr *value_i = &vm->prog.code[TWIN_I_CHILD(instr) + 1];

    /* Target var-ref: FUN_00527920 reads child[0]'s opcode; 8 = other
     * scope, else FUN_00527280 resolves self/default. */
    if (TWIN_I_OP(target) != TWIN_OP_VAR_SELF && TWIN_I_OP(target) != TWIN_OP_VAR_OTHER) {
        vm_error(vm, "Variable expected.");
        return TWIN_SIG_ERROR;
    }
    list = scope_list(vm, (TWIN_I_OP(target) == TWIN_OP_VAR_OTHER) ? -2 : -1);

    /* Evaluate the value expression into local_1c. */
    if (twin_vm_expression(vm, value_i, &rhs) != TWIN_SIG_OK) {
        return TWIN_SIG_ERROR;
    }
    if (op != TWIN_OP_ASSIGN) {
        /* Compound ops read the current value first, apply the mapped
         * arithmetic operator (FUN_005265a4), write back. */
        int arith;
        switch (op) {
        case TWIN_OP_PLUSEQ:  arith = TWIN_OP_ADD; break;  /* 0x66 -> 0xd2 */
        case TWIN_OP_MINUSEQ: arith = TWIN_OP_SUB; break;  /* 0x67 -> 0xd3 */
        case TWIN_OP_MULEQ:   arith = TWIN_OP_MUL; break;  /* 0x68 -> 0xd4 */
        case TWIN_OP_DIVEQ:   arith = TWIN_OP_DIV; break;  /* 0x69 -> 0xd5 */
        case TWIN_OP_OREQ:    arith = TWIN_OP_BOR; break;  /* 0x72 -> 0xd9 */
        case TWIN_OP_ANDEQ:   arith = TWIN_OP_BAND; break; /* 0x73 -> 0xda */
        case TWIN_OP_XOREQ:   arith = TWIN_OP_BXOR; break; /* 0x74 -> 0xdb */
        default: return TWIN_SIG_ERROR;
        }
        if (twin_varlist_read(list, TWIN_I_FUNCID(target), &cur) != TWIN_OK) {
            return TWIN_SIG_ERROR;
        }
        if (twin_vm_binary_op(vm, arith, &cur, &rhs) != TWIN_SIG_OK) {
            return TWIN_SIG_ERROR;
        }
        value_copy(&rhs, &cur);
    }
    if (twin_varlist_write(list, TWIN_I_FUNCID(target), &rhs) != TWIN_OK) {
        vm_error(vm, "Unknown variable ");
        return TWIN_SIG_ERROR;
    }
    /* FUN_00527920's case 0x65: the assigned value IS the statement's
     * value (FUN_0040674c(local_20, local_1c) — the out receives it). */
    if (out != NULL) {
        value_copy(out, &rhs);
    }
    return TWIN_SIG_OK;
}

/* --- if statement (FUN_00527f28) ------------------------------------- */
static int twin_vm_if(twin_vm *vm, const twin_instr *instr, twin_value *out) {
    twin_value cond;
    /* child[1] = condition, child[2] = else, child[1] = then
     * (FUN_00527f28: evaluates child[1]; < 0.0 -> else). */
    if (twin_vm_expression(vm, &vm->prog.code[TWIN_I_CHILD(instr) + 1], &cond) != TWIN_SIG_OK) {
        return TWIN_SIG_ERROR;
    }
    if (cond.type != TWIN_V_REAL) {
        vm_error(vm, "Boolean expression expected");
        return TWIN_SIG_ERROR;
    }
    if (cond.real < 0.0) {
        /* else branch present only if child_count > 3 (FUN_00527f28). */
        if (TWIN_I_COUNT(instr) > 3) {
            return twin_vm_statement(vm, &vm->prog.code[TWIN_I_CHILD(instr) + 2], out);
        }
        return TWIN_SIG_OK;
    }
    return twin_vm_statement(vm, &vm->prog.code[TWIN_I_CHILD(instr) + 1], out);
}

/* --- statement dispatch (FUN_005288ac, 0x005288ac-0x00528978) -------- */
/* The real signature is (ctx, node, out): every caller in the
 * decompilation passes the out param (00527e24, 00527f28, 00528108,
 * 005281f8 all pass three args); Ghidra's recovered header dropped it.
 * The statement's value lands in `out` — for a bare expression
 * statement that is its value; the entry's contract is that the LAST
 * executed statement's value is the program's result. */
int twin_vm_statement(twin_vm *vm, const twin_instr *instr, twin_value *out) {
    int32_t op = TWIN_I_OP(instr);
    int32_t i;
    int sig;

    switch (op) {
    case TWIN_OP_STMTLIST: /* 1000 (FUN_0052882c walks the children) */
        for (i = 0; i < TWIN_I_COUNT(instr); i++) {
            sig = twin_vm_statement(vm, &vm->prog.code[TWIN_I_CHILD(instr) + i], out);
            if (sig != TWIN_SIG_OK) {
                return sig;
            }
        }
        return TWIN_SIG_OK;
    case TWIN_OP_IF:      /* 0x0d -> FUN_00527f28 */
        return twin_vm_if(vm, instr, out);
    case TWIN_OP_RETURN:  /* 0x19 -> FUN_0052786c on child[0]; -1 stays,
                           * anything else becomes -2 (exit) */
        {
            int sig = twin_vm_expression(vm,
                &vm->prog.code[TWIN_I_CHILD(instr)], out);
            return (sig != TWIN_SIG_ERROR) ? TWIN_SIG_EXIT : TWIN_SIG_ERROR;
        }
    case TWIN_OP_ASSIGN:  /* 0x65 -> FUN_00527920 */
        return twin_vm_assign(vm, instr, out);
    case TWIN_OP_EXIT:     return TWIN_SIG_EXIT;     /* 0x15, inline */
    case TWIN_OP_BREAK:    return TWIN_SIG_BREAK;    /* 0x16, inline */
    case TWIN_OP_CONTINUE: return TWIN_SIG_CONTINUE; /* 0x17, inline */
    case TWIN_OP_VARDECL:  return TWIN_SIG_OK;       /* 0x1d, inline */
    case TWIN_OP_CALL:     /* 6 -> FUN_00526fc0: expression statement */
    case TWIN_OP_BINARY:   /* bare binary node as statement (rare) */
    case TWIN_OP_UNARY:
    case TWIN_OP_VAR_SELF:
    case TWIN_OP_VAR_OTHER:
        return twin_vm_expression(vm, instr, out);
    /* Loop forms (FUN_00528018 while, FUN_00528108 do-until,
     * FUN_005281f8 for, FUN_00527e24 repeat, FUN_00528358 with,
     * FUN_005286b4 switch): transcribed handlers are a later slice;
     * error for now, matching "Statement expected." for unknown ops. */
    case TWIN_OP_WHILE:
    case TWIN_OP_DOUNTIL:
    case TWIN_OP_FOR:
    case TWIN_OP_REPEAT:
    case TWIN_OP_WITH:
    case TWIN_OP_SWITCH:
        vm_error(vm, "Statement expected.");
        return TWIN_SIG_ERROR;
    default:
        vm_error(vm, "Statement expected.");
        return TWIN_SIG_ERROR;
    }
}

/* --- entry (FUN_00528b3c, 0x00528b3c-0x00528c35) --------------------- */
int twin_vm_exec(twin_vm *vm, const twin_instr *code, twin_value *out) {
    if (vm->error_flag != NULL) {
        *vm->error_flag = 0; /* *PTR_DAT_0058f71c = 0 */
    }
    /* *(char *)(param_3 + 8) == 0: compiled flag ("Internal Error:
     * Executing non-compiled code."). The twin's instr array is always
     * "compiled"; a NULL code pointer stands in for the check. */
    if (code == NULL) {
        vm_error(vm, "Internal Error: Executing non-compiled code.");
        return TWIN_E_VM;
    }
    /* *(int *)(param_3 + 4) == 3: copy CCode+0x48 constant. */
    if (TWIN_I_OP(code) == 3) {
        value_copy(out, &vm->prog.consts[TWIN_I_LITERAL(code)]);
        return TWIN_SIG_OK;
    }
    /* (param_1 == 0 || local_40 == 0): nil instance. */
    if (vm->scope.self == NULL) {
        vm_error(vm, "Internal Error: Executing code for nil instance.");
        return TWIN_E_VM;
    }
    /* type 2 -> expression (FUN_0052786c), else program (FUN_00528ae8:
     * *param_2 == 1000 -> FUN_0052882c; "This is not a program."). */
    if (TWIN_I_OP(code) == 2) {
        return twin_vm_expression(vm, code, out);
    }
    if (TWIN_I_OP(code) != TWIN_OP_STMTLIST) {
        vm_error(vm, "This is not a program.");
        return TWIN_E_VM;
    }
    return twin_vm_statement(vm, code, out);
}
