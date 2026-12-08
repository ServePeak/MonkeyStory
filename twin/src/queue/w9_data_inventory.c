/* w9_data_inventory.c — wave 9's data-inventory batch (twin model):
 * the GDI palette/DIB-surface (TBitmap manager) block: palette
 * duplication, surface create/rebuild/destroy, pixel-pitch math,
 * pixel-format classification, the TIconImage constructor family
 * and the screen text-charset probe.
 *
 * Twenty-three functions transcribed from decompile/out/decompiled/,
 * each cited to its address. Substitutions (the w3/w8 conventions):
 *   undefined4 -> uint32_t/int32_t/void* (per use),
 *   undefined1/2 -> uint8_t/uint16_t, uint -> uint32_t,
 *   byte -> uint8_t, char stays char, code -> the `code` typedef,
 *   HPALETTE/HDC/HGDIOBJ/HWND/HANDLE/LPVOID -> void*,
 *   BOOL -> int32_t.
 * Ghidra's FS:[0] exception-frame chain is the w7/w8 local-slot
 * emulation (fs_parent + in_FS_OFFSET pointer). Register-argument
 * artefacts the decompile renders as unaff_EBP/unaff_EBX are modelled
 * as explicit parameters, noted inline where Ghidra lost the ABI.
 * Control flow is otherwise the decompile's, exactly.
 */

#include <stdbool.h>
#include <stdint.h>
#include <stddef.h>

/* Ghidra's `code`: any callable (its thunks/handlers). */
typedef void code;
/* vtable-call forms: Delphi virtual-method slots. */
typedef int32_t (*eax_fn)();

/* --- Win32 GDI/user shapes the batch writes through ---------------- */
typedef struct { uint8_t peRed, peGreen, peBlue, peFlags; } PALETTEENTRY_T;
typedef struct {
    uint16_t        palVersion;
    uint16_t        palNumEntries;
    PALETTEENTRY_T  palPalEntry[128];   /* decompile: local_40c[128] x4 */
} LOGPALETTE_T;
typedef struct {
    int32_t  tmHeight, tmAscent, tmDescent;
    int32_t  tmInternalLeading, tmExternalLeading;
    int32_t  tmAveCharWidth, tmMaxCharWidth;
    int32_t  tmWeight;
    uint8_t  tmItalic, tmUnderlined, tmStruckOut, tmCharSet;
    uint8_t  tmFirstChar, tmLastChar, tmDefaultChar, tmBreakChar;
    uint8_t  tmPitchAndFamily, tmCharSetPad;
    uint32_t tmCharSetSpare[4];
} tagTEXTMETRICA_T;   /* tmCharSet at byte offset 39, as in wingdi.h */

/* --- globals (addresses per decompile) ----------------------------- */
extern uint32_t DAT_00593358;            /* 0x00593358: the stock 8bpp palette */
extern void    *DAT_0059336c;            /* 0x0059336c: the charset-probe font */
extern uint32_t DAT_00593374[4];         /* 0x00593374: manager critical section */
extern uint8_t  DAT_00589ee7[];          /* 0x00589ee7: pixelformat->bpp table */
extern void    *PTR_PTR_0058f620;        /* 0x0058f620: error message (bfb4) */
extern void    *PTR_PTR_0058fa74;        /* 0x0058fa74: error message (bf9c) */
extern void    *PTR_orphan_00429610_004295c4; /* 0x00429610: vmt (bitmap manager) */
extern void    *PTR_vmt_TMemoryStream_00419580; /* 0x00419580: TMemoryStream vmt */
extern void    *PTR_vmt_TIconImage_00429710;    /* 0x00429710: TIconImage vmt */
extern void     thunk_FUN_00404f10(void);      /* 0x00404f10 frame thunk */
extern void     thunk_FUN_004051c4(void);      /* 0x004051c4 frame thunk */

/* --- out-of-batch callees (unprototyped externs, cited) ------------ */
extern void    *FUN_00404a00(void *vmt, int32_t flag);  /* 0x00404a00 construct */
extern uint32_t FUN_00404be0();                 /* 0x00404be0 TStream ctor */
extern void     FUN_0041dd60();                 /* 0x0041dd60 stream seek 0 */
extern void     FUN_0041df6c();                 /* 0x0041df6c TStream.ReadBuffer */
extern void     FUN_00403b50();                 /* 0x00403b50 field init (dst,n,v) */
extern void FUN_00411040(void **slot);                 /* 0x00411040 (rec+0x6c) */
extern void     FUN_0042f7dc();                 /* 0x0042f7dc (engine_seam) */
extern void    *FUN_0042c0ec();                 /* 0x0042c0ec DC/handle factory */
extern void     FUN_0042c044();                 /* 0x0042c044 (engine_seam) */
extern uint32_t FUN_0042fc20();                 /* 0x0042fc20 DIB bitmap allocator */
extern int32_t  FUN_0042c7e4();                 /* 0x0042c7e4 SelectPalette shape */
extern int32_t FUN_0042c27c(int32_t a, int32_t b, uint32_t align);                 /* 0x0042c27c (bpp,fmt,0x20)->bytes */
extern void     FUN_0042cb38();                 /* 0x0042cb38 icon/surface loader */
extern void     FUN_0042f8c0();                 /* 0x0042f8c0 (free surface) */
extern void     FUN_0042fa50();                 /* 0x0042fa50 (release manager) */
extern void     FUN_0042fa4c();                 /* 0x0042fa4c (retain manager) */
extern void     FUN_0042bfd8();                 /* 0x0042bfd8 (error path) */
extern void     FUN_0042bfb4(void *msg);        /* 0x0042bfb4 error(msg) */
extern void     FUN_0042bf9c(void *msg);        /* 0x0042bf9c error(msg) */

