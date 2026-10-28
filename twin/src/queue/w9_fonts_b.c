/* w9_fonts_b.c — wave 9's fonts batch B (twin model): the TFont/
 * canvas helper block — DC pen/position moves, the TBitmap lock/
 * unlock critical-section pair, the error-raise stubs, the charset
 * hash and the tiny field/vtable accessors.
 *
 * Twenty functions transcribed from decompile/out/decompiled/,
 * each cited to its address. Substitutions (the w9_data_inventory
 * conventions):
 *   undefined4 -> uint32_t/int32_t/void* (per use),
 *   undefined1 -> uint8_t, uint -> uint32_t, byte -> uint8_t,
 *   code -> the `code` typedef,
 *   HDC/HANDLE/LPPOINT/LPCRITICAL_SECTION -> the Win32 shapes below.
 * Control flow is the decompile's, exactly.
 */

#include <stdbool.h>
#include <stdint.h>
#include <stddef.h>

/* Ghidra's `code`: any callable (its thunks/handlers). */
typedef void (*code)();

/* --- Win32 shapes the decompile names ------------------------------ */
typedef void *HDC;                      /* w3_engine_a convention      */
typedef void *HANDLE;
typedef struct { int32_t x, y; } POINT_T, *LPPOINT_T;
typedef void *LPCRITICAL_SECTION_T;     /* w9_data_inventory: void*-ish */

/* --- globals (addresses per decompile) ----------------------------- */
extern uint8_t DAT_0042b858;            /* 0x0042b858: pen/brush flag (b830) */
extern uint8_t DAT_0042bc28;            /* 0x0042bc28: pen/brush flag (bc04) */
extern uint8_t DAT_0042bd08;            /* 0x0042bd08: pen/brush flag (bce8) */
extern void   *DAT_0059338c;            /* 0x0059338c: bitmap-manager CS */
extern void   *PTR_PTR_0058f644;        /* 0x0058f644: error message (bfd8) */
extern void   *PTR_PTR_0058f62c;        /* 0x0058f62c: error message (bfcc) */
extern void   *PTR_vmt_EInvalidGraphic_00428794;         /* 0x00428794 */
extern void   *PTR_vmt_EInvalidGraphicOperation_004287f0; /* 0x004287f0 */

/* --- out-of-batch callees (unprototyped externs, cited) ------------ */
extern void  FUN_0042bdc4(int32_t *param_1, uint8_t param_2); /* 0x0042bdc4 canvas select */
extern void  FUN_0042a3f0(HANDLE param_1, uint32_t *param_2); /* 0x0042a3f0 font copy out */
extern void  FUN_0042a634(uint32_t param_1, uint32_t param_2); /* 0x0042a634 font assign */
extern int32_t FUN_0040ef9c(int32_t param_1, char param_2, uint32_t param_3); /* 0x0040ef9c raise */
extern void  FUN_004052a4(int32_t param_1);                    /* 0x004052a4 check */

/* --- Win32 imports (the decompile's call shapes) ------------------- */
extern void MoveToEx(HDC dc, int32_t x, int32_t y, LPPOINT_T pt);
extern int32_t GetCurrentPositionEx(HDC dc, LPPOINT_T pt);
extern uint32_t GetSysColor(int32_t index);
extern void EnterCriticalSection(LPCRITICAL_SECTION_T cs);
extern void LeaveCriticalSection(LPCRITICAL_SECTION_T cs);


/* ==== FUN @ 0x0042b830 — 0042b830_FUN_0042b830.c (40 B) ====
 * Canvas move-to: reselect the canvas pen, then MoveToEx on its DC. */
void FUN_0042b830(int32_t param_1, int32_t param_2, int32_t param_3)
{
    FUN_0042bdc4((int32_t *)param_1, DAT_0042b858);
    MoveToEx(*(HDC *)(param_1 + 4), param_2, param_3, (LPPOINT_T)0);
}


/* ==== FUN @ 0x0042bbb4 — 0042bbb4_FUN_0042bbb4.c (37 B) ====
 * TBitmap unlock: release the object CS, drop the manager's lock
 * count under the manager CS. */
