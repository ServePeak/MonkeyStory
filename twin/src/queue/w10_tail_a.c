/* w10_tail_a.c — wave 10 tail, batch A (twin model).
 *
 * Functions transcribed 1:1 from decompile/out/decompiled/, each cited
 * to its decompiled source address. Conventions follow the earlier
 * waves (w3_engine_a.c, w6_render_leaves.c, w7_collision_c.c):
 *   - Handles/registers arrive as int32_t/uint32_t with explicit casts
 *     at dereference sites.
 *   - FS-relative try frames render as locals plus a pointer-to-local
 *     in_FS_OFFSET.
 *   - Ghidra's float10 renders as long double; `code` is a callable
 *     function-pointer typedef.
 *   - The FUN_0040b818 / FUN_0040b8fa / FUN_0040b942 formatting cluster
 *     is register-coupled (Delphi's Format worker: ESI/EDI/EBX and the
 *     caller's EBP-relative frame live across the helper calls, and the
 *     helpers return by `pop`+`jmp` into FUN_0040b818's exit). The
 *     shared EBP-relative slots and the ESI cursor are file-scope
 *     statics (the w6_render_leaves extraout convention); FUN_0040b818
 *     syncs its cursor locals around each helper call. At the two
 *     FUN_0040b8fa call sites Ghidra's extraout_ECX/extraout_EDX are the
 *     caller's own preserved ECX/EDX (format end / remaining capacity),
 *     so they map to plain locals; FUN_0040b942's produced-length ECX is
 *     the one true extraout and is the extraout_ECX_01 static.
 *   - Register returns Ghidra itself dropped are marked inline; the
 *     dead (error-raising) paths keep a zeroed register value.
 *
 * Callees outside this batch are declared extern with the decompile's
 * signature and a source-address comment. Several of the listed
 * functions were already transcribed by earlier waves and are skipped
 * here (see the bottom of this comment).
 *
 * Already transcribed elsewhere (SKIPPED, not duplicated here):
 *   FUN_004014b8  w7_seam.c (seam stub; w7_collision_c.c externs it)
 *   FUN_00402dcc  w7_collision_c.c (full definition)
 *   FUN_00402e90  w7_seam.c (seam stub)
 *   FUN_00404be0  w9_seam.c (seam stub; w9_data_inventory.c externs it)
 *   FUN_00404d54  w8_seam.c (seam stub; w8_data_formats_a.c externs it)
 *   FUN_00404dac  w8_seam.c (seam stub)
 *   FUN_004052a4  w9_seam.c (seam stub; w9_fonts.c externs it)
 *   FUN_00405e58  w8_seam.c (seam stub; w8_gml_a.c externs it)
 *   FUN_0040704c  globals.c (stub)
 *   FUN_0040706c  w5_exec_model.c (full definition)
 *   FUN_00407c44  w7_seam.c (seam stub; w7_collision_c.c externs it)
 */
#include <stdbool.h>
#include <stdint.h>

#ifndef W10A_P
#define P(w)   ((void *)(uintptr_t)(w))
#define I32(w) (*(int32_t *)P(w))
#define U32(w) (*(uint32_t *)P(w))
#endif

typedef void code(void);

/* Ghidra's CONCAT/ROUND helpers. */
#ifndef CONCAT22
#define CONCAT22(hi, lo) ((uint32_t)(((uint32_t)(uint16_t)(hi) << 16) | \
                                     (uint32_t)(uint16_t)(lo)))
#define CONCAT31(hi, lo) ((uint32_t)(((uint32_t)(hi) << 8) | (uint32_t)(uint8_t)(lo)))
#endif
#define ROUND(x) ((int32_t)((x) + ((x) >= 0 ? 0.5L : -0.5L)))

/* ---- externs (callees outside this batch) -------------------------- */

/* thunk_FUN_00404c60 @ 0x00404c60: the class-compat thunk FUN_00404bbc
 * dispatches through. */
extern bool thunk_FUN_00404c60(int32_t param_1, int32_t param_2);
/* FUN_00404f10 @ 0x00404f10: the exception-frame cleanup thunk. */
extern void thunk_FUN_00404f10(void);
/* FUN_004051c4 @ 0x004051c4: the package-unload cleanup thunk. */
extern void thunk_FUN_004051c4(void);
/* FUN_00405934 @ 0x00405934: Delphi frame/destructor teardown
 * (defined in twin/src/queue/bridge.c as the single-arg seam). */
extern void FUN_00405934(void *frame);
/* FUN_004059f8 @ 0x004059f8: Delphi string allocation (defined in
 * twin/src/queue/string_seam.c). */
extern void *FUN_004059f8(int32_t len);
/* FUN_004030a8 @ 0x004030a8: the block move (defined in
 * twin/src/queue/w2_collision_2.c); this batch calls it with both the
 * 2-argument and 3-argument forms. */
extern void FUN_004030a8();
/* FUN_00402d98 @ 0x00402d98: the allocator entry (defined in
 * twin/src/queue/engine_seam.c). */
extern void *FUN_00402d98();
/* FUN_0040706c @ 0x0040706c: the string sanitizer (defined in
 * twin/src/queue/w5_exec_model.c). */
extern int32_t FUN_0040706c(char *dst, int32_t n);
/* FUN_004052a4 @ 0x004052a4: the error-object releaser (seam stub in
 * twin/src/queue/w9_seam.c). */
extern void FUN_004052a4(void);
/* FUN_0040efd8 @ 0x0040efd8: the exception constructor (wave B owns
 * 0x0040efd8; its real C99 definition lands in w10_tail_b.c). */
extern void FUN_0040efd8(int32_t vmt, uint8_t kind, int32_t p3, int32_t p4,
                         int32_t p5);
/* FUN_0040f8fc @ 0x0040f8fc: the string-width probe (wave B owns
 * 0x0040f8fc; the decompile header shows no params but the callers pass
 * the base and index in registers). */
extern int32_t FUN_0040f8fc(int32_t base, int32_t idx);
/* FUN_00405b5c @ 0x00405b5c: the class-ref helper used as a vmt base. */
extern void FUN_00405b5c(void);
/* FUN_00405bbc @ 0x00405bbc: the class-ref helper used as a vmt base. */
extern void FUN_00405bbc(void);
/* FUN_0040a8be @ 0x0040a8be: the unsigned decimal emitter. */
extern void FUN_0040a8be(uint32_t value);
/* FUN_0040a948 @ 0x0040a948: the signed 64-bit decimal emitter; only
 * the pointer arg is visible at this batch's call site. */
extern void *FUN_0040a948(uint64_t *value);
/* FUN_0040bd44 @ 0x0040bd44: the float emitter. */
extern void *FUN_0040bd44(void *buf, void *value, int32_t digits,
                          int32_t decimals);
/* func_0x0040b7e8 @ 0x0040b7e8: the short-string builder. */
extern void *func_0x0040b7e8(void *out, void *value);
/* orphan_00405408 @ 0x00405408: FUN_004054a8's frame-chain orphan. */
extern void orphan_00405408(void);
/* orphan_0040749c @ 0x0040749c: FUN_00407230's frame-chain orphan,
 * passed where the decompile expects an LPCSTR. */
extern char orphan_0040749c;
/* orphan_0040a114 @ 0x0040a114: FUN_0040a140's frame-chain orphan,
 * stored into a code-pointer slot. */
extern void orphan_0040a114(void);

/* ---- externs (Win32 surface) --------------------------------------- */
typedef uint32_t DWORD;
typedef int32_t  BOOL;
typedef int32_t  LSTATUS;
typedef void    *HANDLE;
typedef void    *HMODULE;
typedef void    *HKEY;
typedef void    *HWND;
typedef void    *LPVOID;
typedef void    *LPOVERLAPPED;
typedef uint32_t SIZE_T;
typedef const char *LPCSTR;
typedef char    *LPSTR;
typedef uint32_t LCID;
typedef uint32_t LCTYPE;
typedef uint32_t *LPDWORD;

extern void    *GetStdHandle(uint32_t which);        /* kernel32 (w7_seam.c) */
extern BOOL    WriteFile(HANDLE h, const void *buf, DWORD n, LPDWORD written,
                         LPOVERLAPPED ov);           /* kernel32 */
extern int32_t MessageBoxA(HWND w, LPCSTR text, LPCSTR caption,
                           uint32_t flags);            /* user32 */
extern int32_t FreeLibrary(HMODULE m);                 /* kernel32 */
extern void    ExitProcess(uint32_t code);             /* kernel32 */
extern uint32_t GetModuleFileNameA(HMODULE m, char *buf, uint32_t n);
extern void    *GetModuleHandleA(const char *name);    /* kernel32 (gdi_seam.c) */
extern int32_t lstrcpynA(char *dst, const char *src, int32_t n); /* kernel32 */
extern int32_t lstrlenA(const char *s);                /* kernel32 */
extern void    *LoadLibraryExA(const char *name, HANDLE file, DWORD flags);
extern LSTATUS RegOpenKeyExA(HKEY key, LPCSTR sub, uint32_t opts,
                             uint32_t sam, HKEY *result);
extern LSTATUS RegQueryValueExA(HKEY key, LPCSTR name, LPDWORD reserved,
                                LPDWORD type, uint8_t *data, LPDWORD size);
extern int32_t RegCloseKey(HKEY key);
extern LCID    GetThreadLocale(void);
extern int32_t GetLocaleInfoA(LCID locale, LCTYPE type, char *out, int32_t n);
extern int32_t TlsSetValue(DWORD index, LPVOID value);
extern void    *LocalAlloc(uint32_t flags, SIZE_T bytes);

