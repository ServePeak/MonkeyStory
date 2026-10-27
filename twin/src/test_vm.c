/* test_vm.c — the VM wave's self-test, folded into twin_test via
 * main.c. Programs are hand-assembled CCode trees (56-byte nodes) and
 * asserted against FUN_005265a4 / FUN_0052649c / FUN_00527920 /
 * FUN_005288ac behavior. */
#include "vm.h"

#include <stdio.h>
#include <string.h>

static int g_failures;

static void check(int cond, const char *what) {
    if (!cond) {
        fprintf(stderr, "FAIL: %s\n", what);
        g_failures++;
    }
}

static void check_real(const twin_value *v, double expect, const char *what) {
    if (v->type != TWIN_V_REAL || v->real != expect) {
        fprintf(stderr, "FAIL: %s (got type=%u real=%f, want %f)\n",
                what, v->type, v->real, expect);
        g_failures++;
    }
}

/* Helper: a flat program of n nodes. Node 0 is the 1000 statement
 * list; children follow. */
typedef struct {
    twin_instr  nodes[32];
    int32_t     count;
    twin_value  consts[16];
    int32_t     nconsts;
} test_prog;

static void prog_init(test_prog *p) {
    memset(p, 0, sizeof *p);
}

static int32_t prog_node(test_prog *p, int32_t op, int32_t funcid,
                         int32_t literal, int32_t child, int32_t child_count) {
    twin_instr *n = &p->nodes[p->count];
    memset(n, 0, sizeof *n);
    TWIN_I_OP(n) = op;
    TWIN_I_FUNCID(n) = funcid;
    TWIN_I_LITERAL(n) = literal;
    TWIN_I_CHILD(n) = child;
    TWIN_I_COUNT(n) = child_count;
    return p->count++;
}

static int32_t prog_const(test_prog *p, double real) {
    p->consts[p->nconsts].type = TWIN_V_REAL;
    p->consts[p->nconsts].real = real;
    p->consts[p->nconsts].str = NULL;
    return p->nconsts++;
}

/* Push a real const, push a real const, binary-op them. Hand-assembles
 * what FUN_00543b38 emits for `a OP b`. */
static void build_binary(test_prog *p, int32_t op, double a, double b) {
    prog_init(p);
    int32_t ca = prog_const(p, a);
    int32_t cb = prog_const(p, b);
    /* node layout: [0]=stmtlist, [1]=binary, [2]=lhs const,
     * [3]=rhs const (children contiguous, FUN_005277c0 reads
     * child[0], child[0]+0x38). */
    prog_node(p, TWIN_OP_STMTLIST, 0, 0, 1, 1);
    prog_node(p, TWIN_OP_BINARY, op, 0, 2, 2);
    prog_node(p, 5, 0, ca, 0, 0);
    prog_node(p, 5, 0, cb, 0, 0);
}

/* Assignment: push value, store to var, then read it back. Hand-
 * assembles `v = expr` (FUN_00527920 op 0x65). */
static void build_assign(test_prog *p, double v, int32_t compound_op) {
    prog_init(p);
    int32_t cv = prog_const(p, v);
    /* [0] stmtlist, [1] assign, [2] var-ref target, [3] value const */
    prog_node(p, TWIN_OP_STMTLIST, 0, 0, 1, 1);
    prog_node(p, TWIN_OP_ASSIGN, compound_op, 0, 2, 2);
    prog_node(p, TWIN_OP_VAR_SELF, 1 /* var_id 1 */, 0, 0, 0);
    prog_node(p, 5, 0, cv, 0, 0);
}

