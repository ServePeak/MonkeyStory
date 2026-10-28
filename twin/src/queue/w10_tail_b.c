/* w10_tail_b.c — wave 10, tail batch B. Transcribed from
 * decompile/out/decompiled/ (Ghidra output). Each function cites its
 * decompiled source address. C99.
 *
 * Scope (assignment): 0x0040ef1c..0x0040fe10, 0x00419de0..0x0041b3fc,
 * 0x00421cc8..0x00421e97, 0x0042268c..0x00422744, 0x00422b38..0x00422c18,
 * 0x004500c4..0x0045b794 (0x45 batch), 0x004643dc..0x0046a9d8,
 * 0x0046e29c..0x0046f5a4, 0x0046fc08..0x00470c34, 0x00470e9c..0x004727c4.
 * (0x004014b8..0x0040bc24 lives in w10_tail_a.c.)
 */
#include <stdbool.h>
#include <stdint.h>
#include <string.h>

/* --- Win32 surface (types + imports; ABI-faithful C99) --------------- */
typedef uint32_t DWORD;
typedef int32_t  LONG;
typedef uint32_t BOOL;
typedef uint32_t UINT;
typedef uint32_t UINT_PTR;
typedef void    *HANDLE;
typedef void    *HWND;
typedef void    *HMENU;
typedef void    *HGLOBAL;
typedef void    *HDC;
typedef void    *HBRUSH;
typedef void    *HICON;
typedef void    *HINSTANCE;
typedef void    *HHOOK;
typedef void    *LPVOID;
typedef uint32_t WPARAM;
typedef int32_t  LPARAM;
typedef int32_t  LRESULT;
typedef struct tagPOINT { LONG x; LONG y; } POINT, *LPPOINT, tagPOINT;
typedef struct tagRECT { LONG left, top, right, bottom; } RECT, *LPRECT;
typedef struct tagMSG { HWND hwnd; UINT message; WPARAM wParam;
                        LPARAM lParam; DWORD time; POINT pt; } MSG, *LPMSG;
typedef void *LPCRITICAL_SECTION;   /* PRTL_CRITICAL_SECTION */

extern DWORD    GetCurrentThreadId(void);
extern DWORD    GetCurrentProcessId(void);
extern void     EnterCriticalSection(LPCRITICAL_SECTION cs);
extern void     LeaveCriticalSection(LPCRITICAL_SECTION cs);
extern LONG     InterlockedExchange(volatile LONG *target, LONG value);
extern BOOL     ResetEvent(HANDLE h);
extern BOOL     SetEvent(HANDLE h);
extern DWORD    WaitForSingleObject(HANDLE h, DWORD ms);
extern BOOL     CloseHandle(HANDLE h);
typedef uint32_t LCID;
extern int      CompareStringA(LCID lcid, DWORD flags, const char *s1, int c1, const char *s2, int c2);
extern HGLOBAL  GlobalFindAtomA(const char *atom);

extern BOOL     EnumWindows(BOOL (*cb)(HWND, LPARAM), LPARAM lp);
extern BOOL     GetCursorPos(LPPOINT pt);
extern HWND     WindowFromPoint(POINT pt);
extern HWND     GetParent(HWND h);
extern HWND     GetWindow(HWND h, UINT cmd);
extern HWND     SetActiveWindow(HWND h);
extern HWND     GetCapture(void);
extern BOOL     IsWindowVisible(HWND h);
extern BOOL     IsWindowUnicode(HWND h);
extern BOOL     IsWindowEnabled(HWND h);
extern BOOL     IsIconic(HWND h);
extern LONG     GetWindowLongA(HWND h, int idx);
extern int      ShowWindow(HWND h, int cmd);
extern BOOL     ShowOwnedPopups(HWND h, BOOL show);
extern BOOL     SetWindowPos(HWND h, HWND after, int x, int y, int cx, int cy, UINT flags);
extern UINT_PTR SetTimer(HWND h, UINT_PTR id, UINT elapse, void *proc);
extern BOOL     KillTimer(HWND h, UINT_PTR id);
extern LRESULT  SendMessageA(HWND h, UINT msg, WPARAM w, LPARAM l);
extern LRESULT  SendMessageW(HWND h, UINT msg, WPARAM w, LPARAM l);
extern BOOL     PostMessageA(HWND h, UINT msg, WPARAM w, LPARAM l);
extern DWORD    GetWindowThreadProcessId(HWND h, DWORD *pid);
extern BOOL     SystemParametersInfoA(UINT action, UINT param, void *vparam, UINT init);
extern BOOL     IsDialogMessageA(HWND dlg, LPMSG msg);
extern BOOL     IsDialogMessageW(HWND dlg, LPMSG msg);
extern LRESULT  DefWindowProcA(HWND h, UINT msg, WPARAM w, LPARAM l);
extern BOOL     TranslateMDISysAccel(void *hAccel, LPMSG msg);
extern BOOL     WaitMessage(void);
extern BOOL     PtInRect(const RECT *r, POINT pt);
extern void    *GetPropA(HWND h, const char *name);
extern BOOL     UnhookWindowsHookEx(HHOOK hh);

/* --- out-of-batch callees (extern; cited signatures) ----------------- */
/* w10_tail_a.c (0x004014b8..0x0040bc24 block) */
extern void  FUN_00404bbc(void);                                   /* 0x00404bbc */
extern int   FUN_00404be0(int32_t param_1);                        /* 0x00404be0 */
extern int   FUN_00404c2c(void *a, void *b, void *c);              /* 0x00404c2c (engine_seam.c) */
extern int   FUN_00404d04(uint32_t param_1, int32_t param_2);      /* 0x00404d04 */
extern int   FUN_00404d54(uint32_t param_1, int32_t param_2);      /* 0x00404d54 (w8_seam.c) */
extern int   FUN_00404dac(uint32_t param_1, int32_t param_2);      /* 0x00404dac (w8_seam.c) */
extern void *FUN_00404f10(void);                                   /* 0x00404f10 */
extern void  FUN_004051c4(void);                                   /* 0x004051c4 (w7_seam.c: thunk_FUN_004051c4) */
extern int   FUN_004052a4(uint32_t param_1, int32_t param_2);      /* 0x004052a4 (w8_seam.c) */
extern int   FUN_00405934(void *param_1, int32_t param_2);         /* 0x00405934 (w7_seam.c) */
extern int   FUN_00405958(uint32_t param_1);                       /* 0x00405958 (w8_seam.c) */
extern int   FUN_00405988(uint32_t param_1);                       /* 0x00405988 */
extern int   FUN_00405bd0(void *param_1, int32_t param_2);         /* 0x00405bd0 (w10_tail_a.c) */
extern int   FUN_00405d44(uint32_t param_1, int32_t param_2);      /* 0x00405d44 (bridge.c) */
extern void  FUN_00405df8(void);                                   /* 0x00405df8 (w7_seam.c) */
extern int   FUN_00405e58(uint32_t param_1, int32_t param_2);      /* 0x00405e58 (w8_seam.c) */
extern int   FUN_00407b0c(uint32_t param_1);                       /* 0x00407b0c (w8_seam.c) */
extern void  FUN_00407cf0(uint32_t param_1, int32_t param_2);      /* 0x00407cf0 (w10_tail_a.c) */
extern int   FUN_0040a140(uint32_t param_1, int32_t param_2);      /* 0x0040a140 (w10_tail_a.c) */
extern int   FUN_0040b4a4(uint32_t param_1, int32_t param_2);      /* 0x0040b4a4 (w10_tail_a.c) */
extern int   FUN_0040b6cc(uint32_t param_1);                       /* 0x0040b6cc (w10_tail_a.c) */
extern int   FUN_0040bc10(uint32_t param_1);                       /* 0x0040bc10 (w10_tail_a.c) */
/* Delphi string/list layer (seams + earlier waves) */
extern int   FUN_0041b14c(void *param_1, int32_t param_2);         /* 0x0041b14c */
extern int   FUN_0041b1ec(void *param_1, int32_t param_2);         /* 0x0041b1ec */
extern int   FUN_0041b260(void *param_1, int32_t param_2);         /* 0x0041b260 (w7_seam.c) */
extern int   FUN_00454990(void *param_1, int32_t param_2);         /* 0x00454990 (w8_seam.c) */
extern int   FUN_0045b3f4(uint32_t param_1, int32_t param_2);      /* 0x0045b3f4 */
extern int   FUN_004690fc(uint32_t param_1, int32_t param_2);      /* 0x004690fc */
extern int   FUN_0046e304(uint32_t param_1, int32_t param_2);      /* 0x0046e304 */
extern int   FUN_0046f2a0(uint32_t param_1, int32_t param_2);      /* 0x0046f2a0 */
extern int   FUN_0046fb98(uint32_t param_1, int32_t param_2);      /* 0x0046fb98 */
extern int   FUN_0046fddc(uint32_t param_1, int32_t param_2);      /* 0x0046fddc */
extern int   FUN_00470d70(uint32_t param_1, int32_t param_2);      /* 0x00470d70 */
/* NOTE: w7_seam.c carries a placeholder `void FUN_0041b3fc(void) {}`;
 * this file transcribes the real two-argument body — the seam stub
 * must be dropped at integration (signature conflict). */

/* --- decompile-referenced globals (extern; defined where owned) ------ */
extern void   *DAT_005932d0;   /* event handle (the queue wait) */
extern void   *DAT_005932e8;   /* critical section */
extern int32_t DAT_00589ba8;   /* interlocked message slot */
extern void   *DAT_00589848;
extern void   *DAT_0058a9b0;
extern void   *DAT_005928d4;
extern void   *DAT_00593528;
extern void   *DAT_0059352c;
extern void   *DAT_00593540;
extern void   *DAT_00593544;
extern void   *DAT_005935b8;
extern void   *DAT_005935bc;
extern void   *DAT_005935c8;
extern void   *DAT_005935cc;
extern void   *DAT_005935d0;
extern void   *DAT_005935d4;
extern void   *DAT_005935d8;
extern void   *PTR_DAT_0058f630;
extern void   *PTR_DAT_0058f674;
extern void   *PTR_DAT_0058f780;
extern void   *PTR_DAT_0058f7b4;
extern void   *PTR_DAT_0058f828;
extern void   *PTR_DAT_0058f8ac;
extern void   *PTR_DAT_0058f940;
extern void   *PTR_DAT_0058fca0;
extern void   *PTR_PTR_0058f940;
extern void   *PTR_vmt_EThread_00419964;
extern void   *PTR_vmt_THintAction_0044556c;  /* (w7_seam.c) */
extern void   *PTR_orphan_00463738_004636ec;
extern void   *DAT_004503ec;
extern void   *DAT_00421e64;   /* exception-scope table (FUN_00421e45) */
/* w10b_p1.c — part 1 of wave w10_tail_b (assignment P1).
 * Transcribed 1:1 from decompile/out/decompiled/:
 *   0040ef1c_FUN_0040ef1c.c, 0040efd8_FUN_0040efd8.c,
 *   0040f864_FUN_0040f864.c, 0040f8fc_FUN_0040f8fc.c,
 *   0040fcb0_FUN_0040fcb0.c, 0040fe10_FUN_0040fe10.c
 *
 * Call-shape notes (register-ABI artifacts in the decompiles):
 *  - The preamble prototypes several out-of-batch callees with arities that
 *    disagree with their own decompiled bodies. Each call therefore goes
 *    through a corrected-typed function-pointer cast, citing the callee
 *    decompile; no preamble extern is redeclared.
 *  - Ghidra call-site arguments that are really leftover SEH scope-table
 *    registers (Delphi finally handlers receive the scope-table address in
 *    edx/ecx) are dropped; each such site is commented.
 */

/* in-batch prototypes (defined below, in address order) */
uint32_t FUN_0040f864(const uint8_t *param_1, int param_2);
uint32_t FUN_0040f8fc(const uint8_t *param_1, int param_2);
const char *FUN_0040fe10(const char *param_1, const char *param_2);

/* FUN_0040ef1c @ 0x0040ef1c (body 0040ef1c-0040ef75)
 * Delphi setter: builds the effective string (resource-loaded when
 * param_2 is set), assigns it through the refcounted string slot at
 * [param_1 + 4], releases the temp in the finally block.
 * SEH scope-table bookkeeping elided (thunk_FUN_004051c4 cleanup-thunk,
 * orphan_0040ef7d and 0x0040ef30/0x0040ef75 handler-address stores). */
void FUN_0040ef1c(int param_1, char param_2, void *param_3, void *param_4, void *param_5)
{
  int32_t fs_parent = 0; void **in_FS_OFFSET = (void **)&fs_parent;
  void *uStack_30;
  int local_8;

  local_8 = 0;
  if (param_2 != '\0') {
    /* decompile: param_1 = FUN_00404d54(); param_3 = extraout_ECX;
     * only the EAX result is representable through a C prototype; the
     * callee's ECX result is not observable here, so param_3 keeps its
     * incoming value (noted limitation, see header note). */
    param_1 = ((int (*)(void))FUN_00404d54)();            /* no-arg call form per decompile */
  }
  uStack_30 = *in_FS_OFFSET;
  *in_FS_OFFSET = (void *)(uintptr_t)&uStack_30;
  /* FUN_0040bc10 (0x0040bc10) takes four undefined4 args per its own
   * decompile; the preamble declares it 1-arg, hence the corrected cast. */
  ((void (*)(void *, void *, void *, int *))FUN_0040bc10)(param_3, param_5, param_4, &local_8);
  /* FUN_00405988 (0x00405988) decompiled body is (int *slot, int value). */
  ((void (*)(int *, int))FUN_00405988)((int *)(uintptr_t)(param_1 + 4), local_8);
  *in_FS_OFFSET = uStack_30;
  /* The decompile passes the stale scope-table registers (saved-FS value
   * in edx, scope-table pointer in ecx) as args 2..3; FUN_00405934's own
   * decompile (0x00405934) takes exactly one argument (int *). */
  ((int *(*)(int *))FUN_00405934)(&local_8);
  return;
}

/* FUN_0040efd8 @ 0x0040efd8 (body 0040efd8-0040f043)
 * Same setter pattern as FUN_0040ef1c; the string source goes through the
 * LoadString-based FUN_00407b0c, and the finally block releases two temp
 * slots via FUN_00405958's two-element loop.
 * SEH scope-table bookkeeping elided (thunk_FUN_004051c4, orphan_0040f04b,
 * 0x0040efee/0x0040f043 handler-address stores). */
void FUN_0040efd8(int param_1, char param_2, void *param_3, void *param_4, void *param_5)
{
  int32_t fs_parent = 0; void **in_FS_OFFSET = (void **)&fs_parent;
  void *uStack_34;
  void *puVar2;
  int local_c;
  int local_8;

  local_8 = 0;
  local_c = 0;
  if (param_2 != '\0') {
    /* FUN_00404d54 eax/ecx result pair — ECX unobservable, see FUN_0040ef1c. */
    param_1 = ((int (*)(void))FUN_00404d54)();            /* no-arg call form per decompile */
  }
  uStack_34 = *in_FS_OFFSET;
  *in_FS_OFFSET = (void *)(uintptr_t)&uStack_34;
  puVar2 = (void *)&local_8;
  /* FUN_00407b0c (0x00407b0c) decompiled body is (undefined4 *src, undefined4 out). */
  ((void (*)(void *, void *))FUN_00407b0c)(param_3, &local_c);
  ((void (*)(void *, void *, void *, int *))FUN_0040bc10)((void *)(uintptr_t)local_c, param_5, param_4,
                                                          puVar2);
  ((void (*)(int *, int))FUN_00405988)((int *)(uintptr_t)(param_1 + 4), local_8);
  *in_FS_OFFSET = uStack_34;
  /* FUN_00405958 (0x00405958) decompiled body is (int *slots, int count);
   * the decompile's third argument is the stale scope-table register. */
  ((void (*)(int *, int))FUN_00405958)(&local_c, 2);
  return;
}

/* FUN_0040f864 @ 0x0040f864 (body 0040f864-0040f8d4)
 * Character-class scan against the bitmap table at DAT_00589848
 * (bit for c is table[c>>3]>>(c&7)&1). Returns 0 when param_1 is NULL,
 * param_1[param_2] is NUL, or the trailing run check fails; 1 when the
 * char at param_2 is in the class; 2 when the backward run length
 * param_2-iVar3 is even. */
