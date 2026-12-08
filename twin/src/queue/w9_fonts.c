/* w9_fonts.c — wave 9's fonts/brushes/pens batch (twin model): the
 * TFont/TBrush/TPen GDI-object managers: font handle materialisation
 * (LOGFONTA build + the "Default"/MS Sans Serif charset fallback),
 * the TFontManager name-hash add/release list, the brush and pen
 * handle builders, the canvas font/pen/brush selection trio, the
 * canvas DC attach/detach and resource-freeing error raisers, the
 * window-origin probe and the two slot-walk selectors.
 *
 * Twenty functions transcribed from decompile/out/decompiled/, each
 * cited to its address. Substitutions (the w9_data_inventory
 * conventions):
 *   undefined4 -> uint32_t/int32_t/void* (per use),
 *   undefined1/2 -> uint8_t/uint16_t, uint -> uint32_t,
 *   byte -> uint8_t, char stays char, code -> the `code` typedef,
 *   HFONT/HBRUSH/HPEN/HDC/HGDIOBJ/HANDLE -> void*,
 *   LONG -> int32_t, BYTE -> uint8_t, COLORREF -> uint32_t.
 * Ghidra's FS:[0] exception-frame chain and the Delphi
 * try/finally enter/exit pairs (FUN_004299a4/FUN_004299b0,
 * FUN_0042a1fc/FUN_0042a20c, FUN_00405de8/FUN_00405934, and the
 * FUN_00405958/FUN_00406534 scratch-release epilogues) are compiler
 * scaffolding and are dropped, as in w7/w8/w9_data_inventory.
 * FUN_0042a6c4's LOGFONTA is materialised through a typed struct
 * (as w9_data_inventory does for its GDI shapes). Control flow is
 * otherwise the decompile's, exactly.
 */

#include <stdbool.h>
#include <stdint.h>
#include <stddef.h>

/* Ghidra's `code`: any callable (its thunks/handlers). */
typedef void code;
/* vtable-call forms: Delphi virtual-method slots. */
typedef int32_t (*eax_fn)();

/* --- Win32 GDI shapes the batch writes through --------------------- */
typedef struct { int32_t x, y; } tagPOINT_T;
typedef struct {
    int32_t  lfHeight, lfWidth, lfEscapement, lfOrientation, lfWeight;
    uint8_t  lfItalic, lfUnderline, lfStrikeOut, lfCharSet;
    uint8_t  lfOutPrecision, lfClipPrecision, lfQuality, lfPitchAndFamily;
    char     lfFaceName[32];
} LOGFONTA_T;
typedef struct {
    uint32_t lbStyle;
    uint32_t lbColor;                     /* decompile stores lbHatch first */
    int32_t  lbHatch;
} LOGBRUSH_T;
typedef struct {
    uint32_t   lopnStyle;
    tagPOINT_T lopnWidth;
    uint32_t   lopnColor;
} LOGPEN_T;

/* --- globals (addresses per decompile) ----------------------------- */
extern void    *DAT_005933a4;            /* 0x005933a4: the TFontManager  */
extern void    *DAT_00593364;            /* 0x00593364: stock font obj    */
extern void    *DAT_00593368;            /* 0x00593368: stock brush obj   */
extern void    *DAT_0059336c;            /* 0x0059336c: stock pen obj     */
extern int32_t  DAT_0042a8f4;            /* 0x0042a8f4: len("Default")    */
extern uint8_t  DAT_00589c22;            /* 0x00589c22: default charset   */
extern uint8_t  s_MS_Sans_Serif_00589c23[]; /* 0x00589c23: MS Sans Serif  */
extern uint16_t DAT_00589e94[];          /* 0x00589e94: pen-style table   */
extern uint16_t DAT_00589eb8[];          /* 0x00589eb8: pen-mode table    */
extern uint8_t  DAT_0042be38;            /* 0x0042be38: applied-res mask  */
extern uint8_t  DAT_0042bd68;            /* 0x0042bd68: stock-res mask    */
extern int32_t  DAT_0058f0ec;            /* 0x0058f0ec: screen-form count */
extern void    *DAT_006c8d90;            /* 0x006c8d90 engine class-record base */
extern int32_t  DAT_0058f104;            /* 0x0058f104: brush-list count  */
extern void    *DAT_0058f100;            /* 0x0058f100: brush-list base   */
extern int32_t  DAT_0058f0f8;            /* 0x0058f0f8: font-list count   */
extern void    *DAT_0058f0f0;            /* 0x0058f0f0: font-list base    */
extern void    *DAT_0058f0f4;            /* 0x0058f0f4: font-list parallel */
extern void    *PTR_DAT_0058fc90;        /* 0x0058fc90: kernel-charset flag */
extern void    *PTR_PTR_0058f484;        /* 0x0058f484: EOutOfResources msg */
extern void    *PTR_vmt_EInvalidOperation_00418c6c; /* 0x00418c6c vmt      */
extern void    *PTR_PTR_0058f6a4;        /* 0x0058f6a4: EInvalidOp msg    */
extern void    *PTR_vmt_EOutOfResources_00418c10;   /* 0x00418c10 vmt      */
extern void    *PTR_DAT_005436f0;        /* the Delphi empty-string anchor */

