/* engine_seam.c — the engine wave's host-backed seam. Each function
 * cites its decompiled source; the bodies are the owning wave's to
 * complete (the twin links against these until then). */
#include <stdint.h>
#include <stdlib.h>

/* FUN_00402d98 @ 0x00402d98 (27 B): the runner's GetMem entry. The
 * decompile calls PTR_FUN_0058972c (the memory manager) and returns its
 * block, raising an error when it is null. The twin's host allocator is
 * calloc: every caller of this seam (list resize, bitmap buffers) needs
 * real writable memory, not the old stub's zero. */
void *FUN_00402d98(int n)                                      /* 0x00402d98 */
{
    if (n < 1) return 0;
    return calloc(1, (size_t)n);
}
void FUN_00404c2c(void *a, void *b, void *c) { (void)a;(void)b;(void)c; }  /* 0x00404c2c */
void FUN_00405958(void *a, int b) { (void)a; (void)b; }      /* 0x00405958 */
void FUN_00407b0c(void *a, void *b) { (void)a; (void)b; }    /* 0x00407b0c */
void FUN_00419e08(void *a, void *b, void *c, void *d) { (void)a;(void)b;(void)c;(void)d; } /* 0x00419e08 */
/* FUN_0042bbdc: the real transcription lives in w9_fonts_b.c. */
void FUN_0042c888(void) { }                                  /* 0x0042c888 */
void FUN_0042f7dc(int a) { (void)a; }                        /* 0x0042fbd4 */
void FUN_0042ff7f(void) { }                                  /* 0x0042ff7f */

void FUN_00405b2c(void *a, void *b) { (void)a; (void)b; }    /* 0x00405b2c */
/* FUN_0042bce8: the real transcription lives in w9_fonts_b.c. */
/* FUN_0042bfcc: the real transcription lives in w9_fonts_b.c. */
void FUN_0042c044(void) { }                                  /* 0x0042c044 */
int  FUN_0042c0ec(void *a) { (void)a; return 0; }            /* 0x0042c0ec */
void *FUN_0042dd70(void *a) { (void)a; return 0; }           /* 0x0042dd70 */
void FUN_0042fbd4(void *a) { (void)a; }                      /* 0x0042fbd4 */

/* w4_engine_c's remaining seam (each cites its decompile). */
void FUN_004f2240(void *a, void *b, void *c, void *d, void *e) { (void)a;(void)b;(void)c;(void)d;(void)e; } /* 0x004f2240 */
void swept_p_4f3318(void *a, void *b, void *c) { (void)a;(void)b;(void)c; } /* 0x004f3318 (the swept function) */
void *PTR_DAT_004f1a4c; /* 0x004f1a4c */