void FUN_0042bbb4(int32_t param_1)
{
    LeaveCriticalSection((LPCRITICAL_SECTION_T)(param_1 + 0x38));
    EnterCriticalSection((LPCRITICAL_SECTION_T)&DAT_0059338c);
    *(int32_t *)(param_1 + 0x50) = *(int32_t *)(param_1 + 0x50) + -1;
    LeaveCriticalSection((LPCRITICAL_SECTION_T)&DAT_0059338c);
}


/* ==== FUN @ 0x0042b808 — 0042b808_FUN_0042b808.c (37 B) ====
 * TBitmap lock: bump the manager's lock count under the manager CS,
 * then take the object CS. */
void FUN_0042b808(int32_t param_1)
{
    EnterCriticalSection((LPCRITICAL_SECTION_T)&DAT_0059338c);
    *(int32_t *)(param_1 + 0x50) = *(int32_t *)(param_1 + 0x50) + 1;
    LeaveCriticalSection((LPCRITICAL_SECTION_T)&DAT_0059338c);
    EnterCriticalSection((LPCRITICAL_SECTION_T)(param_1 + 0x38));
}


/* ==== FUN @ 0x0042bc04 — 0042bc04_FUN_0042bc04.c (33 B) ====
 * Canvas current-position: reselect the canvas pen, then
 * GetCurrentPositionEx on its DC. */
void FUN_0042bc04(int32_t param_1, LPPOINT_T param_2)
{
    FUN_0042bdc4((int32_t *)param_1, DAT_0042bc28);
    GetCurrentPositionEx(*(HDC *)(param_1 + 4), param_2);
}


/* ==== FUN @ 0x0042a900 — 0042a900_FUN_0042a900.c (33 B) ====
 * Font assign: copy the source handle's logfont out, then assign it
 * into the destination font object. */
void FUN_0042a900(uint32_t param_1, uint32_t param_2)
{
    uint8_t auStack_38[48];

    FUN_0042a3f0((HANDLE)param_2, (uint32_t *)auStack_38);
    FUN_0042a634(param_1, (uint32_t)(uintptr_t)auStack_38);
}


/* ==== FUN @ 0x0042bc2c — 0042bc2c_FUN_0042bc2c.c (29 B) ====
 * Canvas move-to (POINT form): forward x/y from the point record. */
void FUN_0042bc2c(uint32_t param_1, uint32_t *param_2)
{
    FUN_0042b830((int32_t)param_1, (int32_t)param_2[0], (int32_t)param_2[1]);
}


/* ==== FUN @ 0x0042bce8 — 0042bce8_FUN_0042bce8.c (29 B) ====
 * Canvas DC acquire: vtable slot 0x10 (select stock objects), reselect
 * the canvas pen, return the stored DC handle. */
int32_t FUN_0042bce8(int32_t *param_1)
{
    ((code)(*(code **)(*param_1 + 0x10)))();
    FUN_0042bdc4(param_1, DAT_0042bd08);
    return param_1[1];
}


/* ==== FUN @ 0x0042bfb4 — 0042bfb4_FUN_0042bfb4.c (24 B) ====
 * Raise EInvalidGraphic with the given message object. */
void FUN_0042bfb4(uint32_t param_1)
{
    FUN_0040ef9c((int32_t)(uintptr_t)&PTR_vmt_EInvalidGraphic_00428794, 1, param_1);
    FUN_004052a4(0);
}


/* ==== FUN @ 0x0042bf9c — 0042bf9c_FUN_0042bf9c.c (24 B) ====
 * Raise EInvalidGraphicOperation with the given message object. */
void FUN_0042bf9c(uint32_t param_1)
{
    FUN_0040ef9c((int32_t)(uintptr_t)&PTR_vmt_EInvalidGraphicOperation_004287f0, 1, param_1);
    FUN_004052a4(0);
}


/* ==== FUN @ 0x00429930 — 00429930_FUN_00429930.c (17 B) ====
 * The charset hash: a rotate-left-5 accumulator xored with each byte.
 * Ghidra's CONCAT11/byte-slice dance is the 16-bit rotate left by 5,
 * modelled arithmetically (the loop shape is the decompile's). */
uint32_t FUN_00429930(uint8_t *param_1, int32_t param_2)
{
    uint32_t uVar2;
    uint16_t sVar1;

    uVar2 = 0;
    do {
        sVar1 = (uint16_t)(uVar2 << 5);
        uVar2 = (uint32_t)((uint8_t)((uint16_t)sVar1 >> 8) << 8)
              | (uint8_t)((uint8_t)sVar1 | (uint8_t)((uint8_t)(uVar2 >> 8) >> 3) ^ *param_1);
        param_1 = param_1 + 1;
        param_2 = param_2 + -1;
    } while (param_2 != 0);
    return uVar2;
}