/* ---- externs (globals; none are defined in this batch) ------------- */
extern void    *DAT_00590014;    /* 0x00590014: the exit-proc anchor    */
extern void    *DAT_00590018;    /* 0x00590018: the exit-proc anchor 2  */
extern code    *DAT_00590028;    /* 0x00590028: the final hook          */
extern uint32_t DAT_00590030;    /* 0x00590030: saved init param        */
extern uint32_t DAT_00590038;    /* 0x00590038:                         */
extern code    *DAT_00590048;    /* 0x00590048: the pending hook        */
extern uint8_t  DAT_0059004c;    /* 0x0059004c: the console-error flag  */
extern int32_t  DAT_00589000;    /* 0x00589000: the exit code           */
extern int32_t  DAT_00589004;    /* 0x00589004: the runtime error id    */
extern uint8_t  DAT_00589030;    /* 0x00589030: the quiet-error flag    */
extern uint32_t *DAT_00589040;   /* 0x00589040: the package list head   */
extern int32_t  DAT_00589044;    /* 0x00589044: the unload object       */
extern int32_t  DAT_00590220;    /* 0x00590220: the map magic           */
extern int32_t  DAT_00590228;    /* 0x00590228: the map handler flag    */
extern void    *DAT_00590238;    /* 0x00590238: the map hook            */
extern uint32_t  DAT_0059021c;   /* 0x0059021c: the map base (w7_seam.c) */
extern int32_t  DAT_00592810;    /* 0x00592810: the float-mode word     */
extern uint32_t *DAT_005927c8;   /* 0x005927c8: the package copy base   */
extern int32_t  *DAT_005927cc;   /* 0x005927cc: the FS chain anchor     */
extern uint32_t *DAT_005927d0;   /* 0x005927d0: the unit/package table  */
extern int32_t   DAT_005927d4;   /* 0x005927d4: the finalization index  */
extern uint32_t *DAT_005927d8;   /* 0x005927d8: the package record      */
extern code     *DAT_005927ec;   /* 0x005927ec: the halt hook           */
extern int32_t   DAT_005927f0;   /* 0x005927f0: the shutdown state      */
extern uint32_t  DAT_005927f8;   /* 0x005927f8: the module handle copy  */
extern char      DAT_004012b4;   /* 0x004012b4: exit proc 1             */
extern char      DAT_004012c4;   /* 0x004012c4: exit proc 2             */
extern char      DAT_00405788;   /* 0x00405788: the CRLF pair           */
extern char      DAT_005897b8;   /* 0x005897b8: the hex-digit table     */
extern uint8_t   DAT_005897d0;   /* 0x005897d0: the package table base  */
extern uint32_t  DAT_005897d4;   /* 0x005897d4: the _DAT_005897d4 alias */
extern uint32_t  DAT_005897d8;   /* 0x005897d8: the _DAT_005897d8 alias */
extern uint32_t  DAT_005897dc;   /* 0x005897dc: the _DAT_005897dc alias */
extern void     *DAT_00589870;   /* 0x00589870: the monitor list head   */
extern void    **PTR_DAT_0058f3d0; /* 0x0058f3d0: the monitor vmt slot  */
extern void     *PTR_PTR_0058989c[]; /* 0x0058989c: the error-msg table */
extern void     *PTR_vmt_EConvertError_00409a4c; /* 0x00409a4c: EConvertError vmt */
extern uint32_t  _tls_index;     /* the Delphi TLS index                */
extern char s_Runtime_error_at_00000000_00589798[]; /* 0x00589798: the
 * "Runtime error ... at ..." message buffer */
extern char s___Error_0058978e[]; /* 0x0058978e: the "Error" caption    */

/* ---- FUN_0040b818's shared register window ------------------------- */
/* Ghidra's unaff_EBP/unaff_ESI references inside FUN_0040b8fa and
 * FUN_0040b942 point into FUN_0040b818's frame. Modeled as file-scope
 * slots (the w6_render_leaves extraout convention). */
static uint32_t s_ebp04;       /* 0x0040b82d: zeroed scratch           */
static int32_t  s_ebp08;       /* 0x0040b833: the output origin (EDI0) */
static int32_t  s_ebp0c;       /* 0x0040b838: the TVarRec argument index */
static int32_t  s_ebp10;       /* 0x0040b83b: zeroed scratch           */
static int32_t  s_ebp14;       /* 0x0040b83e: the temp-string handle   */
static int32_t  s_ebp_p08;     /* EBP+0x08 = FUN_0040b818's param_4:
                                  the TVarRec argument count           */
static int32_t  s_ebp_p0c;     /* EBP+0x0c = FUN_0040b818's param_5:
                                  the TVarRec argument array base      */
static int32_t  s_ebp18;       /* 0x0040b868: the '%' start marker     */
static uint8_t  s_ebp19;       /* 0x0040b86b: the current format char  */
static int32_t  s_ebp24;       /* 0x0040b8a0: the precision            */
static int32_t  s_ebp28;       /* 0x0040b8a3: the format resume cursor */
static uint8_t  s_ebp69[0x21]; /* EBP-0x69..EBP-0x49: digit scratch    */
/* FR(off): FUN_0040b818's EBP-relative slot for a negative offset. */
#define FR(off) (s_ebp69 + (0x69 + (off)))
static uint8_t *s_esi;         /* the shared format-string cursor (ESI) */
static uint8_t *s_edi;         /* the shared output cursor (EDI)       */
static uint32_t s_edx;         /* the shared remaining capacity (EDX)  */
static uint8_t *reg_esi;       /* the shared format-string cursor      */
static uint8_t *reg_edi;       /* the shared output cursor             */
static uint32_t reg_edx;       /* the shared remaining capacity        */
static uint32_t reg_ebx;       /* the shared parsed-field register     */
static int32_t  extraout_ECX;  /* FUN_0040b790's ECX return            */
static int32_t  extraout_ECX_01; /* FUN_0040b942's ECX return: the
                                    produced length                    */

/* forward declarations for in-batch callees used before their body;
 * the ones with no prototype are called with register arguments the
 * decompile dropped (Delphi register calling convention). */
void FUN_0040554d();
void FUN_004055b5();
void FUN_00407579();
void FUN_004075a0(uint32_t *param_1);
HMODULE FUN_00407230();
void FUN_00402dcc(int32_t *param_1, int32_t param_2); /* 0x00402dcc (w7_collision_c.c) */
int32_t FUN_0040b4d0(); /* in batch; FUN_0040b790 passes a register arg */
uint32_t FUN_0040bb7f();
uint32_t FUN_0040bb6f(uint32_t param_1);
uint32_t FUN_0040b8fa(uint32_t param_1, int32_t param_2, uint8_t *param_3);
uint64_t *FUN_0040b942(uint32_t param_1, int32_t param_2, int32_t param_3);
void FUN_0040bc24(uint32_t *param_1, int32_t param_2, uint32_t param_3,
                  uint32_t param_4);

/* ---- FUN_00404bbc @ 0x00404bbc (00404bbc-00404bdc, 33 B) ----------- */

int32_t FUN_00404bbc(int32_t *param_1, int32_t param_2)

{
  char cVar1;

  if (param_1 != (int32_t *)0x0) {
    cVar1 = thunk_FUN_00404c60(*param_1, param_2);
    if (cVar1 != '\0') {
      return 1;
    }
  }
  return 0;
}

/* ---- FUN_00404bfc @ 0x00404bfc (00404bfc-00404c29, 46 B) ----------- */
/* The vmt-scoped name search: walk the class hierarchy through the
 * vmtParent slot and each vmt's method-name list; the compared word
 * arrives in the caller's SI (Ghidra's unaff_SI). */

void FUN_00404bfc(int32_t param_1)

{
  uint32_t uVar1;
  uint32_t unaff_SI;
  uint16_t *puVar2;
  bool bVar3;

  do {
    puVar2 = *(uint16_t **)(uintptr_t)(param_1 + -0x30);
    if (puVar2 != (uint16_t *)0x0) {
      uVar1 = (uint32_t)*puVar2;
      bVar3 = puVar2 + 1 == (uint16_t *)0x0;
      puVar2 = puVar2 + 1;
      do {
        if (uVar1 == 0) break;
        uVar1 = uVar1 - 1;
        bVar3 = unaff_SI == *puVar2;
        puVar2 = puVar2 + 1;
      } while (!bVar3);
      if (bVar3) {
        return;
      }
    }
    if (*(int32_t **)(uintptr_t)(param_1 + -0x24) == (int32_t *)0x0) {
      return;
    }
    param_1 = **(int32_t **)(uintptr_t)(param_1 + -0x24);
  } while (true);
}

/* ---- FUN_00404d04 @ 0x00404d04 (00404d04-00404d53, 80 B) ---------- */
/* The case-table lookup: walk the class hierarchy's method-name lists
 * and match param_2 case-insensitively (the &0xdf mask). */

int FUN_00404d04(int32_t *param_1, char *param_2)

{
  uint16_t *puVar1;
  int32_t *piVar2;
  int32_t iVar3;
  char cVar4;
  int32_t *piVar5;
  int32_t iVar6;

  iVar3 = 0;
  iVar6 = 0;
  cVar4 = *param_2;
  piVar2 = param_1;
  do {
    puVar1 = *(uint16_t **)(uintptr_t)(*piVar2 + -0x38);
    if (puVar1 != (uint16_t *)0x0) {
      iVar6 = CONCAT22((int16_t)((uint32_t)iVar6 >> 0x10), *puVar1);
      piVar5 = (int32_t *)(puVar1 + 3);
      do {
        iVar3 = CONCAT31((uint32_t)iVar3 >> 8,
                         *(char *)((int32_t)(intptr_t)piVar5 + 6));
        if (*(char *)((int32_t)(intptr_t)piVar5 + 6) == cVar4) {
          while (((*(uint8_t *)(iVar3 + 6 + (int32_t)(intptr_t)piVar5) ^
                   (uint8_t)param_2[iVar3]) & 0xdf) == 0) {
            iVar3 = iVar3 + -1;
            if (iVar3 == 0) {
              return *piVar5 + (int32_t)(intptr_t)param_1;
            }
          }
          cVar4 = *param_2;
          iVar3 = CONCAT31((uint32_t)iVar3 >> 8,
                           *(char *)((int32_t)(intptr_t)piVar5 + 6));
        }
        piVar5 = (int32_t *)(iVar3 + 7 + (int32_t)(intptr_t)piVar5);
        iVar6 = iVar6 + -1;
      } while (iVar6 != 0);
    }
    piVar2 = *(int32_t **)(uintptr_t)(*piVar2 + -0x24);
  } while (piVar2 != (int32_t *)0x0);
  return 0;
}

