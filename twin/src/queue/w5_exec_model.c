/* w5_exec_model.c — Wave-5 batch: execution model (view draw exec,
 * room queue update, view fixups, dynamic-array builder, long-path
 * resolver).
 *
 * Mechanical transcription from decompile/out/decompiled/; each
 * function cites its source below. Substitutions only:
 *   undefined4 -> int32_t, undefined8 -> uint64_t, undefined2 ->
 *   uint16_t, undefined1 -> uint8_t, byte -> uint8_t, uint ->
 *   uint32_t, float10 -> long double; Ghidra paired-undefined4
 * doubles (CONCAT44/SUB84) are the marked real double locals;
 * the in_STn x87 register dance is rendered as marked long double
 * locals with the FS:[0] frame chain dropped.  Multi-shape calls
 * the decompile shows with varying arity (FUN_004a5aa4,
 * FUN_004a78c8, FUN_004bb618, FUN_004238e8, FUN_00402ee8) are
 * extern'd unprototyped, as the binary calls them.
 * Control flow is otherwise the decompile's, exactly.
 */

#include <stdint.h>

/* Ghidra's `code`: any callable. */
typedef void code;

/* --- Win32 shapes the resolver reaches through ---------------------- */
typedef void *HMODULE;
typedef void *HANDLE;
typedef void *FARPROC;
typedef char *LPCSTR;
typedef struct {
    uint32_t dwFileAttributes;
    uint32_t ftCreationTime[2], ftLastAccessTime[2], ftLastWriteTime[2];
    uint32_t nFileSizeHigh, nFileSizeLow, dwReserved0, dwReserved1;
    char     cFileName[260];
    char     cAlternateFileName[14];
} WIN32_FIND_DATAA_ST;

/* --- out-of-batch callees (cited addresses) ------------------------- */
extern void FUN_0049e748(void);                            /* 0x0049e748 */
/* FUN_0049e774 takes a stdcall double that the decompiler dropped. The first
 * call site pushes the literal 12000.0 (0x40c77000, 0); the remaining ones
 * pass frame-local z doubles that the twin's software renderer does not
 * consume, so they are passed as an explicit zero rather than left as an
 * indeterminate register. */
extern void FUN_0049e774(double value);                    /* 0x0049e774 */
extern void FUN_0049caa8(void *list);                      /* 0x0049caa8 */
extern int32_t FUN_0049c394(void);                         /* 0x0049c394 */
extern int32_t FUN_0049c3d8(void);                         /* 0x0049c3d8 */
extern void FUN_0049b984(int32_t idx);                     /* 0x0049b984 */
extern void FUN_0049b8b4(int32_t idx, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t);                     /* 0x0049b8b4 */
extern char FUN_004a636c(void *obj);                       /* 0x004a636c */
extern void *FUN_004a6458(void *obj);                      /* 0x004a6458 */
extern void *FUN_004a7d28(void *obj);                      /* 0x004a7d28 */
extern char FUN_004a7c3c(void *obj);                       /* 0x004a7c3c */
extern void FUN_004a7804(void *slot, void *arg);           /* 0x004a7804 */
extern void FUN_004a78c8();                                /* 0x004a78c8 draw-slot */
extern void FUN_004a5aa4();                                /* 0x004a5aa4 draw */
extern void FUN_004a5a58(void *slot, void *arg);           /* 0x004a5a58 */
extern void FUN_004a1a90(int32_t flag);                    /* 0x004a1a90 */
extern int32_t FUN_004ad5c0(void *list, int32_t idx);      /* 0x004ad5c0 */
extern uint32_t FUN_004ad5d4(uint8_t *list, int32_t idx);        /* 0x004ad5d4 */
extern int32_t FUN_004ad5e8(void *list, int32_t idx);      /* 0x004ad5e8 */
extern void FUN_004ad610(void *list, int32_t idx, void *out); /* 0x004ad610 */
extern int32_t FUN_004aeeb4(void *list, void *item);       /* 0x004aeeb4 */
extern int32_t FUN_004aeee0(void *list, void *item, int32_t idx); /* 0x004aeee0 */
extern char FUN_004afcc4(int32_t id);                      /* 0x004afcc4 */
extern char FUN_004b037c(void *obj, int32_t idx);          /* 0x004b037c */
extern void FUN_004b20b0(void *a, void *b, int32_t idx);   /* 0x004b20b0 */
extern void FUN_004beaf4(void);                            /* 0x004beaf4 */
extern void FUN_004bebec(void);                            /* 0x004bebec */
extern void FUN_004beb60(void);                            /* 0x004beb60 */
extern void FUN_004bb618();                                /* 0x004bb618 angle pair */
extern void FUN_004bb504(void *a, void *b);                /* 0x004bb504 */
extern void FUN_004bb964(void *obj, void *out);            /* 0x004bb964 */
extern void FUN_00403488(void);                            /* 0x00403488 fsqrt */
extern int32_t FUN_00403498(void);                         /* 0x00403498 */
extern int32_t FUN_004238e8();                             /* 0x004238e8 */
extern void FUN_00402ee8();                                /* 0x00402ee8 range error */
extern void FUN_00402dcc(void **slot, int32_t size);       /* 0x00402dcc */
extern void *FUN_00402d98(int32_t size);                   /* 0x00402d98 */
extern void FUN_004030a8(int32_t *dst, int32_t *src, int32_t n); /* 0x004030a8 */
extern void FUN_00403b50(int32_t *dst, int32_t n, int32_t v);    /* 0x00403b50 */
extern void FUN_00406534(int32_t *a, int32_t *b, int32_t n);     /* 0x00406534 (thunk target) */
extern void FUN_00406d74(int32_t *a, int32_t *b, int32_t c, int32_t n); /* 0x00406d74 */
extern void FUN_00406d8c(void *slot, void *filler);        /* 0x00406d8c */
extern char *FUN_0040704c(char *s);                      /* 0x0040704c */
extern void *GetModuleHandleA(const char *name);           /* kernel32 */
extern void *GetProcAddress(void *mod, const char *name);  /* kernel32 */
extern int32_t lstrcpynA(char *dst, const char *src, int32_t n);   /* kernel32 */
extern int32_t lstrlenA(const char *s);                    /* kernel32 */
extern HANDLE FindFirstFileA(const char *name, void *fd);  /* kernel32 */
extern int32_t FindClose(HANDLE h);                        /* kernel32 */

/* --- globals (addresses per decompile) ------------------------------ */
extern void *PTR_DAT_0058fac4;   /* 0x0058fac4 view list           */
extern void *PTR_DAT_0058f838;   /* 0x0058f838 application object  */
extern void *PTR_DAT_0058f468;   /* 0x0058f468 background object   */
extern void *PTR_DAT_0058f3a0;   /* 0x0058f3a0 builtin-sprite tbl  */
extern int32_t DAT_0058d5a4;     /* 0x0058d5a4 room-def table      */
extern int32_t DAT_0058d5ac;     /* 0x0058d5ac room-state table    */
extern double _DAT_004bdebc;     /* 0x004bdebc 0.0                 */
extern float  _DAT_004bdec0;     /* 0x004bdec0                     */
extern float  _DAT_004bdec4;     /* 0x004bdec4                     */
extern float  _DAT_004bdec8;     /* 0x004bdec8                     */
extern float  _DAT_004bdecc;     /* 0x004bdecc                     */
extern float  _DAT_004bded0;     /* 0x004bded0                     */
extern double _DAT_004be07c;     /* 0x004be07c                     */
extern double _DAT_004be080;     /* 0x004be080 0.0                 */
extern double _DAT_004be084;     /* 0x004be084                     */
extern double _DAT_004be38c;     /* 0x004be38c                     */
extern double _DAT_004be390;     /* 0x004be390                     */
extern float  _DAT_004bea4c;     /* 0x004bea4c                     */
extern float  _DAT_004bea50;     /* 0x004bea50                     */
extern float  _DAT_004bea54;     /* 0x004bea54                     */
extern double _DAT_004bf764;     /* 0x004bf764                     */
extern double _DAT_004bf76c;     /* 0x004bf76c                     */
extern double _DAT_004bf770;     /* 0x004bf770                     */