/* --- Win32 imports (the decompile's call shapes) ------------------- */
extern int32_t GetObjectA(void *obj, int32_t size, void *buf);
extern uint32_t GetPaletteEntries(void *pal, uint32_t start, uint32_t n, void *entries);
extern void *CreatePalette(const LOGPALETTE_T *plpal);
extern int32_t DeleteObject(void *obj);
extern void *GetDC(void *hwnd);
extern int32_t ReleaseDC(void *hwnd, void *dc);
extern int32_t GetDeviceCaps(void *dc, int32_t cap);
extern void *CreateHalftonePalette(void *dc);
extern void GdiFlush(void);
extern void *SelectObject(void *dc, void *obj);
extern int32_t GetTextMetricsA(void *dc, tagTEXTMETRICA_T *tm);
extern void EnterCriticalSection(uint32_t *cs);
extern void LeaveCriticalSection(uint32_t *cs);


/* --- in-batch prototypes (defined below) ---------------------------- */

uint32_t FUN_00430275(int32_t param_1);
void *FUN_00430284(void *param_1);
void FUN_00430694(int32_t param_1, uint32_t param_2, uint32_t param_3,
                  uint32_t *param_4);
void FUN_00430754(int32_t param_1);
void FUN_00430a48(int32_t param_1);
void FUN_0043074a();   /* unprototyped: the decompile's callers pass junk slots */
uint32_t FUN_00430b34(int32_t param_1);
uint32_t FUN_00430bb4(int32_t param_1);
int32_t FUN_00430c38(int32_t param_1, int32_t param_2);
void FUN_00430cf0(int32_t param_1);
void FUN_00430d64(int32_t param_1);
void FUN_00430d74(int32_t *param_1);
void FUN_00430f58(int32_t param_1);
void FUN_00431178(uint32_t param_1, uint32_t param_2, uint32_t param_3,
                  uint32_t param_4, uint8_t param_5, uint32_t *param_6);
void FUN_00431217(int32_t param_1, uint32_t param_2);
uint32_t FUN_0043236c(int32_t param_1);
void FUN_004323a8(int32_t param_1);
void FUN_0043258c(uint32_t param_1, uint32_t param_2, uint32_t param_3);
void FUN_004325e3(int32_t param_1, uint32_t param_2);
void FUN_00432600(int32_t *param_1, uint32_t param_2);
uint8_t FUN_004326f4(void);
void FUN_00431bec(int32_t *param_1, uint8_t param_2);
void FUN_00431d4a(void);


/* ==== FUN @ 0x00430275 — 00430275_FUN_00430275.c (12 B) ====
 * Ghidra lost the ABI: the decompile shows the body returning
 * *(undefined4 *)(unaff_EBP - 0x10), i.e. the caller's stack slot.
 * Modelled as returning its single stack argument. [INFERENCE on
 * the parameter shape; the body is the decompile's, exactly.] */
uint32_t FUN_00430275(int32_t param_1)
{
    return (uint32_t)param_1;
}


/* ==== FUN @ 0x00430284 — 00430284_FUN_00430284.c (97 B) ====
 * Duplicate a palette: GetObjectA its entry count, rebuild a
 * LOGPALETTE (version 0x300) from GetPaletteEntries, CreatePalette. */
void *FUN_00430284(void *param_1)
{
    int32_t iVar1;
    void *pHVar2;
    uint32_t local_410;
    LOGPALETTE_T local_40c;

    pHVar2 = (void *)0x0;
    if (param_1 != (void *)0x0) {
        local_410 = 0;
        iVar1 = GetObjectA(param_1, 4, &local_410);
        if ((iVar1 != 0) && (local_410 != 0)) {
            local_40c.palVersion = 0x300;
            local_40c.palNumEntries = (uint16_t)local_410;
            GetPaletteEntries(param_1, 0, local_410, local_40c.palPalEntry);
            pHVar2 = CreatePalette(&local_40c);
        }
    }
    return pHVar2;
}


/* ==== FUN @ 0x00430694 — 00430694_FUN_00430694.c (144 B) ====
 * Rebuild the surface: copy the 21-word record (param_4), release the
 * old one (FUN_00430d64), alias or duplicate param_3 against the stock
 * palette DAT_00593358, allocate (FUN_0042fc20), install the manager
 * (FUN_00431178), then the empty cleanup FUN_0043074a. */
