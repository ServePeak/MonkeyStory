/* w9_seam.c — the fonts/data-inventory wave's GDI + engine-state seam.
 *
 * The GDI calls are the platform boundary (host: record-and-ignore —
 * the twin's rendering is the software surface, not a Windows DC).
 * Each cites the decompile call site. The globals are the runner's
 * font/pen/brush caches (decompile data rows).
 */
#include <stdint.h>
#include <string.h>

/* --- GDI boundary (host shims; each cites its w9 call site) --------- */
void *CreateBrushIndirect(const void *lb) { (void)lb; return 0; }
void *CreatePenIndirect(const void *lp, void *old) { (void)lp; (void)old; return 0; }
void *CreateHalftonePalette(void *dc) { (void)dc; return 0; }
void *CreatePalette(const void *entries) { (void)entries; return 0; }
int  GetPaletteEntries(void *pal, uint32_t start, uint32_t n, void *buf)
    { (void)pal;(void)start;(void)n;(void)buf; return 0; }
/* SelectObject: the shim lives in gdi_seam.c. */
int  DeleteObject(void *obj) { (void)obj; return 1; }
uint32_t GetSysColor(int idx) { (void)idx; return 0; }
int  GetTextMetricsA(void *dc, void *tm) { (void)dc;(void)tm; return 0; }
int  SetBkColor(void *dc, uint32_t c) { (void)dc;(void)c; return 0; }
int  SetBkMode(void *dc, int m) { (void)dc;(void)m; return 0; }
int  SetTextColor(void *dc, uint32_t c) { (void)dc;(void)c; return 0; }
int  SetROP2(void *dc, int mode) { (void)dc;(void)mode; return 0; }
int  MoveToEx(void *dc, long x, long y, void *pt) { (void)dc;(void)x;(void)y;(void)pt; return 1; }
int  GetCurrentPositionEx(void *dc, void *pt) { (void)dc;(void)pt; return 1; }
int  GetWindowOrgEx(void *dc, void *pt) { (void)dc;(void)pt; return 1; }
int  UnrealizeObject(void *obj) { (void)obj; return 1; }
int  GdiFlush(void) { return 1; }
void *ReleaseDC(void *wnd, void *dc) { (void)wnd;(void)dc; return 0; }
int  CompareStringA(uint32_t locale, uint32_t flags, const char *s1,
                    int n1, const char *s2, int n2)
    { (void)locale;(void)flags;
      (void)n1;(void)n2;
      return s1 && s2 ? (n1 == n2 ? 2 : 1) : 0; }
void EnterCriticalSection(void *cs) { (void)cs; }
void LeaveCriticalSection(void *cs) { (void)cs; }

/* --- font/pen/brush cache state (decompile data rows) ---------------- */
void *DAT_0042a8f4;   /* 0x0042a8f4: the default-font record */
void *DAT_0042b858;   /* 0x0042b858: the brush slot */
void *DAT_0042bc28;   /* 0x0042bc28: the pen slot */
void *DAT_0042bd08;   /* 0x0042bd08: the canvas slot */
void *DAT_0042bd68;   /* 0x0042bd68: the font slot */
void *DAT_0042be38;   /* 0x0042be38: the resource mask */
void *DAT_00589c14;   /* 0x00589c14: the charset fallback */
void *DAT_00589c22;   /* 0x00589c22: the charset byte */
void *DAT_00589e94;   /* 0x00589e94: the screen-font slot */
void *DAT_00589eb8;   /* 0x00589eb8: the font-list root */
void *DAT_0058f0ec;   /* 0x0058f0ec: the canvas list */
void *DAT_0058f0f0;   /* 0x0058f0f0: the font list */
void *DAT_0058f0f4;   /* 0x0058f0f4: the pen list */
void *DAT_0058f0f8;   /* 0x0058f0f8: the brush list */
void *DAT_0058f100;   /* 0x0058f100: the palette list */
void *DAT_0058f104;   /* 0x0058f104: the bitmap list */
void *DAT_00593358;   /* 0x00593358: the icon cache */
void *DAT_00593364;   /* 0x00593364: the cursor cache */
void *DAT_00593368;   /* 0x00593368: the bitmap cache */
void *DAT_0059336c;   /* 0x0059336c: the palette cache */
void *DAT_00593374;   /* 0x00593374: the font cache */
void *DAT_0059338c;   /* 0x0059338c: the resource list */
void *DAT_005933a4;   /* 0x005933a4: the picture list */
const char s_MS_Sans_Serif_00589c23[] = "MS Sans Serif";