uint32_t FUN_0040f864(const uint8_t *param_1, int param_2)
{
  uint32_t uVar1;
  uint32_t uVar2;
  int iVar3;

  uVar2 = 0;
  if ((param_1 != (const uint8_t *)0) && (param_1[param_2] != 0)) {
    iVar3 = param_2;
    if (param_2 == 0) {
      if ((*(const uint8_t *)((uintptr_t)&DAT_00589848 + ((int)(uint32_t)*param_1 >> 3)) >>
           (*param_1 & 7) & 1) != 0) {
        uVar2 = 1;
      }
    }
    else {
      do {
        iVar3 = iVar3 + -1;
        if (iVar3 < 0) break;
      } while ((*(const uint8_t *)((uintptr_t)&DAT_00589848 +
                                   ((int)(uint32_t)param_1[iVar3] >> 3)) >>
                (param_1[iVar3] & 7) & 1) != 0);
      uVar1 = (uint32_t)(param_2 - iVar3) & 0x80000001u;
      if ((int32_t)uVar1 < 0) {
        uVar1 = (uVar1 - 1u | 0xfffffffeu) + 1u;
      }
      if (uVar1 == 0) {
        uVar2 = 2;
      }
      else if ((*(const uint8_t *)((uintptr_t)&DAT_00589848 +
                                   ((int)(uint32_t)param_1[param_2] >> 3)) >>
                (param_1[param_2] & 7) & 1) != 0) {
        uVar2 = 1;
      }
    }
  }
  return uVar2;
}

/* FUN_0040f8fc @ 0x0040f8fc (body 0040f8fc-0040f910)
 * The decompile shows the parameterless form because the function
 * tail-dispatches to FUN_0040f864 with its incoming EAX/EDX untouched;
 * FUN_0040fe10 calls it with (string, index), so the forwarded argument
 * pair is transcribed as parameters. DAT_005928d4 is a byte Boolean flag
 * (decompile: `DAT_005928d4 = iVar2 != 0;` in FUN_0040de64). */
uint32_t FUN_0040f8fc(const uint8_t *param_1, int param_2)
{
  if (*(const uint8_t *)&DAT_005928d4 != 0) {
    return FUN_0040f864(param_1, param_2);
  }
  return 0;
}

/* FUN_0040fcb0 @ 0x0040fcb0 (body 0040fcb0-0040fce4)
 * Normalizes both string arguments through FUN_00405df8 (decompiled at
 * 0x00405df8 as char *(char *) — NULL falls back to a default empty
 * string), searches param_2's normalization inside param_1's via
 * FUN_0040fe10, and returns the 1-based position (0 when absent). */
int FUN_0040fcb0(const char *param_1, const char *param_2)
{
  int uVar1;
  int iVar2;
  int iVar3;
  int iVar4;

  iVar4 = 0;
  uVar1 = (int)(uintptr_t)((char *(*)(const char *))FUN_00405df8)(param_1);
  iVar2 = (int)(uintptr_t)((char *(*)(const char *))FUN_00405df8)(param_2);
  /* note the argument order: (iVar2, uVar1) — transcribed literally */
  iVar3 = (int)(uintptr_t)FUN_0040fe10((const char *)(uintptr_t)iVar2, (const char *)(uintptr_t)uVar1);
  if (iVar3 != 0) {
    iVar4 = (iVar3 - iVar2) + 1;
  }
  return iVar4;
}

/* FUN_0040fe10 @ 0x0040fe10 (body 0040fe10-0040feae)
 * PCNZCH (const pointer to NUL-terminated char) renders as const char *.
 * Case/locale-aware substring search: FUN_0040b4a4 (0x0040b4a4) is the
 * 1-arg string length, FUN_0040b6cc (0x0040b6cc) the 2-arg StrPos; the
 * preamble declares different arities, hence the corrected casts. */
const char *FUN_0040fe10(const char *param_1, const char *param_2)
{
  char cVar1;
  int iVar2;
  uint32_t cchCount1;
  const char *lpString1;
  int iVar3;

  if (((param_1 != (const char *)0) && (*param_1 != '\0')) &&
      ((param_2 != (const char *)0) && (*param_2 != '\0'))) {
    iVar2 = ((int (*)(const char *))FUN_0040b4a4)(param_1);
    cchCount1 = (uint32_t)((int (*)(const char *))FUN_0040b4a4)(param_2);
    for (lpString1 = (const char *)((char *(*)(const char *, const char *))FUN_0040b6cc)(param_1, param_2);
         (lpString1 != (const char *)0 &&
          (cchCount1 <= (uint32_t)(iVar2 - ((int)(lpString1 - param_1))))) ;
         lpString1 = (const char *)((char *(*)(const char *, const char *))FUN_0040b6cc)(lpString1 + 1,
                                                                                        param_2)) {
      cVar1 = (char)FUN_0040f8fc((const uint8_t *)param_1, (int)(lpString1 - param_1));
      if ((cVar1 != '\x02') &&
          (iVar3 = CompareStringA(0x400u, 0u, lpString1, (int)cchCount1, param_2, (int)cchCount1),
           iVar3 == 2)) {
        return lpString1;
      }
      if (cVar1 == '\x01') {
        lpString1 = lpString1 + 1;
      }
    }
  }
  return (const char *)0;
}
/* w10b_p2.c — wave 10 tail, part 2 (14 functions, 0x00419de0..0x00422779).
 * Sources: decompile/out/decompiled/<addr>_FUN_<addr>.c (Ghidra output),
 * transcribed 1:1 per the w10_tail_b contract. SEH scope-table address
 * stores are elided with per-site comments; FS[0] pointer shuffles are kept
 * via the w3-engine-wave convention anchor.
 *
 * Integration notes:
 *  - FUN_0041b3fc is transcribed with its real 2-arg signature (self, item);
 *    w7_seam.c carries a placeholder `void FUN_0041b3fc(void) {}` that must
 *    die at integration (signature conflict).
 *  - The preamble declares FUN_00407cf0 with 2 params, but its real body
 *    (00407cf0_FUN_00407cf0.c, body 00407cf0-00407cf5) is 3-arg
 *    (*param_3 = param_1; param_3[1] = param_2). Call sites here go through
 *    a locally-typed function pointer; the preamble extern should be fixed
 *    to 3 args at integration.
 *  - FUN_0041b1b0 reads [caller_EBP+4] (Delphi ReturnAddress helper); C has
 *    no EBP access, so the enclosing frame pointer is an explicit parameter.
 */

#include <stdint.h>

/* --- part-local externs (not in w10b_preamble.h) --------------------- */
/* 00404a00_FUN_00404a00.c: instance allocator; decompile shows
 * (undefined4 vmt, char flag) with the result recovered by callers from
 * EAX (call site FUN_0042268c stores the full 32-bit result). */
extern void *FUN_00404a00(void *param_1, char param_2);            /* part-local extern */
/* 00404a30_FUN_00404a30.c: TObject.Free — 1-arg (*param_1 != 0 → vmt[-4](1)). */
extern void FUN_00404a30(void *param_1);                           /* part-local extern */
/* 0040efd8_FUN_0040efd8.c: Delphi raise helper. Its own decompile shows a
 * 5-param signature; the call site in FUN_00421d14 passes 3 register args
 * (Ghidra register-arg mismatch) — call sites use the 3-arg cast; the
 * 5-param definition above is authoritative. */
/* 00422c18_FUN_00422c18.c: (int, char). */
extern void FUN_00422c18(int32_t param_1, char param_2);           /* part-local extern */
/* 00422bc8_FUN_00422bc8.c: (int, undefined4, char). */
extern void FUN_00422bc8(int32_t param_1, uint32_t param_2, char param_3); /* part-local extern */
/* vmt pointer referenced by FUN_0042268c (TList class). */
extern void *PTR_vmt_TList_00418ccc;                               /* part-local extern */

/* --- prototypes for batch callees defined later in this file --------- */
void FUN_00421e45(void *saved_fs);                                  /* 0x00421e45 */
static void FUN_00421e97(uint32_t listObj, uint32_t *itemSlot, void *saved_fs); /* 0x00421e97 */
void FUN_00422744(int32_t *param_1, int32_t param_2);               /* 0x00422744 */

/* FUN_00419de0 @ 0x00419de0 (body 00419de0-00419df7, 24 bytes) */
void FUN_00419de0(uint32_t param_1, uint32_t param_2, void *param_3)
{
  /* real FUN_00407cf0 is 3-arg (see file header note); preamble extern is
   * 2-arg, so call through a locally-typed pointer. */
  ((void (*)(uint32_t, uint32_t, void *))FUN_00407cf0)(param_1, param_2, param_3);
  return;
}

/* FUN_0041b100 @ 0x0041b100 (body 0041b100-0041b132, 51 bytes)
 * TList.Add: param_1[1]=FItems, param_1[2]=FCount, param_1[3]=FCapacity. */
int FUN_0041b100(int32_t *param_1, int32_t param_2)
{
  int iVar1;

  iVar1 = param_1[2];
  if (iVar1 == param_1[3]) {
    /* (**(code **)*param_1)() — decompile shows no args (register args
     * dropped by Ghidra); transcribed literally. */
    (*(void (**)(void))(uintptr_t)*(int32_t *)param_1)();
  }
  *(int32_t *)(uintptr_t)(param_1[1] + iVar1 * 4) = param_2;
  param_1[2] = param_1[2] + 1;
  if (param_2 != 0) {
    (*(void (**)(int32_t *, int32_t, int32_t))(uintptr_t)(*(int32_t *)param_1 + 4))(
        param_1, param_2, 0);
  }
  return iVar1;
}

/* FUN_0041b1b0 @ 0x0041b1b0 (body 0041b1b0-0041b1b3, 4 bytes)
 * Delphi ReturnAddress helper: `mov eax,[ebp+4]` — reads the return address
 * stored in the enclosing method's EBP frame. unaff_EBP in the decompile is
 * the caller's frame pointer; modeled as an explicit parameter (contract
 * unaff_EBP rule). Sole corpus caller: TAppExtensionList__vmt3 (0x0041b1b4,
 * out of batch) must pass its enclosing frame. */
uint32_t FUN_0041b1b0(void *caller_ebp)
{
  return *(uint32_t *)((char *)caller_ebp + 4);
}

/* FUN_0041b2bc @ 0x0041b2bc (body 0041b2bc-0041b2da, 31 bytes) — TList.IndexOf */
int FUN_0041b2bc(int32_t param_1, int32_t param_2)
{
  int iVar1;

  for (iVar1 = 0;
      (iVar1 < *(int32_t *)(uintptr_t)(param_1 + 8) &&
       (param_2 != *(int32_t *)(uintptr_t)(*(int32_t *)(uintptr_t)(param_1 + 4) + iVar1 * 4)));
      iVar1 = iVar1 + 1) {
  }
  if (iVar1 == *(int32_t *)(uintptr_t)(param_1 + 8)) {
    iVar1 = -1;
  }
  return iVar1;
}

/* FUN_0041b3fc @ 0x0041b3fc (body 0041b3fc-0041b41a, 31 bytes)
 * TList.Remove: real 2-arg signature (self, item) — the decompile dropped
 * the item register arg at both this call and its FUN_0041b2bc call (see
 * file header note; the w7_seam.c placeholder stub must be dropped). */
int FUN_0041b3fc(uint32_t param_1, int32_t param_2)
{
  int iVar1;

  iVar1 = FUN_0041b2bc((int32_t)param_1, param_2);
  if (-1 < iVar1) {
    FUN_0041b14c((void *)(uintptr_t)param_1, iVar1);
  }
  return iVar1;
}

/* FUN_00421cc8 @ 0x00421cc8 (body 00421cc8-00421cd3, 12 bytes) */
void FUN_00421cc8(void)
{
  ResetEvent(DAT_005932d0);
  return;
}

/* FUN_00421cd4 @ 0x00421cd4 (body 00421cd4-00421ced, 26 bytes) */
void FUN_00421cd4(DWORD param_1)
{
  DWORD DVar1;

  DVar1 = WaitForSingleObject(DAT_005932d0, param_1);
  if (DVar1 == 0) {
    FUN_00421cc8();
  }
  return;
}

/* FUN_00421d14 @ 0x00421d14 (body 00421d14-00421e1d, 266 bytes)
 * Delphi CheckSynchronize-style routine. The uStack_30/uStackY_3c slots and
 * pcStack_2c thunk stores are Delphi SEH scaffolding: scope-table address
 * stores are elided below; the FS[0] shuffles are kept. FUN_00421e97 reads
 * this frame's [ebp-0xc] (LVar3) and [ebp-8] slots, so it is invoked as the
 * parameterized static helper (contract unaff_EBP rule). */
void FUN_00421d14(int32_t param_1)
{
  int32_t fs_parent = 0;
  void **in_FS_OFFSET = (void **)&fs_parent;
  bool bVar1;
  DWORD DVar2;
  LONG LVar3;          /* [ebp-0xc] */
  uint32_t uStack_8;   /* [ebp-8]: item slot written by FUN_00421e97 */
  void *uStackY_3c;
  void *uStack_30;

  DVar2 = GetCurrentThreadId();
  if (DVar2 != *(DWORD *)PTR_DAT_0058fca0) {
    GetCurrentThreadId(); /* decompile: result unused (EAX priming for the raise path) */
    /* pcStack_2c = 0; uStack_30 = 0x421d52 — SEH scope-table bookkeeping elided */
    /* 3-arg call form per decompile; the definition (p1) carries Ghidra's
     * extra register params, so call through the 3-arg type. */
    ((void (*)(void *, int, void *))FUN_0040efd8)(PTR_vmt_EThread_00419964, 1, PTR_PTR_0058f940);
    /* uStack_30 = 0x421d57 — SEH scope-table bookkeeping elided */
    ((int (*)(void))FUN_004052a4)(); /* decompile: 0-arg call; preamble extern is 2-arg */
  }
  if (param_1 < 1) {
    FUN_00421cc8();
  }
  else {
    FUN_00421cd4((DWORD)param_1);
  }
  /* pcStack_2c = 0x421d78 — SEH scope-table bookkeeping elided */
  EnterCriticalSection((LPCRITICAL_SECTION)&DAT_005932e8);
  /* pcStack_2c = thunk_FUN_004051c4 — SEH bookkeeping elided */
  uStack_30 = *in_FS_OFFSET;
  *in_FS_OFFSET = (void *)&uStack_30;
  /* uStackY_3c = 0x421d94 — SEH scope-table bookkeeping elided */
  LVar3 = InterlockedExchange(&DAT_00589ba8, 0);
  uStackY_3c = *in_FS_OFFSET;
  *in_FS_OFFSET = (void *)&uStackY_3c;
  if ((LVar3 == 0) || (*(int32_t *)(uintptr_t)(LVar3 + 8) < 1)) {
    bVar1 = false;
  }
  else {
    bVar1 = true;
  }
  if (bVar1) {
    /* decompile: FUN_00421e97(); the helper receives this frame's [ebp-0xc]
     * value (LVar3), the [ebp-8] slot, and the saved-FS slot content that
     * FUN_00421e97's in_stack_00000000 aliases. */
    FUN_00421e97((uint32_t)LVar3, &uStack_8, uStackY_3c);
    return;
  }
  *in_FS_OFFSET = uStackY_3c;
  /* decompile: FUN_00404a30(LVar3, uStackY_3c, &stack0xfffffffc) — 2nd/3rd
   * args are Ghidra stack artifacts; FUN_00404a30 (TObject.Free) is 1-arg. */
  FUN_00404a30((void *)(uintptr_t)LVar3);
  return;
}

/* FUN_00421e45 @ 0x00421e45 (body 00421e45-00421e5c, 24 bytes)
 * Delphi exception epilogue + re-enter: restores FS[0] from the caller-
 * supplied saved value (decompile in_stack_00000000, incoming stack slot —
 * modeled as explicit parameter; sole caller is FUN_00421e97), installs the
 * next scope table (puStack00000008 = &DAT_00421e64 — SEH scope-table
 * bookkeeping elided), then takes the critical section. */