/* ---- FUN_00404df4 @ 0x00404df4 (00404df4-00404df9, 6 B) ----------- */

void FUN_00404df4(void)

{
  return;
}

/* ---- FUN_004054a8 @ 0x004054a8 (004054a8-004054c4, 29 B) ---------- */
/* The exception-frame push: chain the current FS:0 frame into
 * DAT_005927cc and arm the orphan handler. unaff_EBP is the caller's
 * frame base (Ghidra's register window). */

void FUN_004054a8(void)

{
  int32_t iVar1;
  int32_t unaff_EBP;
  void **in_FS_OFFSET;
  int32_t fs_parent = 0;

  in_FS_OFFSET = (void **)&fs_parent;
  DAT_005927cc = (int32_t *)(uintptr_t)(unaff_EBP + -0xc);
  iVar1 = (int32_t)(intptr_t)*in_FS_OFFSET;
  *in_FS_OFFSET = (void *)DAT_005927cc;
  *DAT_005927cc = iVar1;
  *(code **)(uintptr_t)(unaff_EBP + -8) = orphan_00405408;
  *(int32_t *)(uintptr_t)(unaff_EBP + -4) = unaff_EBP;
  return;
}

/* ---- FUN_004054c8 @ 0x004054c8 (004054c8-004054ef, 40 B) ---------- */
/* The exception-frame pop: unlink DAT_005927cc from the FS:0 chain. */

void FUN_004054c8(void)

{
  int32_t *piVar1;
  void **in_FS_OFFSET;
  int32_t fs_parent = 0;

  in_FS_OFFSET = (void **)&fs_parent;
  if (DAT_005927cc != (int32_t *)0x0) {
    piVar1 = (int32_t *)*in_FS_OFFSET;
    if (DAT_005927cc == piVar1) {
      *in_FS_OFFSET = (void *)*DAT_005927cc;
      return;
    }
    for (; piVar1 != (int32_t *)0xffffffff; piVar1 = (int32_t *)*piVar1) {
      if ((int32_t *)*piVar1 == DAT_005927cc) {
        *piVar1 = *DAT_005927cc;
        return;
      }
    }
  }
  return;
}

/* ---- FUN_004054f0 @ 0x004054f0 (004054f0-00405538, 73 B) ---------- */
/* The unit finalization walker: run the package table's entries from
 * the last index down, then pop the exception frame. */

void FUN_004054f0(void)

{
  int32_t iVar1;
  code *pcVar2;
  int32_t iVar3;
  void **in_FS_OFFSET;
  uint32_t uStack_1c;
  code *pcStack_18;
  uint8_t *puStack_14;
  int32_t fs_parent = 0;

  in_FS_OFFSET = (void **)&fs_parent;
  iVar3 = DAT_005927d4;
  puStack_14 = (uint8_t *)&fs_parent;
  if (DAT_005927d0 != (uint32_t *)0x0) {
    iVar1 = *(int32_t *)(DAT_005927d0 + 4);
    pcStack_18 = thunk_FUN_00404f10;
    uStack_1c = (uint32_t)(intptr_t)*in_FS_OFFSET;
    *in_FS_OFFSET = (void *)&uStack_1c;
    while (0 < iVar3) {
      iVar3 = iVar3 + -1;
      pcVar2 = *(code **)(uintptr_t)(iVar1 + 4 + iVar3 * 8);
      DAT_005927d4 = iVar3;
      if (pcVar2 != (code *)0x0) {
        (*pcVar2)();
      }
    }
    *in_FS_OFFSET = (void *)(uintptr_t)uStack_1c;
    FUN_0040554d(0, uStack_1c, puStack_14);
    return;
  }
  return;
}

/* ---- FUN_0040554d @ 0x0040554d (0040554d-00405551, 5 B) ----------- */
/* The frame-teardown no-op; callers pass the decompile's frame triple
 * in registers, which Ghidra dropped. */

void FUN_0040554d()

{
  return;
}

/* ---- FUN_00405554 @ 0x00405554 (00405554-004055a0, 77 B) ---------- */
/* The unit initialization walker: run the package table's entries from
 * index 0 up, then pop the exception frame. */

void FUN_00405554(void)

{
  int32_t iVar1;
  int32_t iVar2;
  code *pcVar3;
  uint8_t *puVar4;
  int32_t iVar5;
  void **in_FS_OFFSET;
  uint32_t uStack_20;
  code *pcStack_1c;
  uint8_t *puStack_18;
  int32_t fs_parent = 0;

  in_FS_OFFSET = (void **)&fs_parent;
  puStack_18 = (uint8_t *)&fs_parent;
  if (DAT_005927d0 != (uint32_t *)0x0) {
    iVar1 = *DAT_005927d0;
    iVar5 = 0;
    iVar2 = DAT_005927d0[1];
    pcStack_1c = thunk_FUN_00404f10;
    uStack_20 = (uint32_t)(intptr_t)*in_FS_OFFSET;
    *in_FS_OFFSET = (void *)&uStack_20;
    puVar4 = (uint8_t *)&fs_parent;
    if (0 < iVar1) {
      do {
        pcVar3 = *(code **)(uintptr_t)(iVar2 + iVar5 * 8);
        iVar5 = iVar5 + 1;
        DAT_005927d4 = iVar5;
        if (pcVar3 != (code *)0x0) {
          (*pcVar3)();
        }
        puVar4 = puStack_18;
      } while (iVar5 < iVar1);
    }
    puStack_18 = puVar4;
    *in_FS_OFFSET = (void *)(uintptr_t)uStack_20;
    FUN_004055b5(0, uStack_20, puStack_18);
    return;
  }
  return;
}

/* ---- FUN_004055b5 @ 0x004055b5 (004055b5-004055ba, 6 B) ----------- */
/* The frame-teardown no-op twin of FUN_0040554d. */

void FUN_004055b5()

{
  return;
}

/* ---- FUN_004055bc @ 0x004055bc (004055bc-004055fb, 64 B) ---------- */
/* The runtime init: arm the exit-proc anchors, reset the finalization
 * index, record the package table and init state, push the exception
 * frame, run the unit initializations. */

void FUN_004055bc(uint32_t param_1, int32_t param_2)

{
  DAT_00590014 = (void *)&DAT_004012b4;
  DAT_00590018 = (void *)&DAT_004012c4;
  DAT_005927d4 = 0;
  DAT_00590030 = *(uint32_t *)(uintptr_t)(param_2 + 4);
  DAT_005927d0 = (uint32_t *)(uintptr_t)param_1;
  DAT_005927d8 = (uint32_t *)(uintptr_t)param_2;
  FUN_004054a8();
  DAT_00590038 = 0;
  FUN_00405554();
  return;
}

/* ---- FUN_0040566c @ 0x0040566c (0040566c-004056cf, 100 B) --------- */
/* Render "Runtime error  at <addr>": decimal error id at +0x10, hex
 * error address at +0x1c. */

void FUN_0040566c(void)

{
  int32_t iVar1;
  uint32_t uVar2;
  uint32_t uVar3;

  uVar2 = 0x10;
  iVar1 = DAT_00589000;
  do {
    s_Runtime_error_at_00000000_00589798[uVar2 & 0xff] = (char)(iVar1 % 10) + '0';
    iVar1 = iVar1 / 10;
    uVar2 = uVar2 - 1;
  } while (iVar1 != 0);
  uVar3 = 0x1c;
  uVar2 = DAT_00589004;
  do {
    s_Runtime_error_at_00000000_00589798[uVar3 & 0xff] = (&DAT_005897b8)[uVar2 & 0xf];
    uVar2 = uVar2 / 0x10;
    uVar3 = uVar3 - 1;
  } while (uVar2 != 0);
  return;
}

/* ---- FUN_004056d0 @ 0x004056d0 (004056d0-004056fc, 45 B) ---------- */
/* Clear the exit code under the lock and return whether it was already
 * clear. The decompile's LOCK()/UNLOCK() interlocked store renders as a
 * plain store in the single-threaded twin (the w2_collision_2
 * convention). */

bool FUN_004056d0(void)

{
  int32_t iVar1;
  uint32_t *puVar3;
  uint32_t *puVar4;
  int32_t iVar2;

  iVar1 = DAT_00589000;
  /* LOCK prefix: interlocked clear of DAT_00589000 */
  DAT_00589000 = 0;
  /* UNLOCK */
  puVar3 = DAT_005927c8;
  puVar4 = (uint32_t *)&DAT_005927c8;
  for (iVar2 = 0xb; iVar2 != 0; iVar2 = iVar2 + -1) {
    *puVar4 = *puVar3;
    puVar3 = puVar3 + 1;
    puVar4 = puVar4 + 1;
  }
  return iVar1 == 0;
}

/* ---- FUN_00405700 @ 0x00405700 (00405700-0040577e, 127 B) --------- */
/* Report the pending runtime error to the console or a message box. */

void FUN_00405700(uint32_t param_1, uint32_t param_2, DWORD param_3)

