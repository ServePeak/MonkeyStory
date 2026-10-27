/* twin/src/queue/collision_small.c — Wave batch: the four small
 * collision-list functions, transcribed 1:1 from decompile/out/decompiled/:
 *   004af508_FUN_004af508.c  (FUN_004af508 @ 0x004af508)
 *   004ad898_FUN_004ad898.c  (FUN_004ad898 @ 0x004ad898)
 *   004ad780_FUN_004ad780.c  (FUN_004ad780 @ 0x004ad780)
 *   004ad67c_FUN_004ad67c.c  (FUN_004ad67c @ 0x004ad67c)
 * No semantics invented.
 */

// 0x004af508 — instance list scan: bounds-check pass followed by an
// insertion-sort pass (descending) over 0x60-byte records at
// param_1+0x8c. Signed/unsigned distinctions preserved from the
// decompile.
void FUN_004af508(int param_1)

{
  bool bVar1;
  int iVar2;
  int iVar3;
  undefined4 *puVar4;
  int iVar5;
  undefined4 *puVar6;
  int local_74;
  undefined4 local_6c [24];

  bVar1 = true;
  if (-1 < *(int *)(param_1 + 0x88) + -2) {
    local_74 = *(int *)(param_1 + 0x88) + -1;
    iVar5 = 0;
    do {
      if (*(double *)(*(int *)(param_1 + 0x8c) + 0x28 + iVar5 * 0x60) <
          *(double *)(*(int *)(param_1 + 0x8c) + 0x88 + iVar5 * 0x60)) {
        bVar1 = false;
        break;
      }
      iVar5 = iVar5 + 1;
      local_74 = local_74 + -1;
    } while (local_74 != 0);
  }
  if ((!bVar1) && (local_74 = *(int *)(param_1 + 0x88) + -1, 0 < local_74)) {
    iVar5 = 1;
    do {
      iVar3 = iVar5;
      if (0 < iVar5) {
        do {
          if (*(double *)(*(int *)(param_1 + 0x8c) + 0x28 + iVar3 * 0x60) <=
              *(double *)(*(int *)(param_1 + 0x8c) + -0x38 + iVar3 * 0x60)) break;
          puVar4 = (undefined4 *)(*(int *)(param_1 + 0x8c) + iVar3 * 0x60);
          puVar6 = local_6c;
          for (iVar2 = 0x18; iVar2 != 0; iVar2 = iVar2 + -1) {
            *puVar6 = *puVar4;
            puVar4 = puVar4 + 1;
            puVar6 = puVar6 + 1;
          }
          puVar4 = (undefined4 *)(*(int *)(param_1 + 0x8c) + -0x60 + iVar3 * 0x60);
          puVar6 = (undefined4 *)(*(int *)(param_1 + 0x8c) + iVar3 * 0x60);
          for (iVar2 = 0x18; iVar2 != 0; iVar2 = iVar2 + -1) {
            *puVar6 = *puVar4;
            puVar4 = puVar4 + 1;
            puVar6 = puVar6 + 1;
          }
          puVar4 = local_6c;
          puVar6 = (undefined4 *)(*(int *)(param_1 + 0x8c) + -0x60 + iVar3 * 0x60);
          for (iVar2 = 0x18; iVar2 != 0; iVar2 = iVar2 + -1) {
            *puVar6 = *puVar4;
            puVar4 = puVar4 + 1;
            puVar6 = puVar6 + 1;
          }
          iVar3 = iVar3 + -1;
        } while (iVar3 != 0);
      }
      iVar5 = iVar5 + 1;
      local_74 = local_74 + -1;
    } while (local_74 != 0);
  }
  return;
}

// 0x004ad898 — reallocs param_1+0x80 and param_1+0x84 arrays to the
// FUN_004afcbc() count, zeroes param_1+0x84's slots, then re-inits
// each param_1+0x80 slot from the same count.
void FUN_004ad898(int param_1)