/* --- out-of-batch callees (cited) ----------------------------------- */
extern uint32_t FUN_0042a1b8();                    /* 0x0042a1b8 color of */
extern uint32_t FUN_0042b06c(uint8_t *obj);                    /* 0x0042b06c          */
extern int32_t  FUN_0042b188();                    /* 0x0042b188          */
extern void     FUN_0042bc04(void *dc, void *out);        /* 0x0042bc04  */
extern void     FUN_0042bc2c(void *dc, void *pt);         /* 0x0042bc2c  */
extern int32_t  FUN_0042bce8(void *canvas);               /* 0x0042bce8  */
extern int32_t  FUN_0042aa3c(void *font);                 /* 0x0042aa3c  */
extern int8_t   FUN_004326f4(void);                       /* 0x004326f4  */
extern void     FUN_00405b98(void *dst, void *src);       /* 0x00405b98  */
extern void    *FUN_00405df8(void *s);                    /* 0x00405df8  */
extern void     FUN_0040b578(char *dst, void *src);       /* 0x0040b578  */
extern int32_t  FUN_00429930();                           /* 0x00429930  */
extern int8_t FUN_0040a2e0(const void *a, const void *b, uint32_t n);                           /* 0x0040a2e0  */
extern void    *FUN_00402d98(uint32_t size);              /* 0x00402d98  */
extern void     FUN_004030a8(void *src, void *dst, uint16_t w); /* 0x004030a8 */
extern void     FUN_00404c2c(void *obj);                  /* 0x00404c2c  */
extern void     FUN_0040ef9c(void *vmt, int32_t flag, void *msg); /* 0x0040ef9c */
extern void     FUN_004052a4(void);                       /* 0x004052a4  */
extern void     FUN_00407b0c(void **slot, void *out);     /* 0x00407b0c  */
extern void     FUN_0040eee0(void *vmt, int32_t flag, void *arg); /* 0x0040eee0 */
extern void     FUN_0040438c(void *dst, void *src, uint32_t n);   /* 0x0040438c */
extern void     FUN_00403914(void *dst, void *src, uint32_t n);   /* 0x00403914 */
extern void     FUN_004039b4(void *a, void *b);           /* 0x004039b4  */
extern void     FUN_00405d44(void *obj, void *key);       /* 0x00405d44  */
extern void     FUN_00406674(void *dst, void *anchor, int32_t count); /* 0x00406674 */
extern void     FUN_00515eec(int32_t a, void *b, int32_t c, void *d,
                             int32_t e, void *f);         /* 0x00515eec  */
extern void     FUN_005156dc(int32_t a, void *b, int32_t c, void *d); /* 0x005156dc */
extern void     FUN_00517500(int32_t a, void *b, int32_t c, void *d,
                             int32_t e, void *f);         /* 0x00517500  */
extern void     FUN_00516ca4(int32_t a, void *b, int32_t c, void *d); /* 0x00516ca4 */

/* --- Win32 surface (host-backed; the platform layer's) -------------- */
extern void    *CreateFontIndirectA(const void *lf);      /* gdi32       */
extern void    *CreateBrushIndirect(const void *lb);      /* gdi32       */
extern void    *CreatePenIndirect(const void *lp);        /* gdi32       */
extern void    *SelectObject(void *dc, void *obj);        /* gdi32       */
extern int32_t  UnrealizeObject(void *obj);               /* gdi32       */
extern uint32_t SetBkColor(void *dc, uint32_t color);     /* gdi32       */
extern int32_t  SetBkMode(void *dc, int32_t mode);        /* gdi32       */
extern uint32_t SetTextColor(void *dc, uint32_t color);   /* gdi32       */
extern int32_t  SetROP2(void *dc, int32_t rop);           /* gdi32       */
extern int32_t  GetWindowOrgEx(void *dc, tagPOINT_T *pt); /* gdi32       */
extern int32_t  GetObjectA(void *obj, int32_t size, void *buf); /* gdi32 */
extern int32_t  CompareStringA(uint32_t locale, uint32_t flags,
                              const void *s1, int32_t cch1,
                              const void *s2, int32_t cch2);    /* kernel32 */