{
  void *pvVar1;
  char *lpBuffer;
  uint8_t *lpBuffer_00;
  DWORD DVar2;
  DWORD *lpNumberOfBytesWritten;
  DWORD *lpNumberOfBytesWritten_00;
  LPOVERLAPPED p_Var3;
  DWORD local_4;

  local_4 = param_3;
  if (DAT_0059004c != '\0') {
    if ((DAT_00590220 == -0x284e) && (DAT_00590228 != 0)) {
      ((void (*)(void *))(intptr_t)DAT_00590238)(&DAT_0059021c);
    }
    lpNumberOfBytesWritten = &local_4;
    lpNumberOfBytesWritten_00 = &local_4;
    p_Var3 = (LPOVERLAPPED)0x0;
    DVar2 = 0x1e;
    lpBuffer = s_Runtime_error_at_00000000_00589798;
    pvVar1 = GetStdHandle(0xfffffff5);
    WriteFile(pvVar1, lpBuffer, DVar2, lpNumberOfBytesWritten, p_Var3);
    p_Var3 = (LPOVERLAPPED)0x0;
    DVar2 = 2;
    lpBuffer_00 = (uint8_t *)&DAT_00405788; /* the CRLF pair */
    pvVar1 = GetStdHandle(0xfffffff5);
    WriteFile(pvVar1, lpBuffer_00, DVar2, lpNumberOfBytesWritten_00, p_Var3);
    return;
  }
  if (DAT_00589030 == '\0') {
    MessageBoxA((HWND)0x0, s_Runtime_error_at_00000000_00589798,
                s___Error_0058978e + 2, 0);
  }
  return;
}

/* ---- FUN_0040578c @ 0x0040578c (0040578c-00405862, 215 B) --------- */
/* The runtime halt loop: run pending hooks, report the error, unwind
 * finalizations, free the package library and exit. */

void FUN_0040578c(void)

{
  void *hLibModule;
  code *pcVar1;
  int32_t iVar2;
  uint32_t *puVar3;
  uint32_t *puVar4;
  uint8_t bVar5;

  bVar5 = 0;
  pcVar1 = DAT_00590048;
  if (DAT_005927f0 == 0) {
    while (DAT_00590048 = pcVar1, pcVar1 != (code *)0x0) {
      DAT_00590048 = (code *)0x0;
      (*pcVar1)();
      pcVar1 = DAT_00590048;
    }
  }
  if (DAT_00589004 != 0) {
    FUN_0040566c();
    FUN_00405700(0, 0, 0);
    DAT_00589004 = 0;
  }
  while (true) {
    if ((DAT_005927f0 == 2) && (DAT_00589000 == 0)) {
      DAT_005927d4 = 0;
    }
    FUN_004054f0();
    if (((DAT_005927f0 < 2) || (DAT_00589000 != 0)) &&
        (DAT_005927d8 != (uint32_t *)0x0)) {
      FUN_004075a0(DAT_005927d8);
      hLibModule = (void *)*(uint32_t *)(DAT_005927d8 + 0x10);
      if ((hLibModule != (void *)*(uint32_t *)(DAT_005927d8 + 4)) &&
          (hLibModule != (void *)0x0)) {
        FreeLibrary(hLibModule);
      }
    }
    FUN_004054c8();
    if (DAT_005927f0 == 1) {
      (*DAT_005927ec)();
    }
    if (DAT_005927f0 != 0) {
      FUN_004056d0();
    }
    if (DAT_005927c8 == (uint32_t *)0x0) break;
    puVar3 = DAT_005927c8;
    puVar4 = (uint32_t *)&DAT_005927c8;
    for (iVar2 = 0xb; iVar2 != 0; iVar2 = iVar2 + -1) {
      *puVar4 = *puVar3;
      puVar3 = puVar3 + (uint32_t)bVar5 * -2 + 1;
      puVar4 = puVar4 + (uint32_t)bVar5 * -2 + 1;
    }
  }
  if (DAT_00590028 != (code *)0x0) {
    (*DAT_00590028)();
  }
  ExitProcess(DAT_00589000);
}

/* ---- FUN_00405868 @ 0x00405868 (00405868-00405871, 10 B) ---------- */

void FUN_00405868(uint32_t param_1)

{
  DAT_00589000 = param_1;
  FUN_0040578c();
  /* FUN_0040578c does not return */
}

/* ---- FUN_00405874 @ 0x00405874 (00405874-0040587e, 11 B) --------- */
/* The error raiser; the code arrives as the stack-passed argument
 * (Ghidra's in_stack_00000000). */

void FUN_00405874(int32_t in_stack_00000000)

{
  DAT_00589004 = in_stack_00000000;
  FUN_00405868((uint32_t)DAT_00589004);
  return;
}

/* ---- FUN_00405a24 @ 0x00405a24 (00405a24-00405a51, 46 B) --------- */
/* The string assign with reuse: allocate param_3 bytes, move them in
 * when param_2 is a live string, then tear the old frame down. */

void FUN_00405a24(int32_t *param_1, int32_t param_2, int32_t param_3)

{
  int32_t uVar1;

  uVar1 = (int32_t)(intptr_t)FUN_004059f8(param_3);
  if (param_2 != 0) {
    FUN_004030a8(param_2, uVar1, param_3);
  }
  FUN_00405934(param_1);
  *param_1 = uVar1;
  return;
}

/* ---- FUN_00405bd0 @ 0x00405bd0 (00405bd0-00405bf1, 34 B) --------- */
/* The bounded string copy into a short-string header. */

void FUN_00405bd0(uint8_t *param_1, int32_t param_2, int32_t param_3)

{
  int32_t iVar1;

  if ((param_2 != 0) && (iVar1 = *(int32_t *)(uintptr_t)(param_2 + -4), iVar1 != 0)) {
    if (iVar1 <= param_3) {
      param_3 = iVar1;
    }
    *param_1 = (uint8_t)param_3;
    FUN_004030a8(param_2, (int32_t)(intptr_t)(param_1 + 1));
    return;
  }
  *param_1 = 0;
  return;
}

/* ---- FUN_00406080 @ 0x00406080 (00406080-004060e1, 98 B) --------- */
/* The string assign-with-capacity. The 0x4060bd/0x4060d5/0x4060dc
 * values are Ghidra's register-resolved return-slot markers on the
 * fallthrough path. */

void FUN_00406080(int32_t *param_1, int32_t param_2)

{
  int32_t iVar1;
  int32_t iVar2;
  int32_t iVar3;
  int32_t iStack_10;

  iVar3 = 0;
  if (0 < param_2) {
    iStack_10 = *param_1;
    if ((iStack_10 != 0) && (*(int32_t *)(uintptr_t)(iStack_10 + -8) == 1)) {
      iStack_10 = iStack_10 + -8;
      FUN_00402dcc(&iStack_10, param_2 + 9);
      *param_1 = iStack_10 + 8;
      *(int32_t *)(uintptr_t)(iStack_10 + 4) = param_2;
      *(uint8_t *)(uintptr_t)(param_2 + iStack_10 + 8) = 0;
      return;
    }
    iStack_10 = 0x4060bd;
    iVar3 = (int32_t)(intptr_t)FUN_004059f8(param_2);
    iVar1 = *param_1;
    if (iVar1 != 0) {
      iVar2 = *(int32_t *)(uintptr_t)(iVar1 + -4);
      if (param_2 <= *(int32_t *)(uintptr_t)(iVar1 + -4)) {
        iVar2 = param_2;
      }
      iStack_10 = 0x4060d5;
      FUN_004030a8(iVar1, iVar3, iVar2);
    }
  }
  iStack_10 = 0x4060dc;
  FUN_00405934(param_1);
  *param_1 = iVar3;
  return;
}

/* ---- FUN_00406fcc @ 0x00406fcc (00406fcc-00407012, 71 B) --------- */
/* The module-image resolver: load the exe path once into the package
 * record, falling back to the module handle. FUN_00407230 receives a
 * trailing register argument Ghidra dropped from its signature. */

int32_t FUN_00406fcc(int32_t param_1)

{
  int32_t iVar1;
  char local_110[264];

  if (*(int32_t *)(uintptr_t)(param_1 + 0x10) == 0) {
    GetModuleFileNameA((HMODULE)(intptr_t)*(int32_t *)(uintptr_t)(param_1 + 4),
                       local_110, 0x105);
    iVar1 = (int32_t)(intptr_t)FUN_00407230(local_110, 1);
    *(int32_t *)(uintptr_t)(param_1 + 0x10) = iVar1;
    if (iVar1 == 0) {
      *(int32_t *)(uintptr_t)(param_1 + 0x10) =
          *(int32_t *)(uintptr_t)(param_1 + 4);
    }
  }
  return *(int32_t *)(uintptr_t)(param_1 + 0x10);
}

/* ---- FUN_00407014 @ 0x00407014 (00407014-0040704a, 55 B) --------- */
/* The module-handle lookup: walk the package list and resolve records
 * whose handle slots match. */

int32_t FUN_00407014(int32_t param_1)

{
  uint32_t *puVar1;
  int32_t iVar2;

  puVar1 = DAT_00589040;
  while (true) {
    if (puVar1 == (uint32_t *)0x0) {
      return param_1;
    }
    if (((param_1 == (int32_t)puVar1[1]) || (param_1 == (int32_t)puVar1[2])) ||
        (param_1 == (int32_t)puVar1[3])) break;
    puVar1 = (uint32_t *)*puVar1;
  }
  iVar2 = FUN_00406fcc((int32_t)(intptr_t)puVar1);
  return iVar2;
}