/* ==================================================================== */
/* FUN_004befb4 @ 0x004befb4  body 004befb4-004bf762  (1967 B)          */
/* Draw-exec: clears/back-tile pass, instance/instance-and-tile         */
/* merge pass by depth, foreground-tile pass, application background.   */
/* ==================================================================== */
void FUN_004befb4(int32_t *param_1)

{
  int32_t iVar1;
  int32_t iVar2;
  int32_t iVar3;
  int32_t iVar4;
  double dVar5;
  void *puVar6;
  char cVar7;
  uint16_t uVar8;
  int32_t iVar9;
  int32_t uVar10;
  int32_t uVar11;
  int32_t ebp_local;                 /* decompile: unaff_EBP */
  int32_t iVar12;
  long double st0;                   /* decompile: in_ST0..in_ST7 x87 */
  long double st1;
  long double st2;
  long double st3;
  long double st4;
  long double st5;
  long double st6;
  long double st7;
  long double fVar13;
  int32_t uVar14;
  int32_t uVar15;
  double dVar16;
  double dVar18;
  uint64_t uVar19;
  uint64_t uVar20;
  double dVar21;
  uint64_t uVar22;
  uint64_t uVar23;
  int32_t uVar24;
  int32_t uVar25;
  int32_t uVar26;
  uint16_t uVar27;
  double local_10c;
  double local_7c;                   /* decompile: local_7c+uStack_78 pair */
  double local_74;                   /* decompile: local_74+uStack_70 pair */
  int32_t local_6c;
  int32_t local_60;
  int32_t local_5c;
  double local_54;
  double local_44;                   /* decompile: local_44+uStack_40 pair */
  double local_3c;                   /* decompile: local_3c+uStack_38 pair */
  int32_t local_34;
  char local_24;
  int32_t local_1c;
  int32_t local_18;
  int32_t local_14;

  puVar6 = PTR_DAT_0058fac4;
  iVar1 = *param_1;
  iVar2 = param_1[1];
  iVar3 = param_1[2];
  iVar4 = param_1[3];
  FUN_0049e748();
  if (*(char *)(*(int32_t *)puVar6 + 0x1c) != '\0') {
    FUN_0049caa8(*(void **)(*(int32_t *)puVar6 + 0x18));
  }
  FUN_0049e774(12000.0);
  iVar12 = 0;
  do {
    iVar9 = FUN_004ad5c0(puVar6, iVar12);
    if (((*(char *)(iVar9 + 4) != '\0') && (*(char *)(iVar9 + 5) == '\0')) &&
       (cVar7 = FUN_004a7c3c(*(void **)(iVar9 + 8)), cVar7 != '\0')) {
      uVar20 = *(uint64_t *)(iVar9 + 0x10);
      uVar23 = *(uint64_t *)(iVar9 + 0x18);
      uVar27 = (uint16_t)*(int32_t *)(iVar9 + 0x3c);
      uVar11 = *(int32_t *)(iVar9 + 0x38);
      uVar24 = *(int32_t *)(iVar9 + 0x44);
      uVar25 = *(int32_t *)(iVar9 + 0x40);
      dVar21 = (double)iVar1;
      dVar18 = (double)iVar2;
      local_1c = iVar3 - iVar1;
      local_18 = iVar4 - iVar2;
      dVar16 = (double)local_18;
      uVar26 = *(int32_t *)(iVar9 + 0x48);
      uVar15 = *(int32_t *)(iVar9 + 0x54);
      uVar14 = *(int32_t *)(iVar9 + 0x50);
      st7 = st6;                       /* decompile: in_ST7 = in_ST6 */
      uVar10 = (int32_t)FUN_004a7d28(*(void **)(iVar9 + 8));
      FUN_004a78c8((void *)uVar10,*(uint8_t *)(iVar9 + 0x20),*(uint8_t *)(iVar9 + 0x21),
                   uVar14,uVar15,uVar26,dVar16,(double)local_1c,dVar18,dVar21,uVar25,
                   uVar24,uVar11,uVar27,uVar23,uVar20);
    }
    iVar12 = iVar12 + 1;
  } while (iVar12 != 8);
  iVar9 = 0;
  iVar12 = 0;
  FUN_004beaf4();
  local_10c = (double)st0;             /* decompile: (double)in_ST0 */
  while (((iVar9 < *(int32_t *)(*(int32_t *)puVar6 + 0x88) ||
          (iVar12 < *(int32_t *)(*(int32_t *)puVar6 + 0x68))) ||
         (_DAT_004bf764 < local_10c))) {
    if (iVar9 < *(int32_t *)(*(int32_t *)puVar6 + 0x88)) {
      FUN_004ad610(puVar6, iVar9, &local_7c);
    }
    if (iVar12 < *(int32_t *)(*(int32_t *)puVar6 + 0x68)) {
      ebp_local = FUN_004ad5e8(puVar6, iVar12);
    }
    if ((iVar12 < *(int32_t *)(*(int32_t *)puVar6 + 0x68)) &&
        (*(char *)(ebp_local + 0x108) != '\0')) {
      iVar12 = iVar12 + 1;
    }
    else if ((iVar12 < *(int32_t *)(*(int32_t *)puVar6 + 0x68)) &&
             (*(char *)(ebp_local + 200) == '\0')) {
      iVar12 = iVar12 + 1;
    }
    else if ((iVar9 < *(int32_t *)(*(int32_t *)puVar6 + 0x88)) && (local_24 == '\0')) {
      iVar9 = iVar9 + 1;
    }
    else if (((iVar12 < *(int32_t *)(*(int32_t *)puVar6 + 0x68)) &&
             (local_10c < *(double *)(ebp_local + 0x48))) ||
            (((iVar9 < *(int32_t *)(*(int32_t *)puVar6 + 0x88) && (local_10c < local_54)) ||
             (local_10c <= _DAT_004bf764)))) {
      if ((*(int32_t *)(*(int32_t *)puVar6 + 0x68) <= iVar12) ||
         ((iVar9 < *(int32_t *)(*(int32_t *)puVar6 + 0x88) &&
           (*(double *)(ebp_local + 0x48) < local_54))))
      {
        FUN_0049e774(0.0);
        if (local_60 * local_44 + local_7c <= local_7c) {
          dVar21 = local_60 * local_44 + local_7c;
        }
        else {
          dVar21 = local_7c;
        }
        if (local_7c <= local_60 * local_44 + local_7c) {
          dVar18 = local_60 * local_44 + local_7c;
        }
        else {
          dVar18 = local_7c;
        }
        if (local_5c * local_3c + local_74 <= local_74) {
          dVar16 = local_5c * local_3c + local_74;
        }
        else {
          dVar16 = local_74;
        }
        if (local_74 <= local_5c * local_3c + local_74) {
          dVar5 = local_5c * local_3c + local_74;
        }
        else {
          dVar5 = local_74;
        }
        if (((dVar21 <= (double)iVar3) && (dVar16 <= (double)iVar4)) &&
           (((double)iVar1 <= dVar18 &&
            (((double)iVar2 <= dVar5 &&
              (cVar7 = FUN_004a7c3c((void *)local_6c), cVar7 != '\0')))))) {
          uVar11 = (int32_t)FUN_004a7d28((void *)local_6c);
          FUN_004a7804((void *)uVar11, &local_34);
        }
        iVar9 = iVar9 + 1;
      }
      else {
        FUN_0049e774(0.0);
        cVar7 = FUN_004b037c(*(void **)(ebp_local + 0xd0), 8);
        if (cVar7 == '\0') {
          cVar7 = FUN_004a636c(*(void **)(ebp_local + 8));
          if (cVar7 != '\0') {
            if ((((*(double *)(ebp_local + 0x20) == _DAT_004bf76c) &&
                 (*(double *)(ebp_local + 0x28) == _DAT_004bf76c)) &&
                (*(double *)(ebp_local + 0x30) == _DAT_004bf770)) &&
               ((*(int32_t *)(ebp_local + 0x40) == 0xffffff &&
                (*(double *)(ebp_local + 0x38) == _DAT_004bf76c)))) {
              uVar8 = (uint16_t)FUN_004238e8();
              uVar11 = (int32_t)FUN_004a6458(*(void **)(ebp_local + 8));
              FUN_004a5a58((void *)uVar11, (void *)(uint32_t)uVar8);
            }
            else {
              uVar20 = *(uint64_t *)(ebp_local + 0x50);
              uVar23 = *(uint64_t *)(ebp_local + 0x58);
              uVar27 = (uint16_t)*(int32_t *)(ebp_local + 0x24);
              uVar11 = *(int32_t *)(ebp_local + 0x20);
              uVar24 = *(int32_t *)(ebp_local + 0x2c);
              uVar25 = *(int32_t *)(ebp_local + 0x28);
              uVar22 = *(uint64_t *)(ebp_local + 0x30);
              uVar19 = *(uint64_t *)(ebp_local + 0x38);
              uVar8 = (uint16_t)FUN_004238e8();
              uVar26 = (int32_t)FUN_004a6458(*(void **)(ebp_local + 8));
              FUN_004a5aa4((void *)uVar26,(void *)(uint32_t)uVar8,
                           *(int32_t *)(ebp_local + 0x40),uVar19,uVar22,uVar25,
                           uVar24,uVar11,uVar27,uVar23,uVar20);
            }
          }
        }
        else {
          FUN_004b20b0((void *)ebp_local,(void *)ebp_local,8);
        }
        iVar12 = iVar12 + 1;
      }
    }
    else {
      fVar13 = st7;
      FUN_0049e774(0.0);
      FUN_004bebec();
      FUN_004beb60();
      local_10c = (double)st1;
      st1 = st2;
      st2 = st3;
      st3 = st4;
      st4 = st5;
      st5 = st6;
      st6 = st7;
      st7 = fVar13;
    }
  }
  FUN_0049e774(0.0);
  iVar12 = 0;
  do {
    iVar9 = FUN_004ad5c0(puVar6, iVar12);
    if (((*(char *)(iVar9 + 4) != '\0') && (*(char *)(iVar9 + 5) != '\0')) &&
       (cVar7 = FUN_004a7c3c(*(void **)(iVar9 + 8)), cVar7 != '\0')) {
      uVar20 = *(uint64_t *)(iVar9 + 0x10);
      uVar23 = *(uint64_t *)(iVar9 + 0x18);
      uVar27 = (uint16_t)*(int32_t *)(iVar9 + 0x3c);
      uVar11 = *(int32_t *)(iVar9 + 0x38);
      uVar24 = *(int32_t *)(iVar9 + 0x44);
      uVar25 = *(int32_t *)(iVar9 + 0x40);
      dVar21 = (double)iVar1;
      dVar18 = (double)iVar2;
      local_18 = iVar3 - iVar1;
      local_14 = iVar4 - iVar2;
      dVar16 = (double)local_14;
      uVar26 = *(int32_t *)(iVar9 + 0x48);
      uVar15 = *(int32_t *)(iVar9 + 0x54);
      uVar14 = *(int32_t *)(iVar9 + 0x50);
      local_1c = iVar1;
      uVar10 = (int32_t)FUN_004a7d28(*(void **)(iVar9 + 8));
      FUN_004a78c8((void *)uVar10,*(uint8_t *)(iVar9 + 0x20),*(uint8_t *)(iVar9 + 0x21),
                   uVar14,uVar15,uVar26,dVar16,(double)local_18,dVar18,dVar21,uVar25,
                   uVar24,uVar11,uVar27,uVar23,uVar20);
    }
    iVar12 = iVar12 + 1;
  } while (iVar12 != 8);
  FUN_0049e774(0.0);
  cVar7 = FUN_004a636c(*(void **)PTR_DAT_0058f838);
  if (cVar7 != '\0') {
    local_1c = FUN_0049c394();
    dVar21 = (double)local_1c;
    local_18 = FUN_0049c3d8();
    dVar18 = (double)local_18;
    uVar8 = 0;
    uVar26 = 0;
    uVar25 = 0x3ff00000;               /* high half of 1.0 */
    uVar24 = 0;
    uVar23 = 0;
    uVar20 = 0x3ff0000000000000;       /* 1.0 */
    uVar11 = (int32_t)FUN_004a6458(*(void **)PTR_DAT_0058f838);
    FUN_004a5aa4((void *)uVar11,*(void **)PTR_DAT_0058f468,0xffffff,
                 *(double *)&uVar20,*(double *)&uVar23,*(double *)&uVar24,
                 /* decompile: uVar20,uVar23,uVar24,uVar25/uVar24,uVar26/uVar8 pairs */
                 *(double *)&uVar25,*(double *)&uVar26,*(double *)&uVar8,
                 dVar18,dVar21);
  }
  return;
}