void FUN_00421e45(void *saved_fs)
{
  int32_t fs_parent = 0;
  void **in_FS_OFFSET = (void **)&fs_parent;

  *in_FS_OFFSET = saved_fs;
  EnterCriticalSection((LPCRITICAL_SECTION)&DAT_005932e8);
  return;
}

/* FUN_00421e97 @ 0x00421e97 (body 00421e97-00421eb9, 35 bytes)
 * unaff_EBP: caller FUN_00421d14's frame — [ebp-0xc] holds its LVar3 (the
 * InterlockedExchange result, the sync-list object), [ebp-8] its popped-
 * item slot. Modeled per contract as a static helper taking those values as
 * parameters. in_stack_00000000 is the caller's saved-FS value (used in the
 * empty-list branch FS restore); in_stack_00000008 only fed a Ghidra-
 * reconstructed extra arg of the 1-arg FUN_00404a30 call — dropped. */
void FUN_00421e97(uint32_t listObj, uint32_t *itemSlot, void *saved_fs)
{
  int32_t fs_parent = 0;
  void **in_FS_OFFSET = (void **)&fs_parent;
  uint32_t uVar1;
  int32_t vmt;         /* **(int **)(unaff_EBP + -8) */
  void *uStackY_18;
  void *uStackY_c;

  if (*(int32_t *)(uintptr_t)(listObj + 8) < 1) {
    *in_FS_OFFSET = saved_fs;
    /* decompile: FUN_00404a30(listObj, in_stack_00000000, in_stack_00000008)
     * — extra args are Ghidra stack artifacts; FUN_00404a30 is 1-arg. */
    FUN_00404a30((void *)(uintptr_t)listObj);
    return;
  }
  uVar1 = (uint32_t)FUN_0041b260((void *)(uintptr_t)listObj, 0);
  *itemSlot = uVar1;
  FUN_0041b14c((void *)(uintptr_t)listObj, 0);
  /* pcStackY_8 = 0x421ded — SEH scope-table bookkeeping elided */
  LeaveCriticalSection((LPCRITICAL_SECTION)&DAT_005932e8);
  /* pcStackY_8 = thunk_FUN_004051c4 — SEH bookkeeping elided */
  uStackY_c = *in_FS_OFFSET;
  *in_FS_OFFSET = (void *)&uStackY_c;
  /* pcStackY_14 = thunk_FUN_00404f10 — SEH bookkeeping elided */
  uStackY_18 = *in_FS_OFFSET;
  *in_FS_OFFSET = (void *)&uStackY_18;
  /* (**(code **)(**(int **)(unaff_EBP + -8) + 8))
   *   (*(undefined4 *)(**(int **)(unaff_EBP + -8) + 0xc));
   * vmt = first dword of the popped item; dispatch vmt[2] with vmt[3]. */
  vmt = *(int32_t *)(uintptr_t)*itemSlot;
  (*(void (**)(uint32_t))(uintptr_t)(vmt + 8))(*(uint32_t *)(uintptr_t)(vmt + 0xc));
  *in_FS_OFFSET = uStackY_18;
  /* decompile: FUN_00421e45(0, uStackY_18, unaff_EBP) — uStackY_18 is the
   * FS-carrying value; the other args are register/stack artifacts. */
  FUN_00421e45(uStackY_18);
  return;
}

/* FUN_0042268c @ 0x0042268c (body 0042268c-004226b6, 43 bytes)
 * Owner-list add: lazily create the TList at [param_1+0x10], add param_2,
 * and set param_2's owner field (+4). */
void FUN_0042268c(int32_t param_1, int32_t param_2)
{
  uint32_t uVar1;

  if (*(int32_t *)(uintptr_t)(param_1 + 0x10) == 0) {
    uVar1 = (uint32_t)(uintptr_t)FUN_00404a00(PTR_vmt_TList_00418ccc, 1);
    *(uint32_t *)(uintptr_t)(param_1 + 0x10) = uVar1;
  }
  FUN_0041b100((int32_t *)(uintptr_t)*(uint32_t *)(uintptr_t)(param_1 + 0x10), param_2);
  *(int32_t *)(uintptr_t)(param_2 + 4) = param_1;
  return;
}

/* FUN_004226b8 @ 0x004226b8 (body 004226b8-004226dc, 37 bytes)
 * Owner-list remove: clear param_2's owner field, remove param_2 from the
 * list at [param_1+0x10]; free the list when it empties. */
void FUN_004226b8(int32_t param_1, int32_t param_2)
{
  *(uint32_t *)(uintptr_t)(param_2 + 4) = 0;
  /* decompile shows a 1-arg call; FUN_0041b3fc's real signature is 2-arg
   * (self, item) — the item register arg (param_2) was dropped by Ghidra. */
  FUN_0041b3fc(*(uint32_t *)(uintptr_t)(param_1 + 0x10), param_2);
  if (*(int32_t *)(uintptr_t)(*(int32_t *)(uintptr_t)(param_1 + 0x10) + 8) == 0) {
    /* decompile: FUN_00404a30() with no args — the object register arg (the
     * emptied list) was dropped; FUN_00404a30 (TObject.Free) is 1-arg. */
    FUN_00404a30((void *)(uintptr_t)*(uint32_t *)(uintptr_t)(param_1 + 0x10));
    *(uint32_t *)(uintptr_t)(param_1 + 0x10) = 0;
  }
  return;
}

/* FUN_004226e0 @ 0x004226e0 (body 004226e0-00422742, 99 bytes)
 * Component insert path: detach from a previous owner, notify the container
 * vmt+0x20 slot, register with the new owner's list, flag update, optional
 * child propagation, then the vmt+0x10 slot notification. */
void FUN_004226e0(int32_t *param_1, int32_t param_2)
{
  /* decompile: FUN_00404c2c(param_2, param_1) — 2 register args; preamble
   * extern is 3-arg (engine_seam.c), so call through a locally-typed
   * pointer (Ghidra register-arg mismatch — noted at integration). */
  ((void (*)(void *, void *))FUN_00404c2c)((void *)(uintptr_t)param_2, param_1);
  if (*(int32_t *)(uintptr_t)(param_2 + 4) != 0) {
    FUN_00422744((int32_t *)(uintptr_t)*(int32_t *)(uintptr_t)(param_2 + 4), param_2);
  }
  (*(void (**)(int32_t *, int32_t, int32_t, uint32_t))(
      (char *)(uintptr_t)*(int32_t *)param_1 + 0x20))(param_1, param_2, 0,
      *(uint32_t *)(uintptr_t)(param_2 + 8));
  FUN_0042268c((int32_t)(uintptr_t)param_1, param_2);
  FUN_00422c18(param_2, 1);
  if ((*(uint8_t *)(param_1 + 7) & 0x10) != 0) {
    FUN_00422bc8(param_2, 1, 1);
  }
  (*(void (**)(int32_t *, int32_t, int32_t))(
      (char *)(uintptr_t)*(int32_t *)param_1 + 0x10))(param_1, param_2, 0);
  return;
}

/* FUN_00422744 @ 0x00422744 (body 00422744-00422779, 54 bytes)
 * Component removal path: notify container vmt+0x20 and vmt+0x10 slots,
 * clear flag via FUN_00422c18, then owner-list removal. */
void FUN_00422744(int32_t *param_1, int32_t param_2)
{
  (*(void (**)(int32_t *, int32_t, uint32_t, int32_t))(
      (char *)(uintptr_t)*(int32_t *)param_1 + 0x20))(param_1, param_2,
      *(uint32_t *)(uintptr_t)(param_2 + 8), 0);
  (*(void (**)(int32_t *, int32_t, int32_t))(
      (char *)(uintptr_t)*(int32_t *)param_1 + 0x10))(param_1, param_2, 1);
  FUN_00422c18(param_2, 0);
  FUN_004226b8((int32_t)(uintptr_t)param_1, param_2);
  return;
}
/* w10b_p3.c — wave 10 tail batch B, part 3.
 * Transcribed from decompile/out/decompiled/ (Ghidra C output), C99.
 *
 * Functions in this part (source -> definition order):
 *   0x00422b38, 0x00422b64, 0x00422c18, 0x004500c4, 0x004500f8, 0x00450154,
 *   0x004503ac, 0x00451bdc, 0x00451c10, 0x00453200, 0x004535f0.
 *
 * NOTE (stale preamble prototypes): the shared w10b_preamble.h declares
 * FUN_0041b1ec / FUN_00405bd0 / FUN_00405988 / FUN_00405e58 with fewer
 * parameters than their own decompiled bodies (Delphi register-ABI calls;
 * e.g. decompiled FUN_0041b1ec is (undefined4,undefined4,undefined4) while
 * the preamble says (void*,int32_t)). Those calls are routed through
 * explicit function-pointer casts below — same callee address, same
 * argument list as the decompile — so each part file compiles standalone.
 * Integration should reconcile the preamble prototypes with the decompiled
 * bodies and drop the casts.
 */
/* (w10b_preamble.h is injected by the build's -include flag; do not
 * #include it here — it has no include guards.) */

/* --- part-local externs (not in w10b_preamble.h; cited to decompiles) --- */
extern void *PTR_vmt_TList_00418ccc;  /* cited: FUN_00422b38 / FUN_0041b260 decompiles */
extern void *PTR_PTR_0058fa78;       /* cited: FUN_00422b38 / FUN_0041b260 decompiles */
extern uint16_t DAT_0059353a;        /* cited: FUN_004500f8 decompile (ATOM compare, WORD-sized) */
extern int FUN_0040fcb0(const char *param_1, const char *param_2);       /* 0x0040fcb0 (def above) */
extern int FUN_00458420(int32_t param_1, uint32_t param_2,
                        uint8_t param_3, char param_4, char param_5); /* 0x00458420 (def below) */

/* part-local Win32 type aliases not in the preamble */
typedef uint16_t ATOM;        /* WORD atom */
typedef const char *LPCSTR;

/* in-batch forward declaration (called before its definition) */
void FUN_00453200(int32_t *param_1, int32_t *param_2, int32_t *param_3);

/* FUN_00422b38 @ 0x00422b38 (body 00422b38-00422b62, 43 bytes)
 * Ghidra types it void, but the recursive caller FUN_00422bc8 consumes
 * the returned child (EAX passthrough of FUN_0041b260's result). */
uint32_t FUN_00422b38(int param_1, uint32_t param_2)
{
  if (*(int *)(param_1 + 0x10) == 0) {
    /* preamble prototype for FUN_0041b1ec is stale (real decompile:
     * (undefined4,undefined4,undefined4)); exact-arity cast call. */
    ((int (*)(void *, void *, int32_t))FUN_0041b1ec)(
        PTR_vmt_TList_00418ccc, PTR_PTR_0058fa78, (int32_t)param_2);
  }
  return (uint32_t)(uintptr_t)
    FUN_0041b260((void *)(*(uint32_t *)(param_1 + 0x10)), (int32_t)param_2);
}

/* FUN_00422b64 @ 0x00422b64 (body 00422b64-00422b71, 14 bytes) */
uint32_t FUN_00422b64(int param_1)
{
  if (*(int *)(param_1 + 0x10) != 0) {
    return *(uint32_t *)(*(int *)(param_1 + 0x10) + 8);
  }
  return 0;
}

/* FUN_00422c18 @ 0x00422c18 (body 00422c18-00422c5d, 70 bytes) */
void FUN_00422c18(int param_1, char param_2)
{
  int iVar1;
  int *piVar2;
  uint8_t auStack_10c[256];

  iVar1 = *(int *)(param_1 + 4);
  if (iVar1 != 0) {
    /* preamble prototype for FUN_00405bd0 is stale (real decompile:
     * (undefined1 *dest, int src, int maxlen)); exact-arity cast call. */
    ((void (*)(uint8_t *, int32_t, int32_t))FUN_00405bd0)(
        auStack_10c, (int32_t)(*(uint32_t *)(param_1 + 8)), 0xff);
    piVar2 = (int *)(uintptr_t)FUN_00404d04((uint32_t)iVar1,
                                            (int32_t)(uintptr_t)auStack_10c);
    if (piVar2 != (int *)0) {
      if (param_2 == '\0') {
        *piVar2 = 0;
      }
      else {
        *piVar2 = param_1;
      }
    }
  }
  return;
}

/* FUN_00422bc8 @ 0x00422bc8 (body 00422bc8-00422c16, 79 bytes)
 * Sets/clears the enabled bit (0x10) in the control's flag word at +0x1c
 * from param_2's low byte, then recursively propagates to every child
 * (FUN_00422b64 count / FUN_00422b38 child fetch) when param_3 is set. */
void FUN_00422bc8(int param_1, uint32_t param_2, char param_3)
{
  int iVar1;
  uint32_t uVar2;
  int iVar3;

  if ((char)param_2 == '\0') {
    *(uint16_t *)(uintptr_t)(param_1 + 0x1c) =
      (uint16_t)(*(uint16_t *)(uintptr_t)(param_1 + 0x1c) & 0xffef);
  }
  else {
    *(uint16_t *)(uintptr_t)(param_1 + 0x1c) =
      (uint16_t)(*(uint16_t *)(uintptr_t)(param_1 + 0x1c) | 0x10);
  }
  if (param_3 != '\0') {
    iVar1 = (int)FUN_00422b64(param_1);
    if (-1 < iVar1 + -1) {
      iVar3 = 0;
      do {
        uVar2 = FUN_00422b38(param_1, (uint32_t)iVar3);
        FUN_00422bc8((int)(uintptr_t)uVar2, param_2, 1);
        iVar3 = iVar3 + 1;
        iVar1 = iVar1 + -1;
      } while (iVar1 != 0);
    }
  }
  return;
}

/* FUN_004500c4 @ 0x004500c4 (body 004500c4-004500f4, 49 bytes) */
LRESULT FUN_004500c4(HWND param_1, uint32_t param_2, DWORD param_3)
{
  DWORD DVar1;
  LRESULT LVar2;
  DWORD local_8;

  local_8 = param_3;
  DVar1 = GetWindowThreadProcessId(param_1, &local_8);
  if (DVar1 != 0) {
    DVar1 = GetCurrentProcessId();
    if (DVar1 == local_8) {
      LVar2 = SendMessageA(param_1, (UINT)(uintptr_t)DAT_00593544, 0, 0);
      return LVar2;
    }
  }
  return 0;
}

/* FUN_004500f8 @ 0x004500f8 (body 004500f8-00450151, 90 bytes) */
HANDLE FUN_004500f8(HWND param_1, uint32_t param_2, DWORD param_3)
{
  ATOM AVar1;
  DWORD DVar2;
  LPCSTR lpString;
  HANDLE pvVar3;
  DWORD local_c;

  pvVar3 = (HANDLE)0;
  if (param_1 != (HWND)0) {
    local_c = param_3;
    DVar2 = GetWindowThreadProcessId(param_1, &local_c);
    if (DVar2 != 0) {
      DVar2 = GetCurrentProcessId();
      if (DVar2 == local_c) {
        /* preamble prototype for FUN_00405df8 is stale (real decompile:
         * undefined * FUN_00405df8(undefined *)); exact-arity cast call. */
        lpString = (LPCSTR)(void *)((uint8_t * (*)(uint32_t))FUN_00405df8)(
            (uint32_t)(uintptr_t)DAT_00593540);
        AVar1 = (ATOM)(uintptr_t)GlobalFindAtomA(lpString);
        if (AVar1 == DAT_0059353a) {
          pvVar3 = GetPropA(param_1, (LPCSTR)(uintptr_t)(uint32_t)DAT_0059353a);
        }
        else {
          /* 1-arg call in decompile (Delphi register ABI: remaining params
           * carry garbage); exact-arity cast call. */
          pvVar3 = (HANDLE)(uintptr_t)((LRESULT (*)(HWND))FUN_004500c4)(param_1);
        }
      }
    }
  }
  return pvVar3;
}

/* FUN_00450154 @ 0x00450154 (body 00450154-00450180, 45 bytes) */
void FUN_00450154(uint32_t param_1)
{
  int iVar1;

  /* 1-arg call in decompile; exact-arity cast call. */
  iVar1 = (int)(uintptr_t)((HANDLE (*)(uint32_t))FUN_004500f8)(param_1);
  if ((iVar1 == 0) &&
      (*(uint16_t *)((uintptr_t)&DAT_00593528 + 2) != 0)) {  /* DAT_00593528._2_2_ */
    ((void (*)(void *, uint32_t))DAT_00593528)(DAT_0059352c, param_1);
  }
  return;
}