/* ---- FUN_00407230 @ 0x00407230 (00407230-0040745d, 551 B) -------- */
/* The Borland locale-DLL loader: read Software\Borland\Locales for the
 * exe's locale suffix and load the matching resource module. The
 * FS-relative try frame is the decompile's in_FS_OFFSET window.

 * local_11 is char[2] in the decompile while GetLocaleInfoA is called
 * with a 5-byte capacity; kept at the decompile's size. */

HMODULE FUN_00407230(LPCSTR param_1)

{
  LSTATUS LVar1;
  HMODULE pHVar2;
  LCID Locale;
  char *pcVar3;
  LPSTR lpString1;
  void **in_FS_OFFSET;
  uint32_t uVar4;
  LCTYPE LCType;
  int32_t iVar5;
  char local_121[261];
  DWORD local_1c;
  uint8_t local_16[4];
  uint8_t local_12;
  char local_11[2];
  uint8_t local_f;
  HKEY local_c;
  LPCSTR local_8;
  int32_t fs_parent = 0;

  in_FS_OFFSET = (void **)&fs_parent;
  local_8 = param_1;
  GetModuleFileNameA((HMODULE)0x0, local_121, 0x105);
  local_16[0] = '\0';
  LVar1 = RegOpenKeyExA((HKEY)0x80000001, "Software\\Borland\\Locales", 0,
                        0xf0019, &local_c);
  if (LVar1 != 0) {
    LVar1 = RegOpenKeyExA((HKEY)0x80000002, "Software\\Borland\\Locales", 0,
                          0xf0019, &local_c);
    if (LVar1 != 0) {
      LVar1 = RegOpenKeyExA((HKEY)0x80000001, "Software\\Borland\\Delphi\\Locales",
                            0, 0xf0019, &local_c);
      if (LVar1 != 0) {
        lstrcpynA(local_121, local_8, 0x105);
        iVar5 = 5;
        pcVar3 = local_11;
        LCType = 3;
        Locale = GetThreadLocale();
        GetLocaleInfoA(Locale, LCType, pcVar3, iVar5);
        pHVar2 = (HMODULE)0x0;
        if ((local_121[0] != '\0') &&
            ((local_11[0] != '\0' || (local_16[0] != '\0')))) {
          iVar5 = lstrlenA(local_121);
          for (pcVar3 = local_121 + iVar5; (*pcVar3 != '.' && (pcVar3 != local_121));
              pcVar3 = pcVar3 + -1) {
          }
          if (pcVar3 != local_121) {
            lpString1 = pcVar3 + 1;
            if (local_16[0] != '\0') {
              lstrcpynA(lpString1, (LPCSTR)local_16,
                        0x105 - ((int32_t)(intptr_t)lpString1 -
                                 (int32_t)(intptr_t)local_121));
              pHVar2 = LoadLibraryExA(local_121, (HANDLE)0x0, 2);
            }
            if ((pHVar2 == (HMODULE)0x0) && (local_11[0] != '\0')) {
              lstrcpynA(lpString1, local_11,
                        0x105 - ((int32_t)(intptr_t)lpString1 -
                                 (int32_t)(intptr_t)local_121));
              pHVar2 = LoadLibraryExA(local_121, (HANDLE)0x0, 2);
              if (pHVar2 == (HMODULE)0x0) {
                local_f = 0;
                lstrcpynA(lpString1, local_11,
                          0x105 - ((int32_t)(intptr_t)lpString1 -
                                   (int32_t)(intptr_t)local_121));
                pHVar2 = LoadLibraryExA(local_121, (HANDLE)0x0, 2);
              }
            }
          }
        }
        return pHVar2;
      }
    }
  }
  uVar4 = (uint32_t)(intptr_t)*in_FS_OFFSET;
  *in_FS_OFFSET = (void *)&fs_parent;
  local_1c = 5;
  FUN_0040706c(local_121, 0x105);
  LVar1 = RegQueryValueExA(local_c, local_121, (LPDWORD)0x0, (LPDWORD)0x0,
                           local_16, &local_1c);
  if (LVar1 != 0) {
    LVar1 = RegQueryValueExA(local_c, (LPCSTR)&orphan_0040749c, (LPDWORD)0x0,
                             (LPDWORD)0x0, local_16, &local_1c);
    if (LVar1 != 0) {
      local_16[0] = '\0';
    }
  }
  local_12 = 0;
  *in_FS_OFFSET = (void *)(uintptr_t)uVar4;
  pHVar2 = (HMODULE)(intptr_t)RegCloseKey(local_c);
  return pHVar2;
}

/* ---- FUN_00407534 @ 0x00407534 (00407534-0040756e, 59 B) --------- */
/* The package free: dispatch the object's vmt destructor under the
 * exception frame. */

void FUN_00407534(uint32_t param_1)

{
  int32_t iVar1;
  void **in_FS_OFFSET;
  uint32_t uStack_24;
  code *pcStack_20;
  uint8_t *puStack_1c;
  int32_t fs_parent = 0;

  in_FS_OFFSET = (void **)&fs_parent;
  iVar1 = DAT_00589044;
  puStack_1c = (uint8_t *)&fs_parent;
  if (DAT_00589044 != 0) {
    pcStack_20 = thunk_FUN_00404f10;
    uStack_24 = (uint32_t)(intptr_t)*in_FS_OFFSET;
    *in_FS_OFFSET = (void *)&uStack_24;
    ((void (*)(uint32_t))(intptr_t)*(code **)(uintptr_t)(iVar1 + 4))(param_1);
    *in_FS_OFFSET = (void *)(uintptr_t)uStack_24;
    FUN_00407579(0, uStack_24, puStack_1c);
    return;
  }
  return;
}

/* ---- FUN_00407579 @ 0x00407579 (00407579-0040758d, 21 B) --------- */
/* The exception-frame release chain: pop each frame's handler pair and
 * dispatch its destructor; recurses into itself for the next frame. */

void FUN_00407579()

{
  int32_t unaff_EBP;
  void **in_FS_OFFSET;
  uint32_t uStack_c;
  code *pcStack_8;
  int32_t fs_parent = 0;

  in_FS_OFFSET = (void **)&fs_parent;
  *(uint32_t *)(uintptr_t)(unaff_EBP + -8) =
      *(uint32_t *)(uintptr_t)*(uint32_t **)(uintptr_t)(unaff_EBP + -8);
  if (*(int32_t *)(uintptr_t)(unaff_EBP + -8) == 0) {
    return;
  }
  pcStack_8 = thunk_FUN_00404f10;
  uStack_c = (uint32_t)(intptr_t)*in_FS_OFFSET;
  *in_FS_OFFSET = (void *)&uStack_c;
  ((void (*)(uint32_t))(intptr_t)*(code **)(uintptr_t)
      (*(int32_t *)(uintptr_t)(unaff_EBP + -8) + 4))
      (*(uint32_t *)(uintptr_t)(unaff_EBP + -4));
  *in_FS_OFFSET = (void *)(uintptr_t)uStack_c;
  FUN_00407579(0, uStack_c, unaff_EBP);
  return;
}

/* ---- FUN_00407590 @ 0x00407590 (00407590-0040759d, 14 B) --------- */
/* Push the record onto the package list. */

void FUN_00407590(uint32_t *param_1)

{
  *param_1 = (uint32_t)(intptr_t)DAT_00589040;
  DAT_00589040 = (uint32_t *)param_1;
  return;
}

/* ---- FUN_004075a0 @ 0x004075a0 (004075a0-00407603, 100 B) -------- */
/* The package unload: free the record's object under the exception
 * frame, then unlink it from the package list. */

void FUN_004075a0(uint32_t *param_1)

{
  uint32_t *puVar1;
  void **in_FS_OFFSET;
  uint32_t uStack_14;
  code *pcStack_10;
  uint8_t *puStack_c;
  uint32_t *local_8;
  int32_t fs_parent = 0;

  in_FS_OFFSET = (void **)&fs_parent;
  puStack_c = (uint8_t *)&fs_parent;
  pcStack_10 = thunk_FUN_004051c4;
  uStack_14 = (uint32_t)(intptr_t)*in_FS_OFFSET;
  *in_FS_OFFSET = (void *)&uStack_14;
  local_8 = param_1;
  FUN_00407534(param_1[1]);
  *in_FS_OFFSET = (void *)(uintptr_t)uStack_14;
  puVar1 = DAT_00589040;
  if (local_8 == DAT_00589040) {
    DAT_00589040 = (uint32_t *)*local_8;
  }
  else {
    for (; puVar1 != (uint32_t *)0x0; puVar1 = (uint32_t *)*puVar1) {
      if ((uint32_t *)*puVar1 == local_8) {
        *puVar1 = *local_8;
        return;
      }
    }
  }
  return;
}

/* ---- FUN_00407bec @ 0x00407bec (00407bec-00407bf4, 9 B) ---------- */
/* The TLS scratch allocator (LPTR|LMEM_ZEROINIT); the decompile drops
 * the returned handle. */

LPVOID FUN_00407bec(SIZE_T param_1)

{
  return LocalAlloc(0x40, param_1);
}

/* ---- FUN_00407bf8 @ 0x00407bf8 (00407bf8-00407bfd, 6 B) ---------- */

int32_t FUN_00407bf8(void)

{
  return 0x40;
}

/* ---- FUN_00407c00 @ 0x00407c00 (00407c00-00407c43, 68 B) --------- */
/* Allocate and install this thread's TLS scratch slot. */

void FUN_00407c00(void)

{
  int32_t iVar1;
  LPVOID lpTlsValue;

  iVar1 = FUN_00407bf8();
  if (iVar1 != 0) {
    if (_tls_index == 0xffffffff) {
      FUN_00405874(0xe2);
    }
    lpTlsValue = (LPVOID)FUN_00407bec((SIZE_T)iVar1);
    if (lpTlsValue == (LPVOID)0x0) {
      FUN_00405874(0xe2);
    }
    else {
      TlsSetValue(_tls_index, lpTlsValue);
    }
  }
  return;
}