/* ==================================================================== */
/* FUN_004bda50 @ 0x004bda50  body 004bda50-004bdebb  (1132 B)          */
/* Per-room queue update: integrate tile/instance motion, force-field   */
/* attractors, wobble offsets.                                          */
/* ==================================================================== */
void FUN_004bda50(int32_t param_1)

{
  int32_t iVar1;
  int32_t iVar2;
  double dVar3;
  float fVar4;
  int32_t iVar5;
  long double fVar6;                   /* decompile: in_ST0/fVar6 */
  int32_t local_8c;
  double local_84;
  double local_7c;
  double local_74;
  double local_6c;
  double local_64;
  double local_5c;
  double local_54;
  double local_4c;
  double local_44;
  double local_3c;
  double local_34;
  int32_t local_2c;
  int32_t local_28;
  int32_t local_24;
  long double local_20;                /* decompile: float10 local_20 */
  int32_t local_14;

  iVar1 = DAT_0058d5ac + param_1 * 0x58;
  local_2c = *(int32_t *)(iVar1 + 8);
  if (-1 < local_2c + -1) {
    local_8c = 0;
    do {
      iVar2 = *(int32_t *)(iVar1 + 4) + local_8c * 0x68;
      local_28 = DAT_0058d5a4 + *(int32_t *)(iVar2 + 4) * 0x120;
      *(int32_t *)(iVar2 + 0x20) = *(int32_t *)(iVar2 + 0x10);
      *(int32_t *)(iVar2 + 0x24) = *(int32_t *)(iVar2 + 0x14);
      *(int32_t *)(iVar2 + 0x28) = *(int32_t *)(iVar2 + 0x18);
      *(int32_t *)(iVar2 + 0x2c) = *(int32_t *)(iVar2 + 0x1c);
      *(double *)(iVar2 + 0x30) = *(double *)(iVar2 + 0x30) + *(double *)(local_28 + 0x68);
      if (*(double *)(iVar2 + 0x30) < _DAT_004bdebc) {
        *(int32_t *)(iVar2 + 0x30) = 0;
        *(int32_t *)(iVar2 + 0x34) = 0;
      }
      *(double *)(iVar2 + 0x38) = *(double *)(iVar2 + 0x38) + *(double *)(local_28 + 0x88);
      *(double *)(iVar2 + 0x40) = *(double *)(iVar2 + 0x40) + *(double *)(local_28 + 0xb8);
      local_4c = 0.0;
      local_44 = 0.0;
      if ((*(double *)(local_28 + 0x98) != _DAT_004bdebc) ||
          (0 < *(int32_t *)(iVar1 + 0x18))) {
        FUN_004bb618(&local_84,&local_7c);
        if (*(double *)(local_28 + 0x98) != _DAT_004bdebc) {
          FUN_004bb618(&local_74,&local_6c);
          local_84 = local_84 + local_74;
          local_7c = local_7c + local_6c;
        }
        if (-1 < *(int32_t *)(iVar1 + 0x18) + -1) {
          iVar5 = 0;
          fVar6 = 0.0L;                /* decompile: fVar6 = in_ST0 */
          local_24 = *(int32_t *)(iVar1 + 0x18);
          do {
            if (*(char *)(*(int32_t *)(iVar1 + 0x14) + iVar5 * 0x30) != '\0') {
              local_64 = *(double *)(*(int32_t *)(iVar1 + 0x14) + 8 + iVar5 * 0x30) -
                         *(double *)(iVar2 + 0x10);
              local_5c = *(double *)(*(int32_t *)(iVar1 + 0x14) + 0x10 + iVar5 * 0x30) -
                         *(double *)(iVar2 + 0x18);
              local_20 = (long double)local_64 * (long double)local_64;
              /* decompile shifts ST0..ST5 down, then FUN_00403488 (fsqrt) */
              FUN_00403488();
              local_54 = (double)fVar6;
              if ((((local_54 <= *(double *)(*(int32_t *)(iVar1 + 0x14) + 0x20 + iVar5 * 0x30)) &&
                   (local_54 != _DAT_004bdebc)) &&
                  (*(double *)(*(int32_t *)(iVar1 + 0x14) + 0x18 + iVar5 * 0x30) !=
                   _DAT_004bdebc)) &&
                 (*(double *)(*(int32_t *)(iVar1 + 0x14) + 0x20 + iVar5 * 0x30) != _DAT_004bdebc
                 )) {
                local_74 = (*(double *)(*(int32_t *)(iVar1 + 0x14) + 0x18 + iVar5 * 0x30) *
                            local_64) / local_54;
                local_6c = (*(double *)(*(int32_t *)(iVar1 + 0x14) + 0x18 + iVar5 * 0x30) *
                            local_5c) / local_54;
                if (*(int32_t *)(*(int32_t *)(iVar1 + 0x14) + 0x28 + iVar5 * 0x30) == 1) {
                  local_74 = ((*(double *)(*(int32_t *)(iVar1 + 0x14) + 0x20 + iVar5 * 0x30) -
                               local_54) * local_74) /
                             *(double *)(*(int32_t *)(iVar1 + 0x14) + 0x20 + iVar5 * 0x30);
                  local_6c = ((*(double *)(*(int32_t *)(iVar1 + 0x14) + 0x20 + iVar5 * 0x30) -
                               local_54) * local_6c) /
                             *(double *)(*(int32_t *)(iVar1 + 0x14) + 0x20 + iVar5 * 0x30);
                }
                if (*(int32_t *)(*(int32_t *)(iVar1 + 0x14) + 0x28 + iVar5 * 0x30) == 2) {
                  dVar3 = (*(double *)(*(int32_t *)(iVar1 + 0x14) + 0x20 + iVar5 * 0x30) -
                           local_54) /
                          *(double *)(*(int32_t *)(iVar1 + 0x14) + 0x20 + iVar5 * 0x30);
                  local_74 = dVar3 * dVar3 * local_74;
                  dVar3 = (*(double *)(*(int32_t *)(iVar1 + 0x14) + 0x20 + iVar5 * 0x30) -
                           local_54) /
                          *(double *)(*(int32_t *)(iVar1 + 0x14) + 0x20 + iVar5 * 0x30);
                  local_6c = dVar3 * dVar3 * local_6c;
                }
                if (*(char *)(*(int32_t *)(iVar1 + 0x14) + 0x2c + iVar5 * 0x30) == '\0') {
                  local_4c = local_4c + local_74;
                  local_44 = local_44 + local_6c;
                }
                else {
                  local_84 = local_84 + local_74;
                  local_7c = local_7c + local_6c;
                }
              }
            }
            iVar5 = iVar5 + 1;
            local_24 = local_24 + -1;
          } while (local_24 != 0);
        }
        FUN_004bb504((void *)(iVar2 + 0x38),(void *)(iVar2 + 0x30));
      }
      fVar4 = (float)((*(int32_t *)(iVar2 + 8) + *(int32_t *)(iVar2 + 100) * 3) % 0x18) /
              _DAT_004bdec0;
      if (_DAT_004bdec4 < fVar4) {
        fVar4 = _DAT_004bdec8 - fVar4;
      }
      local_3c = (double)(fVar4 - _DAT_004bdecc);
      local_14 = (*(int32_t *)(iVar2 + 8) + *(int32_t *)(iVar2 + 100) * 4) % 0x14;
      fVar4 = (float)local_14 / _DAT_004bded0;
      if (_DAT_004bdec4 < fVar4) {
        fVar4 = _DAT_004bdec8 - fVar4;
      }
      local_34 = (double)(fVar4 - _DAT_004bdecc);
      dVar3 = local_3c * *(double *)(local_28 + 0x90) + *(double *)(iVar2 + 0x38);
      /* decompile passes 0x14 and the composed y/x through the stack
       * slot pair the callee's later params occupy */
      FUN_004bb618(&local_84,&local_7c,0x14,
                   local_34 * *(double *)(local_28 + 0x70) + *(double *)(iVar2 + 0x30),
                   dVar3);
      *(double *)(iVar2 + 0x10) = *(double *)(iVar2 + 0x10) + local_84 + local_4c;
      *(double *)(iVar2 + 0x18) = *(double *)(iVar2 + 0x18) + local_7c + local_44;
      local_8c = local_8c + 1;
      local_2c = local_2c + -1;
    } while (local_2c != 0);
  }
  return;
}