/* FUN_004503ac @ 0x004503ac (body 004503ac-004503e3, 56 bytes) */
void FUN_004503ac(uint32_t param_1, uint32_t param_2)
{
  int iVar1;

  iVar1 = FUN_0040fcb0((const char *)(uintptr_t)&DAT_004503ec,
                       (const char *)(uintptr_t)param_1);
  if (iVar1 == 0) {
    /* preamble prototype for FUN_00405988 is stale (real decompile:
     * (int *obj, int item)); exact-arity cast call. */
    ((void (*)(int32_t, int32_t))FUN_00405988)((int32_t)param_2, (int32_t)param_1);
  }
  else {
    /* preamble prototype for FUN_00405e58 is stale (real decompile:
     * (int, int, int, undefined4)); exact-arity cast call. */
    ((void (*)(int32_t, int32_t, int32_t, uint32_t))FUN_00405e58)(
        (int32_t)param_1, iVar1 + 1, 0x7fffffff, param_2);
  }
  return;
}

/* FUN_00451bdc @ 0x00451bdc (body 00451bdc-00451c0d, 50 bytes) */
int FUN_00451bdc(POINT *param_1)
{
  HWND hWnd;
  int iVar1;

  hWnd = WindowFromPoint(*param_1);
  iVar1 = 0;
  while ((hWnd != (HWND)0 &&
          (iVar1 = (int)(uintptr_t)((HANDLE (*)(HWND))FUN_004500f8)(hWnd),
           iVar1 == 0))) {
    hWnd = GetParent(hWnd);
  }
  return iVar1;
}

/* FUN_00451c10 @ 0x00451c10 (body 00451c10-00451c58, 73 bytes) */
int FUN_00451c10(uint32_t param_1, uint32_t param_2)
{
  int iVar1;
  int iVar2;
  int iVar3;
  uint32_t uVar4;
  uint32_t uVar5;
  uint8_t local_18[8];

  iVar1 = FUN_00451bdc((POINT *)(uintptr_t)param_1);
  iVar3 = 0;
  if (iVar1 != 0) {
    uVar5 = 0;
    uVar4 = 0;
    /* 5-arg call in decompile while FUN_00453200's own body takes 3
     * (trailing uVar4/uVar5 are leftover register args Ghidra materialized
     * as 0); exact-arity cast call preserves the decompiled arg list. */
    ((void (*)(int32_t *, int32_t *, int32_t *, int32_t, int32_t))FUN_00453200)(
        (int32_t *)(uintptr_t)iVar1, (int32_t *)(uintptr_t)param_1,
        (int32_t *)(void *)local_18, (int32_t)uVar4, (int32_t)uVar5);
    iVar2 = FUN_00458420((int32_t)iVar1, (uint32_t)(uintptr_t)local_18,
                         (uint8_t)param_2, (int8_t)uVar4, (int8_t)uVar5);
    iVar3 = iVar1;
    if (iVar2 != 0) {
      iVar3 = iVar2;
    }
  }
  return iVar3;
}

/* FUN_00453200 @ 0x00453200 (body 00453200-0045322b, 44 bytes) */
void FUN_00453200(int32_t *param_1, int32_t *param_2, int32_t *param_3)
{
  int32_t iStack_14[2];  /* iStack_10 == iStack_14[1]: Delphi var POINT out-param
                          * written as 8 bytes starting at -0x14 */

  (*(void (**)(int32_t *, int32_t *))((char *)(uintptr_t)*(uint32_t *)param_1 + 0x40))(
      param_1, iStack_14);
  *param_3 = *param_2 - iStack_14[0];
  param_3[1] = param_2[1] - iStack_14[1];
  return;
}

/* FUN_004535f0 @ 0x004535f0 (body 004535f0-00453625, 54 bytes) */
void FUN_004535f0(int32_t *param_1, char param_2)
{
  if (param_2 != *(char *)((char *)param_1 + 0x57)) {
    /* 1-arg call in decompile while FUN_00404c2c's own body takes 3
     * (Delphi register ABI); exact-arity cast call. */
    ((void (*)(int32_t *))FUN_00404c2c)(param_1);
    *(char *)((char *)param_1 + 0x57) = param_2;
    /* preamble prototype for FUN_00454990 is stale (real decompile:
     * (int, undefined4, undefined4, undefined4)); exact-arity cast call. */
    ((int32_t (*)(int32_t *, int32_t, int32_t, int32_t))FUN_00454990)(
        param_1, 0xb00b, (int32_t)param_2, 0);
    (*(void (**)(void))((char *)(uintptr_t)*(uint32_t *)param_1 + 0x5c))();
  }
  return;
}
/* w10b_p4.c — wave 10, tail batch B, part 4 (0x00458354..0x0046a9d8).
 * Transcribed from decompile/out/decompiled/. C99.
 *
 * Conventions (as in the sibling parts, e.g. w10b_p5.c):
 * - Byte-scaled derefs: `(uintptr_t)` casts where the decompile does
 *   int-typed address arithmetic; int*-indexed fields kept as
 *   int*-indexed (identical byte offsets).
 * - EAX passthrough: a result-less call immediately followed by a
 *   no-argument call is transcribed as one nested call (the x86 call
 *   passes the first call's EAX straight through), per w10b_p5.c.
 * - Register-garbage extra/missing call-site arguments
 *   (extraout_ECX/EDX artifacts, unspecified stack args) are dropped or
 *   defaulted via a matching function-pointer cast, with a note.
 */

/* --- part-local externs --------------------------------------------- */
/* part-local extern; per 0x00419de0's own decompile
 * (`void FUN_00419de0(undefined4, undefined4, undefined4)`); the first
 * two carry signed pixel deltas at this call site. */
extern void FUN_00419de0(uint32_t param_1, uint32_t param_2, void *param_3); /* def above */
/* part-local externs; per w10b_p5.c definitions (shared list/accessor
 * layer, 0x0046e29c..0x0046f5a4): */
extern uint32_t FUN_0046e5f0(int32_t param_1, uint32_t param_2); /* list.Get */
extern int32_t  FUN_0046e604(int32_t param_1);                   /* list.Count */
extern void     FUN_0046f580(int32_t param_1);
extern uint32_t FUN_0046e29c(uint32_t param_1);
extern int32_t  FUN_0046e2b4(uint32_t param_1);
extern uint32_t FUN_0046e2d0(uint32_t param_1);
extern int32_t  FUN_0046e2e8(uint32_t param_1);
/* part-local extern; per w10b_p5.c definition (`uint32_t
 * FUN_0046f5a4(uint32_t param_1)`, its own one-arg decompile). */
extern uint32_t FUN_0046f5a4(uint32_t param_1);

/* FUN_00458354 @ 0x00458354 (body 00458354-0045841e, 203 bytes)
 * Hit-test of a control against the cursor position. param_4 aliases
 * the caller's outgoing frame: the callee reads the cursor coordinates
 * from the caller's stack slots (param_4 -4/-8/-0xc/-0xd) and, on a
 * hit, stores the control pointer at param_4 -0x14. Ghidra prints the
 * return as void, but the in-batch caller FUN_00458420 consumes the
 * return (AL) and tests it, so bVar4 is returned here. FUN_00454990's
 * preamble prototype is two-arg; the call site shows four arguments
 * (EAX=obj, EDX=0xb00a, ECX=0, stack=lParam), passed via a matching
 * cast. */
bool FUN_00458354(int32_t *param_1,uint32_t param_2,uint32_t param_3,int32_t param_4)

{
  char cVar1;
  bool bVar4;
  BOOL BVar2;
  int32_t iVar3;
  LONG LVar5;
  LONG LVar6;
  RECT local_20;
  POINT pt;
  int32_t local_10;
  int32_t local_c;
  uint32_t local_8;

  FUN_00419de0(**(int32_t **)(uintptr_t)(param_4 + -4) - param_1[0x10],
               *(int32_t *)(uintptr_t)
                 ((int32_t)*(int32_t **)(uintptr_t)(param_4 + -4) + 4) - param_1[0x11],
               &local_10);
  *(int32_t *)(uintptr_t)(param_4 + -0xc) = local_10;
  *(int32_t *)(uintptr_t)(param_4 + -8) = local_c;
  LVar6 = *(LONG *)(uintptr_t)(param_4 + -8);
  LVar5 = *(LONG *)(uintptr_t)(param_4 + -0xc);
  (*(void (**)(int32_t *, RECT *))(*(int32_t *)param_1 + 0x44))(param_1,&local_20);
  pt.y = LVar6;
  pt.x = LVar5;
  BVar2 = PtInRect(&local_20,pt);
  if (BVar2 == 0) {
    bVar4 = false;
  }
  else if (((*(uint8_t *)(param_1 + 7) & 0x10) == 0) ||
           ((*(char *)((uintptr_t)param_1 + 0x57) == '\0' &&
            ((*(uint8_t *)((uintptr_t)param_1 + 0x51) & 4) != 0)))) {
    if (*(char *)((uintptr_t)param_1 + 0x57) != '\0') {
      cVar1 = (*(char (**)(void))(*(int32_t *)param_1 + 0x50))();
      if ((cVar1 != '\0') || (*(char *)(uintptr_t)(param_4 + -0xd) != '\0')) {
        local_8 = (uint32_t)*(uint16_t *)(uintptr_t)(param_4 + -8) << 16 |
                  (uint32_t)*(uint16_t *)(uintptr_t)(param_4 + -0xc);
        iVar3 = ((int32_t (*)(void *, int32_t, int32_t, uint32_t))(void *)FUN_00454990)
                  (param_1,0xb00a,0,local_8);
        bVar4 = iVar3 != 0;
        goto LAB_00458410;
      }
    }
    bVar4 = false;
  }
  else {
    bVar4 = true;
  }
LAB_00458410:
  if (bVar4) {
    *(int32_t **)(uintptr_t)(param_4 + -0x14) = param_1;
  }
  return bVar4;
}

/* FUN_00458420 @ 0x00458420 (body 00458420-004584e1, 194 bytes)
 * Walks two child-control lists. FUN_00458354's control parameter is
 * the EAX return of the immediately preceding FUN_0041b260 call at both
 * call sites (nothing else touches EAX in between); forwarded per the
 * EAX-passthrough convention. FUN_00458354's remaining parameters
 * (EDX/ECX/outgoing frame) are unspecified at these call sites. */
int32_t FUN_00458420(int32_t param_1,uint32_t param_2,uint8_t param_3,char param_4,
                    char param_5)

{
  char cVar1;
  uint32_t uVar2;
  int32_t iVar3;
  uint32_t uVar4;
  uint32_t uVar5;
  int32_t local_18;

  local_18 = 0;
  if (((param_5 != '\0') && (*(int32_t *)(uintptr_t)(param_1 + 0x1d0) != 0)) &&
     (iVar3 = *(int32_t *)(uintptr_t)(*(int32_t *)(uintptr_t)(param_1 + 0x1d0) + 8) + -1,
      -1 < iVar3)) {
    do {
      if (param_4 != '\0') {
        uVar5 = 1;
        uVar4 = 1;
        uVar2 = (uint32_t)FUN_0041b260((void *)(uintptr_t)
                                          *(uint32_t *)(uintptr_t)(param_1 + 0x1d0),iVar3);
        local_18 = FUN_00458420((int32_t)uVar2,param_2,param_3,(char)uVar4,(char)uVar5);
      }
      if (local_18 == 0) {
        cVar1 = ((char (*)(uint32_t))(void *)FUN_00458354)
                  ((uint32_t)FUN_0041b260((void *)(uintptr_t)
                     *(uint32_t *)(uintptr_t)(param_1 + 0x1d0),iVar3));
        if (cVar1 != '\0') break;
      }
      iVar3 = iVar3 + -1;
    } while (iVar3 != -1);
  }
  if (((*(int32_t *)(uintptr_t)(param_1 + 0x1cc) != 0) && (local_18 == 0)) &&
     (iVar3 = *(int32_t *)(uintptr_t)(*(int32_t *)(uintptr_t)(param_1 + 0x1cc) + 8) + -1,
      -1 < iVar3)) {
    do {
      cVar1 = ((char (*)(uint32_t))(void *)FUN_00458354)
                ((uint32_t)FUN_0041b260((void *)(uintptr_t)
                   *(uint32_t *)(uintptr_t)(param_1 + 0x1cc),iVar3));
      if (cVar1 != '\0') {
        return 0;
      }
      iVar3 = iVar3 + -1;
    } while (iVar3 != -1);
  }
  return local_18;
}

/* FUN_0045b3d0 @ 0x0045b3d0 (body 0045b3d0-0045b3f3, 36 bytes)
 * The recursive call shows no argument in the decompile; EAX (param_1)
 * is untouched since entry, so param_1 is forwarded. */
void FUN_0045b3d0(int32_t *param_1)

{
  if (param_1[0x6d] == 0) {
    if (param_1[0xc] != 0) {
      FUN_0045b3d0(param_1);
    }
    (*(void (**)(void))(*(int32_t *)param_1 + 0x98))();
  }
  return;
}

/* FUN_0045b794 @ 0x0045b794 (body 0045b794-0045b79e, 11 bytes) */
bool FUN_0045b794(int32_t param_1)

{
  return *(int32_t *)(uintptr_t)(param_1 + 0x1b4) != 0;
}

/* FUN_004643dc @ 0x004643dc (body 004643dc-0046443a, 95 bytes)
 * The guarded block runs on FUN_00405d44's Boolean return (in_ZF is the
 * test of the result). FUN_00404be0 and FUN_00405988: the preamble's
 * prototypes are one-arg; the callees' own decompiles are two-arg, so
 * the calls pass exactly the two arguments the decompile shows, via
 * matching casts. */
void FUN_004643dc(int32_t *param_1,uint32_t param_2)

{
  int32_t *piVar1;
  int32_t iVar2;
  int32_t iVar3;

  if (FUN_00405d44(param_2,param_1[0x1f]) != 0) {
    iVar2 = *(int32_t *)(uintptr_t)(param_1[0x14] + 8);
    if (-1 < iVar2 + -1) {
      iVar3 = 0;
      do {
        piVar1 = (int32_t *)((int32_t *(*)(void *, uint32_t))(void *)FUN_00404be0)
                   ((void *)(uintptr_t)*(uint32_t *)(uintptr_t)
                      (*(int32_t *)(uintptr_t)(param_1[0x14] + 4) + iVar3 * 4),
                    (uint32_t)(uintptr_t)PTR_orphan_00463738_004636ec);
        if (piVar1 != (int32_t *)0x0) {
          (*(void (**)(int32_t *, uint32_t))(*(int32_t *)piVar1 + 0x68))(piVar1,param_2);
        }
        iVar3 = iVar3 + 1;
        iVar2 = iVar2 + -1;
      } while (iVar2 != 0);
    }
    ((int32_t (*)(int32_t *, int32_t))(void *)FUN_00405988)(param_1 + 0x1f,(int32_t)param_2);
    (*(void (**)(void))(*(int32_t *)param_1 + 0x30))();
  }
  return;
}

/* FUN_00468c8c @ 0x00468c8c (body 00468c8c-00468caa, 31 bytes) */
int32_t FUN_00468c8c(int32_t param_1)

{
  if (((*(uint8_t *)(uintptr_t)(param_1 + 0x1c) & 0x10) != 0) &&
      (*(int32_t *)(uintptr_t)(param_1 + 0x30) != 0)) {
    return (int32_t)(int16_t)((uint32_t)*(uint32_t *)(uintptr_t)(param_1 + 0x18) >> 0x10);
  }
  return *(int32_t *)(uintptr_t)(param_1 + 0x40);
}

/* FUN_00468cac @ 0x00468cac (body 00468cac-00468cc7, 28 bytes) */
int32_t FUN_00468cac(int32_t param_1)

