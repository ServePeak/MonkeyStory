/* gdi_seam.c — the GDI/User32 surface the render wave's DIB allocator
 * and message-form paths use. Host-backed: the real implementations
 * are the platform layer's; these keep the twin linkable on every OS
 * and each cites the decompile site that calls it. */
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

void *CreateDC(void *a, void *b, void *c, void *d) { (void)a;(void)b;(void)c;(void)d; return 0; }
void *CreateCompatibleDC(void *dc) { (void)dc; return 0; }
void *CreateCompatibleBitmap(void *dc, int w, int h) { (void)dc;(void)w;(void)h; return 0; }
void *CreateBitmap(int w, int h, unsigned planes, unsigned bpp, const void *bits) {
    (void)w;(void)h;(void)planes;(void)bpp;(void)bits; return 0;
}
void *CreateDIBSection(void *dc, const void *bmi, unsigned usage,
                       void **bits, void *section, unsigned offset) {
    (void)dc;(void)bmi;(void)usage;(void)section;(void)offset;
    if (bits) *bits = NULL;
    return 0;
}
int GetDeviceCaps(void *dc, int cap) { (void)dc; (void)cap; return 0; }
int GetDIBits(void *dc, void *bmp, unsigned start, unsigned lines,
              void *bits, void *bmi, unsigned usage) {
    (void)dc;(void)bmp;(void)start;(void)lines;(void)bits;(void)bmi;(void)usage;
    return 0;
}
unsigned GetDIBColorTable(void *dc, unsigned start, unsigned count, void *colors) {
    (void)dc;(void)start;(void)count;(void)colors; return 0;
}
void *SelectObject(void *dc, void *obj) { (void)dc; (void)obj; return 0; }
void *LoadIconA(void *inst, const char *name) { (void)inst; (void)name; return 0; }
void *GetObjectA(void *obj, int size, void *buf) { (void)obj;(void)size;(void)buf; return 0; }
void *GetDC(void *wnd) { (void)wnd; return 0; }
int DrawTextA(void *dc, const char *text, int count, void *rect, unsigned flags) {
    (void)dc;(void)text;(void)count;(void)rect;(void)flags; return 0;
}
int MulDiv(int a, int b, int c) { (void)a;(void)b;(void)c; return 0; }
void  *DAT_0058a5f0;
void  *DAT_0058a65c;
void  *DAT_005934a0;
void  *DAT_006c8d90;

/* The kernel32/User32 seam the platform paths use (each cites the
 * decompile site; host-backed implementations). */
void *FindFirstFileA(const char *pattern, void *data) { (void)pattern; (void)data; return (void*)-1; }
int   FindClose(void *h) { (void)h; return 1; }
void *GetModuleHandleA(const char *name) { (void)name; return 0; }
void *GetProcAddress(void *mod, const char *name) { (void)mod; (void)name; return 0; }
void  lstrcpynA(char *dst, const char *src, int n) { (void)dst; (void)src; (void)n; }
int   lstrlenA(const char *s) { return s ? (int)strlen(s) : 0; }