/* ==================================================================== */
/* FUN_004beca4 @ 0x004beca4  body 004beca4-004befb2  (783 B)           */
/* View-position fixups: scroll-follow instance views, clamp to room,   */
/* then per-view begin/end callbacks.                                   */
/* ==================================================================== */
void FUN_004beca4(void)

{
  uint32_t uVar1;
  uint32_t uVar2;
  char cVar3;
  int32_t iVar4;
  int32_t iVar5;
  int32_t iVar6;
  int32_t iVar7;
  int32_t iVar8;
  int32_t iVar9;
  int32_t local_20;
  int32_t local_1c;

  if (*(char *)(*(int32_t *)PTR_DAT_0058fac4 + 0x40) == '\0') {
    iVar9 = 0;
    do {
      FUN_0049b984(iVar9);
      iVar9 = iVar9 + 1;
    } while (iVar9 != 8);
  }
  else {
    iVar9 = 0;
    do {
      iVar4 = (int32_t)FUN_004ad5d4(PTR_DAT_0058fac4, iVar9);
      if (*(char *)(iVar4 + 4) != '\0') {
        iVar8 = 0;
        if (*(int32_t *)(iVar4 + 0x40) < 100000) {
          cVar3 = FUN_004afcc4(*(int32_t *)(iVar4 + 0x40));
          if (cVar3 == '\0') goto LAB_004bef1f;
          iVar5 = FUN_004aeeb4(PTR_DAT_0058fac4, *(void **)(iVar4 + 0x40));
          if (-1 < iVar5 + -1) {
            local_20 = 0;
            do {
              iVar8 = FUN_004aeee0(PTR_DAT_0058fac4, *(void **)(iVar4 + 0x40), local_20);
              if (*(char *)(iVar8 + 0x108) == '\0') break;
              iVar8 = 0;
              local_20 = local_20 + 1;
              iVar5 = iVar5 + -1;
            } while (iVar5 != 0);
          }
        }
        else {
          iVar5 = *(int32_t *)(*(int32_t *)PTR_DAT_0058fac4 + 0x68);
          if (-1 < iVar5 + -1) {
            local_20 = 0;
            do {
              iVar8 = FUN_004ad5e8(PTR_DAT_0058fac4, local_20);
              if ((*(char *)(iVar8 + 0x108) == '\0') &&
                 (*(int32_t *)(iVar8 + 4) == *(int32_t *)(iVar4 + 0x40))) break;
              iVar8 = 0;
              local_20 = local_20 + 1;
              iVar5 = iVar5 + -1;
            } while (iVar5 != 0);
          }
        }
        if (iVar8 != 0) {
          iVar8 = *(int32_t *)(iVar4 + 8);
          local_1c = *(int32_t *)(iVar4 + 0xc);
          iVar6 = FUN_00403498();
          iVar7 = FUN_00403498();
          iVar5 = *(int32_t *)(iVar4 + 0x30);
          uVar1 = *(uint32_t *)(iVar4 + 0x10);
          if (iVar5 * 2 < (int32_t)uVar1) {
            if (iVar6 - iVar5 < *(int32_t *)(iVar4 + 8)) {
              iVar8 = iVar6 - *(int32_t *)(iVar4 + 0x30);
            }
            else if ((int32_t)(*(int32_t *)(iVar4 + 8) + uVar1) < iVar6 + iVar5) {
              iVar8 = (iVar6 + *(int32_t *)(iVar4 + 0x30)) - uVar1;
            }
          }
          else {
            iVar8 = (int32_t)uVar1 >> 1;
            if (iVar8 < 0) {
              iVar8 = iVar8 + (uint32_t)((uVar1 & 1) != 0);
            }
            iVar8 = iVar6 - iVar8;
          }
          uVar2 = *(uint32_t *)(iVar4 + 0x14);
          if (*(int32_t *)(iVar4 + 0x34) * 2 < (int32_t)uVar2) {
            if (iVar7 - *(int32_t *)(iVar4 + 0x34) < *(int32_t *)(iVar4 + 0xc)) {
              local_1c = iVar7 - *(int32_t *)(iVar4 + 0x34);
            }
            else if ((int32_t)(*(int32_t *)(iVar4 + 0xc) + uVar2) < iVar7 + *(int32_t *)(iVar4 + 0x34)) {
              local_1c = (iVar7 + *(int32_t *)(iVar4 + 0x34)) - uVar2;
            }
          }
          else {
            local_1c = (int32_t)uVar2 >> 1;
            if (local_1c < 0) {
              local_1c = local_1c + (uint32_t)((uVar2 & 1) != 0);
            }
            local_1c = iVar7 - local_1c;
          }
          if (iVar8 < 0) {
            iVar8 = 0;
          }
          if (*(int32_t *)(*(int32_t *)PTR_DAT_0058fac4 + 0xc) < (int32_t)(uVar1 + iVar8)) {
            iVar8 = *(int32_t *)(*(int32_t *)PTR_DAT_0058fac4 + 0xc) - uVar1;
          }
          if (local_1c < 0) {
            local_1c = 0;
          }
          if (*(int32_t *)(*(int32_t *)PTR_DAT_0058fac4 + 0x10) < (int32_t)(local_1c + uVar2)) {
            local_1c = *(int32_t *)(*(int32_t *)PTR_DAT_0058fac4 + 0x10) - uVar2;
          }
          if (-1 < *(int32_t *)(iVar4 + 0x38)) {
            iVar5 = *(int32_t *)(iVar4 + 8);
            if ((iVar8 < iVar5) && (*(int32_t *)(iVar4 + 0x38) < iVar5 - iVar8)) {
              iVar8 = iVar5 - *(int32_t *)(iVar4 + 0x38);
            }
            iVar5 = *(int32_t *)(iVar4 + 8);
            if ((iVar5 < iVar8) && (*(int32_t *)(iVar4 + 0x38) < iVar8 - iVar5)) {
              iVar8 = iVar5 + *(int32_t *)(iVar4 + 0x38);
            }
          }
          if (-1 < *(int32_t *)(iVar4 + 0x3c)) {
            iVar5 = *(int32_t *)(iVar4 + 0xc);
            if ((local_1c < iVar5) && (*(int32_t *)(iVar4 + 0x3c) < iVar5 - local_1c)) {
              local_1c = iVar5 - *(int32_t *)(iVar4 + 0x3c);
            }
            iVar5 = *(int32_t *)(iVar4 + 0xc);
            if ((iVar5 < local_1c) && (*(int32_t *)(iVar4 + 0x3c) < local_1c - iVar5)) {
              local_1c = iVar5 + *(int32_t *)(iVar4 + 0x3c);
            }
          }
          *(int32_t *)(iVar4 + 8) = iVar8;
          *(int32_t *)(iVar4 + 0xc) = local_1c;
        }
      }
LAB_004bef1f:
      iVar9 = iVar9 + 1;
    } while (iVar9 != 8);
    iVar9 = 0;
    do {
      iVar4 = (int32_t)FUN_004ad5d4(PTR_DAT_0058fac4, iVar9);
      FUN_0049b984(iVar9);
      if (*(char *)(iVar4 + 4) != '\0') {
        FUN_0049b8b4(iVar9, 0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0);
      }
      iVar9 = iVar9 + 1;
    } while (iVar9 != 8);
  }
  return;
}