{
  if (((*(uint8_t *)(uintptr_t)(param_1 + 0x1c) & 0x10) != 0) &&
      (*(int32_t *)(uintptr_t)(param_1 + 0x30) != 0)) {
    return (int32_t)*(int16_t *)(uintptr_t)(param_1 + 0x18);
  }
  return *(int32_t *)(uintptr_t)(param_1 + 0x44);
}

/* FUN_0046a1f0 @ 0x0046a1f0 (body 0046a1f0-0046a28f, 160 bytes)
 * Looks up a list entry whose +4 field equals the result of the
 * PTR_DAT_0058f780 virtual call, first in DAT_005935bc, then after a
 * FUN_0046f580 refresh, again in DAT_005935bc. The decompile's four-arg
 * FUN_0046e5f0 call forms carry ECX/EDX register artifacts
 * (extraout_ECX); the callee's own two-arg signature (body
 * 0046e5f0-0046e602) takes only the list and index, so the calls are
 * transcribed two-arg. FUN_0045b3f4's preamble prototype is two-arg;
 * the call site shows four arguments, passed via a matching cast. */
uint32_t FUN_0046a1f0(uint32_t param_1,uint32_t param_2,uint32_t param_3)

{
  uint32_t uVar1;
  int32_t iVar2;
  int32_t iVar3;
  int32_t iVar4;
  int32_t iVar6;

  uVar1 = ((uint32_t (*)(uint32_t, uint32_t, uint32_t, uint32_t))(void *)FUN_0045b3f4)
            (param_1,param_2,param_3,2);
  iVar2 = (*(int32_t (**)(void))(*(void **)PTR_DAT_0058f780))();
  iVar3 = FUN_0046e604((int32_t)(uintptr_t)DAT_005935bc);
  if (-1 < iVar3 + -1) {
    iVar6 = 0;
    do {
      iVar4 = (int32_t)FUN_0046e5f0((int32_t)(uintptr_t)DAT_005935bc,(uint32_t)iVar6);
      if (iVar2 == *(int32_t *)(uintptr_t)(iVar4 + 4)) {
        uVar1 = FUN_0046e5f0((int32_t)(uintptr_t)DAT_005935bc,(uint32_t)iVar6);
        return uVar1;
      }
      iVar6 = iVar6 + 1;
      iVar3 = iVar3 + -1;
    } while (iVar3 != 0);
  }
  FUN_0046f580((int32_t)(uintptr_t)DAT_005935bc);
  iVar3 = FUN_0046e604((int32_t)(uintptr_t)DAT_005935bc);
  if (-1 < iVar3 + -1) {
    iVar6 = 0;
    do {
      iVar4 = (int32_t)FUN_0046e5f0((int32_t)(uintptr_t)DAT_005935bc,(uint32_t)iVar6);
      if (iVar2 == *(int32_t *)(uintptr_t)(iVar4 + 4)) {
        uVar1 = FUN_0046e5f0((int32_t)(uintptr_t)DAT_005935bc,(uint32_t)iVar6);
        return uVar1;
      }
      iVar6 = iVar6 + 1;
      iVar3 = iVar3 + -1;
    } while (iVar3 != 0);
  }
  return 0;
}

/* FUN_0046a998 @ 0x0046a998 (body 0046a998-0046a9d5, 62 bytes)
 * FUN_0045b3f4's own decompile takes one argument (the preamble's
 * prototype is two-arg); the call passes exactly the one argument the
 * decompile shows, via a matching cast. */
void FUN_0046a998(int32_t param_1,uint8_t param_2)

{
  HWND hWnd;
  int32_t nCmdShow;

  if (((param_2 != *(uint8_t *)(uintptr_t)(param_1 + 0x273)) &&
       (*(uint8_t *)(uintptr_t)(param_1 + 0x273) = param_2,
        (*(uint8_t *)(uintptr_t)(param_1 + 0x1c) & 0x10) == 0)) &&
      (*(char *)(uintptr_t)(param_1 + 0x1da) != '\0')) {
    nCmdShow = *(int32_t *)((uintptr_t)&DAT_0058a9b0 + (uint32_t)param_2 * 4);
    hWnd = (HWND)((HWND (*)(uint32_t))(void *)FUN_0045b3f4)((uint32_t)param_1);
    ShowWindow(hWnd,nCmdShow);
  }
  return;
}

/* FUN_0046a9d8 @ 0x0046a9d8 (body 0046a9d8-0046ad3a, 867 bytes)
 * Alignment/positioning pass over two nested control lists: param_1's
 * mode byte at +0x279 selects the anchor (2/3: the list owning the
 * control found by FUN_0046a1f0 at DAT_005935b8+0x44 / DAT_005935bc+0x68;
 * 1: FUN_0046f5a4), then for each entry in DAT_005935bc whose +4 field
 * matches the anchor (and differs from the pass's own lookup result)
 * the vtable +0x88 entry places the inner-loop entry, centered
 * (mode 4/6) or edge-aligned (else). EAX passthroughs are merged per
 * the header note. FUN_0046a1f0's remaining parameters (EDX/ECX) are
 * unspecified at its one-arg call sites (register garbage in the
 * decompile); FUN_0046f5a4 is one-arg in its own decompile and in
 * w10b_p5.c's definition (part-local extern added here). */
void FUN_0046a9d8(int32_t *param_1)

{
  int32_t iVar1;
  int32_t iVar2;
  int32_t iVar3;
  int32_t iVar4;
  int32_t iVar5;
  int32_t iVar6;
  int32_t iVar7;
  int32_t iVar8;
  int32_t local_24;
  int32_t local_1c;
  int32_t local_18;
  int32_t local_14;

  if ((*(char *)((uintptr_t)param_1 + 0x279) != '\0') &&
      (*(int32_t *)(uintptr_t)((uintptr_t)DAT_005935b8 + 0x44) != 0)) {
    local_24 = 0;
    if (*(char *)((uintptr_t)param_1 + 0x279) == '\x02') {
      iVar1 = (int32_t)((uint32_t (*)(uint32_t))(void *)FUN_0046a1f0)
                (*(uint32_t *)(uintptr_t)((uintptr_t)DAT_005935b8 + 0x44));
      local_24 = *(int32_t *)(uintptr_t)(iVar1 + 4);
    }
    else if ((*(char *)((uintptr_t)param_1 + 0x279) == '\x03') &&
             (*(int32_t *)(uintptr_t)((uintptr_t)DAT_005935bc + 0x68) != 0)) {
      iVar1 = (int32_t)((uint32_t (*)(uint32_t))(void *)FUN_0046a1f0)
                (*(uint32_t *)(uintptr_t)((uintptr_t)DAT_005935bc + 0x68));
      local_24 = *(int32_t *)(uintptr_t)(iVar1 + 4);
    }
    else if (*(char *)((uintptr_t)param_1 + 0x279) == '\x01') {
      iVar1 = (int32_t)FUN_0046f5a4((uint32_t)(uintptr_t)DAT_005935bc);
      local_24 = *(int32_t *)(uintptr_t)(iVar1 + 4);
    }
    iVar1 = (int32_t)((uint32_t (*)(uint32_t))(void *)FUN_0046a1f0)
              ((uint32_t)(uintptr_t)param_1);
    iVar1 = *(int32_t *)(uintptr_t)(iVar1 + 4);
    local_14 = FUN_0046e604((int32_t)(uintptr_t)DAT_005935bc);
    if (-1 < local_14 + -1) {
      iVar8 = 0;
      do {
        iVar2 = (int32_t)FUN_0046e5f0((int32_t)(uintptr_t)DAT_005935bc,(uint32_t)iVar8);
        if ((*(int32_t *)(uintptr_t)(iVar2 + 4) == local_24) && (local_24 != iVar1)) {
          iVar2 = FUN_0046e604((int32_t)(uintptr_t)DAT_005935bc);
          if (-1 < iVar2 + -1) {
            local_1c = 0;
            do {
              iVar3 = (int32_t)FUN_0046e5f0((int32_t)(uintptr_t)DAT_005935bc,
                                            (uint32_t)local_1c);
              if (*(int32_t *)(uintptr_t)(iVar3 + 4) == iVar1) {
                if (*(char *)(param_1 + 0x9e) == '\x04') {
                  iVar3 = param_1[0x13];
                  iVar4 = FUN_0046e2d0((uint32_t)FUN_0046e5f0(
                      (int32_t)(uintptr_t)DAT_005935bc,(uint32_t)iVar8));
                  iVar5 = FUN_0046e2b4((uint32_t)FUN_0046e5f0(
                      (int32_t)(uintptr_t)DAT_005935bc,(uint32_t)iVar8));
                  iVar6 = iVar5 - iVar3 >> 1;
                  if (iVar6 < 0) {
                    iVar6 = iVar6 + (uint32_t)((iVar5 - iVar3 & 1U) != 0);
                  }
                  iVar3 = (int32_t)FUN_0046e29c((uint32_t)FUN_0046e5f0(
                      (int32_t)(uintptr_t)DAT_005935bc,(uint32_t)iVar8));
                  iVar5 = FUN_0046e2e8((uint32_t)FUN_0046e5f0(
                      (int32_t)(uintptr_t)DAT_005935bc,(uint32_t)iVar8));
                  iVar7 = iVar5 - param_1[0x12] >> 1;
                  if (iVar7 < 0) {
                    iVar7 = iVar7 + (uint32_t)((iVar5 - param_1[0x12] & 1U) != 0);
                  }
                  (*(void (**)(int32_t *, int32_t, int32_t))(*(int32_t *)param_1 + 0x88))
                    (param_1,iVar3 + iVar7,iVar4 + iVar6);
                }
                else if (*(char *)(param_1 + 0x9e) == '\x06') {
                  iVar3 = param_1[0x13];
                  iVar4 = FUN_0046e2d0((uint32_t)FUN_0046e5f0(
                      (int32_t)(uintptr_t)DAT_005935bc,(uint32_t)iVar8));
                  iVar5 = FUN_0046e2b4((uint32_t)FUN_0046e5f0(
                      (int32_t)(uintptr_t)DAT_005935bc,(uint32_t)iVar8));
                  iVar6 = iVar5 - iVar3 >> 1;
                  if (iVar6 < 0) {
                    iVar6 = iVar6 + (uint32_t)((iVar5 - iVar3 & 1U) != 0);
                  }
                  iVar3 = (int32_t)FUN_0046e29c((uint32_t)FUN_0046e5f0(
                      (int32_t)(uintptr_t)DAT_005935bc,(uint32_t)iVar8));
                  iVar5 = FUN_0046e2e8((uint32_t)FUN_0046e5f0(
                      (int32_t)(uintptr_t)DAT_005935bc,(uint32_t)iVar8));
                  iVar7 = iVar5 - param_1[0x12] >> 1;
                  if (iVar7 < 0) {
                    iVar7 = iVar7 + (uint32_t)((iVar5 - param_1[0x12] & 1U) != 0);
                  }
                  (*(void (**)(int32_t *, int32_t, int32_t))(*(int32_t *)param_1 + 0x88))
                    (param_1,iVar3 + iVar7,iVar4 + iVar6);
                }
                else {
                  iVar3 = (int32_t)FUN_0046e29c((uint32_t)FUN_0046e5f0(
                      (int32_t)(uintptr_t)DAT_005935bc,(uint32_t)iVar8));
                  iVar4 = FUN_00468c8c((int32_t)(uintptr_t)param_1);
                  iVar5 = FUN_0046e2b4((uint32_t)FUN_0046e5f0(
                      (int32_t)(uintptr_t)DAT_005935bc,(uint32_t)local_1c));
                  iVar5 = (iVar3 + iVar4) - iVar5;
                  iVar3 = (int32_t)FUN_0046e29c((uint32_t)FUN_0046e5f0(
                      (int32_t)(uintptr_t)DAT_005935bc,(uint32_t)iVar8));
                  iVar4 = FUN_0046e2e8((uint32_t)FUN_0046e5f0(
                      (int32_t)(uintptr_t)DAT_005935bc,(uint32_t)iVar8));
                  if (iVar3 + iVar4 < param_1[0x12] + iVar5) {
                    iVar3 = (int32_t)FUN_0046e29c((uint32_t)FUN_0046e5f0(
                        (int32_t)(uintptr_t)DAT_005935bc,(uint32_t)iVar8));
                    iVar4 = FUN_0046e2e8((uint32_t)FUN_0046e5f0(
                        (int32_t)(uintptr_t)DAT_005935bc,(uint32_t)iVar8));
                    iVar5 = (iVar3 + iVar4) - param_1[0x12];
                  }
                  local_18 = FUN_0046e2d0((uint32_t)FUN_0046e5f0(
                      (int32_t)(uintptr_t)DAT_005935bc,(uint32_t)iVar8));
                  iVar3 = FUN_00468cac((int32_t)(uintptr_t)param_1);
                  local_18 = local_18 + iVar3;
                  iVar3 = FUN_0046e2d0((uint32_t)FUN_0046e5f0(
                      (int32_t)(uintptr_t)DAT_005935bc,(uint32_t)local_1c));
                  local_18 = local_18 - iVar3;
                  iVar3 = (int32_t)FUN_0046e29c((uint32_t)FUN_0046e5f0(
                      (int32_t)(uintptr_t)DAT_005935bc,(uint32_t)iVar8));
                  iVar4 = FUN_0046e2b4((uint32_t)FUN_0046e5f0(
                      (int32_t)(uintptr_t)DAT_005935bc,(uint32_t)iVar8));
                  if (iVar3 + iVar4 < local_18 + param_1[0x13]) {
                    iVar3 = (int32_t)FUN_0046e29c((uint32_t)FUN_0046e5f0(
                        (int32_t)(uintptr_t)DAT_005935bc,(uint32_t)iVar8));
                    iVar4 = FUN_0046e2e8((uint32_t)FUN_0046e5f0(
                        (int32_t)(uintptr_t)DAT_005935bc,(uint32_t)iVar8));
                    local_18 = (iVar3 + iVar4) - param_1[0x13];
                  }
                  (*(void (**)(int32_t *, int32_t, int32_t, int32_t, int32_t))
                     (*(int32_t *)param_1 + 0x88))
                    (param_1,iVar5,local_18,param_1[0x13],param_1[0x12]);
                }
              }
              local_1c = local_1c + 1;
              iVar2 = iVar2 + -1;
            } while (iVar2 != 0);
          }
        }
        iVar8 = iVar8 + 1;
        local_14 = local_14 + -1;
      } while (local_14 != 0);
    }
  }
  return;
}
/* w10b_p5.c — wave 10, tail batch B, part 5 (0x0046e29c..0x0046f5a4).
 * Transcribed from decompile/out/decompiled/. C99. */

/* --- part-local externs --------------------------------------------- */
/* part-local extern; signature per 0x00404a30's own decompile
 * (`void FUN_00404a30(int *param_1)`) — not in the shared preamble. */
extern void FUN_00404a30(void *param_1);

/* FUN_0046e29c @ 0x0046e29c (body 0046e29c-0046e2b2, 23 bytes) */
uint32_t FUN_0046e29c(uint32_t param_1)
{
  uint32_t local_14[4];

  FUN_0046e304(param_1, (int32_t)(intptr_t)local_14);
  return local_14[0];
}

/* FUN_0046e2b4 @ 0x0046e2b4 (body 0046e2b4-0046e2cf, 28 bytes)
 * FUN_0046e304 writes past the 4-byte auStack_14 buffer through the
 * passed pointer, filling local_10/local_8 (stack-adjacent in the
 * original frame); kept literal to the decompile. */
int32_t FUN_0046e2b4(uint32_t param_1)
{
  uint8_t auStack_14[4];
  int32_t local_10;
  int32_t local_8;

  FUN_0046e304(param_1, (int32_t)(intptr_t)auStack_14);
  return local_8 - local_10;
}

/* FUN_0046e2d0 @ 0x0046e2d0 (body 0046e2d0-0046e2e7, 24 bytes) */
uint32_t FUN_0046e2d0(uint32_t param_1)
{
  uint8_t auStack_14[4];
  uint32_t local_10;

  FUN_0046e304(param_1, (int32_t)(intptr_t)auStack_14);
  return local_10;
}

/* FUN_0046e2e8 @ 0x0046e2e8 (body 0046e2e8-0046e302, 27 bytes) */
int32_t FUN_0046e2e8(uint32_t param_1)
{
  int32_t local_14[2];
  int32_t local_c;

  FUN_0046e304(param_1, (int32_t)(intptr_t)local_14);
  return local_c - local_14[0];
}