/* ==== FUN @ 0x0042a1b8 — 0042a1b8_FUN_0042a1b8.c (16 B) ====
 * Color select: for a negative index (a GetSysColor constant), probe
 * the system color. The decompile discards the result. */
void FUN_0042a1b8(uint32_t param_1)
{
    if ((int32_t)param_1 < 0) {
        GetSysColor((int32_t)(param_1 & 0xff));
    }
}


/* ==== FUN @ 0x0042a1fc — 0042a1fc_FUN_0042a1fc.c (14 B) ====
 * Font-list enter: take the CS at +0x14 when present. */
void FUN_0042a1fc(int32_t param_1)
{
    if (*(LPCRITICAL_SECTION_T *)(param_1 + 0x14) != (LPCRITICAL_SECTION_T)0) {
        EnterCriticalSection(*(LPCRITICAL_SECTION_T *)(param_1 + 0x14));
    }
}


/* ==== FUN @ 0x0042a20c — 0042a20c_FUN_0042a20c.c (14 B) ====
 * Font-list leave: release the CS at +0x14 when present. */
void FUN_0042a20c(int32_t param_1)
{
    if (*(LPCRITICAL_SECTION_T *)(param_1 + 0x14) != (LPCRITICAL_SECTION_T)0) {
        LeaveCriticalSection(*(LPCRITICAL_SECTION_T *)(param_1 + 0x14));
    }
}


/* ==== FUN @ 0x0042bbdc — 0042bbdc_FUN_0042bbdc.c (13 B) ====
 * Vtable slot 8 on the object at +0xc. NOTE: engine_seam.c already
 * defines FUN_0042bbdc (a stub); if linked together, that duplicate
 * must be dropped in favour of this transcription. */
void FUN_0042bbdc(int32_t param_1)
{
    ((code)(*(code **)(**(int32_t **)(param_1 + 0xc) + 8)))();
}


/* ==== FUN @ 0x0042bfd8 — 0042bfd8_FUN_0042bfd8.c (11 B) ====
 * Raise the error whose message pointer sits at 0x0058f644. */
void FUN_0042bfd8(void)
{
    FUN_0042bfb4((uint32_t)(uintptr_t)PTR_PTR_0058f644);
}


/* ==== FUN @ 0x0042bfcc — 0042bfcc_FUN_0042bfcc.c (11 B) ====
 * Raise the error whose message pointer sits at 0x0058f62c. NOTE:
 * engine_seam.c already defines FUN_0042bfcc (a stub); if linked
 * together, that duplicate must be dropped in favour of this. */
void FUN_0042bfcc(void)
{
    FUN_0042bfb4((uint32_t)(uintptr_t)PTR_PTR_0058f62c);
}


/* ==== FUN @ 0x004299a4 — 004299a4_FUN_004299a4.c (10 B) ====
 * Enter the CS at +8. */
void FUN_004299a4(int32_t param_1)
{
    EnterCriticalSection((LPCRITICAL_SECTION_T)(param_1 + 8));
}


/* ==== FUN @ 0x004299b0 — 004299b0_FUN_004299b0.c (10 B) ====
 * Leave the CS at +8. */
void FUN_004299b0(int32_t param_1)
{
    LeaveCriticalSection((LPCRITICAL_SECTION_T)(param_1 + 8));
}


/* ==== FUN @ 0x0042aa3c — 0042aa3c_FUN_0042aa3c.c (8 B) ====
 * Read the charset byte at +0x1c of the object at +0x10. */
uint8_t FUN_0042aa3c(int32_t param_1)
{
    return *(uint8_t *)(*(int32_t *)(param_1 + 0x10) + 0x1c);
}


/* ==== FUN @ 0x0042b188 — 0042b188_FUN_0042b188.c (8 B) ====
 * Read the charset byte at +0x1c of the object at +0x10 (identical
 * body to FUN_0042aa3c; kept separate per the decompile). */
uint8_t FUN_0042b188(int32_t param_1)
{
    return *(uint8_t *)(*(int32_t *)(param_1 + 0x10) + 0x1c);
}