void FUN_00430694(int32_t param_1, uint32_t param_2, uint32_t param_3, uint32_t *param_4)
{
    int32_t iVar1;
    uint32_t *puVar2;
    void **in_FS_OFFSET;
    uint32_t uVar3;
    uint32_t uStack_78;
    code *pcStack_74;
    uint8_t *puStack_70;
    uint32_t local_60[21];
    int32_t local_c;
    uint32_t local_8;
    int32_t fs_parent = 0;
    in_FS_OFFSET = (void **)&fs_parent;

    puVar2 = local_60;
    for (iVar1 = 0x15; iVar1 != 0; iVar1 = iVar1 + -1) {
        *puVar2 = *param_4;
        param_4 = param_4 + 1;
        puVar2 = puVar2 + 1;
    }
    puStack_70 = (uint8_t *)0x4306b9;
    FUN_00430d64(param_1);
    local_8 = 0;
    local_c = 0;
    pcStack_74 = thunk_FUN_00404f10;
    uStack_78 = (uint32_t)(uintptr_t)*in_FS_OFFSET;
    *in_FS_OFFSET = &uStack_78;
    puStack_70 = (uint8_t *)&local_c;          /* decompile: &stack0xfffffffc */
    iVar1 = (int32_t)param_3;
    if (param_3 != DAT_00593358) {
        puStack_70 = (uint8_t *)&local_c;
        iVar1 = (int32_t)(uintptr_t)FUN_00430284((void *)(uintptr_t)param_3);
    }
    local_c = iVar1;
    puVar2 = local_60;
    local_8 = FUN_0042fc20(param_2, param_3, (uint32_t)local_c,
                           *(uint32_t *)(param_1 + 0x2c), puVar2);
    uVar3 = 0;
    FUN_00431178(param_1, local_8, (uint32_t)local_c, 0,
                 *(uint8_t *)(*(int32_t *)(param_1 + 0x28) + 0x70), puVar2);
    *in_FS_OFFSET = (void *)(uintptr_t)uVar3;
    FUN_0043074a(0, uVar3, local_60, puVar2);  /* decompile's arity junk */
    return;
}


/* ==== FUN @ 0x0043074a — 00430754_FUN_0043074a.c (9 B) ==== */
void FUN_0043074a()
{
    return;
}


/* ==== FUN @ 0x00430754 — 00430754_FUN_00430754.c (33 B) ====
 * Free the surface and clear the record's size/stride fields.
 * (The decompile's only caller passes (param_1, param_1); the second
 * slot is dead stack junk — modelled at arity 1.) */
void FUN_00430754(int32_t param_1)
{
    int32_t iVar1;

    FUN_00430a48(param_1);
    iVar1 = *(int32_t *)(param_1 + 0x28);
    *(uint32_t *)(iVar1 + 0x50) = 0;
    *(uint32_t *)(iVar1 + 0x54) = 0;
    FUN_00411040((void **)(intptr_t)(iVar1 + 0x6c));
    return;
}


/* ==== FUN @ 0x00430a48 — 00430a48_FUN_00430a48.c (99 B) ====
 * Release: with a rebuilt record, push the stored record through
 * FUN_00430694 (masked by +0x71); otherwise drop the DIB handle. */
void FUN_00430a48(int32_t param_1)
{
    int32_t iVar1;
    uint32_t uVar2;
    int32_t BVar3;

    iVar1 = *(int32_t *)(param_1 + 0x28);
    if (1 < *(int32_t *)(iVar1 + 4)) {
        FUN_00430d74((int32_t *)(uintptr_t)param_1);
        if (*(char *)(iVar1 + 0x71) == '\0') {
            uVar2 = *(uint32_t *)(iVar1 + 0x10);
        }
        else {
            uVar2 = 0;
        }
        FUN_00430694(param_1, *(uint32_t *)(iVar1 + 8), uVar2, (uint32_t *)(iVar1 + 0x18));
        return;
    }
    if ((*(int32_t *)(iVar1 + 8) != 0) && (*(int32_t *)(iVar1 + 8) != *(int32_t *)(iVar1 + 0x14))) {
        if (*(void **)(iVar1 + 0x14) != (void *)0x0) {
            BVar3 = DeleteObject(*(void **)(iVar1 + 0x14));
            if (BVar3 == 0) {
                FUN_0042c044();
            }
        }
        *(uint32_t *)(iVar1 + 0x14) = 0;
        *(uint32_t *)(iVar1 + 0x2c) = 0;
    }
    return;
}


/* ==== FUN @ 0x00430b34 — 00430b34_FUN_00430b34.c (41 B) ====
 * "Needs rebuild" flag. Ghidra's CONCAT31(uVar3, 1) is the low three
 * bytes of iVar1>>8 with the top byte set — the caller consumes only
 * the low byte (== 1); rendered as the CONCAT expression, exactly. */