/* FUN_0046e364 @ 0x0046e364 (body 0046e364-0046e387, 36 bytes)
 * bStack_c is read from the stack after the virtual call; the decompile
 * leaves it unwritten locally (likely aliases the callee's Boolean
 * return), transcribed literally. */
bool FUN_0046e364(void)
{
  uint8_t bStack_c;

  (*(void (**)(void))(*(void **)PTR_DAT_0058f630))();
  return (bStack_c & 1) != 0;
}

/* FUN_0046e5f0 @ 0x0046e5f0 (body 0046e5f0-0046e602, 19 bytes)
 * Ghidra prints this as `void`, but the in-batch caller FUN_0046f5a4
 * consumes the return (EAX passthrough of FUN_0041b260), so the result
 * is returned here. */
uint32_t FUN_0046e5f0(int32_t param_1, uint32_t param_2)
{
  return (uint32_t)FUN_0041b260((void *)(uintptr_t)*(uint32_t *)(uintptr_t)(param_1 + 0x58),
                                param_2);
}

/* FUN_0046e604 @ 0x0046e604 (body 0046e604-0046e61c, 25 bytes) */
int32_t FUN_0046e604(int32_t param_1)
{
  int32_t iVar1;

  iVar1 = *(int32_t *)(uintptr_t)(*(int32_t *)(uintptr_t)(param_1 + 0x58) + 8);
  if (iVar1 == 0) {
    iVar1 = (int32_t)(*(int32_t (**)(void))(*(void **)PTR_DAT_0058f674))();
    return iVar1;
  }
  return iVar1;
}

/* FUN_0046e63c @ 0x0046e63c (body 0046e63c-0046e64e, 19 bytes) */
void FUN_0046e63c(int32_t param_1, uint32_t param_2)
{
  FUN_0041b260((void *)(uintptr_t)*(uint32_t *)(uintptr_t)(param_1 + 0x50), param_2);
  return;
}

/* FUN_0046e650 @ 0x0046e650 (body 0046e650-0046e656, 7 bytes) */
uint32_t FUN_0046e650(int32_t param_1)
{
  return *(uint32_t *)(uintptr_t)(*(int32_t *)(uintptr_t)(param_1 + 0x50) + 8);
}

/* FUN_0046f248 @ 0x0046f248 (body 0046f248-0046f27d, 54 bytes)
 * The preamble prototype for FUN_00405934 (two-arg) differs from the
 * callee's own decompile (single pointer arg); the call below passes
 * exactly the one argument the decompile shows, via a matching cast.
 * Same for FUN_00405988: the callee's own decompile is two-arg. */
void FUN_0046f248(int32_t param_1, uint32_t param_2)
{
  while (true) {
    if (param_1 == 0) {
      ((int32_t (*)(void *))(void *)FUN_00405934)((void *)(uintptr_t)param_2);
      return;
    }
    if (*(int32_t *)(uintptr_t)(param_1 + 0x84) != 0)
      break;
    param_1 = *(int32_t *)(uintptr_t)(param_1 + 0x30);
  }
  ((void (*)(uint32_t, uint32_t))(void *)FUN_00405988)(param_2,
                                                      *(uint32_t *)(uintptr_t)(param_1 + 0x84));
  return;
}

/* FUN_0046f408 @ 0x0046f408 (body 0046f408-0046f463, 92 bytes) */
void FUN_0046f408(void)
{
  DWORD DVar1;

  if (DAT_005935d0 != (HHOOK)0x0) {
    UnhookWindowsHookEx(DAT_005935d0);
  }
  DAT_005935d0 = (HHOOK)0x0;
  if (DAT_005935d4 != (HANDLE)0x0) {
    SetEvent(DAT_005935cc);
    DVar1 = GetCurrentThreadId();
    if (DVar1 != (DWORD)(uintptr_t)DAT_005935c8) {
      WaitForSingleObject(DAT_005935d4, 0xffffffff);
    }
    CloseHandle(DAT_005935d4);
    DAT_005935d4 = (HANDLE)0x0;
  }
  return;
}

/* FUN_0046f464 @ 0x0046f464 (body 0046f464-0046f491, 46 bytes)
 * local_4 is filled by SystemParametersInfoA (SPI_GETDRAGFULLWINDOWS),
 * never written locally; transcribed as-is. */
bool FUN_0046f464(void)
{
  BOOL BVar1;
  uint32_t local_8;
  int32_t local_4;

  local_8 = 8;
  BVar1 = SystemParametersInfoA(0x48, 8, &local_8, 0);
  if (BVar1 != 0) {
    return local_4 != 0;
  }
  return false;
}

/* FUN_0046f494 @ 0x0046f494 (body 0046f494-0046f4b9, 38 bytes) */
void FUN_0046f494(char param_1)
{
  uint32_t local_8;
  int32_t local_4;

  local_8 = 8;
  local_4 = (int32_t)(0u - (uint32_t)(param_1 != '\0'));
  SystemParametersInfoA(0x49, 8, &local_8, 0);
  return;
}

/* FUN_0046f4bc @ 0x0046f4bc (body 0046f4bc-0046f4ea, 47 bytes) */
void FUN_0046f4bc(HWND param_1, int32_t param_2)
{
  char cVar1;

  cVar1 = (char)FUN_0046f464();
  if (cVar1 != '\0') {
    FUN_0046f494(0);
  }
  ShowWindow(param_1, param_2);
  if (cVar1 != '\0') {
    FUN_0046f494(1);
  }
  return;
}

/* FUN_0046f548 @ 0x0046f548 (body 0046f548-0046f57e, 55 bytes)
 * The decompile shows `FUN_00404a30()` with no tracked argument; the
 * callee's own body takes one pointer and the x86 call passes EAX
 * (FUN_0041b260's return) straight through, so the item is forwarded.
 * The final virtual call's base pointer comes from
 * *(DAT_005935bc + 0x58), field +8; both offsets byte-scaled as in the
 * sibling accessors. */
void FUN_0046f548(int32_t param_1)
{
  int32_t iVar1;
  int32_t iVar2;

  iVar1 = *(int32_t *)(uintptr_t)(*(int32_t *)(uintptr_t)(param_1 + 0x58) + 8);
  if (-1 < iVar1 + -1) {
    iVar2 = 0;
    do {
      FUN_00404a30((void *)(uintptr_t)FUN_0041b260(
          (void *)(uintptr_t)*(uint32_t *)(uintptr_t)(param_1 + 0x58), iVar2));
      iVar2 = iVar2 + 1;
      iVar1 = iVar1 + -1;
    } while (iVar1 != 0);
  }
  (*(void (**)(void))(*(void **)(*(uintptr_t *)(uintptr_t)((char *)(uintptr_t)DAT_005935bc + 0x58) + 8)))();
  return;
}

/* FUN_0046f580 @ 0x0046f580 (body 0046f580-0046f5a1, 34 bytes)
 * Ghidra prints FUN_0046f580(void) with no tracked argument, but the
 * in-batch caller FUN_0046f5a4 passes param_1 (EAX) and it flows into
 * FUN_0046f548's param_1; kept as a parameter for exact passthrough. */
void FUN_0046f580(int32_t param_1)
{
  FUN_0046f548(param_1);
  (*(void (**)(void))(*(void **)PTR_DAT_0058f828))();
  return;
}

/* FUN_0046f5a4 @ 0x0046f5a4 (body 0046f5a4-0046f621, 126 bytes) */
uint32_t FUN_0046f5a4(uint32_t param_1)
{
  char cVar1;
  int32_t iVar2;
  uint32_t uVar3;
  int32_t iVar4;

  iVar2 = FUN_0046e604((int32_t)param_1);
  if (-1 < iVar2 + -1) {
    iVar4 = 0;
    do {
      uVar3 = FUN_0046e5f0((int32_t)param_1, iVar4);
      cVar1 = (char)FUN_0046e364();
      if (cVar1 != '\0') {
        uVar3 = FUN_0046e5f0((int32_t)param_1, iVar4);
        return uVar3;
      }
      iVar4 = iVar4 + 1;
      iVar2 = iVar2 + -1;
    } while (iVar2 != 0);
  }
  FUN_0046f580((int32_t)param_1);
  iVar2 = FUN_0046e604((int32_t)param_1);
  if (-1 < iVar2 + -1) {
    iVar4 = 0;
    do {
      FUN_0046e5f0((int32_t)param_1, iVar4);
      cVar1 = (char)FUN_0046e364();
      if (cVar1 != '\0') {
        uVar3 = FUN_0046e5f0((int32_t)param_1, iVar4);
        return uVar3;
      }
      iVar4 = iVar4 + 1;
      iVar2 = iVar2 + -1;
    } while (iVar2 != 0);
  }
  return 0;
}
/* w10b_p6.c — wave 10 tail B, part 6. Transcribed from
 * decompile/out/decompiled/0046fc08, 0046fd10, 0046fe4c, 004707c0,
 * 00470aa8, 00470af0, 00470b40, 00470c34 (Ghidra output).
 * Window-show/minimize/MDI message-pump helpers. */

/* --- part-local externs (not in preamble; sigs per their decompiles) --- */
extern void  FUN_00450154(uint32_t param_1); /* part-local extern — its decompile types it void; the FUN_0046fe4c caller consumes the AL leftover, via a char-returning cast below */
extern void  FUN_0046f4bc(HWND param_1, int param_2); /* part-local extern — sig per 0046f4bc_FUN_0046f4bc.c (void(HWND,int)) */
extern void  FUN_00471e9c(int param_1);      /* part-local extern — sig per 00471e9c_FUN_00471e9c.c (void(int)) */
extern int32_t FUN_00468cac(int32_t param_1); /* part-local extern — sig per its definition above */
extern int32_t FUN_00468c8c(int32_t param_1); /* part-local extern — sig per its definition above */

/* FUN_0046fc08 @ 0x0046fc08 (body 0046fc08-0046fcb6) */
void FUN_0046fc08(int param_1, uint8_t param_2)
{
  uint32_t uVar1;
  HWND hWnd;
  int iVar2;
  HWND hWndInsertAfter;
  int X;
  int Y;
  int cx;
  int cy;
  UINT uFlags;
  HWND local_10;
  uint8_t local_c;

  if (*(int *)((char *)DAT_005935b8 + 0x30) != 0) {
    if (*(int *)(param_1 + 0x94) == 0) {
      local_10 = *(HWND *)(param_1 + 0x30);
      local_c = param_2;
      EnumWindows((BOOL (*)(HWND, LPARAM))FUN_0046fb98, (LPARAM)&local_10);
      if (*(int *)(*(int *)(param_1 + 0x90) + 8) != 0) {
        local_10 = GetWindow(local_10, 3);
        uVar1 = (uint32_t)GetWindowLongA(local_10, -0x14);
        if ((uVar1 & 8) != 0) {
          local_10 = (HWND)0xfffffffe;
        }
        iVar2 = *(int *)(*(int *)(param_1 + 0x90) + 8) + -1;
        if (-1 < iVar2) {
          do {
            uFlags = 0x213;
            cy = 0;
            cx = 0;
            Y = 0;
            X = 0;
            hWndInsertAfter = local_10;
            hWnd = (HWND)FUN_0041b260(*(void **)(param_1 + 0x90), iVar2);
            SetWindowPos(hWnd, hWndInsertAfter, X, Y, cx, cy, uFlags);
            iVar2 = iVar2 + -1;
          } while (iVar2 != -1);
        }
      }
    }
    *(int *)(param_1 + 0x94) = *(int *)(param_1 + 0x94) + 1;
  }
  return;
}

/* FUN_0046fd10 @ 0x0046fd10 (body 0046fd10-0046fd17) */
void FUN_0046fd10(uint32_t param_1)
{
  FUN_0046fc08((int)param_1, 0);
  return;
}

/* FUN_0046fe4c @ 0x0046fe4c (body 0046fe4c-0046ff13) */
void FUN_0046fe4c(int param_1, char param_2)
{
  HWND pHVar1;
  int iVar2;
  BOOL fShow;
  int fShow_00;

  if (*(int *)((char *)DAT_005935b8 + 0x30) != 0) {
    if (param_2 == '\0') {
      if (*(int *)(param_1 + 0x9c) == 0) {
        EnumWindows((BOOL (*)(HWND, LPARAM))FUN_0046fddc, 0);
        iVar2 = *(int *)(*(int *)(param_1 + 0x98) + 8);
        if ((0 < iVar2) && (iVar2 = iVar2 + -1, -1 < iVar2)) {
          do {
            fShow = 0;
            pHVar1 = (HWND)FUN_0041b260(*(void **)(param_1 + 0x98), iVar2);
            ShowOwnedPopups(pHVar1, fShow);
            iVar2 = iVar2 + -1;
          } while (iVar2 != -1);
        }
      }
      *(int *)(param_1 + 0x9c) = *(int *)(param_1 + 0x9c) + 1;
    }
    else if ((0 < *(int *)(param_1 + 0x9c)) &&
             (*(int *)(param_1 + 0x9c) = *(int *)(param_1 + 0x9c) + -1,
              *(int *)(param_1 + 0x9c) == 0)) {
      iVar2 = *(int *)(*(int *)(param_1 + 0x98) + 8);
      if ((0 < iVar2) && (iVar2 = iVar2 + -1, -1 < iVar2)) {
        do {
          fShow_00 = -(uint32_t)(param_2 != '\0');
          pHVar1 = (HWND)FUN_0041b260(*(void **)(param_1 + 0x98), iVar2);
          ShowOwnedPopups(pHVar1, fShow_00);
          iVar2 = iVar2 + -1;
        } while (iVar2 != -1);
      }
      /* decompile: (**(code **)(**(int **)(param_1 + 0x98) + 8))();
       * vmt = *(int *)obj; call code pointer stored at vmt + 8. */
      {
        int pvmt_98;
        pvmt_98 = *(int *)(*(int *)(param_1 + 0x98));
        (*(void (**)(void))(*(void **)((char *)pvmt_98 + 8)))();
      }
    }
  }
  return;
}

/* FUN_004707c0 @ 0x004707c0 (body 004707c0-00470880) */
void FUN_004707c0(int param_1)
{
  BOOL BVar1;
  HWND pHVar2;
  int Y;
  int X;
  int cx;
  int cy;
  UINT uFlags;

  BVar1 = IsIconic(*(HWND *)(param_1 + 0x30));
  if (BVar1 != 0) {
    return;
  }
  FUN_0046fd10(param_1);
  SetActiveWindow(*(HWND *)(param_1 + 0x30));
  FUN_0046fe4c(param_1, 0);
  if ((*(int *)(param_1 + 0x44) != 0) &&
      ((*(char *)(param_1 + 0x5b) != '\0' ||
        (*(char *)(*(int *)(param_1 + 0x44) + 0x57) != '\0')))) {
    /* preamble declares FUN_0045b3f4(uint32_t,int32_t), but the real body
     * (0045b3f4_FUN_0045b3f4.c) is single-argument; the call site is
     * transcribed arity-preserving through a cast. */
    pHVar2 = (HWND)((int (*)(uint32_t))FUN_0045b3f4)(*(uint32_t *)(param_1 + 0x44));
    BVar1 = IsWindowEnabled(pHVar2);
    if (BVar1 != 0) {
      uFlags = 0x40;
      cy = 0;
      cx = *(int *)(*(int *)(param_1 + 0x44) + 0x48);
      Y = FUN_00468cac(*(uint32_t *)(param_1 + 0x44));
      X = FUN_00468c8c(*(uint32_t *)(param_1 + 0x44));
      pHVar2 = (HWND)((int (*)(uint32_t))FUN_0045b3f4)(*(uint32_t *)(param_1 + 0x44));
      SetWindowPos(*(HWND *)(param_1 + 0x30), pHVar2, X, Y, cx, cy, uFlags);
      DefWindowProcA(*(HWND *)(param_1 + 0x30), 0x112, 0xf020, 0);
      goto LAB_00470867;
    }
  }
  FUN_0046f4bc(*(HWND *)(param_1 + 0x30), 6);
LAB_00470867:
  if (*(short *)(param_1 + 0x142) != 0) {
    /* decompile: (**(code **)(param_1 + 0x140))(*(undefined4 *)(param_1 + 0x144), param_1);
     * the field at +0x140 holds the code pointer; field at +0x144 is its arg. */
    (*(void (**)(uint32_t, int))(*(void **)(param_1 + 0x140)))
      (*(uint32_t *)(param_1 + 0x144), param_1);
  }
  return;
}