/* --- intra-batch forward declarations ------------------------------- */
void  *FUN_0042a6c4(void *param_1);           /* 0x0042a6c4 */
void  *FUN_0042b0a8(void *param_1);           /* 0x0042b0a8 */
void  *FUN_004299bc(void *param_1, uint32_t *param_2); /* 0x004299bc        */
void   FUN_00429aa0(void *param_1, uint32_t *param_2); /* 0x00429aa0        */
void   FUN_00429b64(void *param_1, void *param_2, void *param_3); /* 0x00429b64 */
uint32_t FUN_0042a698(int32_t param_1);       /* 0x0042a698 */
void   FUN_0042be64(int32_t param_1);         /* 0x0042be64 */
void   FUN_0042be90(int32_t param_1);         /* 0x0042be90 */
void   FUN_0042bec0(int32_t param_1);         /* 0x0042bec0 */
void   FUN_0042bd0c(int32_t param_1);         /* 0x0042bd0c */

/* FUN_0042a698 @ 0x0042a698 (42 B): is the source face the default
 * charset's MS Sans Serif? (TFont.Handle build helper) */
uint32_t FUN_0042a698(int32_t param_1)
{
  bool bVar1;

  if (*(char *)(param_1 + 0xe) == (char)DAT_00589c22) {
    bVar1 = s_MS_Sans_Serif_00589c23[0] == 0xff;
    FUN_004039b4(s_MS_Sans_Serif_00589c23, (void *)(param_1 + 0xf));
    if (bVar1) {
      return 1;
    }
  }
  return 0;
}

/* FUN_0042a6c4 @ 0x0042a6c4 (533 B): materialise TFont.Handle — build
 * the LOGFONTA from the font record and CreateFontIndirectA it.
 * (The decompile's void return is the Ghidra miss w4_engine_c.c's
 * extern already models: the handle comes back in EAX.) */
void *FUN_0042a6c4(void *param_1)
{
  char cVar2;
  void *lpString2;
  void *lpString1;
  int32_t iVar3;
  void *pHVar4;
  void *local_54;
  void *local_50;
  void *local_4c;
  void *local_48;
  LOGFONTA_T local_44;
  int32_t local_8;

  local_54 = 0;
  local_50 = 0;
  local_4c = 0;
  local_48 = 0;
  local_8 = *(int32_t *)((uint8_t *)param_1 + 0x10);
  if (*(int32_t *)(local_8 + 8) == 0) {
    local_44.lfHeight = *(int32_t *)(local_8 + 0x14);
    local_44.lfWidth = 0;
    local_44.lfEscapement = *(int32_t *)(local_8 + 0x18);
    if ((*(uint8_t *)(local_8 + 0x1d) & 1) == 0) {
      local_44.lfWeight = 400;
    }
    else {
      local_44.lfWeight = 700;
    }
    local_44.lfItalic = (*(uint8_t *)(local_8 + 0x1d) & 2) != 0;
    local_44.lfUnderline = (*(uint8_t *)(local_8 + 0x1d) & 4) != 0;
    local_44.lfStrikeOut = (*(uint8_t *)(local_8 + 0x1d) & 8) != 0;
    local_44.lfCharSet = *(uint8_t *)(local_8 + 0x1e);
    if ((local_44.lfCharSet == 0x01) && (DAT_00589c22 != 0x01)) {
      local_44.lfCharSet = DAT_00589c22;
    }
    local_44.lfOrientation = local_44.lfEscapement;
    FUN_00405b98(&local_48, (void *)(local_8 + 0x1f));
    iVar3 = 0;
    if (local_48 != 0) {
      iVar3 = *(int32_t *)((uint8_t *)local_48 + -4);
    }
    lpString2 = FUN_00405df8((void *)"Default");
    FUN_00405b98(&local_4c, (void *)(local_8 + 0x1f));
    lpString1 = FUN_00405df8((void *)(intptr_t)local_4c);
    iVar3 = CompareStringA(0x400, 1, lpString1, iVar3, lpString2,
                           DAT_0042a8f4);
    if (iVar3 == 2) {
      FUN_00405b98(&local_50, s_MS_Sans_Serif_00589c23);
      FUN_0040b578(local_44.lfFaceName, local_50);
    }
    else {
      FUN_00405b98(&local_54, (void *)(local_8 + 0x1f));
      FUN_0040b578(local_44.lfFaceName, local_54);
    }
    if (((*(int32_t *)PTR_DAT_0058fc90 == 1) &&
         (cVar2 = FUN_004326f4(), cVar2 == (char)-0x80)) &&
        (cVar2 = (char)FUN_0042a698(local_8 + 0x10), cVar2 != '\0')) {
      local_44.lfCharSet = 0x80;
    }
    local_44.lfQuality = '\0';
    if (local_44.lfOrientation == 0) {
      local_44.lfOutPrecision = '\0';
    }
    else {
      local_44.lfOutPrecision = '\a';
    }
    local_44.lfClipPrecision = '\0';
    cVar2 = (char)FUN_0042aa3c(param_1);
    if (cVar2 == '\x01') {
      local_44.lfPitchAndFamily = '\x02';
    }
    else if (cVar2 == '\x02') {
      local_44.lfPitchAndFamily = '\x01';
    }
    else {
      local_44.lfPitchAndFamily = '\0';
    }
    pHVar4 = CreateFontIndirectA(&local_44);
    *(void **)(local_8 + 8) = pHVar4;
  }
  return *(void **)(local_8 + 8);
}