uint32_t FUN_00430b34(int32_t param_1)
{
    int32_t iVar1;
    uint32_t uVar2;
    uint32_t uVar3;

    iVar1 = *(int32_t *)(param_1 + 0x28);
    uVar3 = ((uint32_t)iVar1 >> 8) & 0xffffff;
    if ((*(int32_t *)(iVar1 + 8) == 0) || (*(int32_t *)(iVar1 + 8) == *(int32_t *)(iVar1 + 0x14))) {
        if (*(int32_t *)(iVar1 + 0x14) != 0) {
            return 0;
        }
        if (*(int32_t *)(iVar1 + 0x30) == 0) {
            uVar2 = (uVar3 & 0x00ffffff) | 0x01000000;
        }
        else {
            uVar2 = 0;
        }
    }
    else {
        uVar2 = (uVar3 & 0x00ffffff) | 0x01000000;
    }
    return uVar2;
}


/* ==== FUN @ 0x00430bb4 — 00430bb4_FUN_00430bb4.c (129 B) ====
 * Classify the record's pixel format (bpp 0x3e / compression 0x40 /
 * mask 0x5c) into the 0..8 format code; 8 = unsupported. */
uint32_t FUN_00430bb4(int32_t param_1)
{
    uint16_t uVar1;
    int32_t iVar2;
    char cVar3;
    uint32_t uVar4;

    uVar4 = 8;
    cVar3 = (char)FUN_00430b34(param_1);
    if (cVar3 == '\x01') {
        uVar4 = 0;
    }
    else {
        iVar2 = *(int32_t *)(param_1 + 0x28);
        uVar1 = *(uint16_t *)(iVar2 + 0x3e);
        if (uVar1 < 0x11) {
            if (uVar1 == 0x10) {
                if (*(int32_t *)(iVar2 + 0x40) == 0) {
                    uVar4 = 4;
                }
                else if ((*(int32_t *)(iVar2 + 0x40) == 3) && (*(int32_t *)(iVar2 + 0x5c) == 0x7e0)) {
                    uVar4 = 5;
                }
            }
            else if (uVar1 == 1) {
                uVar4 = 1;
            }
            else if (uVar1 == 4) {
                uVar4 = 2;
            }
            else if (uVar1 == 8) {
                uVar4 = 3;
            }
        }
        else if (uVar1 == 0x18) {
            uVar4 = 6;
        }
        else if ((uVar1 == 0x20) && (*(int32_t *)(iVar2 + 0x40) == 0)) {
            uVar4 = 7;
        }
    }
    return uVar4;
}


/* ==== FUN @ 0x00430c38 — 00430c38_FUN_00430c38.c (102 B) ====
 * Scanline address of row param_2: bounds-check against +0x20, force
 * the surface in (FUN_00430cf0), GdiFlush, flip top-down rows when
 * +0x38 is positive, then stride*bpp/8 (FUN_0042c27c) + pixel base. */
int32_t FUN_00430c38(int32_t param_1, int32_t param_2)
{
    int32_t iVar1;
    int32_t iVar2;

    FUN_00430754(param_1);                     /* decompile: (param_1, param_1) */
    iVar1 = *(int32_t *)(param_1 + 0x28);
    if ((param_2 < 0) || (*(int32_t *)(iVar1 + 0x20) <= param_2)) {
        FUN_0042bf9c(PTR_PTR_0058fa74);
    }
    FUN_00430cf0(param_1);
    GdiFlush();
    if (0 < *(int32_t *)(iVar1 + 0x38)) {
        param_2 = (*(int32_t *)(iVar1 + 0x38) - param_2) + -1;
    }
    iVar2 = FUN_0042c27c(*(uint32_t *)(iVar1 + 0x34), *(uint16_t *)(iVar1 + 0x3e), 0x20);
    return iVar2 * param_2 + *(int32_t *)(iVar1 + 0x2c);
}


/* ==== FUN @ 0x00430cf0 — 00430cf0_FUN_00430cf0.c (115 B) ====
 * Force the DIB in: with a handle but no DIB section, read the BITMAP
 * record (0x54 bytes at +0x18) once, fill +0x30..+0x3e from it, then
 * allocate via FUN_0042fc20 into +0x14. (The decompile renders the
 * FUN_00430f58 call argumentless — its param_1 is this object.) */
void FUN_00430cf0(int32_t param_1)
{
    int32_t iVar1;
    uint32_t uVar2;

    iVar1 = *(int32_t *)(param_1 + 0x28);
    if ((*(int32_t *)(iVar1 + 8) != 0) && (*(int32_t *)(iVar1 + 0x14) == 0)) {
        FUN_00430f58(param_1);
        if (*(int32_t *)(iVar1 + 0x30) == 0) {
            GetObjectA((void *)(uintptr_t)*(uint32_t *)(iVar1 + 8), 0x54,
                       (void *)(iVar1 + 0x18));
            *(uint32_t *)(iVar1 + 0x30) = 0x28;
            *(uint32_t *)(iVar1 + 0x34) = *(uint32_t *)(iVar1 + 0x1c);
            *(uint32_t *)(iVar1 + 0x38) = *(uint32_t *)(iVar1 + 0x20);
            *(uint16_t *)(iVar1 + 0x3c) = 1;
            *(uint16_t *)(iVar1 + 0x3e) = (uint16_t)(*(uint16_t *)(iVar1 + 0x28)
                                                   * *(uint16_t *)(iVar1 + 0x2a));
        }
        uVar2 = FUN_0042fc20(*(uint32_t *)(iVar1 + 8), *(uint32_t *)(iVar1 + 0x10),
                             *(uint32_t *)(iVar1 + 0x10), 0, (uint32_t *)(iVar1 + 0x18));
        *(uint32_t *)(iVar1 + 0x14) = uVar2;
    }
    return;
}