/* ==================================================================== */
/* FUN_004be088 @ 0x004be088  body 004be088-004be38a  (771 B)           */
/* Per-room transition-region scan: instances inside an enabled         */
/* region get the region's effect applied by effect kind.               */
/* ==================================================================== */
void FUN_004be088(int32_t param_1)

{
  int32_t iVar1;
  int32_t iVar2;
  double dVar3;
  double dVar4;
  int32_t iVar5;
  int32_t iVar6;
  int32_t *puVar7;
  int32_t *puVar8;
  uint8_t bVar9;
  long double fVar10;
  long double local_1c;
  int32_t local_a4;
  int32_t local_8c;
  int32_t local_88;
  int32_t local_84;
  int32_t local_80;
  int32_t local_54;
  int32_t local_50;
  int32_t local_4c;
  int32_t local_48;
  int32_t local_44;
  int32_t local_40;
  int32_t local_3c;
  int32_t local_34;
  int32_t local_30;
  int32_t local_2c;
  int32_t local_28;
  int32_t local_24;

  bVar9 = 0;
  iVar1 = DAT_0058d5ac + param_1 * 0x58;
  local_8c = *(int32_t *)(iVar1 + 0x30);
  if (-1 < local_8c + -1) {
    iVar6 = 0;
    do {
      if ((((*(double *)(*(int32_t *)(iVar1 + 0x2c) + 8 + iVar6 * 0x38) <
             *(double *)(*(int32_t *)(iVar1 + 0x2c) + 0x10 + iVar6 * 0x38)) &&
           (*(double *)(*(int32_t *)(iVar1 + 0x2c) + 0x18 + iVar6 * 0x38) <
            *(double *)(*(int32_t *)(iVar1 + 0x2c) + 0x20 + iVar6 * 0x38))) &&
          (*(char *)(*(int32_t *)(iVar1 + 0x2c) + iVar6 * 0x38) != '\0')) &&
         (local_88 = *(int32_t *)(iVar1 + 8), -1 < local_88 + -1)) {
        local_a4 = 0;
        do {
          iVar5 = *(int32_t *)(iVar1 + 4) + local_a4 * 0x68;
          if (((*(double *)(*(int32_t *)(iVar1 + 0x2c) + 8 + iVar6 * 0x38) <=
                *(double *)(iVar5 + 0x10))
              && (*(double *)(iVar5 + 0x10) <=
                  *(double *)(*(int32_t *)(iVar1 + 0x2c) + 0x10 + iVar6 * 0x38))) &&
             ((*(double *)(*(int32_t *)(iVar1 + 0x2c) + 0x18 + iVar6 * 0x38) <=
               *(double *)(iVar5 + 0x18) &&
              (*(double *)(iVar5 + 0x18) <=
               *(double *)(*(int32_t *)(iVar1 + 0x2c) + 0x20 + iVar6 * 0x38))))) {
            dVar3 = (_DAT_004be38c *
                    (*(double *)(iVar5 + 0x10) -
                    (*(double *)(*(int32_t *)(iVar1 + 0x2c) + 0x10 + iVar6 * 0x38) +
                    *(double *)(*(int32_t *)(iVar1 + 0x2c) + 8 + iVar6 * 0x38)) / _DAT_004be38c)
                    ) / (*(double *)(*(int32_t *)(iVar1 + 0x2c) + 0x10 + iVar6 * 0x38) -
                        *(double *)(*(int32_t *)(iVar1 + 0x2c) + 8 + iVar6 * 0x38));
            dVar4 = (_DAT_004be38c *
                    (*(double *)(iVar5 + 0x18) -
                    (*(double *)(*(int32_t *)(iVar1 + 0x2c) + 0x20 + iVar6 * 0x38) +
                    *(double *)(*(int32_t *)(iVar1 + 0x2c) + 0x18 + iVar6 * 0x38)) /
                    _DAT_004be38c)) /
                    (*(double *)(*(int32_t *)(iVar1 + 0x2c) + 0x20 + iVar6 * 0x38) -
                    *(double *)(*(int32_t *)(iVar1 + 0x2c) + 0x18 + iVar6 * 0x38));
            iVar2 = *(int32_t *)(*(int32_t *)(iVar1 + 0x2c) + 0x28 + iVar6 * 0x38);
            if (iVar2 == 1) {
              local_1c = (long double)dVar3;
              local_1c = local_1c * local_1c;
              fVar10 = (long double)dVar4;
              if (local_1c + fVar10 * fVar10 <= (long double)_DAT_004be390) goto LAB_004be2a5;
            }
            else if ((iVar2 != 2) ||
                    (local_1c = local_1c < 0.0L ? -local_1c : local_1c,
                    (local_1c + (dVar4 < 0.0 ? -dVar4 : dVar4)) <= (long double)_DAT_004be390)) {
LAB_004be2a5:
              if (*(int32_t *)(*(int32_t *)(iVar1 + 0x2c) + 0x2c + iVar6 * 0x38) ==
                  *(int32_t *)(iVar5 + 4)) {
                FUN_004bb964(*(void **)(*(int32_t *)(iVar1 + 0x2c) + 0x30 + iVar6 * 0x38),
                             &local_84);
                *(int32_t *)(iVar5 + 4) = local_80;
                if (*(int32_t *)(*(int32_t *)(iVar1 + 0x2c) + 0x34 + iVar6 * 0x38) == 0) {
                  puVar7 = &local_84;
                  puVar8 = (int32_t *)(*(int32_t *)(iVar1 + 4) + local_a4 * 0x68);
                  for (iVar5 = 0x1a; iVar5 != 0; iVar5 = iVar5 + -1) {
                    *puVar8 = *puVar7;
                    puVar7 = puVar7 + (int32_t)bVar9 * -2 + 1;
                    puVar8 = puVar8 + (int32_t)bVar9 * -2 + 1;
                  }
                }
                else if (*(int32_t *)(*(int32_t *)(iVar1 + 0x2c) + 0x34 + iVar6 * 0x38) == 1) {
                  *(int32_t *)(iVar5 + 0x48) = local_3c;
                  *(int32_t *)(iVar5 + 0x50) = local_34;
                  *(int32_t *)(iVar5 + 0x54) = local_30;
                  *(int32_t *)(iVar5 + 0x58) = local_2c;
                  *(int32_t *)(iVar5 + 0x5c) = local_28;
                  *(int32_t *)(iVar5 + 0x60) = local_24;
                  *(int32_t *)(iVar5 + 0x40) = local_44;
                  *(int32_t *)(iVar5 + 0x44) = local_40;
                }
                else {
                  *(int32_t *)(iVar5 + 0x30) = local_54;
                  *(int32_t *)(iVar5 + 0x34) = local_50;
                  *(int32_t *)(iVar5 + 0x38) = local_4c;
                  *(int32_t *)(iVar5 + 0x3c) = local_48;
                }
              }
            }
          }
          local_a4 = local_a4 + 1;
          local_88 = local_88 + -1;
        } while (local_88 != 0);
      }
      iVar6 = iVar6 + 1;
      local_8c = local_8c + -1;
    } while (local_8c != 0);
  }
  return;
}