/* ---- FUN_00407c84 @ 0x00407c84 (00407c84-00407c8e, 11 B) --------- */

void FUN_00407c84(void)

{
  FUN_00407590(&DAT_005897d0);
  return;
}

/* ---- FUN_00407c90 @ 0x00407c90 (00407c90-00407cd0, 65 B) --------- */
/* The package-table bootstrap: reset the TLS index, record this
 * module's handle, register the table and start the runtime. */

void FUN_00407c90(uint32_t param_1)

{
  _tls_index = 0;
  DAT_005897d4 = (uint32_t)(intptr_t)GetModuleHandleA((LPCSTR)0x0);
  DAT_005897d8 = 0;
  DAT_005897dc = 0;
  DAT_005927f8 = DAT_005897d4;
  FUN_00407c84();
  FUN_004055bc(param_1, (int32_t)(intptr_t)&DAT_005897d0);
  return;
}

/* ---- FUN_00407cf0 @ 0x00407cf0 (00407cf0-00407cf5, 6 B) ---------- */

void FUN_00407cf0(uint32_t param_1, uint32_t param_2, uint32_t *param_3)

{
  *param_3 = param_1;
  param_3[1] = param_2;
  return;
}

/* ---- FUN_0040a0f0 @ 0x0040a0f0 (0040a0f0-0040a111, 34 B) --------- */
/* The EConvertError raiser: build the exception object, then release
 * the format scratch. */

void FUN_0040a0f0(uint32_t param_1, uint32_t param_2, uint32_t param_3)

{
  FUN_0040efd8((int32_t)(intptr_t)PTR_vmt_EConvertError_00409a4c, 1, param_1,
               param_3, param_2);
  FUN_004052a4();
  return;
}

/* ---- FUN_0040a140 @ 0x0040a140 (0040a140-0040a174, 53 B) --------- */
/* The monitor registration: prepend a 0xc-byte record to DAT_00589870
 * and arm the orphan vmt slot. */

void FUN_0040a140(uint32_t param_1)

{
  uint32_t *puVar1;

  puVar1 = (uint32_t *)FUN_00402d98(0xc);
  *puVar1 = (uint32_t)(intptr_t)DAT_00589870;
  puVar1[1] = *(uint32_t *)PTR_DAT_0058f3d0;
  puVar1[2] = param_1;
  DAT_00589870 = (void *)puVar1;
  *(code **)PTR_DAT_0058f3d0 = (code *)orphan_0040a114;
  return;
}

/* ---- FUN_0040b4a4 @ 0x0040b4a4 (0040b4a4-0040b4ba, 23 B) --------- */
/* The backwards string-length probe. */

int FUN_0040b4a4(char *param_1)

{
  char cVar1;
  int32_t iVar2;

  iVar2 = -1;
  do {
    if (iVar2 == 0) break;
    iVar2 = iVar2 + -1;
    cVar1 = *param_1;
    param_1 = param_1 + 1;
  } while (cVar1 != '\0');
  return -2 - iVar2;
}

/* ---- FUN_0040b4d0 @ 0x0040b4d0 (0040b4d0-0040b4dc, 13 B) --------- */
/* The two-argument block move. */

int32_t FUN_0040b4d0(param_1, param_2)
     int32_t param_1; int32_t param_2; /* FUN_0040b790 passes a third
     register argument Ghidra dropped from the signature */
{
  FUN_004030a8(param_2, param_1);
  return param_1;
}

/* ---- FUN_0040b6cc @ 0x0040b6cc (0040b6cc-0040b71c, 81 B) --------- */
/* The case-sensitive substring search (Delphi Pos with PChar args). */

char * FUN_0040b6cc(char *param_1, char *param_2)

{
  char cVar1;
  uint32_t uVar2;
  uint32_t uVar3;
  uint32_t uVar4;
  int32_t iVar5;
  int32_t iVar6;
  char *pcVar7;
  char *pcVar8;
  bool bVar9;

  if ((param_1 != (char *)0x0) && (param_2 != (char *)0x0)) {
    uVar2 = 0xffffffff;
    pcVar7 = param_2;
    do {
      if (uVar2 == 0) break;
      uVar2 = uVar2 - 1;
      cVar1 = *pcVar7;
      pcVar7 = pcVar7 + 1;
    } while (cVar1 != '\0');
    uVar3 = ~uVar2 - 1;
    if (uVar3 != 0) {
      uVar4 = 0xffffffff;
      pcVar7 = param_1;
      do {
        if (uVar4 == 0) break;
        uVar4 = uVar4 - 1;
        cVar1 = *pcVar7;
        pcVar7 = pcVar7 + 1;
      } while (cVar1 != '\0');
      iVar5 = ~uVar4 - uVar3;
      bVar9 = iVar5 == 0;
      if (uVar3 <= ~uVar4 && !bVar9) {
        do {
          pcVar7 = param_1;
          do {
            param_1 = pcVar7;
            if (iVar5 == 0) break;
            iVar5 = iVar5 + -1;
            param_1 = pcVar7 + 1;
            bVar9 = *param_2 == *pcVar7;
            pcVar7 = param_1;
          } while (!bVar9);
          iVar6 = ~uVar2 - 2;
          pcVar8 = param_1;
          pcVar7 = param_2;
          if (!bVar9) {
            return (char *)0x0;
          }
          do {
            if (iVar6 == 0) break;
            bVar9 = pcVar7[1] == *pcVar8;
            iVar6 = iVar6 + -1;
            pcVar8 = pcVar8 + 1;
            pcVar7 = pcVar7 + 1;
          } while (bVar9);
          if (bVar9) {
            return param_1 + -1;
          }
        } while (true);
      }
    }
  }
  return (char *)0x0;
}

/* ---- FUN_0040b790 @ 0x0040b790 (0040b790-0040b7e7, 88 B) --------- */
/* The invalid-format-error builder: clip the specifier to 31 bytes and
 * raise the EConvertError named by param_1. */

uint64_t *FUN_0040b790(int32_t param_1, uint32_t param_2, uint32_t param_3)

{
  char cVar1;
  uint8_t auStack_35[33];
  uint8_t *local_14;
  uint8_t local_10;

  if (0x1f < param_3) {
    param_3 = 0x1f;
  }
  cVar1 = (char)FUN_0040f8fc(param_2, param_3 - 1);
  if (cVar1 == '\x01') {
    param_3 = param_3 - 1;
  }
  FUN_0040b4d0((int32_t)(intptr_t)(auStack_35 + 1), param_2, param_3);
  auStack_35[param_3 + 1] = 0;
  local_10 = 6;
  local_14 = auStack_35 + 1;
  FUN_0040a0f0((uint32_t)(intptr_t)PTR_PTR_0058989c[param_1],
               (uint32_t)(intptr_t)&local_14, 0);
  extraout_ECX = 0; /* ECX: register dead on the raising path */
  return (uint64_t *)0;
}

/* ---- FUN_0040b80c @ 0x0040b80c (0040b80c-0040b817, 12 B) --------- */

void FUN_0040b80c(int32_t *param_1)

{
  FUN_00405934(param_1);
  return;
}

/* ---- FUN_0040b818 @ 0x0040b818 (0040b818-0040b8f9, 226 B) -------- */
/* The Delphi Format engine core. Calling convention (Delphi register):
 * EAX = param_1 (output cursor), EDX = param_2 (remaining capacity),
 * ECX = param_3 (format cursor); the stack carries param_4 (TVarRec
 * count), param_5 (TVarRec array) and param_6 (format length). See the
 * file header note for the shared ESI/EBP register window. */

int32_t FUN_0040b818(char *param_1, int32_t param_2, char *param_3, int32_t param_4,
                     int32_t param_5, int32_t param_6)