void twin_test_vm(void) {
    twin_vm vm;
    twin_value out;
    test_prog p;

    /* --- arithmetic: 1 + 2 -> 3 (FUN_005265a4 case 0xd2) --- */
    check(twin_vm_init(&vm) == TWIN_OK, "vm init");
    {
        static twin_varentry self_entries[4] = {
            { 1, 0, { TWIN_V_REAL, 0, 0.0, NULL }, NULL },
            { 2, 0, { TWIN_V_REAL, 0, 0.0, NULL }, NULL },
            { 0, 0, { TWIN_V_REAL, 0, 0.0, NULL }, NULL },
            { 0, 0, { TWIN_V_REAL, 0, 0.0, NULL }, NULL },
        };
        static twin_varlist self = { 0x004a8708u, self_entries, 2 };
        static twin_varlist glob = { 0x004a8708u, NULL, 0 };
        vm.scope.self = &self;
        vm.scope.global = &glob;

        build_binary(&p, TWIN_OP_ADD, 1.0, 2.0);
        vm.prog.code = p.nodes; vm.prog.count = p.count;
        vm.prog.consts = p.consts; vm.prog.nconsts = p.nconsts;
        check(twin_vm_exec(&vm, &p.nodes[0], &out) == TWIN_SIG_OK, "1+2 exec");
        check_real(&out, 3.0, "1+2 == 3");

        /* --- comparison: 1 < 2 -> 1 (FUN_005265a4 case 0xcc) --- */
        build_binary(&p, TWIN_OP_LT, 1.0, 2.0);
        vm.prog.code = p.nodes; vm.prog.count = p.count;
        vm.prog.consts = p.consts; vm.prog.nconsts = p.nconsts;
        check(twin_vm_exec(&vm, &p.nodes[0], &out) == TWIN_SIG_OK, "1<2 exec");
        check_real(&out, 1.0, "1<2 == 1");

        /* commit 0f1164e: DnD op 1 = LESS, op 2 = GREATER; the GML
         * expression pair is 0xcc/0xd0 — exercise both directions. */
        build_binary(&p, TWIN_OP_GT, 1.0, 2.0);
        vm.prog.code = p.nodes; vm.prog.count = p.count;
        vm.prog.consts = p.consts; vm.prog.nconsts = p.nconsts;
        check(twin_vm_exec(&vm, &p.nodes[0], &out) == TWIN_SIG_OK, "1>2 exec");
        check_real(&out, 0.0, "1>2 == 0");

        build_binary(&p, TWIN_OP_GT, 2.0, 1.0);
        vm.prog.code = p.nodes; vm.prog.count = p.count;
        vm.prog.consts = p.consts; vm.prog.nconsts = p.nconsts;
        check(twin_vm_exec(&vm, &p.nodes[0], &out) == TWIN_SIG_OK, "2>1 exec");
        check_real(&out, 1.0, "2>1 == 1");

        /* --- equality (0xce; also 0x65 in the expression path) --- */
        build_binary(&p, TWIN_OP_EQ, 5.0, 5.0);
        vm.prog.code = p.nodes; vm.prog.count = p.count;
        vm.prog.consts = p.consts; vm.prog.nconsts = p.nconsts;
        check(twin_vm_exec(&vm, &p.nodes[0], &out) == TWIN_SIG_OK, "5==5 exec");
        check_real(&out, 1.0, "5==5 == 1");

        /* --- division by zero guard (FUN_005265a4 "Division by 0.") --- */
        build_binary(&p, TWIN_OP_DIV, 1.0, 0.0);
        vm.prog.code = p.nodes; vm.prog.count = p.count;
        vm.prog.consts = p.consts; vm.prog.nconsts = p.nconsts;
        check(twin_vm_exec(&vm, &p.nodes[0], &out) == TWIN_SIG_ERROR,
              "1/0 errors");
        check(vm.error_flag == NULL || *vm.error_flag == 1, "error flag set");
        /* a failed 1/0 leaves out untouched (the runner errors before writing) */

        /* --- assignment: v = 7, then read back (FUN_00527920 0x65) --- */
        build_assign(&p, 7.0, TWIN_OP_ASSIGN);
        vm.prog.code = p.nodes; vm.prog.count = p.count;
        vm.prog.consts = p.consts; vm.prog.nconsts = p.nconsts;
        check(twin_vm_exec(&vm, &p.nodes[0], &out) == TWIN_SIG_OK, "v=7 exec");
        check_real(&out, 7.0, "assignment writes the value into out (FUN_00527920: local_20 receives local_1c)");
        check_real(&self.vars[0].value, 7.0, "var_id 1 == 7");

        /* --- compound: v += 3 (FUN_00527920 0x66 -> FUN_005265a4 0xd2) --- */
        build_assign(&p, 3.0, TWIN_OP_PLUSEQ);
        vm.prog.code = p.nodes; vm.prog.count = p.count;
        vm.prog.consts = p.consts; vm.prog.nconsts = p.nconsts;
        check(twin_vm_exec(&vm, &p.nodes[0], &out) == TWIN_SIG_OK, "v+=3 exec");
        check_real(&self.vars[0].value, 10.0, "var_id 1 == 10 after +=");

        /* --- statement list ordering: two statements run in order --- */
        prog_init(&p);
        {
            int32_t c2 = prog_const(&p, 2.0);
            int32_t c5 = prog_const(&p, 5.0);
            /* stmtlist of 2: assign v=2, assign w=5 */
            /* The original's child array is contiguous per level: the
             * stmtlist's children (the two assigns) sit adjacent; each
             * assign's own children follow after both siblings. */
            prog_node(&p, TWIN_OP_STMTLIST, 0, 0, 1, 2);
            prog_node(&p, TWIN_OP_ASSIGN, TWIN_OP_ASSIGN, 0, 3, 2);
            prog_node(&p, TWIN_OP_ASSIGN, TWIN_OP_ASSIGN, 0, 5, 2);
            prog_node(&p, TWIN_OP_VAR_SELF, 1, 0, 0, 0);
            prog_node(&p, 5, 0, c2, 0, 0);
            prog_node(&p, TWIN_OP_VAR_SELF, 2, 0, 0, 0);
            prog_node(&p, 5, 0, c5, 0, 0);
        }
        vm.prog.code = p.nodes; vm.prog.count = p.count;
        vm.prog.consts = p.consts; vm.prog.nconsts = p.nconsts;
        check(twin_vm_exec(&vm, &p.nodes[0], &out) == TWIN_SIG_OK, "list exec");
        check_real(&self.vars[0].value, 2.0, "var 1 == 2 (in-order)");
        check_real(&self.vars[1].value, 5.0, "var 2 == 5 (in-order)");
    }
    twin_vm_free(&vm);

    if (g_failures == 0) {
        printf("vm: all tests passed\n");
    } else {
        printf("vm: %d test(s) FAILED\n", g_failures);
    }
}

int twin_test_vm_failures(void) {
    return g_failures;
}