/* ==== FUN @ 0x00430d64 — 00430d64_FUN_00430d64.c (15 B) ==== */
void FUN_00430d64(int32_t param_1)
{
    if (*(int32_t *)(param_1 + 0x2c) != 0) {
        FUN_0042f8c0((void *)(uintptr_t)*(int32_t *)(param_1 + 0x2c));
    }
    return;
}


/* ==== FUN @ 0x00430d74 — 00430d74_FUN_00430d74.c (153 B) ====
 * Materialize the record: with no handle, no DIB and a stored stream
 * at +0x6c, run the record's vtable slot 0x54 under a save/restore of
 * its +0x10/+0x14 fields inside an FS frame; otherwise alias the DIB
 * into the handle slot. */
void FUN_00430d74(int32_t *param_1)
{
    int32_t iVar1;
    void **in_FS_OFFSET;
    uint32_t uStack_20;
    code *pcStack_1c;
    uint8_t *puStack_18;
    int32_t local_14;
    int32_t local_10;
    int32_t *local_8;
    int32_t fs_parent = 0;
    in_FS_OFFSET = (void **)&fs_parent;

    iVar1 = param_1[10];
    if (((*(int32_t *)(iVar1 + 8) == 0) && (*(int32_t *)(iVar1 + 0x14) == 0)) &&
        (*(int32_t *)(iVar1 + 0x6c) != 0)) {
        puStack_18 = (uint8_t *)0x0;
        pcStack_1c = (code *)0x0;
        uStack_20 = 0x430da1;
        local_8 = param_1;
        FUN_0041dd60((void *)(uintptr_t)*(uint32_t *)(iVar1 + 0x6c));
        local_14 = local_8[4];
        local_10 = local_8[5];
        pcStack_1c = thunk_FUN_004051c4;
        uStack_20 = (uint32_t)(uintptr_t)*in_FS_OFFSET;
        *in_FS_OFFSET = &uStack_20;
        local_8[4] = 0;
        local_8[5] = 0;
        puStack_18 = (uint8_t *)&local_10;     /* decompile: &stack0xfffffffc */
        (*(void (**)(int32_t *, uint32_t))(*(void **)local_8 + 0x54))
            (local_8, *(uint32_t *)(local_8[10] + 0x6c));
        *in_FS_OFFSET = (void *)(uintptr_t)uStack_20;
        local_8[4] = local_14;
        local_8[5] = local_10;
        return;
    }
    iVar1 = param_1[10];
    if (*(int32_t *)(iVar1 + 8) == 0) {
        *(uint32_t *)(iVar1 + 8) = *(uint32_t *)(iVar1 + 0x14);
    }
    return;
}


/* ==== FUN @ 0x00430f58 — 00430f58_FUN_00430f58.c (184 B) ====
 * Ensure a palette at +0x10: already flagged/selected/no-DIB bail;
 * SelectPalette-shape FUN_0042c7e4 with 2^bpp first; on failure probe
 * the screen DC and build a halftone palette when the bitmap exceeds
 * the desktop, recording the decision at +0x71 and the fatal flag at
 * param_1+0x30. */
void FUN_00430f58(int32_t param_1)
{
    int32_t iVar1;
    int32_t iVar2;
    void *hdc;
    int32_t iVar3;
    void *pHVar4;
    char cVar5;

    iVar1 = *(int32_t *)(param_1 + 0x28);
    if (*(char *)(param_1 + 0x30) != '\0') {
        return;
    }
    if (*(int32_t *)(iVar1 + 0x10) != 0) {
        return;
    }
    if (*(int32_t *)(iVar1 + 0x14) == 0) {
        return;
    }
    if (*(int32_t *)(iVar1 + 0x14) == *(int32_t *)(iVar1 + 8)) {
        FUN_0042f7dc();
    }
    iVar2 = FUN_0042c7e4((void *)(uintptr_t)*(uint32_t *)(iVar1 + 0x14), 0,
                         1 << (*(uint8_t *)(uintptr_t)*(uint16_t *)(iVar1 + 0x3e) & 0x1f));
    *(int32_t *)(iVar1 + 0x10) = iVar2;
    if (iVar2 != 0) {
        return;
    }
    GetDC((void *)0x0);
    hdc = (void *)FUN_0042c0ec();
    if (*(char *)(iVar1 + 0x71) == '\0') {
        iVar2 = GetDeviceCaps(hdc, 0xc);
        iVar3 = GetDeviceCaps(hdc, 0xe);
        if ((int32_t)((uint32_t)*(uint16_t *)(iVar1 + 0x2a)
                    * (uint32_t)*(uint16_t *)(iVar1 + 0x28)) <= iVar2 * iVar3) {
            cVar5 = '\0';
            goto LAB_00430fe9;
        }
    }
    cVar5 = '\x01';
LAB_00430fe9:
    *(char *)(iVar1 + 0x71) = cVar5;
    if (cVar5 != '\0') {
        pHVar4 = CreateHalftonePalette(hdc);
        *(void **)(iVar1 + 0x10) = pHVar4;
    }
    ReleaseDC((void *)0x0, hdc);
    if (*(int32_t *)(iVar1 + 0x10) == 0) {
        *(uint8_t *)(param_1 + 0x30) = 1;
    }
    return;
}