{
  char cVar1;
  char cVar2;
  char *pcVar3;
  char *pcVar4;
  char *pcVar5;
  char *pcVar6;
  char *pcVar7;
  char *pcVar8;
  bool bVar9;
  uint8_t bVar10;
  char *local_10;
  char *fmt_end;

  bVar10 = 0;
  s_ebp04 = 0;
  s_ebp_p08 = param_4;
  s_ebp_p0c = param_5;
  pcVar3 = param_3 + param_6;             /* ECX: the format end       */
  fmt_end = pcVar3;
  s_ebp08 = (int32_t)(intptr_t)param_1;   /* [ebp-8] = EDI: dest start */
  s_ebp0c = 0;
  s_ebp10 = 0;
  s_ebp14 = 0;
  s_ebp_p08 = param_4;
  s_ebp_p0c = param_5;
  s_ebp18 = 0;
  s_ebp19 = 0;
  s_ebp24 = 0;
  s_ebp28 = 0;
  s_esi = (uint8_t *)param_3;
  local_10 = (char *)0x0;
LAB_0040b841:
  if (param_2 != 0) {
    do {
      if (param_3 == pcVar3) break;
      pcVar6 = param_3 + (uint32_t)bVar10 * -2 + 1;
      cVar1 = *param_3;
      param_3 = pcVar6;
      if (cVar1 == '%') {
        if (pcVar6 == pcVar3) break;
        param_3 = pcVar6 + (uint32_t)bVar10 * -2 + 1;
        cVar1 = *pcVar6;
        if (cVar1 != '%') goto code_r0x0040b865;
      }
      pcVar6 = param_1 + (uint32_t)bVar10 * -2 + 1;
      *param_1 = cVar1;
      param_2 = param_2 + -1;
      param_1 = pcVar6;
      if (param_2 == 0) break;
    } while (true);
  }
LAB_0040b852:
  return FUN_0040bb7f((int32_t)(intptr_t)param_1 - s_ebp08);
code_r0x0040b865:
  pcVar6 = param_3 + -2;
  s_ebp18 = (int32_t)(intptr_t)pcVar6;   /* 0x0040b868: mov [ebp-0x18],ebx */
  s_ebp19 = (uint8_t)cVar1;              /* 0x0040b86b: mov [ebp-0x19],al */
  while (true) {
    pcVar7 = param_3;
    cVar2 = cVar1;
    if (cVar1 == '-') {
      if (param_3 == pcVar3) goto LAB_0040b852;
      pcVar7 = param_3 + (uint32_t)bVar10 * -2 + 1;
      cVar2 = *param_3;
    }
    reg_esi = (uint8_t *)param_3;
    reg_edi = (uint8_t *)param_1;
    reg_edx = (uint32_t)param_2;
    cVar2 = (char)FUN_0040b8fa((uint32_t)(uint8_t)cVar2, 0, (uint8_t *)pcVar3);
    param_3 = (char *)reg_esi;
    param_1 = (char *)reg_edi;
    param_2 = (int32_t)reg_edx;
    if (cVar2 != ':') break;
    local_10 = pcVar6;
    if (pcVar7 == pcVar3) goto LAB_0040b852;
    param_3 = pcVar7 + (uint32_t)bVar10 * -2 + 1;
    cVar1 = *pcVar7;
  }
  pcVar5 = (char *)(uintptr_t)param_2; /* extraout_EDX: the preserved EDX */
  param_3 = pcVar7;
  if (cVar2 == '.') {
    if (pcVar7 == pcVar3) goto LAB_0040b852;
    param_3 = pcVar7 + (uint32_t)bVar10 * -2 + 1;
    reg_esi = (uint8_t *)param_3;
    FUN_0040b8fa((uint32_t)(uint8_t)*pcVar7, 0, (uint8_t *)pcVar3);
    param_3 = (char *)reg_esi;
    /* ECX (pcVar3, the format end) and EDX (param_2) are preserved */
    pcVar5 = (char *)(uintptr_t)param_2;
  }
  s_ebp24 = reg_ebx;                     /* 0x0040b8a0: mov [ebp-0x24],ebx */
  s_ebp28 = (int32_t)(intptr_t)param_3;  /* 0x0040b8a3: mov [ebp-0x28],esi */
  reg_esi = (uint8_t *)param_3;
  reg_edi = (uint8_t *)param_1;
  reg_edx = (uint32_t)param_2;
  FUN_0040b942((uint32_t)(uint8_t)cVar1, 0, 0);
  param_3 = (char *)reg_esi;
  param_1 = (char *)reg_edi;
  param_2 = (int32_t)reg_edx;
  pcVar7 = pcVar6 + -(int32_t)extraout_ECX_01;
  if ((int32_t)(intptr_t)pcVar6 < extraout_ECX_01) {
    pcVar7 = (char *)0x0;
  }
  pcVar6 = (char *)(uintptr_t)extraout_ECX_01;
  pcVar8 = param_3;
  if (cVar1 == '-') {
    bVar9 = (int32_t)(intptr_t)pcVar5 < extraout_ECX_01;
    pcVar5 = (char *)((int32_t)(intptr_t)pcVar5 - extraout_ECX_01);
    pcVar4 = (char *)(uintptr_t)extraout_ECX_01;
    if (bVar9) {
      pcVar4 = (char *)(extraout_ECX_01 + (int32_t)(intptr_t)pcVar5);
      pcVar5 = (char *)0x0;
    }
    for (; pcVar4 != (char *)0x0; pcVar4 = pcVar4 + -1) {
      *param_1 = *pcVar8;
      pcVar8 = pcVar8 + (uint32_t)bVar10 * -2 + 1;
      param_1 = param_1 + (uint32_t)bVar10 * -2 + 1;
    }
  }
  pcVar4 = pcVar5 + -(int32_t)(intptr_t)pcVar7;
  if ((int32_t)(intptr_t)pcVar5 < (int32_t)(intptr_t)pcVar7) {
    pcVar7 = pcVar7 + (int32_t)(intptr_t)pcVar4;
    pcVar4 = (char *)0x0;
  }
  for (; pcVar7 != (char *)0x0; pcVar7 = pcVar7 + -1) {
    *param_1 = ' ';
    param_1 = param_1 + (uint32_t)bVar10 * -2 + 1;
  }
  param_2 = (int32_t)(intptr_t)pcVar4 - (int32_t)(intptr_t)pcVar6;
  if ((int32_t)(intptr_t)pcVar4 < (int32_t)(intptr_t)pcVar6) {
    pcVar6 = pcVar6 + param_2;
    param_2 = 0;
  }
  for (; pcVar6 != (char *)0x0; pcVar6 = pcVar6 + -1) {
    *param_1 = *pcVar8;
    pcVar8 = pcVar8 + (uint32_t)bVar10 * -2 + 1;
    param_1 = param_1 + (uint32_t)bVar10 * -2 + 1;
  }
  if (s_ebp14 != 0) {
    FUN_0040b80c(&s_ebp14);
  }
  goto LAB_0040b841;
}

/* ---- FUN_0040b8fa @ 0x0040b8fa (0040b8fa-0040b941, 72 B) ---------- */
/* FUN_0040b818's width/index scanner, sharing its register window:
 * ESI is the format cursor, ECX (param_3) the format end, EBX the
 * parsed field value, EBP the shared frame. Ghidra's decompile lost
 * the EBX/ESI side effects; they are restored from the disassembly:
 *   0x0040b8fa: xor ebx,ebx — clear the parsed value
 *   0x0040b908: imul ebx,ebx,0xa / add ebx,eax — accumulate digits
 *   0x0040b922: mov eax,[ebp-0xc] — the current TVarRec index
 *   0x0040b92d: mov ebx,[ebp+0xc]; mov ebx,[ebx+eax*8] — fetch the
 *               TVarRec value when its type tag is 0, else 0
 *   0x0040b91c: pop eax; jmp 0x40b852 — exit to FUN_0040b818's
 *               cleanup label (renders here as FUN_0040bb7f + return). */

uint32_t FUN_0040b8fa(uint32_t param_1, int32_t param_2, uint8_t *param_3)

{
  int32_t iVar1;
  uint32_t uVar2;

  reg_ebx = 0;                    /* 0x0040b8fa: xor ebx,ebx */
  if ((char)param_1 == '*') {     /* 0x0040b8fc */
    iVar1 = s_ebp0c;              /* 0x0040b922: mov eax,[ebp-0xc] */
    if (iVar1 <= s_ebp_p08) {
      s_ebp0c = s_ebp0c + 1;      /* 0x0040b92a: inc dword ptr [ebp-0xc] */
      if (*(uint8_t *)(uintptr_t)(s_ebp_p0c + iVar1 * 8 + 4) == 0) {
        reg_ebx = *(uint32_t *)(uintptr_t)(s_ebp_p0c + iVar1 * 8);
      }
      else {
        reg_ebx = 0;              /* 0x0040b93a: xor ebx,ebx */
      }
    }
    if (s_esi == param_3) {
LAB_0040b852:
      return FUN_0040bb7f((int32_t)(intptr_t)s_edi - s_ebp08);
    }
    param_1 = (uint32_t)*s_esi;   /* 0x0040b940: lodsb */
    s_esi = s_esi + 1;
    return param_1;
  }
  while (0x2f < (uint8_t)param_1 && ((uint8_t)param_1 < 0x3a)) { /* 0x0040b900 */
    if (s_esi == param_3) {
      goto LAB_0040b852;
    }
    reg_ebx = reg_ebx * 10 + ((uint8_t)param_1 - 0x30); /* 0x0040b908 */
    param_1 = (uint32_t)*s_esi;   /* 0x0040b919: lodsb */
    s_esi = s_esi + 1;
  }
  return param_1;
}

/* ---- FUN_0040b942 @ 0x0040b942 (0040b942-0x0040b9f9, 116 B core) -- */
/* The TVarRec dispatcher. Reads FUN_0040b818's argument array through
 * the shared EBP window (the kind tag selects via the jump table at
 * 0x0040b969); the shared register window's EBX return is Ghidra's
 * extraout_ECX. The string/char result is returned in EAX. */

uint64_t * FUN_0040b942(uint32_t param_1, int32_t param_2, int32_t param_3)