/* --- pointer/vmt anchors (decompile data rows) ----------------------- */
void *PTR_DAT_0058fc90;
void *PTR_PTR_0058f484;
void *PTR_PTR_0058f620;
void *PTR_PTR_0058f62c;
void *PTR_PTR_0058f644;
void *PTR_PTR_0058f6a4;
void *PTR_PTR_0058fa74;
void *PTR_orphan_00429610_004295c4;
void *PTR_vmt_EInvalidGraphic_00428794;
void *PTR_vmt_EInvalidGraphicOperation_004287f0;
void *PTR_vmt_EInvalidOperation_00418c6c;
void *PTR_vmt_EOutOfResources_00418c10;
void *PTR_vmt_TIconImage_00429710;
void *PTR_vmt_TMemoryStream_00419580;

/* --- out-of-batch callees (each cites its decompile address) --------- */
/* FUN_00403914 @ 0x00403914 (25 B): bounded copy of a counted string;
 * n is clamped to the source's count byte, then the remainder is moved
 * by FUN_004030a8 (source first, destination second). */
extern void FUN_004030a8(void *src, void *dst, uint32_t n);
void FUN_00403914(uint8_t *dst, uint8_t *src, uint8_t n) {
    if (*src < n) n = *src;
    *dst = n;
    FUN_004030a8(src + 1, dst + 1, n);
}
/* FUN_0040438c @ 0x0040438c (35 B): copy a C string into a Pascal
 * string, capped at 255. The decompile writes the first character at
 * dst+1 and stores the resulting length in dst[0]. */
void FUN_0040438c(char *dst, char *src, uint32_t max) {
    char *out = dst;
    if (max > 255) max = 255;
    do {
        char c = *src++;
        if (c == 0) break;
        ++out;
        *out = c;
        --max;
    } while (max != 0);
    *dst = (char)(out - dst);
}
/* FUN_00404be0 @ 0x00404be0 (27 B): walk a runner list node chain until
 * the value is found; a missing tail raises error 10. */
extern void FUN_00402ee8(int32_t code);
void FUN_00404be0(int32_t *item, int32_t value) {
    if (item != 0) {
        while (*item != value) {
            item = *(int32_t **)((uint8_t *)*item - 0x24);
            if (item == 0) {
                FUN_00402ee8(10);
                return;
            }
        }
    }
}
void FUN_004052a4(void) {}
void FUN_00406674(void) {}
/* FUN_0040a2e0 @ 0x0040a2e0 (145 B): compare `n` bytes of two buffers.
 * The decompile walks dwords, then a short, then a byte; memcmp is the same
 * equality test and the caller only consumes the boolean result. */
int8_t FUN_0040a2e0(const void *a, const void *b, uint32_t n) {
    return memcmp(a, b, n) == 0 ? 1 : 0;
}
void FUN_0040b578(void) {}
void FUN_0040eee0(void) {}
void FUN_0040ef9c(void) {}
/* FUN_00411040 @ 0x00411040 (14 B): clear the slot and release it. */
extern void FUN_00404a30(void *obj);
void FUN_00411040(void **slot) {
    void *old = *slot;
    *slot = 0;
    FUN_00404a30(old);
}
/* FUN_0042c27c @ 0x0042c27c (29 B): round a product up to a power of
 * two boundary and convert to bytes. */
int32_t FUN_0042c27c(int32_t a, int32_t b, uint32_t align) {
    uint32_t mask = align - 1u;
    return (int32_t)((((uint32_t)a * (uint32_t)b + mask) & ~mask) / 8u);
}
void FUN_0042c7e4(void) {}
void FUN_0042f8c0(void) {}
/* FUN_0042fa4c @ 0x0042fa4c (4 B): bump the retain count at +4. */
void FUN_0042fa4c(uint32_t *obj) { obj[1] += 1; }
void FUN_0042fa50(void) {}
void FUN_005156dc(void) {}
void FUN_00516ca4(void) {}