/* FUN_0042b0a8 @ 0x0042b0a8 (216 B): materialise TBrush.Handle —
 * build the LOGBRUSH (stock style, hatch or pattern object) and
 * CreateBrushIndirect it. */
void *FUN_0042b0a8(void *param_1)
{
  uint8_t bVar1;
  int32_t *piVar2;
  void *pHVar4;
  void *uVar5;
  LOGBRUSH_T local_14;
  int32_t local_8;

  local_8 = *(int32_t *)((uint8_t *)param_1 + 0x10);
  if (*(int32_t *)(local_8 + 8) == 0) {
    piVar2 = *(int32_t **)(local_8 + 0x18);
    if (piVar2 == (int32_t *)0x0) {
      local_14.lbHatch = 0;
      bVar1 = *(uint8_t *)(local_8 + 0x1c);
      if (bVar1 == 0) {
        local_14.lbStyle = 0;
      }
      else if (bVar1 == 1) {
        local_14.lbStyle = 1;
      }
      else {
        local_14.lbStyle = 2;
        local_14.lbHatch = (bVar1 & 0x7f) - 2;
      }
    }
    else {
      local_14.lbStyle = 3;
      ((eax_fn)*(void **)((uint8_t *)*(void **)piVar2 + 0x70))(piVar2, 1);
      local_14.lbHatch =
        (int32_t)((eax_fn)*(void **)((uint8_t *)*(void **)(local_8 + 0x18) + 0x68))();
    }
    local_14.lbColor = FUN_0042a1b8(*(uint32_t *)(local_8 + 0x14));
    pHVar4 = CreateBrushIndirect(&local_14);
    *(void **)(local_8 + 8) = pHVar4;
    uVar5 = *(void **)(local_8 + 8);
    return uVar5;
  }
  return *(void **)(local_8 + 8);
}

/* FUN_004299bc @ 0x004299bc (212 B): TFontManager add — find the
 * name entry by hash (or allocate + link one) and bump its refcount. */
void *FUN_004299bc(void *param_1, uint32_t *param_2)
{
  uint8_t *local_c;
  char cVar2;
  int32_t sVar3;
  uint8_t *mgr;
  uint16_t w;

  mgr = (uint8_t *)param_1;
  w = *(uint16_t *)(mgr + 0x20);
  sVar3 = FUN_00429930(param_2, w);
  for (local_c = *(uint8_t **)(mgr + 4); local_c != (uint8_t *)0x0;
       local_c = *(uint8_t **)local_c) {
    if (sVar3 == (int32_t)*(int16_t *)(local_c + 12)) {
      cVar2 = FUN_0040a2e0(local_c + 16, param_2, w);
      if (cVar2 != '\0') break;
    }
  }
  if (local_c == (uint8_t *)0x0) {
    local_c = (uint8_t *)FUN_00402d98(w + 0x10);
    *(uint32_t **)local_c = *(uint32_t **)(mgr + 4);
    *(uint32_t *)(local_c + 4) = 0;
    *(uint32_t *)(local_c + 8) = *param_2;
    *(int16_t *)(local_c + 12) = (int16_t)sVar3;
    FUN_004030a8(param_2, local_c + 16, w);
    *(uint8_t **)(mgr + 4) = local_c;
  }
  *(uint32_t *)(local_c + 4) = *(uint32_t *)(local_c + 4) + 1;
  /* Ghidra typed this void, but FUN_00429b64 consumes its EAX: the
   * node pointer (the font record's +0x10 slot, later released via
   * FUN_00429aa0). */
  return local_c;
}