/* FUN_00470aa8 @ 0x00470aa8 (body 00470aa8-00470aef) */
bool FUN_00470aa8(int param_1, LPMSG param_2)
{
  BOOL BVar1;
  bool bVar2;

  bVar2 = false;
  if (*(int *)(param_1 + 0xb8) != 0) {
    BVar1 = IsWindowUnicode(param_2->hwnd);
    if (BVar1 == 0) {
      BVar1 = IsDialogMessageA(*(HWND *)(param_1 + 0xb8), param_2);
      bVar2 = BVar1 != 0;
    }
    else {
      BVar1 = IsDialogMessageW(*(HWND *)(param_1 + 0xb8), param_2);
      bVar2 = BVar1 != 0;
    }
  }
  return bVar2;
}

/* FUN_00470af0 @ 0x00470af0 (body 00470af0-00470b3d) */
bool FUN_00470af0(int param_1, LPMSG param_2)
{
  int iVar1;
  BOOL BVar2;
  bool bVar3;

  bVar3 = false;
  iVar1 = *(int *)(param_1 + 0x44);
  if ((((iVar1 != 0) && (*(char *)(iVar1 + 0x277) == '\x02')) &&
       (*(int *)((char *)DAT_005935bc + 0x6c) != 0)) &&
      (*(char *)(*(int *)((char *)DAT_005935bc + 0x6c) + 0x277) == '\x01')) {
    BVar2 = TranslateMDISysAccel(*(HWND *)(iVar1 + 0x29c), param_2);
    bVar3 = BVar2 != 0;
  }
  return bVar3;
}

/* FUN_00470b40 @ 0x00470b40 (body 00470b40-00470c33) */
uint32_t FUN_00470b40(int param_1, int *param_2)
{
  char cVar1;
  HWND pHVar2;
  BOOL BVar3;
  LRESULT LVar4;
  uint32_t uVar5;
  DWORD local_18;
  DWORD local_14;

  uVar5 = 0;
  if ((0xff < (uint32_t)param_2[1]) && ((uint32_t)param_2[1] < 0x10a)) {
    pHVar2 = GetCapture();
    if (pHVar2 == (HWND)0x0) {
      pHVar2 = (HWND)*param_2;
      if ((*(int *)(param_1 + 0x44) == 0) ||
          (pHVar2 != *(HWND *)(*(int *)(param_1 + 0x44) + 0x29c))) {
        while (1) {
          /* the callee's decompile types it void; the caller consumes the
           * AL leftover — EAX/AL passthrough via a char-returning cast. */
          cVar1 = ((char (*)(uint32_t))FUN_00450154)((uint32_t)pHVar2);
          if ((cVar1 != '\0') || (pHVar2 == (HWND)0x0)) break;
          pHVar2 = GetParent(pHVar2);
        }
        if (pHVar2 == (HWND)0x0) {
          pHVar2 = (HWND)*param_2;
        }
      }
      else {
        /* decompile shows a zero-argument call; preamble declares
         * FUN_0045b3f4(uint32_t,int32_t). Kept literal via cast — no invented arg. */
        pHVar2 = (HWND)((int (*)(void))FUN_0045b3f4)();
      }
      BVar3 = IsWindowUnicode(pHVar2);
      if (BVar3 == 0) {
        LVar4 = SendMessageA(pHVar2, param_2[1] + 0xbc00, param_2[2], param_2[3]);
        if (LVar4 != 0) {
          uVar5 = 1;
        }
      }
      else {
        LVar4 = SendMessageW(pHVar2, param_2[1] + 0xbc00, param_2[2], param_2[3]);
        if (LVar4 != 0) {
          uVar5 = 1;
        }
      }
    }
    else {
      GetWindowThreadProcessId(pHVar2, &local_18);
      GetWindowThreadProcessId(*(HWND *)(param_1 + 0x30), &local_14);
      if (local_18 == local_14) {
        LVar4 = SendMessageA(pHVar2, param_2[1] + 0xbc00, param_2[2], param_2[3]);
        if (LVar4 != 0) {
          uVar5 = 1;
        }
      }
    }
  }
  return uVar5;
}

/* FUN_00470c34 @ 0x00470c34 (body 00470c34-00470c65) */
uint32_t FUN_00470c34(int param_1, uint32_t param_2)
{
  int *piVar1;
  char cVar2;

  piVar1 = *(int **)(param_1 + 0x84);
  if (piVar1 != (int *)0x0) {
    /* decompile: (**(code **)(*piVar1 + 0xec))(piVar1, param_2) — vmt predicate call */
    cVar2 = (*(char (**)(int *, uint32_t))(*(void **)((char *)*piVar1 + 0xec)))
              (piVar1, param_2);
    if (cVar2 != '\0') {
      FUN_00471e9c(param_1);
    }
  }
  return 0;
}
/* w10_tail_b.c — part 7 (P7): 0x00470e9c..0x004727c4.
 *
 * Transcribed 1:1 from decompile/out/decompiled/<addr>_FUN_<addr>.c.
 * Conventions follow the wave (w3_engine_a.c / w10_tail_a.c):
 *   - `code` is the callable-address typedef; handles/registers are
 *     int32_t/uint32_t with explicit casts at dereference sites.
 *   - FS-relative try frames render as a local chain slot (`fs_parent`)
 *     plus `in_FS_OFFSET` pointing at it; Ghidra's stack0xfffffffc
 *     frame-base stores map to &fs_parent.
 *   - Pure SEH scope-table address stores that are never read are
 *     dropped (one elided comment per function).
 *   - Caller-frame register locals (unaff_EBP/ESI/EBX) stay as the
 *     decompile's unbound locals; call sites that pass Ghidra's
 *     register artifacts (the (0,saved,frame) triples) are kept
 *     literally, which requires the callee to be declared without a
 *     prototype (C99 unspecified-parameters form).
 *   - Call sites whose arity/typing disagrees with the callee's own
 *     decompiled signature call through an explicit function-pointer
 *     cast, each noted inline.
 *
 * Callees outside this batch that the shared preamble does not declare
 * are marked `part-local extern` below with their decompiled signature.
 */
#include <stdbool.h>
#include <stdint.h>

/* Ghidra `code *` renders as void * with an explicit function-pointer
 * cast at each call site (no pseudotypes). */

/* --- part-local externs (not in the shared preamble) ---------------- */
/* Signatures reconciled to the transcribed definitions earlier in this
 * file (the authoritative forms); call sites that disagree with them use
 * explicit function-pointer casts with comments. */
/* FUN_0046a998 @ 0x0046a998: (int, byte) per its decompile. */
extern void FUN_0046a998(int32_t param_1, uint8_t param_2);       /* part-local extern */
/* FUN_004707c0 @ 0x004707c0: (int) per its decompile. */
extern void FUN_004707c0(int32_t param_1);                        /* part-local extern */
/* FUN_0046e63c @ 0x0046e63c: its own decompile types this void, but the
 * call site consumes the returned list element (EAX passthrough) — cast
 * at the call site. */
/* FUN_0046f408 @ 0x0046f408: unhooks the hint hook and tears the wait
 * event down (uses DAT_005935d0/d4/cc/c8). */
extern void FUN_0046f408(void);                                   /* part-local extern */
/* FUN_004535f0 @ 0x004535f0: (control, char) per its decompile. */
/* FUN_004643dc @ 0x004643dc: (control, param) per its decompile. */
/* THintAction__vmt11 @ 0x00445660: (self, char) allocating ctor per its
 * decompile; the call site's third argument is a register artifact. */
extern int32_t THintAction__vmt11(int32_t param_1, char param_2); /* part-local extern */
/* FUN_00421d14 @ 0x00421d14: its own decompile types it void, but the
 * call site in FUN_004719d9 consumes the AL flag it leaves. */
/* FUN_00404a30 @ 0x00404a30: one real parameter (object free dispatch);
 * the decompiled call site passes register artifacts with it. */
/* FUN_004500f8 @ 0x004500f8: real decompile signature is
 * (HWND, undefined4, DWORD); the call sites here pass only the handle,
 * so they call through a one-argument cast. */
extern void *FUN_004500f8(void *param_1, uint32_t param_2,
                           uint32_t param_3);                     /* part-local extern */
/* orphan_00471868 @ 0x00471868: the hint timer callback (orphan). */
extern void orphan_00471868(void);                                /* part-local extern */
/* orphan_00466884 @ 0x00466884: orphan proc queued by FUN_0040a140. */
extern void orphan_00466884(void);                                /* part-local extern */

/* --- in-batch forward declarations ----------------------------------- */
/* FUN_00471004/FUN_004710ea/FUN_004719d9 read caller-frame register
 * locals (unaff_*), so their decompiled call sites pass register
 * artifacts; they are declared without a prototype (C99 unspecified
 * parameters) so those literal call sites compile. */
void FUN_00471004();
void FUN_004710ea();
void FUN_004719d9();
void FUN_004718d0(int32_t param_1);
void FUN_00471b58(void);
void FUN_00471ca8(int32_t param_1);
void FUN_00471e9c(int32_t param_1);
void FUN_00471acc(int32_t param_1, uint32_t param_2);

/* ---- FUN_00470e9c @ 0x00470e9c (00470e9c-00470ebc, 33 B) ------------ */

void FUN_00470e9c(uint32_t param_1)

{
  char cVar1;
  uint8_t auStack_20 [28];

  /* call-site passes the caller's scratch buffer; the preamble decl of
   * FUN_00470d70 is (uint32_t,int32_t), so call through a cast. */
  cVar1 = ((char (*)(uint32_t, void *))FUN_00470d70)(param_1, auStack_20);
  if (cVar1 == '\0') {
    /* second arg is the call site's register artifact; FUN_004718d0's
     * decompile has one parameter. */
    ((void (*)(uint32_t, void *))FUN_004718d0)(param_1, auStack_20);
  }
  return;
}

/* ---- FUN_00470f98 @ 0x00470f98 (00470f98-00470fae, 23 B) ------------ */

void FUN_00470f98(void)

{
  if (*(int32_t *)PTR_DAT_0058f7b4 != 0) {
    ((void (*)(void))(*(void **)PTR_DAT_0058f7b4))();
  }
  return;
}

/* ---- FUN_00470fb0 @ 0x00470fb0 (00470fb0-00470fed, 62 B) ------------ */

void FUN_00470fb0(uint32_t param_1, int32_t param_2, uint32_t *param_3)

{
  int32_t *piVar1;
  void **in_FS_OFFSET;
  uint32_t uStack_20;
  void *puStack_18;
  int32_t fs_parent = 0;

  in_FS_OFFSET = (void **)&fs_parent;
  puStack_18 = (void *)(uintptr_t)0x470fc3;
  /* the -0xc vmt slot dispatches a class function; its result is the
   * object handed back through param_3. SEH scope-table bookkeeping
   * (pcStack_1c = thunk_FUN_00404f10) elided. */
  piVar1 = (int32_t *)((void *(*)(void))(*(void **)(uintptr_t)(param_2 + -0xc)))();
  *param_3 = (uint32_t)(uintptr_t)piVar1;
  uStack_20 = (uint32_t)(uintptr_t)*in_FS_OFFSET;
  *in_FS_OFFSET = (void *)&uStack_20;
  puStack_18 = (void *)&fs_parent;     /* = &stack0xfffffffc */
  ((void (*)(void *, uint32_t, uint32_t))(*(void **)(uintptr_t)(*piVar1 + 0x2c)))((void *)piVar1, 0xffffffff, param_1);
  *in_FS_OFFSET = (void *)(uintptr_t)uStack_20;
  FUN_00471004(0, uStack_20, puStack_18);
  return;
}

/* ---- FUN_00471004 @ 0x00471004 (00471004-0047102c, 41 B) ------------ */
/* Reads its caller's preserved ESI/EBX (the Application object and the
 * value stored into +0x44); left as the decompile's unbound locals. */

void FUN_00471004()

{
  char cVar1;
  uint32_t unaff_EBX;
  int32_t unaff_ESI;

  if (*(int32_t *)(uintptr_t)(unaff_ESI + 0x44) == 0) {
    /* the decompile consumes the flag FUN_00404bbc leaves in AL (its
     * own decompile types it undefined4); call through a cast. */
    cVar1 = ((char (*)(void))FUN_00404bbc)();
    if (cVar1 != '\0') {
      /* no argument at this call site; FUN_0045b3d0's decompile takes
       * the object pointer. */
      ((void (*)(void))FUN_0045b3d0)();
      *(uint32_t *)(uintptr_t)(unaff_ESI + 0x44) = unaff_EBX;
    }
  }
  return;
}

/* ---- FUN_00471030 @ 0x00471030 (00471030-004710d4, 165 B) ----------- */

void FUN_00471030(int32_t param_1)

{
  int32_t iVar1;
  void **in_FS_OFFSET;
  uint32_t uStack_2c;
  void *puStack_24;
  uint32_t local_20;
  int32_t fs_parent = 0;

  in_FS_OFFSET = (void **)&fs_parent;
  /* SEH scope-table bookkeeping (pcStack_1c/pcStack_28, puStack_18) elided */
  *(uint8_t *)(uintptr_t)(param_1 + 0xad) = 1;
  local_20 = (uint32_t)(uintptr_t)*in_FS_OFFSET;
  *in_FS_OFFSET = (void *)&local_20;
  puStack_24 = (void *)(uintptr_t)0x47105c;
  /* one-argument call site; the preamble decl of FUN_0040a140 is
   * (uint32_t,int32_t), so call through a cast. The orphan's address is
   * queued as the callback. */
  ((void (*)(void *))FUN_0040a140)((void *)orphan_00466884);
  iVar1 = *(int32_t *)(uintptr_t)(param_1 + 0x44);
  if (iVar1 != 0) {
    if (*(int32_t *)PTR_DAT_0058f8ac == 3) {
      puStack_24 = (void *)(uintptr_t)0x47108c;
      FUN_0046a998(iVar1, 2);
    }
    else if (*(int32_t *)PTR_DAT_0058f8ac == 7) {
      *(uint8_t *)(uintptr_t)(iVar1 + 0x273) = 1;
    }
    if (*(char *)(uintptr_t)(param_1 + 0x5b) != '\0') {
      if (*(char *)(uintptr_t)(*(int32_t *)(uintptr_t)(param_1 + 0x44) + 0x273) == '\x01') {
        puStack_24 = (void *)(uintptr_t)0x4710ac;
        FUN_004707c0(param_1);
      }
      else {
        puStack_24 = (void *)(uintptr_t)0x4710b5;
        FUN_004690fc((uint32_t)*(int32_t *)(uintptr_t)(param_1 + 0x44), 1);
      }
    }
    uStack_2c = (uint32_t)(uintptr_t)*in_FS_OFFSET;
    *in_FS_OFFSET = (void *)&uStack_2c;
    puStack_24 = (void *)&fs_parent;   /* = &stack0xfffffffc */
    FUN_00470e9c(param_1);
    *in_FS_OFFSET = (void *)(uintptr_t)uStack_2c;
    FUN_004710ea(0, uStack_2c, puStack_24);
    return;
  }
  *in_FS_OFFSET = (void *)(uintptr_t)local_20;
  *(uint8_t *)(uintptr_t)(param_1 + 0xad) = 0;
  return;
}

/* ---- FUN_004710ea @ 0x004710ea (004710ea-0047110d, 36 B) ------------ */
/* Reads its caller's EBP ([ebp-4] holds the object) and tail-recurses
 * while the +0xa4 flag is clear; unaff_EBP stays the decompile's
 * unbound caller-frame local. */

void FUN_004710ea()

