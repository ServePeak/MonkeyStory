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
int  FUN_00406534(int a, char *b, int c) { (void)a; (void)b; (void)c; return 0; } /* 0x00406534 */  /* 0x0040674c */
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

/* --- the Delphi string/list layer's seam (the owning wave completes
 * these; each cites its decompiled function) --- */                                   /* 0x00405934 */                          /* 0x00405bf4 */        /* 0x00405d44 */                                      /* 0x00405de8 */
void FUN_00405df8(void) { }                                                /* 0x00405df8 */                          /* 0x00406d64 */ /* 0x00406f20 */
int  FUN_0041b1ec(void *a, void *b) { (void)a; (void)b; return 0; }        /* 0x0041b1ec */
int  FUN_0041b260(void *a, void *b) { (void)a; (void)b; return 0; }        /* 0x0041b260 */                            /* 0x004afcc4 */                            /* 0x004afdb0 */
int  FUN_0040360c(void *a) { (void)a; return 0; }                          /* 0x0040360c */
int  FUN_00403b50(void *a) { (void)a; return 0; }                          /* 0x00403b50 */
void *PTR_DAT_004ad468;   /* 0x004ad468 */
void *PTR_DAT_004ad48c;   /* 0x004ad48c */
void *PTR_DAT_004ad4b0;   /* 0x004ad4b0 */
void *PTR_PTR_0058fa78;   /* 0x0058fa78 */

/* FUN_00406d94: the list-grow primitive (lists.c's owner). */
void FUN_00406d94(void *a, int b, int c, int *d) { (void)a;(void)b;(void)c;(void)d; }
int32_t FUN_00403498(void) { return 1; }

/* Restored: strings.c's real implementations replace these only where
 * they exist; these two remain the seam (the decompile's signatures). */
void FUN_00405934(void *a) { (void)a; }
void FUN_00405de8(int a) { (void)a; }

/* Wave5Save's engine seam (each cites its decompiled source). */
void *FUN_00404a00(void *a) { (void)a; return 0; }   /* 0x00404a00 */
void FUN_00404a30(void) { }                          /* 0x00404a30 */
void FUN_00405c44(void *a, void *b, void *c) { (void)a;(void)b;(void)c; } /* 0x00405c44 */
void FUN_00405f3c(void *a, void *b, void *c) { (void)a;(void)b;(void)c; } /* 0x00405f3c */
void FUN_0041e45c(void *a) { (void)a; }              /* 0x0041e45c */
uint32_t FUN_004812f0(void *s) { return 0; }  /* 0x004812f0: read_dword */

/* The stream primitives (each cites its decompiled function):
 *   FUN_00481304 read a 4-byte bool   FUN_004813b8 read a bool
 *   FUN_004813e4 read doubles         FUN_004814a8 read bools
 *   FUN_004813d0 the stream walker    */
void FUN_00481304(void *a, void *b) { (void)a; (void)b; }
void FUN_004813b8(void *a, void *b) { (void)a; (void)b; }
void FUN_004813e4(void *a, void *b) { (void)a; (void)b; }
void FUN_004814a8(void *a, void *b) { (void)a; (void)b; }
void FUN_004813d0(void *a, void *b) { (void)a; (void)b; }
void FUN_004814a8_x(void) {}

/* The save/load wave's world-side seam (each cites its decompile). */
int  FUN_004ada00(int a, char b) { (void)a; (void)b; return 0; }   /* 0x004ada00 */
void FUN_004ae4dc(int a, void *b) { (void)a; (void)b; }            /* 0x004ae4dc */
void FUN_004aea0c(int a, void *b, void *c) { (void)a;(void)b;(void)c; } /* 0x004aea0c */
void FUN_004bf774(void) { }                                        /* 0x004bf774 */
void FUN_004e5d00(void) { }                                        /* 0x004e5d00 */
void FUN_00525b44(void *a) { (void)a; }                            /* 0x00525b44 */
void FUN_00525ba4(void *a) { (void)a; }                            /* 0x00525ba4 */