/* ==== FUN @ 0x00431178 — 00431178_FUN_00431178.c (136 B) ====
 * Construct the manager object (vmt PTR_orphan_00429610_004295c4),
 * copy the 21-word record from param_6, set handle +8 / palette +0x10
 * / the +0x70 flag, alias handle into +0x14 when +0x2c, build the
 * TMemoryStream (FUN_00404be0) into +0x6c, then hand (param_1, the
 * new object) to FUN_00431217. (The decompile renders that call's
 * arguments as saved-register junk — the pair is the only assignment
 * it performs.) [INFERENCE on the reconstructed argument pair.] */
void FUN_00431178(uint32_t param_1, uint32_t param_2, uint32_t param_3, uint32_t param_4,
                  uint8_t param_5, uint32_t *param_6)
{
    int32_t iVar1;
    uint32_t uVar2;
    int32_t iVar3;
    uint32_t *puVar4;
    void **in_FS_OFFSET;
    uint8_t bVar5;
    uint32_t uStack_24;
    code *pcStack_20;
    uint8_t *puStack_1c;
    int32_t fs_parent = 0;
    in_FS_OFFSET = (void **)&fs_parent;

    bVar5 = 0;
    puStack_1c = (uint8_t *)0x431194;
    iVar1 = (int32_t)(uintptr_t)FUN_00404a00(PTR_orphan_00429610_004295c4, 1);
    pcStack_20 = thunk_FUN_00404f10;
    uStack_24 = (uint32_t)(uintptr_t)*in_FS_OFFSET;
    *in_FS_OFFSET = &uStack_24;
    *(uint32_t *)(iVar1 + 8) = param_2;
    *(uint32_t *)(iVar1 + 0x10) = param_3;
    puVar4 = (uint32_t *)(iVar1 + 0x18);
    for (iVar3 = 0x15; iVar3 != 0; iVar3 = iVar3 + -1) {
        *puVar4 = *param_6;
        param_6 = param_6 + (uint32_t)bVar5 * -2 + 1;
        puVar4 = puVar4 + (uint32_t)bVar5 * -2 + 1;
    }
    *(uint8_t *)(iVar1 + 0x70) = param_5;
    if (*(int32_t *)(iVar1 + 0x2c) != 0) {
        *(uint32_t *)(iVar1 + 0x14) = *(uint32_t *)(iVar1 + 8);
    }
    puStack_1c = (uint8_t *)&iVar1;            /* decompile: &stack0xfffffffc */
    uVar2 = FUN_00404be0(param_4, PTR_vmt_TMemoryStream_00419580);
    *(uint32_t *)(iVar1 + 0x6c) = uVar2;
    *in_FS_OFFSET = (void *)(uintptr_t)uStack_24;
    FUN_00431217(param_1, (uint32_t)(uintptr_t)iVar1);
    return;
}


/* ==== FUN @ 0x00431217 — 00431217_FUN_00431217.c (73 B) ====
 * Swap the manager in (obj +0x28 <- param_2) under DAT_00593374's
 * critical section, releasing the old manager (FUN_0042fa50) and
 * retaining the new one (FUN_0042fa4c). Ghidra lost the ABI (the
 * decompile shows unaff_EBP-4/-8): modelled as (obj, manager). */
void FUN_00431217(int32_t param_1, uint32_t param_2)
{
    void **in_FS_OFFSET;
    uint32_t uStackY_c;
    int32_t fs_parent = 0;
    in_FS_OFFSET = (void **)&fs_parent;

    EnterCriticalSection(DAT_00593374);
    uStackY_c = (uint32_t)(uintptr_t)*in_FS_OFFSET;
    *in_FS_OFFSET = &uStackY_c;
    FUN_0042fa50((void *)(uintptr_t)*(uint32_t *)(param_1 + 0x28));
    *(uint32_t *)(param_1 + 0x28) = param_2;
    FUN_0042fa4c((void *)(uintptr_t)param_2);
    *in_FS_OFFSET = (void *)(uintptr_t)uStackY_c;
    uStackY_c = 0x43125f;
    LeaveCriticalSection(DAT_00593374);
    return;
}


/* ==== FUN @ 0x0043236c — 0043236c_FUN_0043236c.c (18 B) ====
 * Ensure the icon record is loaded (FUN_004323a8) and return its
 * handle. */
