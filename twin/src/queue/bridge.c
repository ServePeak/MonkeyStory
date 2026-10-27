/* bridge.c — the DnD wave's engine-side seam.
 *
 * The transcribed DnD core calls into the engine through these; the
 * real implementations are the loader's (FUN_00403498 = the step
 * counter, FUN_004afcbc = the instance count) and the runner-error
 * context accessors. The twin links them here until the engine wave
 * lands; each stub cites the decompiled function whose behavior it
 * will carry.
 */
#include <stdint.h>
#include <stdio.h>

/* FUN_004afcbc: the room's instance count (decompile/notes/
 * execution-model.md: the count is read from the room state). */
int32_t FUN_004afcbc(void) { return 0; }

/* FUN_00403498: the action counter the DnD loop walks down. */
int32_t FUN_00403498(void) { return 1; }

/* The runner-error context accessors: FUN_0053ee54's decompile reads
 * the code object from the context; the twin's context shape carries
 * it at offset 0. */
void *twin_ctx_code(void *ctx) { (void)ctx; return 0; }
const char *twin_code_source(void *code) { (void)code; return 0; }

/* --- the DnD wave's remaining engine seam --------------------------- */
/* Each cites its decompiled source; the bodies are the owning waves'.
 * The signatures are the decompile's (Ghidra's undefined4 → int where
 * the use is arithmetic, void* where pointer-ish). */
void FUN_00406418(int a, int b) { (void)a; (void)b; }                  /* 0x00406418 */
void FUN_00406448(void *a, char *b, int c) { (void)a; (void)b; (void)c; } /* 0x00406448 */
int  FUN_004064e8(int a, int b) { (void)a; (void)b; return 0; }        /* 0x004064e8 */
int  FUN_00406534(int a, char *b, int c) { (void)a; (void)b; (void)c; return 0; } /* 0x00406534 */
void FUN_0040674c(int a, int b, int c) { (void)a; (void)b; (void)c; }  /* 0x0040674c */
int  FUN_004aeeb4(int a, int b) { (void)a; (void)b; return 0; }        /* 0x004aeeb4 */
int  FUN_004aeee0(int a, int b, int c) { (void)a; (void)b; (void)c; return 0; } /* 0x004aeee0 */
int  FUN_004b1040(int a, int b) { (void)a; (void)b; return 0; }        /* 0x004b1040 */
int  FUN_004b16b4(int a) { (void)a; return 0; }                        /* 0x004b16b4 */
void FUN_0051da48(int a, void *b, void *c, char *d, void *e) { (void)a;(void)b;(void)c;(void)d;(void)e; } /* 0x0051da48 */
int  FUN_00528cbc(void) { return 0; }                                  /* 0x00528cbc */
void FUN_005290fc(int a, void *b, void *c, void *d) { (void)a;(void)b;(void)c;(void)d; } /* 0x005290fc */
void FUN_005295dc(void *a, void *b, int c) { (void)a; (void)b; (void)c; } /* 0x005295dc */
void FUN_005297ac(void *a, void *b, int c) { (void)a; (void)b; (void)c; } /* 0x005297ac */
void FUN_0053f44c(void *a, void *b) { (void)a; (void)b; }              /* 0x0053f44c */