/* ==================================================================== */
/* FUN_004be7f8 @ 0x004be7f8  body 004be7f8-004bea4b  (596 B)           */
/* Draw one instance against its room def: sprite selection, wobble,    */
/* alpha-mode push/pop, draw-slot call.                                 */
/* ==================================================================== */
void FUN_004be7f8(int32_t param_1, int32_t param_2, int32_t param_3,
                  double param_4, double param_5)

{
  double dVar1;
  int32_t iVar2;
  int64_t lVar3;
  double dVar4;
  float fVar5;
  float fVar6;
  char cVar7;
  int32_t iVar8;
  uint32_t uVar9;
  double local_14;
  int32_t local_8;

  if (0 < *(int32_t *)(param_1 + 0xc)) {
    cVar7 = FUN_004a636c(*(void **)(DAT_0058d5a4 + 4 + *(int32_t *)(param_1 + 4) * 0x120));
    if (cVar7 == '\0') {
      iVar8 = *(int32_t *)(DAT_0058d5a4 + 0xc + *(int32_t *)(param_1 + 4) * 0x120);
      if (iVar8 < 0) {
        return;
      }
      if (0xd < iVar8) {
        return;
      }
      iVar8 = *(int32_t *)(*(int32_t *)PTR_DAT_0058f3a0 + iVar8 * 4);
    }
    else {
      iVar8 = (int32_t)FUN_004a6458(*(void **)(DAT_0058d5a4 + 4 + *(int32_t *)(param_1 + 4) * 0x120));
    }
    if (0 < *(int32_t *)(iVar8 + 4)) {
      if (*(char *)(DAT_0058d5a4 + 8 + *(int32_t *)(param_1 + 4) * 0x120) == '\0') {
        local_8 = *(int32_t *)(param_1 + 0x60);
      }
      else if (*(char *)(DAT_0058d5a4 + 9 + *(int32_t *)(param_1 + 4) * 0x120) == '\0') {
        local_8 = *(int32_t *)(param_1 + 0x60) + *(int32_t *)(param_1 + 8);
      }
      else {
        lVar3 = (int64_t)*(int32_t *)(iVar8 + 4) * (int64_t)*(int32_t *)(param_1 + 8);
        FUN_004238e8((int32_t)lVar3, (int32_t)((uint64_t)lVar3 >> 0x20));
        local_8 = local_8 + *(int32_t *)(param_1 + 0x60);
      }
      uVar9 = (*(int32_t *)(param_1 + 8) + *(int32_t *)(param_1 + 100) * 2) & 0x8000000f;
      if ((int32_t)uVar9 < 0) {
        uVar9 = (uVar9 - 1 | 0xfffffff0) + 1;
      }
      fVar5 = (float)(int32_t)uVar9 / _DAT_004bea4c;
      if (_DAT_004bea50 < fVar5) {
        fVar5 = _DAT_004bea4c - fVar5;
      }
      fVar5 = fVar5 - _DAT_004bea54;
      local_14 = *(double *)(param_1 + 0x40);
      iVar2 = *(int32_t *)(param_1 + 4);
      if (*(char *)(DAT_0058d5a4 + 200 + iVar2 * 0x120) != '\0') {
        local_14 = local_14 + *(double *)(param_1 + 0x38);
      }
      dVar1 = *(double *)(DAT_0058d5a4 + 0xc0 + iVar2 * 0x120);
      uVar9 = (*(int32_t *)(param_1 + 8) + *(int32_t *)(param_1 + 100)) & 0x8000000f;
      if ((int32_t)uVar9 < 0) {
        uVar9 = (uVar9 - 1 | 0xfffffff0) + 1;
      }
      fVar6 = (float)(int32_t)uVar9 / _DAT_004bea4c;
      if (_DAT_004bea50 < fVar6) {
        fVar6 = _DAT_004bea4c - fVar6;
      }
      dVar4 = (double)(fVar6 - _DAT_004bea54) *
              *(double *)(DAT_0058d5a4 + 0x28 + iVar2 * 0x120) +
              *(double *)(param_1 + 0x58);
      if (*(char *)(DAT_0058d5a4 + 0x118 + iVar2 * 0x120) != '\0') {
        FUN_004a1a90(1);
      }
      param_5 = *(double *)(param_1 + 0x10) + param_5;
      FUN_004a5aa4((void *)iVar8, (void *)local_8,
                   *(int32_t *)(param_1 + 0x48), *(int32_t *)(param_1 + 0x50),
                   *(int32_t *)(param_1 + 0x54),
                   (double)fVar5 * dVar1 + local_14,
                   *(double *)(DAT_0058d5a4 + 0x38 + *(int32_t *)(param_1 + 4) * 0x120) * dVar4,
                   *(double *)(DAT_0058d5a4 + 0x30 + *(int32_t *)(param_1 + 4) * 0x120) * dVar4,
                   *(double *)(param_1 + 0x18) + param_4, param_5);
      if (*(char *)(DAT_0058d5a4 + 0x118 + *(int32_t *)(param_1 + 4) * 0x120) != '\0') {
        FUN_004a1a90(0);
      }
    }
  }
  return;
}