uint32_t FUN_0043236c(int32_t param_1)
{
    FUN_004323a8(param_1);
    return *(uint32_t *)(*(int32_t *)(param_1 + 0x28) + 8);
}


/* ==== FUN @ 0x004323a8 — 004323a8_FUN_004323a8.c (120 B) ====
 * Load the icon: seek the stored stream to 0 (FUN_0041dd60), read the
 * 6-byte header via FUN_0041df6c, and on kind 1 load through
 * FUN_0042cb38 into +0x10/+0x2c (handle 6), else the error path
 * FUN_0042bfd8. uStack_18 carries the decompile's spilled result
 * selector (the return-address junk 0x4323d7 when untouched). */
void FUN_004323a8(int32_t param_1)
{
    int32_t iVar1;
    uint32_t uStack_18;
    uint8_t auStack_14[2];
    uint16_t local_12;
    uint16_t local_10;
    uint8_t local_c[4];

    iVar1 = *(int32_t *)(param_1 + 0x28);
    if ((*(int32_t *)(iVar1 + 8) == 0) && (*(int32_t *)(iVar1 + 0xc) != 0)) {
        FUN_0041dd60();
        uStack_18 = 0x4323d7;
        FUN_0041df6c((void *)(uintptr_t)*(uint32_t *)(iVar1 + 0xc), auStack_14, 6);
        if (local_12 != 0) {
            if (local_12 == 1) {
                uStack_18 = 6;
                FUN_0042cb38((void *)(uintptr_t)*(uint32_t *)(iVar1 + 0xc),
                             local_c, local_10, (uint32_t *)(iVar1 + 0x10),
                             (uint32_t *)(param_1 + 0x2c));
            }
            else {
                uStack_18 = 0x432413;
                FUN_0042bfd8();
            }
        }
        *(uint32_t *)(iVar1 + 8) = uStack_18;
    }
    return;
}


/* ==== FUN @ 0x0043258c — 0043258c_FUN_0043258c.c (64 B) ====
 * TIconImage constructor: build at PTR_vmt_TIconImage_00429710, set
 * handle +8 = param_2 and stream +0xc = param_3, then install it into
 * param_1's +0x28 via FUN_004325e3. (The decompile renders the tail
 * call's arguments as saved-register junk; the pair (param_1, new
 * object) is the only assignment it performs.)
 * [INFERENCE on the reconstructed argument pair.] */
void FUN_0043258c(uint32_t param_1, uint32_t param_2, uint32_t param_3)
{
    int32_t iVar1;
    void **in_FS_OFFSET;
    uint32_t uStack_20;
    code *pcStack_1c;
    uint8_t *puStack_18;
    int32_t fs_parent = 0;
    in_FS_OFFSET = (void **)&fs_parent;

    puStack_18 = (uint8_t *)0x4325a5;
    iVar1 = (int32_t)(uintptr_t)FUN_00404a00(PTR_vmt_TIconImage_00429710, 1);
    pcStack_1c = thunk_FUN_00404f10;
    uStack_20 = (uint32_t)(uintptr_t)*in_FS_OFFSET;
    *in_FS_OFFSET = &uStack_20;
    *(uint32_t *)(iVar1 + 8) = param_2;
    *(uint32_t *)(iVar1 + 0xc) = param_3;
    *in_FS_OFFSET = (void *)(uintptr_t)uStack_20;
    puStack_18 = (uint8_t *)&iVar1;            /* decompile: &stack0xfffffffc */
    FUN_004325e3(param_1, (uint32_t)(uintptr_t)iVar1);
    return;
}


/* ==== FUN @ 0x004325e3 — 004325e3_FUN_004325e3.c (28 B) ====
 * Install the icon: release the new reference slot (FUN_0042fa4c),
 * release the old +0x28 (FUN_0042fa50), store. Ghidra lost the ABI
 * (unaff_EBX = obj, unaff_EBP-4 = icon): modelled as (obj, icon). */
void FUN_004325e3(int32_t param_1, uint32_t param_2)
{
    FUN_0042fa4c((void *)(uintptr_t)param_2);
    FUN_0042fa50((void *)(uintptr_t)*(uint32_t *)(param_1 + 0x28));
    *(uint32_t *)(param_1 + 0x28) = param_2;
    return;
}


/* ==== FUN @ 0x00432600 — 00432600_FUN_00432600.c (23 B) ====
 * Set the icon (no stream) and run the owner's vtable slot 0x10
 * refresh (the decompile's duplicated argument is its spill junk). */
void FUN_00432600(int32_t *param_1, uint32_t param_2)
{
    FUN_0043258c((uint32_t)(uintptr_t)param_1, param_2, 0);
    (*(void (**)(int32_t *, int32_t *))(*(void **)param_1 + 0x10))(param_1, param_1);
    return;
}


/* ==== FUN @ 0x004326f4 — 004326f4_FUN_004326f4.c (68 B) ====
 * Probe the screen DC's charset through DAT_0059336c's font; default
 * 1 when anything along the way fails. */