/* FUN_00429aa0 @ 0x00429aa0 (141 B): TFontManager release — drop the
 * entry's refcount and unlink it from the manager list at zero. */
void FUN_00429aa0(void *param_1, uint32_t *param_2)
{
  uint32_t *puVar1;
  uint32_t *puVar2;
  uint8_t *mgr;

  if (param_2 == (uint32_t *)0x0) {
    return;
  }
  mgr = (uint8_t *)param_1;
  param_2[1] = param_2[1] + -1;
  if (param_2[1] == 0) {
    puVar1 = *(uint32_t **)(mgr + 4);
    if (*(uint32_t **)(mgr + 4) == param_2) {
      *(uint32_t **)(mgr + 4) = (uint32_t *)*param_2;
    }
    else {
      do {
        puVar2 = puVar1;
        puVar1 = (uint32_t *)*puVar2;
      } while (puVar1 != param_2);
      *puVar2 = *param_2;
    }
  }
  return;
}

/* FUN_0042a3f0 @ 0x0042a3f0 (191 B): fill a font-info record from the
 * template defaults plus a materialised font's LOGFONTA. */
void FUN_0042a3f0(void *param_1, uint32_t *param_2)
{
  int32_t iVar1;
  uint32_t *puVar2;
  uint32_t *puVar3;
  extern uint32_t DAT_00589c14[];      /* 0x00589c14: the font template */
  LOGFONTA_T lf;
  uint8_t *dst;
  uint8_t local_30[36];

  puVar2 = DAT_00589c14;
  puVar3 = param_2;
  for (iVar1 = 0xc; iVar1 != 0; iVar1 = iVar1 + -1) {
    *puVar3 = *puVar2;
    puVar2 = puVar2 + 1;
    puVar3 = puVar3 + 1;
  }
  if (param_1 != (void *)0x0) {
    iVar1 = GetObjectA(param_1, 0x3c, &lf);
    if (iVar1 != 0) {
      dst = (uint8_t *)param_2;
      param_2[1] = (uint32_t)lf.lfHeight;
      if (699 < lf.lfWeight) {
        dst[0xd] = dst[0xd] | 1;
      }
      if (lf.lfItalic == '\x01') {
        dst[0xd] = dst[0xd] | 2;
      }
      if (lf.lfUnderline == '\x01') {
        dst[0xd] = dst[0xd] | 4;
      }
      if (lf.lfStrikeOut == '\x01') {
        dst[0xd] = dst[0xd] | 8;
      }
      dst[0xe] = lf.lfCharSet;
      FUN_0040438c(local_30, lf.lfFaceName, 0x20);
      FUN_00403914(dst + 0xf, local_30, 0x1f);
      if ((lf.lfPitchAndFamily & 0xf) == 1) {
        dst[0xc] = 2;
      }
      else if ((lf.lfPitchAndFamily & 0xf) == 2) {
        dst[0xc] = 1;
      }
      else {
        dst[0xc] = 0;
      }
      *param_2 = (uint32_t)(uintptr_t)param_1;
      param_2[2] = (uint32_t)lf.lfOrientation;
    }
  }
  return;
}

/* FUN_0042ad98 @ 0x0042ad98 (144 B): materialise TPen.Handle — build
 * the LOGPEN and CreatePenIndirect it. */