/* ==================================================================== */
/* FUN_004bded4 @ 0x004bded4  body 004bded4-004be078  (421 B)           */
/* Per-room transition undo: restore positions/speeds for instances     */
/* inside each enabled region, by region kind.                          */
/* ==================================================================== */
void FUN_004bded4(int32_t param_1)

{
  int32_t iVar1;
  int32_t iVar2;
  int32_t iVar3;
  int32_t iVar4;
  int32_t local_14;

  iVar1 = DAT_0058d5ac + param_1 * 0x58;
  iVar3 = *(int32_t *)(iVar1 + 0x28);   /* decompile: local_10 */
  if (-1 < iVar3 + -1) {
    iVar3 = 0;                          /* decompile reuses local_10 as counter */
    do {
      /* NOTE: decompile counts local_10 down from *(iVar1+0x28) while
       * indexing regions by a second counter; transcribed as the
       * decompile's two counters below. */
      if ((((*(double *)(*(int32_t *)(iVar1 + 0x24) + 8 + iVar3 * 0x38) <
             *(double *)(*(int32_t *)(iVar1 + 0x2c) + 0x10 + iVar3 * 0x38)) &&
           (*(double *)(*(int32_t *)(iVar1 + 0x24) + 0x18 + iVar3 * 0x38) <
            *(double *)(*(int32_t *)(iVar1 + 0x24) + 0x20 + iVar3 * 0x38))) &&
          (*(char *)(*(int32_t *)(iVar1 + 0x24) + iVar3 * 0x38) != '\0')) &&
         (iVar4 = *(int32_t *)(iVar1 + 8), -1 < iVar4 + -1)) {
        local_14 = 0;
        do {
          iVar2 = *(int32_t *)(iVar1 + 4) + local_14 * 0x68;
          if (((*(double *)(*(int32_t *)(iVar1 + 0x24) + 8 + iVar3 * 0x38) <=
                *(double *)(iVar2 + 0x10))
              && (*(double *)(iVar2 + 0x10) <=
                  *(double *)(*(int32_t *)(iVar1 + 0x24) + 0x10 + iVar3 * 0x38))) &&
             ((*(double *)(*(int32_t *)(iVar1 + 0x24) + 0x18 + iVar3 * 0x38) <=
               *(double *)(iVar2 + 0x18) &&
              (*(double *)(iVar2 + 0x18) <=
               *(double *)(*(int32_t *)(iVar1 + 0x24) + 0x20 + iVar3 * 0x38))))) {
            if (*(int32_t *)(*(int32_t *)(iVar1 + 0x24) + 0x28 + iVar3 * 0x38) == 1) {
              *(double *)(iVar2 + 0x38) =
                  (double)(_DAT_004be07c - (float)*(double *)(iVar2 + 0x38));
              if (*(double *)(iVar2 + 0x38) < _DAT_004be080) {
                *(double *)(iVar2 + 0x38) = *(double *)(iVar2 + 0x38) + _DAT_004be084;
              }
              *(double *)(iVar2 + 0x10) =
                   *(double *)(iVar2 + 0x20) -
                   (*(double *)(iVar2 + 0x10) - *(double *)(iVar2 + 0x20));
              *(double *)(iVar2 + 0x30) =
                   *(double *)(iVar2 + 0x30) -
                   *(double *)(*(int32_t *)(iVar1 + 0x24) + 0x30 + iVar3 * 0x38);
              if (*(double *)(iVar2 + 0x30) < _DAT_004be080) {
                *(int32_t *)(iVar2 + 0x30) = 0;
                *(int32_t *)(iVar2 + 0x34) = 0;
              }
            }
            else {
              *(double *)(iVar2 + 0x38) =
                  (double)(_DAT_004be084 - (float)*(double *)(iVar2 + 0x38));
              *(double *)(iVar2 + 0x18) =
                   *(double *)(iVar2 + 0x28) -
                   (*(double *)(iVar2 + 0x18) - *(double *)(iVar2 + 0x28));
              *(double *)(iVar2 + 0x30) =
                   *(double *)(iVar2 + 0x30) -
                   *(double *)(*(int32_t *)(iVar1 + 0x24) + 0x30 + iVar3 * 0x38);
              if (*(double *)(iVar2 + 0x30) < _DAT_004be080) {
                *(int32_t *)(iVar2 + 0x30) = 0;
                *(int32_t *)(iVar2 + 0x34) = 0;
              }
            }
          }
          local_14 = local_14 + 1;
          iVar4 = iVar4 + -1;
        } while (iVar4 != 0);
      }
      iVar3 = iVar3 + 1;
      /* decompile: local_10 = local_10 + -1 with `while (local_10 != 0)` */
      iVar3 = (iVar3 == *(int32_t *)(iVar1 + 0x28)) ? -1 : iVar3;
      if (iVar3 < 0) break;
    } while (1);
  }
  return;
}