uint8_t FUN_004326f4(void)
{
    void *hdc;
    void *pvVar1;
    int32_t BVar2;
    uint8_t BVar3;
    tagTEXTMETRICA_T tStack_40;

    BVar3 = '\x01';
    hdc = GetDC((void *)0x0);
    if (hdc != (void *)0x0) {
        pvVar1 = SelectObject(hdc, DAT_0059336c);
        if (pvVar1 != (void *)0x0) {
            BVar2 = GetTextMetricsA(hdc, &tStack_40);
            if (BVar2 != 0) {
                BVar3 = tStack_40.tmCharSet;
            }
        }
        ReleaseDC((void *)0x0, hdc);
    }
    return BVar3;
}


/* ==== FUN @ 0x00431bec — 00431bec_FUN_00431bec.c (332 B) ====
 * Set the pixel format: classify the current one (FUN_00430bb4), bail
 * on match; 0 frees (vtable slot 0x70), 8 errors (FUN_0042bfb4);
 * otherwise rebuild the 0x54-byte BITMAP record from the surface's
 * +0x18 fields, pick the palette per format (2: the stock palette,
 * 3: a fresh screen halftone palette deleted after use, 5: the 565
 * masks), allocate through vtable slot 0x68 + FUN_00430694, and flag
 * +0x22 by palette presence. */
void FUN_00431bec(int32_t *param_1, uint8_t param_2)
{
    int32_t iVar1;
    uint8_t bVar2;
    void *hdc;
    uint32_t uVar3;
    int32_t iVar4;
    uint32_t *puVar5;
    uint32_t *puVar6;
    void **in_FS_OFFSET;
    uint8_t bVar7;
    uint32_t uStack_7c;
    uint32_t local_61;
    uint32_t local_5d;
    uint32_t local_59;
    uint32_t local_4d;
    uint32_t local_49;
    uint32_t local_45;
    uint32_t local_41;
    uint16_t local_3d;
    uint16_t local_3b;
    uint32_t local_39;
    uint32_t local_21;
    uint32_t local_1d;
    uint32_t local_19;
    char local_d;
    void *local_c;
    int32_t *local_8;
    int32_t fs_parent = 0;
    in_FS_OFFSET = (void **)&fs_parent;

    bVar7 = 0;
    local_8 = param_1;
    bVar2 = (uint8_t)FUN_00430bb4((int32_t)param_1);
    if (param_2 == bVar2) {
        return;
    }
    if (param_2 == 0) {
        (*(void (**)(int32_t *, int32_t))(*(void **)local_8 + 0x70))(local_8, 1);
        FUN_00431d4a();
        return;
    }
    if (param_2 == 8) {
        FUN_0042bfb4(PTR_PTR_0058f620);
        FUN_00431d4a();
        return;
    }
    FUN_00403b50(&local_61, 0x54, 0);
    iVar1 = local_8[10];
    puVar5 = (uint32_t *)(iVar1 + 0x18);
    puVar6 = &local_61;
    for (iVar4 = 6; iVar4 != 0; iVar4 = iVar4 + -1) {
        *puVar6 = *puVar5;
        puVar5 = puVar5 + (uint32_t)bVar7 * -2 + 1;
        puVar6 = puVar6 + (uint32_t)bVar7 * -2 + 1;
    }
    local_d = '\0';
    local_4d = 0;
    local_49 = 0x28;
    local_45 = local_5d;
    local_41 = local_59;
    local_3d = 1;
    local_3b = (uint16_t)(uint8_t)DAT_00589ee7[param_2];
    local_c = *(void **)(iVar1 + 0x10);
    if (param_2 == 2) {
        local_c = (void *)(uintptr_t)DAT_00593358;
    }
    else if (param_2 == 3) {
        GetDC((void *)0x0);
        hdc = (void *)FUN_0042c0ec();
        local_c = CreateHalftonePalette(hdc);
        local_d = '\x01';
        uStack_7c = 0x431cc9;
        ReleaseDC((void *)0x0, hdc);
    }
    else if (param_2 == 5) {
        local_39 = 3;
        local_21 = 0xf800;
        local_1d = 0x7e0;
        local_19 = 0x1f;
    }
    uStack_7c = (uint32_t)(uintptr_t)*in_FS_OFFSET;
    *in_FS_OFFSET = &uStack_7c;
    puVar5 = &local_61;
    uVar3 = (*(uint32_t (**)(int32_t *))(*(void **)local_8 + 0x68))(local_8);
    FUN_00430694((int32_t)local_8, uVar3, (uint32_t)(uintptr_t)local_c, puVar5);
    *(bool *)((int32_t)local_8 + 0x22) = local_c != (void *)0x0;
    *in_FS_OFFSET = (void *)(uintptr_t)uStack_7c;
    if (local_d != '\0') {
        uStack_7c = 0x431d37;
        DeleteObject(local_c);
    }
    return;
}


/* ==== FUN @ 0x00431d4a — 00431d4a_FUN_00431d4a.c (7 B) ==== */
void FUN_00431d4a(void)
{
    return;
}