void *FUN_0042ad98(int32_t param_1)
{
  void *pHVar2;
  uint32_t uVar3;
  LOGPEN_T local_18;
  int32_t local_8;

  local_8 = *(int32_t *)((uint8_t *)param_1 + 0x10);
  if (*(int32_t *)(local_8 + 8) == 0) {
    local_18.lopnStyle =
      (uint32_t)*(uint16_t *)((uint8_t *)DAT_00589e94 +
                              (uint32_t)*(uint8_t *)(local_8 + 0x1c) * 2);
    local_18.lopnWidth.x = *(int32_t *)(local_8 + 0x18);
    local_18.lopnColor = FUN_0042a1b8(*(uint32_t *)(local_8 + 0x14));
    pHVar2 = CreatePenIndirect(&local_18);
    *(void **)(local_8 + 8) = pHVar2;
    uVar3 = (uint32_t)(uintptr_t)*(void **)(local_8 + 8);
    return (void *)(uintptr_t)uVar3;
  }
  return *(void **)(local_8 + 8);
}

/* FUN_00429b64 @ 0x00429b64 (105 B): TFont manager assign — add the
 * new name, swap the font's handle slot, refresh on change, release
 * the previous entry. */
void FUN_00429b64(void *param_1, void *param_2, void *param_3)
{
  int32_t iVar1;
  void *iVar3;

  iVar1 = *(int32_t *)((uint8_t *)param_2 + 0x10);
  iVar3 = FUN_004299bc(param_1, param_3);
  *(int32_t *)((uint8_t *)param_2 + 0x10) = (int32_t)(uintptr_t)iVar3;
  if (iVar1 != *(int32_t *)((uint8_t *)param_2 + 0x10)) {
    FUN_00404c2c(param_2);
  }
  FUN_00429aa0(param_1, (uint32_t *)(uintptr_t)iVar1);
  return;
}

/* FUN_0042bd0c @ 0x0042bd0c (91 B): TCanvas deselect — put the stock
 * objects back when any real resource is still selected. */
void FUN_0042bd0c(int32_t param_1)
{
  if ((*(void **)(param_1 + 4) != (void *)0x0) &&
      (*(uint8_t *)(param_1 + 8) !=
       (uint8_t)(~DAT_0042bd68 & *(uint8_t *)(param_1 + 8)))) {
    SelectObject(*(void **)(param_1 + 4), DAT_00593364);
    SelectObject(*(void **)(param_1 + 4), DAT_00593368);
    SelectObject(*(void **)(param_1 + 4), DAT_0059336c);
    *(uint8_t *)(param_1 + 8) =
      (uint8_t)(~DAT_0042bd68 & *(uint8_t *)(param_1 + 8));
  }
  return;
}

/* FUN_0042bd70 @ 0x0042bd70 (84 B): TCanvas DC attach/detach — flush
 * the origin on release and re-read it on attach. */
void FUN_0042bd70(int32_t param_1, int32_t param_2)
{
  uint32_t local_10;
  uint32_t local_c;

  if (param_2 != *(int32_t *)(param_1 + 4)) {
    if (*(int32_t *)(param_1 + 4) != 0) {
      FUN_0042bd0c(param_1);
      FUN_0042bc04((void *)(uintptr_t)param_1, &local_10);
      *(uint32_t *)(param_1 + 0x18) = local_10;
      *(uint32_t *)(param_1 + 0x1c) = local_c;
      *(int32_t *)(param_1 + 4) = 0;
      *(uint8_t *)(param_1 + 8) = *(uint8_t *)(param_1 + 8) & 0xfe;
    }
    if (param_2 != 0) {
      *(uint8_t *)(param_1 + 8) = *(uint8_t *)(param_1 + 8) | 1;
      *(int32_t *)(param_1 + 4) = param_2;
      FUN_0042bc2c((void *)(uintptr_t)param_1, (void *)(param_1 + 0x18));
    }
  }
  return;
}

/* FUN_0042be64 @ 0x0042be64 (44 B): TCanvas select font + text color. */
void FUN_0042be64(int32_t param_1)
{
  void *h;
  uint32_t color;

  h = FUN_0042a6c4(*(void **)(param_1 + 0xc));
  SelectObject(*(void **)(param_1 + 4), h);
  color = FUN_0042a1b8(*(uint32_t *)(*(int32_t *)(param_1 + 0xc) + 0x18));
  SetTextColor(*(void **)(param_1 + 4), color);
  return;
}

/* FUN_0042be90 @ 0x0042be90 (48 B): TCanvas select pen + draw mode. */
void FUN_0042be90(int32_t param_1)
{
  void *h;

  h = FUN_0042ad98(*(int32_t *)(param_1 + 0x10));
  SelectObject(*(void **)(param_1 + 4), h);
  SetROP2(*(void **)(param_1 + 4),
          (int32_t)*(uint16_t *)((uint8_t *)DAT_00589eb8 +
            (uint32_t)*(uint8_t *)(*(int32_t *)(param_1 + 0x10) + 0x18) * 2));
  return;
}