/* ==================================================================== */
/* FUN_00406d94 @ 0x00406d94  body 00406d94-00406f1e  (395 B)           */
/* Dynamic multi-dimension array builder (Delphi dynarray constructor): */
/* allocates/copies per dimension, recursing over remaining dims.       */
/* ==================================================================== */
/* The runner is 32-bit: its `undefined4 *param_1` is a POINTER to the
 * dynarray slot. The twin compiles 64-bit, so widening it as int32_t
 * truncated the slot pointer to 32 bits (and `*local_8 = (int32_t)piVar2`
 * stored only half the new pointer). Use pointer-sized slot types. */
void FUN_00406d94(void **param_1, void *param_2, int32_t param_3, int32_t *param_4)

{
  int32_t *piVar1;
  int32_t *piVar2;
  int32_t iVar3;
  int32_t iVar4;
  int32_t *local_24;
  int32_t local_20;
  int32_t local_1c;
  int32_t local_18;
  int32_t local_14;
  int32_t local_10;
  int32_t local_c;
  void **local_8;

  piVar2 = (int32_t *)*param_1;
  iVar4 = *param_4;
  local_c = param_3;
  local_8 = param_1;
  if (iVar4 < 1) {
    if (iVar4 < 0) {
      FUN_00402ee8(4);
    }
    FUN_00406d8c(local_8, param_2);
  }
  else {
    local_14 = 0;
    if (piVar2 != (int32_t *)0) {
      local_14 = piVar2[-1];
      piVar2 = piVar2 + -2;
    }
    /* The RTTI walk, in BYTES (the assembly: esi=filler; nameLen=esi[1];
     * esi+=nameLen; elSize=*(u32*)(esi+2); elType=*(void**)(esi+6)).
     * The decompile's int32_t* arithmetic shifted these by 4 — the
     * harness's RTTI at elSize=0 caught it. */
    { uint8_t *ti = (uint8_t *)param_2;
      /* The decompile: param_2 += *(byte *)(param_2 + 1). The extra +1
       * here shifted the RTTI walk and made the recursive filler NULL. */
      ti += ti[1];
      local_1c = *(int32_t *)(ti + 2);
      piVar1 = *(int32_t **)(ti + 6); }
    if (piVar1 == (int32_t *)0) {
      iVar3 = 0;
    }
    else {
      iVar3 = *piVar1;
    }
    local_20 = iVar4 * local_1c;
    if (local_20 / iVar4 != local_1c) {
      FUN_00402ee8((int32_t)((uint32_t)(local_20 / iVar4) >> 8) & 0xffffff | 4 << 24
                       ? 4 : 4, local_20 % iVar4);
    }
    local_20 = local_20 + 8;
    if ((piVar2 == (int32_t *)0) || (*piVar2 == 1)) {
      local_24 = piVar2;
      if ((iVar4 < local_14) && (iVar3 != 0)) {
        FUN_00406534((int32_t *)((int32_t)piVar2 + iVar4 * local_1c + 8), (int32_t *)iVar3,
                     local_14 - iVar4);
      }
      FUN_00402dcc((void **)&local_24, local_20);
      piVar2 = local_24;
    }
    else {
      *piVar2 = *piVar2 + -1;
      piVar2 = (int32_t *)FUN_00402d98(local_20);
      local_18 = local_14;
      if (iVar4 < local_14) {
        local_18 = iVar4;
      }
      if (iVar3 == 0) {
        FUN_004030a8((int32_t *)*local_8, piVar2 + 2, local_18 * local_1c);
      }
      else {
        FUN_00403b50(piVar2 + 2, local_18 * local_1c, 0);
        FUN_00406d74(piVar2 + 2, (int32_t *)*local_8, iVar3, local_18);
      }
    }
    *piVar2 = 1;
    piVar2[1] = iVar4;
    piVar2 = piVar2 + 2;
    FUN_00403b50((int32_t *)(local_1c * local_14 + (int32_t)piVar2), (iVar4 - local_14) * local_1c,
                 0);
    if (1 < local_c) {
      local_c = local_c + -1;
      if (-1 < iVar4 + -1) {
        local_10 = 0;
        do {
          FUN_00406d94((void **)(piVar2 + local_10), (void *)(intptr_t)iVar3, local_c, param_4 + 1);
          local_10 = local_10 + 1;
          iVar4 = iVar4 + -1;
        } while (iVar4 != 0);
      }
    }
    *local_8 = piVar2;
  }
  return;
}

/* ==================================================================== */
/* FUN_0040706c @ 0x0040706c  body 0040706c-0040720b  (416 B)           */
/* Long-path resolver: uses GetLongPathNameA when available, else a     */
/* component-by-component FindFirstFileA walk.                          */
/* ==================================================================== */
char * FUN_0040706c(char *param_1, int32_t param_2)

{
  FARPROC pFVar1;
  int32_t iVar2;
  char *pcVar3;
  char *pCVar4;
  int32_t iVar5;
  char local_257[261];
  uint8_t local_152[322];              /* reused as WIN32_FIND_DATAA   */
  int32_t local_318;                   /* decompile: local_152._318_4_  */
  char *local_10;
  int32_t local_c;
  char *local_8;

  local_10 = param_1;
  local_c = param_2;
  local_8 = param_1;
  local_318 = (int32_t)GetModuleHandleA("kernel32.dll");
  if ((((HMODULE)local_318 == (HMODULE)0) ||
      (pFVar1 = (FARPROC)GetProcAddress((HMODULE)local_318, "GetLongPathNameA"),
      pFVar1 == (FARPROC)0)) || (iVar2 = ((int32_t (*)(void))pFVar1)(), iVar2 == 0)) {
    if (*local_8 == '\\') {
      if (local_8[1] != '\\') {
        return local_10;
      }
      pcVar3 = (char *)(int32_t)FUN_0040704c(local_8 + 2);
      if (*pcVar3 == '\0') {
        return local_10;
      }
      pcVar3 = (char *)(int32_t)FUN_0040704c(pcVar3 + 1);
      if (*pcVar3 == '\0') {
        return local_10;
      }
    }
    else {
      pcVar3 = local_8 + 2;
    }
    iVar2 = (int32_t)(intptr_t)pcVar3 - (int32_t)(intptr_t)local_8;
    lstrcpynA(local_257, local_8, iVar2 + 1);
    while (*pcVar3 != '\0') {
      pCVar4 = (char *)(int32_t)FUN_0040704c(pcVar3 + 1);
      if (0x105 < (int32_t)(intptr_t)pCVar4 + (iVar2 - (int32_t)(intptr_t)pcVar3) + 1) {
        return local_10;
      }
      lstrcpynA(local_257 + iVar2, pcVar3,
                (int32_t)(intptr_t)pCVar4 + (1 - (int32_t)(intptr_t)pcVar3));
      local_318 = (int32_t)FindFirstFileA(local_257, local_152);
      if ((HMODULE)local_318 == (HMODULE)0xffffffff) {
        return local_10;
      }
      FindClose((HANDLE)local_318);
      iVar5 = lstrlenA((char *)(local_152 + 0x2c));
      if (0x105 < iVar5 + iVar2 + 2) {
        return local_10;
      }
      local_257[iVar2] = '\\';
      lstrcpynA(local_257 + iVar2 + 1, (char *)(local_152 + 0x2c), 0x104 - iVar2);
      iVar5 = lstrlenA((char *)(local_152 + 0x2c));
      iVar2 = iVar2 + iVar5 + 1;
      pcVar3 = pCVar4;
    }
    lstrcpynA(local_8, local_257, local_c);
  }
  else {
    lstrcpynA(local_8, local_257, local_c);
  }
  return local_10;
}