{
  undefined4 uVar1;
  int iVar2;
  int iVar3;

  uVar1 = FUN_004afcbc();
  FUN_00406f20(param_1 + 0x80,PTR_DAT_004ad48c,1,uVar1);
  uVar1 = FUN_004afcbc();
  FUN_00406f20(param_1 + 0x84,PTR_DAT_004ad4b0,1,uVar1);
  iVar2 = FUN_004afcbc();
  if (-1 < iVar2 + -1) {
    iVar3 = 0;
    do {
      *(undefined4 *)(*(int *)(param_1 + 0x84) + iVar3 * 4) = 0;
      iVar3 = iVar3 + 1;
      iVar2 = iVar2 + -1;
    } while (iVar2 != 0);
  }
  iVar2 = FUN_004afcbc();
  if (-1 < iVar2 + -1) {
    iVar3 = 0;
    do {
      FUN_00406f20(*(int *)(param_1 + 0x80) + iVar3 * 4,PTR_DAT_004ad468,1,0);
      iVar3 = iVar3 + 1;
      iVar2 = iVar2 + -1;
    } while (iVar2 != 0);
  }
  return;
}

// 0x004ad780 — register one instance (param_2) into the param_1+0x78
// array at slot (*(int *)(param_2 + 0xcc)), growing it by 5 when
// FUN_00406d64 reports the current length below the new count.
void FUN_004ad780(int param_1,int param_2)
{
  int *piVar1;
  int iVar2;
  int iVar3;
  undefined4 uVar4;
  int iVar5;

  uVar4 = FUN_004afcbc();
  FUN_00406f20(param_1 + 0x78,PTR_DAT_004ad420,1,uVar4);
  uVar4 = FUN_004afcbc();
  FUN_00406f20(param_1 + 0x7c,PTR_DAT_004ad444,1,uVar4);
  iVar2 = *(int *)(param_2 + 0xcc);
  piVar1 = (int *)(*(int *)(param_1 + 0x7c) + iVar2 * 4);
  *piVar1 = *piVar1 + 1;
  iVar5 = FUN_00406d64(*(undefined4 *)(*(int *)(param_1 + 0x78) + iVar2 * 4));
  iVar3 = *(int *)(*(int *)(param_1 + 0x7c) + iVar2 * 4);
  if (iVar5 < iVar3) {
    FUN_00406f20(*(int *)(param_1 + 0x78) + iVar2 * 4,PTR_DAT_004ad3fc,1,iVar3 + 5);
  }
  *(int *)(*(int *)(*(int *)(param_1 + 0x78) + iVar2 * 4) + -4 +
          *(int *)(*(int *)(param_1 + 0x7c) + iVar2 * 4) * 4) = param_2;
  return;
}

// 0x004ad67c — init param_1+0x78 and param_1+0x7c arrays from
// FUN_004afcbc(), zero param_1+0x7c's slots, then re-register every
// instance at param_1+0x6c via FUN_004ad780.
void FUN_004ad67c(int param_1)
{
  undefined4 uVar1;
  int iVar2;
  int iVar3;

  uVar1 = FUN_004afcbc();
  FUN_00406f20(param_1 + 0x78,PTR_DAT_004ad420,1,uVar1);
  uVar1 = FUN_004afcbc();
  FUN_00406f20(param_1 + 0x7c,PTR_DAT_004ad444,1,uVar1);
  iVar2 = FUN_004afcbc();
  if (-1 < iVar2 + -1) {
    iVar3 = 0;
    do {
      *(undefined4 *)(*(int *)(param_1 + 0x7c) + iVar3 * 4) = 0;
      iVar3 = iVar3 + 1;
      iVar2 = iVar2 + -1;
    } while (iVar2 != 0);
  }
  iVar2 = *(int *)(param_1 + 0x68);
  if (-1 < iVar2 + -1) {
    iVar3 = 0;
    do {
      FUN_004ad780(param_1,*(undefined4 *)(*(int *)(param_1 + 0x6c) + iVar3 * 4));
      iVar3 = iVar3 + 1;
      iVar2 = iVar2 + -1;
    } while (iVar2 != 0);
  }
  return;
}