/* FUN_0042bec0 @ 0x0042bec0 (121 B): TCanvas select brush + back
 * color/mode (transparent vs the inverted opaque pair). */
void FUN_0042bec0(int32_t param_1)
{
  char cVar1;
  void *pvVar2;
  uint32_t color;
  uint32_t uVar3;

  pvVar2 = FUN_0042b0a8(*(void **)(param_1 + 0x14));
  UnrealizeObject(pvVar2);
  pvVar2 = FUN_0042b0a8(*(void **)(param_1 + 0x14));
  SelectObject(*(void **)(param_1 + 4), pvVar2);
  cVar1 = (char)FUN_0042b188(*(void **)(param_1 + 0x14));
  if (cVar1 == '\0') {
    FUN_0042b06c(*(void **)(param_1 + 0x14));
    color = FUN_0042a1b8();
    SetBkColor(*(void **)(param_1 + 4), color);
    SetBkMode(*(void **)(param_1 + 4), 2);
    return;
  }
  FUN_0042b06c(*(void **)(param_1 + 0x14));
  uVar3 = FUN_0042a1b8();
  SetBkColor(*(void **)(param_1 + 4), ~uVar3);
  SetBkMode(*(void **)(param_1 + 4), 1);
  return;
}

/* FUN_0042bdc4 @ 0x0042bdc4 (115 B): TCanvas resource-changed — apply
 * the requested resource mask bits (font/pen/brush) and record them. */
void FUN_0042bdc4(int32_t *param_1, uint8_t param_2)
{
  param_2 = (uint8_t)(~*(uint8_t *)(param_1 + 2) & param_2);
  if (DAT_0042be38 != param_2) {
    if ((param_2 & 1) != 0) {
      ((eax_fn)*(void **)((uint8_t *)*(void **)param_1 + 0x14))();
      if (param_1[1] == 0) {
        FUN_0040ef9c(PTR_vmt_EInvalidOperation_00418c6c, 1,
                     PTR_PTR_0058f6a4);
        FUN_004052a4();
      }
    }
    if ((param_2 & 2) != 0) {
      FUN_0042be64((int32_t)(uintptr_t)param_1);
    }
    if ((param_2 & 4) != 0) {
      FUN_0042be90((int32_t)(uintptr_t)param_1);
    }
    if ((param_2 & 8) != 0) {
      FUN_0042bec0((int32_t)(uintptr_t)param_1);
    }
    *(uint8_t *)(param_1 + 2) = (uint8_t)(param_2 | *(uint8_t *)(param_1 + 2));
  }
  return;
}

/* FUN_0042bff0 @ 0x0042bff0 (74 B): raise EOutOfResources (the canvas
 * resource-freeing error path). */
void FUN_0042bff0(void)
{
  uint32_t local_8;

  local_8 = 0;
  FUN_00407b0c(PTR_PTR_0058f484, &local_8);
  FUN_0040eee0(PTR_vmt_EOutOfResources_00418c10, 1,
               (void *)(uintptr_t)local_8);
  FUN_004052a4();
  return;
}

/* FUN_0042b960 @ 0x0042b960 (44 B): TControlCanvas — is the window
 * origin non-zero (the scrolled flag)? */
uint32_t FUN_0042b960(int32_t param_1)
{
  void *hdc;
  uint32_t uVar1;
  tagPOINT_T local_10;

  uVar1 = 0;
  if ((*(uint8_t *)(param_1 + 0x54) & 0x80) != 0) {
    hdc = (void *)(uintptr_t)FUN_0042bce8((void *)(uintptr_t)param_1);
    GetWindowOrgEx(hdc, &local_10);
    if (local_10.x != 0) {
      uVar1 = 1;
    }
  }
  return uVar1;
}

/* FUN_0042a634 @ 0x0042a634 (69 B): TFont name assign — route through
 * the font manager's add/release. */
void FUN_0042a634(void *param_1, void *param_2)
{
  FUN_00429b64(DAT_005933a4, param_1, param_2);
  return;
}

/* FUN_0051a240 @ 0x0051a240 (108 B): walk the font list, keying each
 * live entry against param_1 (the first match wins). */