{
  uint32_t *puVar1;
  long double fVar2;
  int32_t iVar3;
  uint8_t uVar4;
  uint64_t uVar5;
  uint8_t uVar6;
  uint8_t bVar7;
  uint64_t *puVar8;
  uint32_t uVar9;
  uint64_t *puVar10;
  char cVar11;
  int16_t sVar12;
  uint32_t uVar13;
  uint32_t uVar16;
  code *pcVar19;
  uint32_t uStack_8;
  int32_t iVar15;
  uint8_t *pbVar17;
  uint8_t *pbVar18;

  uVar13 = CONCAT31((uint32_t)param_3 >> 8, param_1) & 0xffffffdf;
  uVar9 = 1;
  iVar15 = s_ebp0c;
  if (*(int32_t *)(uintptr_t)(s_ebp_p08) < iVar15) goto LAB_0040b9af;
  s_ebp0c = s_ebp0c + 1;
  puVar1 = (uint32_t *)(uintptr_t)(s_ebp_p0c + iVar15 * 8);
  puVar10 = (uint64_t *)(uintptr_t)*puVar1;
  cVar11 = (char)uVar13;
  switch (*(uint8_t *)(puVar1 + 1)) {
  case 0:
    uVar13 = *(uint32_t *)(uintptr_t)&s_ebp24;
    if (0x10 < uVar13) {
      uVar13 = 0;
    }
    uVar16 = CONCAT31((uint32_t)extraout_ECX, cVar11 + -0x44);
    if ((((char)(cVar11 + -0x44) == '\0') || (uVar16 = 0x10, (param_1 & 0xdf) == 0x58)) ||
        (uVar16 = 10, (param_1 & 0xdf) == 0x55)) {
FUN_0040a8a8:
      pbVar17 = (uint8_t *)FR(-0x59);
      pbVar18 = pbVar17;
      if ((char)uVar16 == '\0') {
        if ((int32_t)(intptr_t)puVar10 < 0) {
          FUN_0040a8be(-(uint32_t)(intptr_t)puVar10);
          FR(-0x5a)[0] = 0x2d;
          extraout_ECX_01 = 0;
          return (uint64_t *)0x2d;
        }
        uVar16 = 10;
      }
      do {
        puVar8 = (uint64_t *)((uintptr_t)puVar10 / uVar16);
        pbVar18 = pbVar18 + -1;
        cVar11 = (char)((uint32_t)(uintptr_t)puVar10 % uVar16);
        bVar7 = cVar11 + 0x30;
        if (0x39 < bVar7) {
          bVar7 = cVar11 + 0x37;
        }
        *pbVar18 = bVar7;
        puVar10 = puVar8;
      } while (puVar8 != (uint64_t *)0x0);
      iVar15 = uVar13 - ((int32_t)(intptr_t)pbVar17 - (int32_t)(intptr_t)pbVar18);
      puVar10 = (uint64_t *)0x0;
      if ((uint32_t)((int32_t)(intptr_t)pbVar17 - (int32_t)(intptr_t)pbVar18) <= uVar13 &&
          iVar15 != 0) {
        puVar10 = (uint64_t *)0x30;
        iVar3 = -iVar15;
        while (iVar15 = iVar15 + -1, iVar15 != 0) {
          (pbVar18 + iVar3)[iVar15] = 0x30;
        }
        pbVar18[iVar3] = 0x30;
      }
      extraout_ECX_01 = 0;
      return puVar10;
    }
    break;
  case 2:
    if (cVar11 == 'S') {
      return puVar10;
    }
    break;
  case 3:
    uVar4 = 0;
    uVar6 = 0;
    goto code_r0x0040bafc;
  case 4:
    if (cVar11 != 'S') break;
    uVar5 = *puVar10;
    puVar10 = (uint64_t *)(uintptr_t)(uint32_t)(uint8_t)uVar5;
    uVar13 = (uint32_t)(uint8_t)uVar5;
    goto code_r0x0040bab1;
  case 5:
    if (cVar11 == 'P') {
      uVar13 = 8;
      uVar16 = 0x10;
      goto FUN_0040a8a8;
    }
    break;
  case 6:
    if (cVar11 == 'S') {
      iVar15 = *(int32_t *)(uintptr_t)&s_ebp24;
      if (iVar15 != 0) {
        do {
          if (iVar15 == 0) {
            return (uint64_t *)0x0;
          }
          iVar15 = iVar15 + -1;
          uVar5 = *puVar10;
          puVar10 = (uint64_t *)((int32_t)(intptr_t)puVar10 + 1);
        } while ((uint8_t)uVar5 != 0);
      }
      return (uint64_t *)0x0;
    }
    break;
  case 10:
    pcVar19 = (code *)FUN_00405b5c;
    goto code_r0x0040ba80;
  case 0xb:
    puVar8 = puVar10;
    if (cVar11 != 'S') break;
    goto LAB_0040baaa;
  case 0xc:
    uVar4 = 0;
    uVar6 = 1;
code_r0x0040bafc:
    if ((cVar11 == 'G') || (uVar6 = uVar4, cVar11 == 'E')) {
      uVar4 = uVar6;
      uStack_8 = *(uint32_t *)(uintptr_t)&s_ebp24;
      uVar13 = 3;
      if (0x12 < uStack_8) {
        uStack_8 = 0xf;
      }
    }
    else {
      if (((cVar11 != 'F') && (cVar11 != 'N')) && (cVar11 != 'M')) break;
      uStack_8 = 0x12;
      uVar13 = *(uint32_t *)(uintptr_t)&s_ebp24;
      if ((0x12 < uVar13) && (uVar13 = 2, cVar11 == 'M')) {
        uVar13 = (uint32_t)DAT_00592810;
      }
    }
    puVar10 = (uint64_t *)(uintptr_t)FUN_0040bd44((void *)FR(-0x69), puVar10, uVar4, uVar13);
    return puVar10;
  case 0xd:
    if (cVar11 != 'S') break;
    if ((uint16_t)*(uint32_t *)(uintptr_t)puVar10 < 2) {
      return puVar10;
    }
    puVar10 = (uint64_t *)(uintptr_t)func_0x0040b7e8((void *)(uintptr_t)(s_ebp_p0c - 0x10), puVar10);
    puVar8 = *(uint64_t **)(uintptr_t)(s_ebp_p0c - 0x10);
    goto LAB_0040baaa;
  case 0xf:
    pcVar19 = (code *)FUN_00405b5c;
code_r0x0040ba80:
    if (cVar11 != 'S') break;
    uStack_8 = 0x40ba97;
    ((void (*)(int32_t, int32_t))(intptr_t)pcVar19)(s_ebp04, (int32_t)(intptr_t)puVar10);
    puVar10 = *(uint64_t **)(uintptr_t)s_ebp04;
    puVar8 = puVar10;
LAB_0040baaa:
    if (puVar8 == (uint64_t *)0x0) {
      extraout_ECX_01 = 0;
      return puVar10;
    }
    uVar13 = *(uint32_t *)((int32_t)(intptr_t)puVar8 + -4);
code_r0x0040bab1:
    if (*(uint32_t *)(uintptr_t)&s_ebp24 < uVar13) {
      extraout_ECX_01 = 0;
      return puVar10;
    }
    extraout_ECX_01 = 0;
    return puVar10;
  }
  do {
    uVar9 = 0;
LAB_0040b9af:
    uVar9 = (uint32_t)FUN_0040bb6f(uVar9);
    puVar10 = (uint64_t *)(uintptr_t)
              FUN_0040b790(uVar9, s_ebp18, s_ebp28 - s_ebp18);
    uVar13 = extraout_ECX;
code_r0x0040b9c4:
    uVar16 = *(uint32_t *)(uintptr_t)&s_ebp24;
    if (0x20 < uVar16) {
      uVar16 = 0;
    }
    cVar11 = (char)uVar13;
    sVar12 = (int16_t)CONCAT31((uint32_t)uVar13 >> 8, cVar11 + -0x44);
  } while (true);
}

/* ---- FUN_0040bb6f @ 0x0040bb6f (0040bb6f-0040bb7e, 16 B) --------- */
/* FUN_0040b942's error-path frame helper: FUN_00405934 on the caller's
 * -0x14 slot, returning the unchanged parameter. */

uint32_t FUN_0040bb6f(uint32_t param_1)

{
  FUN_00405934((void *)&s_ebp14);
  return param_1;
}

/* ---- FUN_0040bb7f @ 0x0040bb7f (0040bb7f-0040bb8d, 15 B) --------- */
/* FUN_0040b8fa's cleanup helper: FUN_00405934 on the caller's -0x14
 * slot, discarding its result (the format engine reads EAX as garbage
 * here; FUN_0040b8fa's exit path returns 0 through it). */

uint32_t FUN_0040bb7f(uint32_t param_1)

{
  return FUN_0040bb6f(param_1);
}

/* ---- FUN_0040bc10 @ 0x0040bc10 (0040bc10-0040bc22, 19 B) --------- */

void FUN_0040bc10(uint32_t param_1, uint32_t param_2, uint32_t param_3,
                  uint32_t param_4)

{
  FUN_0040bc24((uint32_t *)(uintptr_t)param_4, param_1, param_2, param_3);
  return;
}

/* ---- FUN_0040bc24 @ 0x0040bc24 (0040bc24-0040bcff, 220 B) -------- */

void FUN_0040bc24(uint32_t *param_1, int32_t param_2, uint32_t param_3,
                  uint32_t param_4)

{
  int32_t iVar1;
  uint32_t uVar2;
  int32_t iVar3;
  uint8_t local_1010[12];
  uint32_t *puStack_1004;
  int32_t local_10;
  uint32_t local_c;
  int32_t local_8;

  iVar3 = 0x1000;
  iVar1 = 0;
  if (param_2 != 0) {
    iVar1 = *(int32_t *)(uintptr_t)(param_2 + -4);
  }
  puStack_1004 = param_1;
  local_c = param_3;
  local_8 = param_2;
  if (iVar1 < 0xc00) {
    uVar2 = 0;
    if (param_2 != 0) {
      uVar2 = *(uint32_t *)(uintptr_t)(param_2 + -4);
    }
    local_10 = FUN_0040b818((char *)local_1010, 0xfff, (char *)(uintptr_t)param_2,
                            param_4, param_3, uVar2);
  }
  else {
    iVar3 = 0;
    local_10 = iVar3;
    if (param_2 != 0) {
      iVar3 = *(int32_t *)(uintptr_t)(param_2 + -4);
      local_10 = iVar3;
    }
  }
  if (local_10 < iVar3 + -1) {
    FUN_00405a24(param_1, (int32_t)(intptr_t)local_1010, local_10);
  }
  else {
    while (iVar3 + -1 <= local_10) {
      iVar3 = iVar3 * 2;
      FUN_00405934(param_1);
      FUN_00406080(param_1, iVar3);
      uVar2 = 0;
      if (local_8 != 0) {
        uVar2 = *(uint32_t *)(uintptr_t)(local_8 + -4);
      }
      local_10 = FUN_0040b818(*(char **)param_1, iVar3 + -1, (char *)(uintptr_t)local_8,
                              param_4, local_c, uVar2);
    }
    FUN_00406080(param_1, local_10);
  }
  return;
}