{
  int32_t unaff_EBP;
  void **in_FS_OFFSET;
  uint32_t in_stack_00000000;
  uint32_t uStack_c;
  int32_t fs_parent = 0;

  in_FS_OFFSET = (void **)&fs_parent;
  if (*(char *)(uintptr_t)(*(int32_t *)(uintptr_t)(unaff_EBP + -4) + 0xa4) != '\0') {
    *in_FS_OFFSET = (void *)(uintptr_t)in_stack_00000000;
    *(uint8_t *)(uintptr_t)(*(int32_t *)(uintptr_t)(unaff_EBP + -4) + 0xad) = 0;
    return;
  }
  uStack_c = (uint32_t)(uintptr_t)*in_FS_OFFSET;
  *in_FS_OFFSET = (void *)&uStack_c;
  FUN_00470e9c(*(uint32_t *)(uintptr_t)(unaff_EBP + -4));
  *in_FS_OFFSET = (void *)(uintptr_t)uStack_c;
  FUN_004710ea(0, uStack_c, unaff_EBP);
  return;
}

/* ---- FUN_004717e0 @ 0x004717e0 (004717e0-00471843, 100 B) ---------- */

void FUN_004717e0(void)

{
  char cVar1;
  int32_t iVar2;
  int32_t *piVar3;
  HWND pHVar4;
  BOOL BVar5;
  int32_t iVar6;

  iVar2 = (int32_t)FUN_0046e650((int32_t)(uintptr_t)DAT_005935bc);
  if (-1 < iVar2 + -1) {
    iVar6 = 0;
    do {
      /* def types the callee void; the caller consumes the EAX-passed
       * element — EAX passthrough via cast. */
      piVar3 = (int32_t *)((void *(*)(int32_t, uint32_t))FUN_0046e63c)((int32_t)(uintptr_t)DAT_005935bc, (uint32_t)iVar6);
      cVar1 = (char)FUN_0045b794((int32_t)(uintptr_t)piVar3);
      if (cVar1 != '\0') {
        /* one-argument call site; the preamble decl of FUN_0045b3f4 is
         * (uint32_t,int32_t), so call through a cast. */
        pHVar4 = (HWND)((void *(*)(void *))FUN_0045b3f4)(piVar3);
        BVar5 = IsWindowVisible(pHVar4);
        if (BVar5 != 0) {
          pHVar4 = (HWND)((void *(*)(void *))FUN_0045b3f4)(piVar3);
          BVar5 = IsWindowEnabled(pHVar4);
          if (BVar5 != 0) {
            ((void (*)(void))(*(void **)(uintptr_t)(*piVar3 + 0xec)))();
          }
        }
      }
      iVar6 = iVar6 + 1;
      iVar2 = iVar2 + -1;
    } while (iVar2 != 0);
  }
  return;
}

/* ---- FUN_00471844 @ 0x00471844 (00471844-00471864, 33 B) ----------- */
/* Ghidra types this void, but FUN_004718d0 consumes its register
 * return; EAX at exit still holds FUN_00451c10's result (the
 * field-write path does not clobber it), so the value is returned
 * explicitly to preserve the observed behavior. */

uint32_t FUN_00471844(int32_t param_1)

{
  int32_t iVar1;
  POINT tStack_c;

  GetCursorPos(&tStack_c);
  iVar1 = FUN_00451c10((uint32_t)(uintptr_t)&tStack_c, 1);
  if (iVar1 != *(int32_t *)(uintptr_t)(param_1 + 0x48)) {
    *(int32_t *)(uintptr_t)(param_1 + 0x48) = iVar1;
  }
  return (uint32_t)iVar1;
}

/* ---- FUN_004718d0 @ 0x004718d0 (004718d0-004719c3, 244 B) ---------- */

void FUN_004718d0(int32_t param_1)

{
  uint32_t uVar1;
  void **in_FS_OFFSET;
  uint32_t uStack_38;
  void *puStack_30;
  uint32_t local_14;
  uint32_t local_10;
  char local_9;
  int32_t local_8;
  int32_t fs_parent = 0;

  in_FS_OFFSET = (void **)&fs_parent;
  /* SEH scope-table bookkeeping (pcStack_28/pcStack_34, puStack_24) elided */
  local_10 = 0;
  local_14 = 0;
  puStack_30 = (void *)(uintptr_t)0x4718fa;
  local_8 = param_1;
  uVar1 = FUN_00471844(local_8);
  if ((*(char *)(uintptr_t)(local_8 + 0x88) != '\0') && (*(int32_t *)(uintptr_t)(local_8 + 0x48) == 0)) {
    puStack_30 = (void *)(uintptr_t)0x471919;
    FUN_00471e9c(local_8);
  }
  puStack_30 = (void *)(uintptr_t)0x471923;
  FUN_0046f248((int32_t)uVar1, (uint32_t)(uintptr_t)&local_14);
  puStack_30 = (void *)(uintptr_t)0x47192e;
  FUN_004503ac(local_14, (uint32_t)(uintptr_t)&local_10);
  puStack_30 = (void *)(uintptr_t)0x47193b;
  FUN_00471acc((int32_t)(intptr_t)DAT_005935b8, local_10);
  local_9 = '\x01';
  uStack_38 = (uint32_t)(uintptr_t)*in_FS_OFFSET;
  *in_FS_OFFSET = (void *)&uStack_38;
  puStack_30 = (void *)&fs_parent;   /* = &stack0xfffffffc */
  if (*(int16_t *)(uintptr_t)(local_8 + 0x12a) != 0) {
    puStack_30 = (void *)&fs_parent;   /* = &stack0xfffffffc */
    ((void (*)(uint32_t, int32_t, void *))(*(void **)(uintptr_t)(local_8 + 0x128)))(*(uint32_t *)(uintptr_t)(local_8 + 300), local_8, &local_9);
  }
  if (local_9 != '\0') {
    /* FUN_004717e0's own decompile is (void); the call site passes the
     * Application object in a register, so call through a cast. */
    if ((int32_t)*(UINT *)(uintptr_t)(local_8 + 0xc0) < 1) {
      ((void (*)(int32_t))FUN_004717e0)(local_8);
    }
    else if (DAT_005935d8 == (void *)0x0) {
      DAT_005935d8 = (void *)(uintptr_t)SetTimer((HWND)0x0, 0,
                                                 *(UINT *)(uintptr_t)(local_8 + 0xc0),
                                                 (void *)orphan_00471868);
      if (DAT_005935d8 == (void *)0x0) {
        ((void (*)(int32_t))FUN_004717e0)(local_8);
      }
    }
  }
  *in_FS_OFFSET = (void *)(uintptr_t)uStack_38;
  FUN_004719d9(0, uStack_38, puStack_30);
  return;
}

/* ---- FUN_004719d9 @ 0x004719d9 (004719d9-00471a1c, 68 B) ----------- */
/* Reads its caller's EBP ([ebp-5] = the wait flag, [ebp-0x10] = the
 * frame slot FUN_00405958 releases); unaff_EBP stays the decompile's
 * unbound caller-frame local. */

void FUN_004719d9()

{
  char cVar1;
  DWORD DVar2;
  int32_t unaff_EBP;
  void **in_FS_OFFSET;
  uint32_t in_stack_00000000;
  int32_t fs_parent = 0;

  in_FS_OFFSET = (void **)&fs_parent;
  DVar2 = GetCurrentThreadId();
  if (DVar2 == *(DWORD *)PTR_DAT_0058fca0) {
    /* the call site consumes the AL flag FUN_00421d14 leaves; the
     * part-local extern reflects that (its decompile types it void). */
    /* its decompile types it void; the caller consumes the AL flag it
     * leaves — EAX/AL passthrough via cast. */
    cVar1 = ((char (*)(int32_t))FUN_00421d14)(0);
    if (cVar1 != '\0') {
      *(uint8_t *)(uintptr_t)(unaff_EBP + -5) = 0;
    }
  }
  if (*(char *)(uintptr_t)(unaff_EBP + -5) != '\0') {
    WaitMessage();
  }
  *in_FS_OFFSET = (void *)(uintptr_t)in_stack_00000000;
  /* two-argument call site; the preamble decl of FUN_00405958 is
   * one-argument (its real decompile is (int*,int)), so call through a
   * cast; the decompile's third argument (in_stack_00000008) is the
   * call site's register artifact and carries no callee parameter. */
  ((int32_t (*)(void *, int32_t))FUN_00405958)((void *)(uintptr_t)(unaff_EBP + -0x10), 2);
  return;
}

/* ---- FUN_00471acc @ 0x00471acc (00471acc-00471b50, 133 B) ---------- */

void FUN_00471acc(int32_t param_1, uint32_t param_2)

{
  void *pcVar1;
  uint32_t uVar2;
  void **in_FS_OFFSET;
  uint32_t uStack_1c;
  void *pcStack_14;
  int32_t fs_parent = 0;

  in_FS_OFFSET = (void **)&fs_parent;
  /* SEH scope-table bookkeeping (pcStack_18, the 0x471ae0/0x471aec/
   * 0x471b04/0x471b14/0x471b21 stores) elided */
  /* in_ZF: the decompile branches on the ZF FUN_00405d44 leaves
   * (its string compare returns 0 when equal). */
  if (FUN_00405d44(*(uint32_t *)(uintptr_t)(param_1 + 0x54), (int32_t)param_2) == 0) {
    return;
  }
  /* two-argument call site; the preamble decl of FUN_00405988 is
   * one-argument (its real decompile is (int*,int)), so call through a
   * cast. */
  ((void (*)(void *, uint32_t))FUN_00405988)((void *)(uintptr_t)(param_1 + 0x54), param_2);
  if (*(int16_t *)(uintptr_t)(param_1 + 0x122) != 0) {
    ((void (*)(uint32_t, int32_t))(*(void **)(uintptr_t)(param_1 + 0x120)))(*(uint32_t *)(uintptr_t)(param_1 + 0x124), param_1);
    FUN_00471b58();
    return;
  }
  /* third argument is the call site's register artifact;
   * THintAction__vmt11's decompile takes (self, char). */
  uVar2 = (uint32_t)(uintptr_t)((int32_t (*)(void *, int32_t, void *))THintAction__vmt11)
            (PTR_vmt_THintAction_0044556c, 1, (void *)(uintptr_t)param_1);
  FUN_004643dc((void *)(uintptr_t)uVar2, param_2);
  uStack_1c = (uint32_t)(uintptr_t)*in_FS_OFFSET;
  *in_FS_OFFSET = (void *)&uStack_1c;
  pcStack_14 = (void *)&fs_parent;   /* = &stack0xfffffffc */
  /* one-argument call site; the preamble decl of FUN_00404c2c is
   * three-argument, so call through a cast. */
  ((void (*)(void *))FUN_00404c2c)((void *)(uintptr_t)uVar2);
  pcVar1 = pcStack_14;
  *in_FS_OFFSET = (void *)(uintptr_t)uStack_1c;
  pcStack_14 = (void *)FUN_00471b58;
  /* decompile shows 3 register args; TObject.Free's real body is 1-arg —
   * keep the literal call through a 3-arg pointer type. */
  ((void (*)(void *, void *, void *))FUN_00404a30)((void *)(uintptr_t)uVar2, (void *)(uintptr_t)uStack_1c, pcVar1);
  return;
}

/* ---- FUN_00471b58 @ 0x00471b58 (00471b58-00471b5c, 5 B) ------------ */

void FUN_00471b58(void)

{
  return;
}

/* ---- FUN_00471c64 @ 0x00471c64 (00471c64-00471ca4, 65 B) ----------- */

void FUN_00471c64(int32_t param_1, UINT param_2, uint8_t param_3)

{
  UINT_PTR UVar1;

  FUN_00471ca8(param_1);
  UVar1 = SetTimer((HWND)0x0, 0, param_2, (void *)FUN_0046f2a0);
  *(int16_t *)(uintptr_t)(param_1 + 0x8a) = (int16_t)UVar1;
  *(uint8_t *)(uintptr_t)(param_1 + 0x89) = param_3;
  if (*(int16_t *)(uintptr_t)(param_1 + 0x8a) == 0) {
    FUN_00471e9c(param_1);
  }
  return;
}

/* ---- FUN_00471ca8 @ 0x00471ca8 (00471ca8-00471ccc, 37 B) ----------- */

void FUN_00471ca8(int32_t param_1)

{
  if (*(uint16_t *)(uintptr_t)(param_1 + 0x8a) != 0) {
    KillTimer((HWND)0x0, (UINT_PTR)*(uint16_t *)(uintptr_t)(param_1 + 0x8a));
    *(uint16_t *)(uintptr_t)(param_1 + 0x8a) = 0;
  }
  return;
}

/* ---- FUN_00471e28 @ 0x00471e28 (00471e28-00471e98, 113 B) ---------- */

void FUN_00471e28(int32_t param_1)

{
  char cVar1;
  HWND pHVar2;
  BOOL BVar3;
  int32_t nCmdShow;

  if (*(int32_t *)(uintptr_t)(param_1 + 0x84) != 0) {
    cVar1 = (char)FUN_0045b794(*(int32_t *)(uintptr_t)(param_1 + 0x84));
    if (cVar1 != '\0') {
      pHVar2 = (HWND)((void *(*)(void *))FUN_0045b3f4)
                 ((void *)(uintptr_t)*(uint32_t *)(uintptr_t)(param_1 + 0x84));
      BVar3 = IsWindowVisible(pHVar2);
      if (BVar3 != 0) {
        /* the decompile consumes the flag the +0xf0 vmt method leaves in
         * AL; call through a char-returning cast. */
        cVar1 = ((char (*)(void))(*(void **)(uintptr_t)(*(int32_t *)(uintptr_t)(param_1 + 0x84) + 0xf0)))();
        if (cVar1 == '\0') {
          FUN_00471c64(param_1, *(uint32_t *)(uintptr_t)(param_1 + 0x74), 1);
        }
        else {
          nCmdShow = 0;
          pHVar2 = (HWND)((void *(*)(void *))FUN_0045b3f4)
                     ((void *)(uintptr_t)*(uint32_t *)(uintptr_t)(param_1 + 0x84));
          ShowWindow(pHVar2, nCmdShow);
          FUN_004535f0((void *)(uintptr_t)*(uint32_t *)(uintptr_t)(param_1 + 0x84), 0);
        }
      }
    }
  }
  return;
}

/* ---- FUN_00471e9c @ 0x00471e9c (00471e9c-00471ec2, 39 B) ----------- */

void FUN_00471e9c(int32_t param_1)

{
  if (*(int32_t *)(uintptr_t)(param_1 + 0x60) != 0) {
    FUN_00471e28(param_1);
    *(uint32_t *)(uintptr_t)(param_1 + 0x60) = 0;
    *(uint8_t *)(uintptr_t)(param_1 + 0x58) = 0;
    FUN_0046f408();
    FUN_00471ca8(param_1);
  }
  return;
}

/* ---- FUN_004727c4 @ 0x004727c4 (004727c4-0047282d, 106 B) ---------- */

uint32_t FUN_004727c4(int32_t param_1, int32_t *param_2)

{
  HWND pHVar1;
  int32_t iVar2;
  uint32_t uVar3;

  uVar3 = 0;
  pHVar1 = GetCapture();
  if (pHVar1 == (HWND)0x0) {
    pHVar1 = (HWND)(uintptr_t)*param_2;
    iVar2 = *(int32_t *)(uintptr_t)(param_1 + 0x44);
    if ((iVar2 == 0) || (pHVar1 != *(HWND *)(uintptr_t)(iVar2 + 0x29c))) {
      /* one-argument call sites; FUN_004500f8's real decompile lists
       * (HWND, undefined4, DWORD) — the trailing register args are
       * artifacts, so call through a one-argument cast. */
      iVar2 = ((int32_t (*)(void *))FUN_004500f8)(pHVar1);
      while ((iVar2 == 0 && (pHVar1 = GetParent(pHVar1), pHVar1 != (HWND)0x0))) {
        iVar2 = ((int32_t (*)(void *))FUN_004500f8)(pHVar1);
      }
    }
    if (iVar2 != 0) {
      /* two-argument call site; the preamble decl of FUN_00404c2c is
       * three-argument, so call through a cast. */
      uVar3 = (uint32_t)(uintptr_t)((int32_t (*)(int32_t, int32_t *))FUN_00404c2c)
                (iVar2, param_2);
    }
  }
  return uVar3;
}