void FUN_0051a240(void *param_1)
{
  int32_t iVar2;
  int32_t iVar3;
  bool bVar4;

  if (-1 < DAT_0058f0f8 + -1) {
    iVar2 = 0;
    iVar3 = DAT_0058f0f8;
    do {
      bVar4 = *(int32_t *)((uint8_t *)DAT_0058f0f0 + iVar2 * 4) == 0;
      if ((!bVar4) &&
          (FUN_00405d44(*(void **)((uint8_t *)DAT_0058f0f4 + iVar2 * 4),
                        param_1), bVar4)) {
        break;
      }
      iVar2 = iVar2 + 1;
      iVar3 = iVar3 + -1;
    } while (iVar3 != 0);
  }
  return;
}

/* FUN_0051aa50 @ 0x0051aa50 (111 B): walk the brush list the same way
 * (entries carry the keyed object at +0x10). */
void FUN_0051aa50(void *param_1)
{
  int32_t iVar1;
  int32_t iVar3;
  int32_t iVar4;
  bool bVar5;

  if (-1 < DAT_0058f104 + -1) {
    iVar3 = 0;
    iVar4 = DAT_0058f104;
    do {
      iVar1 = *(int32_t *)((uint8_t *)DAT_0058f100 + iVar3 * 4);
      bVar5 = iVar1 == 0;
      if ((!bVar5) &&
          (FUN_00405d44(*(void **)(iVar1 + 0x10), param_1), bVar5)) {
        break;
      }
      iVar3 = iVar3 + 1;
      iVar4 = iVar4 + -1;
    } while (iVar4 != 0);
  }
  return;
}

/* FUN_0051859c @ 0x0051859c (424 B): build a screen-font slot
 * description — stage the slot record's sizes and names into scratch
 * arrays, then dispatch to the small/large builder pair by class. */
void FUN_0051859c(int32_t param_1, int32_t param_2, void *param_3,
                  uint32_t *param_4, int32_t param_5)
{
  uint32_t *puVar1;
  uint32_t uVar2;
  uint32_t *puVar3;
  int32_t iVar4;
  uint32_t local_e0[17];
  uint32_t local_9c[34];
  uint32_t *arr;
  int32_t local_14;
  int32_t local_10;

  /* the decompile's stack-probe loop (0x0051859c), kept exactly */
  for (iVar4 = param_5 * 6 + 5; -1 < iVar4; iVar4 = iVar4 + -1) {
  }
  {
    uint32_t buf[(param_5 + 1) * 6];
    arr = buf;
    local_14 = param_2;
    local_10 = param_1;
    FUN_00406674(buf, PTR_DAT_005436f0, param_5 + 1);
    *param_4 = 0;
    param_4[2] = 0;
    param_4[3] = 0;
    if ((((-1 < local_10) && (local_10 < DAT_0058f0ec)) &&
         (*(int32_t *)((uint8_t *)DAT_006c8d90 + 0x14 + local_10 * 0x60) ==
          local_14)) &&
        (*(int32_t *)((uint8_t *)DAT_006c8d90 + 4 + local_10 * 0x60) != 0)) {
      if (-1 < local_14) {
        iVar4 = local_14 + 1;
        puVar1 = arr + 2;
        puVar3 = local_9c;
        do {
          *puVar3 = *puVar1;
          puVar3[1] = puVar1[1];
          puVar3 = puVar3 + 2;
          puVar1 = puVar1 + 6;
          iVar4 = iVar4 + -1;
        } while (iVar4 != 0);
      }
      if (-1 < local_14) {
        iVar4 = local_14 + 1;
        puVar1 = arr + 4;
        puVar3 = local_e0;
        do {
          uVar2 = (uint32_t)(uintptr_t)FUN_00405df8((void *)(uintptr_t)*puVar1);
          *puVar3 = uVar2;
          puVar3 = puVar3 + 1;
          puVar1 = puVar1 + 6;
          iVar4 = iVar4 + -1;
        } while (iVar4 != 0);
      }
      if (*(int32_t *)((uint8_t *)DAT_006c8d90 + 0x10 + local_10 * 0x60) == 1) {
        if (local_14 < 5) {
          FUN_00515eec(local_10, local_9c, 0x10, param_4, 0x10, local_e0);
        }
        else {
          FUN_005156dc(local_10, local_9c, 0x10, param_4);
        }
      }
      else if (local_14 < 5) {
        FUN_00517500(local_10, local_9c, 0x10, param_4, 0x10, local_e0);
      }
      else {
        FUN_00516ca4(local_10, local_9c, 0x10, param_4);
      }
    }
  }
  return;
}
