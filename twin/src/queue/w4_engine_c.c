/* w4_engine_c.c — wave 4 engine batch.
 *
 * Transcribed 1:1 from decompile/out/decompiled/ (MonkeyStoryv400.exe,
 * PE32, image base 0x00400000). Source functions and body ranges:
 *   FUN_004f83cc @ 0x004f83cc (1904 B)  — sprite blit multiplexer
 *   FUN_004f5a5c @ 0x004f5a5c (3099 B)  — palette-8/16 blit path
 *   FUN_004f3614 + the 0x004f3694 swept run — inflate state machine
 *   FUN_004caff8 swept body             — GDI font/toolbar dispatch
 * FUN_004f4a5c and FUN_004f4a48 are this batch's own helpers.
 *
 * Ghidra pseudotype map (batch-wide): undefined1/2/4 ->
 * uint8_t/uint16_t/uint32_t; byte -> uint8_t; char (signed-byte
 * compares) -> int8_t; code * -> the callee's transcribed prototype;
 * bool1 -> uint8_t. The decompile's extraout_var chains are renders
 * of the same EAX:AX register pair and collapse to one return value.
 * Ghidra stack anchors (puStack_60/ppuStack_5c, the caller's __try
 * spills) carry no data the transcribed control flow reads and are
 * elided as marked at each site.
 */
#include <stdint.h>

/* ---- shared seam (defined in the twin's other translation units) --- */
extern uint32_t FUN_00403498(void);                     /* 0x00403498 */
extern void     FUN_004030a8(void *dst, const void *src, uint32_t n); /* 0x004030a8 */
extern void     FUN_00407b0c(void *slot, void *arg);    /* 0x00407b0c */

/* ---- this batch's small pixel helpers (cited bodies above) --------- */
uint16_t FUN_004f4a5c(uint16_t a, uint16_t b, uint16_t c)
{
  return (uint16_t)(((uint32_t)a * (uint32_t)b) / (uint32_t)c);
}

uint32_t FUN_004f4a48(uint32_t param_1)
{
  int32_t iv = (int32_t)param_1;
  if (iv < 0) {
    return 0;
  }
  if (0xff < param_1) {
    param_1 = 0xff;
  }
  return param_1;
}

/* FUN_004f4af0 @ 0x004f4af0 — identity slot (returns the pixel). */
uint16_t FUN_004f4af0(int32_t param_1, uint16_t param_2)
{
  (void)param_1;
  return param_2;
}

/* FUN_004f4af8 @ 0x004f4af8 — palette lookup: byte at +0x14+index.   */
uint8_t FUN_004f4af8(int32_t param_1, uint8_t param_2)
{
  return *(uint8_t *)(param_1 + 0x14 + (uint32_t)param_2);
}

/* FUN_004f4b04 @ 0x004f4b04 — scale an 8-bit pixel by 0xff/0xffff.   */
void FUN_004f4b04(int32_t param_1, uint8_t param_2)
{
  (void)param_1;
  (void)FUN_004f4a5c(param_2, 0xff, 0xffff);
  return;
}

/* FUN_004f4b5c @ 0x004f4b5c — the same scale applied to a 16-bit px. */
void FUN_004f4b5c(int32_t param_1, uint16_t param_2)
{
  (void)param_1;
  FUN_004f4a5c(param_2, 0xff, 0xffff);
  return;
}

/* FUN_004f4b18 @ 0x004f4b18 — 16-bit pixel through the 0xff scale.   */
uint16_t FUN_004f4b18(int32_t param_1, uint16_t param_2)
{
  (void)param_1;
  return FUN_004f4a5c(param_2, 0xff, 0xffff);
}

/* FUN_004f4b38 @ 0x004f4b38 — 8-bit pixel through the 0xff scale.    */
uint8_t FUN_004f4b38(int32_t param_1, uint8_t param_2)
{
  (void)param_1;
  return (uint8_t)FUN_004f4a5c(param_2, 0xff, 0xffff);
}

/* FUN_004f4b74 @ 0x004f4b74 — swap the bytes of a 16-bit pixel.      */
uint16_t FUN_004f4b74(int32_t param_1, uint16_t param_2)
{
  (void)param_1;
  return (uint16_t)(((param_2 & 0xff) << 8) | (param_2 >> 8));
}

/* ------------------------------------------------------------------ */
/* FUN_004f83cc @ 0x004f83cc (1904 B) — the sprite blit multiplexer.   */
/* ------------------------------------------------------------------ */
typedef uint32_t (*blit_any_fn)();  /* the decompile's code* slot */

void FUN_004f83cc(int32_t param_1, int32_t param_2, int32_t param_3,
                  uint8_t param_4, int32_t param_5, uint16_t *param_6)
{
  uint32_t uVar1;
  uint8_t uVar2;
  uint16_t uVar3;
  uint32_t uVar4;
  uint32_t *unaff_EBX;
  int32_t iVar5;
  uint32_t *unaff_ESI;
  uint32_t *unaff_EDI;
  uint32_t uStack_54;
  int32_t local_50;
  blit_any_fn local_4c;
  blit_any_fn local_44;
  blit_any_fn local_3c;
  blit_any_fn local_34;
  uint32_t *local_2c;
  uint32_t *local_28;
  uint32_t *local_24;
  uint32_t *local_20;
  uint32_t *local_1c;
  uint32_t *local_18;
  uint32_t *local_14;
  uint32_t *local_10;
  uint8_t local_5;

  uVar1 = uStack_54 & 0xffffff;
  for (iVar5 = param_3; -1 < iVar5; iVar5 = iVar5 + -1) {
    unaff_EDI = *(uint32_t **)(param_2 + iVar5 * 4);
  }
  local_5 = 0x80;
  uStack_54 = (uint32_t)(uint8_t)(uStack_54 & 0xffffff);
  if ((*(uint8_t *)(param_1 + 0x140) & 1) == 0) {
    iVar5 = 3;
    if ((*(uint8_t *)(param_1 + 0x141) & 1) == 0) {
      local_50 = 3;
    }
    else {
      local_50 = 4;
    }
  }
  else {
    iVar5 = 4;
    local_50 = 3;
    if ((*(uint8_t *)(param_1 + 0x141) & 1) != 0) {
      uStack_54 = uVar1 | 0x1000000;
    }
  }
  if (1 < param_3 + 1) {
    iVar5 = 1;
  }
  if (*(int8_t *)(param_1 + 5) == '\b') {
    local_24 = unaff_ESI;
    if (param_3 == 0) {
      local_24 = (uint32_t *)((intptr_t)unaff_EDI + 1);
      local_28 = unaff_EDI + 1;
      local_2c = (uint32_t *)((intptr_t)unaff_EDI + 3);
    }
    else {
      local_28 = unaff_EBX;
      if ((*(uint8_t *)(param_1 + 0x140) & 1) == 0) {
        local_2c = (uint32_t *)0;
      }
      else {
        local_2c = (uint32_t *)(uintptr_t)uStack_54;
      }
    }
    if (*(int8_t *)(param_1 + 6) == '\b') {
      if ((*(uint8_t *)(param_1 + 0x141) & 2) == 0) {
        local_34 = (blit_any_fn)FUN_004f4af0;
      }
      else {
        local_34 = (blit_any_fn)FUN_004f4af8;
      }
      local_20 = unaff_EDI;
      if ((int8_t)(uStack_54 >> 24) == 0) {
        for (; param_5 != 0; param_5 = param_5 + -1) {
          if ((param_4 & local_5) != 0) {
            uVar2 = (uint8_t)(*local_34)(param_1, (uint8_t)*(uint32_t *)local_20);
            *(uint8_t *)(param_6 + 1) = uVar2;
            uVar2 = (uint8_t)(*local_34)(param_1, (uint8_t)*(uint32_t *)local_24);
            *(uint8_t *)((intptr_t)param_6 + 1) = uVar2;
            uVar2 = (uint8_t)(*local_34)(param_1, (uint8_t)*(uint32_t *)local_28);
            *(uint8_t *)param_6 = uVar2;
            local_28 = (uint32_t *)((intptr_t)local_28 + iVar5);
            local_24 = (uint32_t *)((intptr_t)local_24 + iVar5);
            local_20 = (uint32_t *)((intptr_t)local_20 + iVar5);
          }
          local_5 = local_5 >> 1 | local_5 << 7;
          param_6 = (uint16_t *)((intptr_t)param_6 + local_50);
        }
      }
      else {
        for (; param_5 != 0; param_5 = param_5 + -1) {
          if ((param_4 & local_5) != 0) {
            uVar2 = (uint8_t)(*local_34)(param_1, (uint8_t)*(uint32_t *)local_20);
            *(uint8_t *)(param_6 + 1) = uVar2;
            uVar2 = (uint8_t)(*local_34)(param_1, (uint8_t)*(uint32_t *)local_24);
            *(uint8_t *)((intptr_t)param_6 + 1) = uVar2;
            uVar2 = (uint8_t)(*local_34)(param_1, (uint8_t)*(uint32_t *)local_28);
            *(uint8_t *)param_6 = uVar2;
            *(uint8_t *)((intptr_t)param_6 + 3) = (uint8_t)*(uint32_t *)local_2c;
            local_28 = (uint32_t *)((intptr_t)local_28 + iVar5);
            local_24 = (uint32_t *)((intptr_t)local_24 + iVar5);
            local_20 = (uint32_t *)((intptr_t)local_20 + iVar5);
            local_2c = (uint32_t *)((intptr_t)local_2c + iVar5);
          }
          local_5 = local_5 >> 1 | local_5 << 7;
          param_6 = param_6 + 2;
        }
      }
    }
    else if (*(int8_t *)(param_1 + 6) == '\x10') {
      if ((*(uint8_t *)(param_1 + 0x141) & 2) == 0) {
        local_34 = (blit_any_fn)FUN_004f4af0;
      }
      else {
        local_34 = (blit_any_fn)FUN_004f4af8;
      }
      if ((*(uint8_t *)(param_1 + 0x140) & 4) == 0) {
        local_4c = (blit_any_fn)FUN_004f4af0;
      }
      else {
        local_4c = (blit_any_fn)FUN_004f4b74;
      }
      if (param_3 == 0) {
        local_24 = (uint32_t *)((intptr_t)unaff_EDI + 1);
        local_20 = unaff_EDI + 1;
        local_2c = (uint32_t *)((intptr_t)unaff_EDI + 3);
      }
      else {
        local_20 = unaff_EBX;
        if ((*(uint8_t *)(param_1 + 0x140) & 1) == 0) {
          local_2c = (uint32_t *)0;
          local_24 = unaff_ESI;
        }
        else {
          local_2c = (uint32_t *)(uintptr_t)uStack_54;
          local_24 = unaff_ESI;
        }
      }
      local_28 = unaff_EDI;
      if ((int8_t)(uStack_54 >> 24) == 0) {
        for (; param_5 != 0; param_5 = param_5 + -1) {
          if ((param_4 & local_5) != 0) {
            uVar2 = (uint8_t)(*local_34)(param_1, (uint8_t)*(uint32_t *)local_20);
            uVar4 = FUN_004f4a5c((uint16_t)uVar2, 0xffff, 0xff);
            uVar3 = (*local_4c)(param_1, uVar4);
            param_6[2] = uVar3;
            uVar2 = (uint8_t)(*local_34)(param_1, (uint8_t)*(uint32_t *)local_24);
            uVar4 = FUN_004f4a5c((uint16_t)uVar2, 0xffff, 0xff);
            uVar3 = (*local_4c)(param_1, uVar4);
            param_6[1] = uVar3;
            uVar2 = (uint8_t)(*local_34)(param_1, (uint8_t)*(uint32_t *)local_28);
            uVar4 = FUN_004f4a5c((uint16_t)uVar2, 0xffff, 0xff);
            uVar3 = (*local_4c)(param_1, uVar4);
            *param_6 = uVar3;
            local_28 = (uint32_t *)((intptr_t)local_28 + iVar5);
            local_24 = (uint32_t *)((intptr_t)local_24 + iVar5);
            local_20 = (uint32_t *)((intptr_t)local_20 + iVar5);
          }
          local_5 = local_5 >> 1 | local_5 << 7;
          param_6 = param_6 + local_50;
        }
      }
      else {
        for (; param_5 != 0; param_5 = param_5 + -1) {
          if ((param_4 & local_5) != 0) {
            uVar2 = (uint8_t)(*local_34)(param_1, (uint8_t)*(uint32_t *)local_20);
            uVar4 = FUN_004f4a5c((uint16_t)uVar2, 0xffff, 0xff);
            uVar3 = (*local_4c)(param_1, uVar4);
            param_6[2] = uVar3;
            uVar2 = (uint8_t)(*local_34)(param_1, (uint8_t)*(uint32_t *)local_24);
            uVar4 = FUN_004f4a5c((uint16_t)uVar2, 0xffff, 0xff);
            uVar3 = (*local_4c)(param_1, uVar4);
            param_6[1] = uVar3;
            uVar2 = (uint8_t)(*local_34)(param_1, (uint8_t)*(uint32_t *)local_28);
            uVar4 = FUN_004f4a5c((uint16_t)uVar2, 0xffff, 0xff);
            uVar3 = (*local_4c)(param_1, uVar4);
            *param_6 = uVar3;
            uVar4 = FUN_004f4a5c((uint16_t)*(uint8_t *)local_2c, 0xffff, 0xff);
            uVar3 = (*local_4c)(param_1, uVar4);
            param_6[3] = uVar3;
            local_28 = (uint32_t *)((intptr_t)local_28 + iVar5);
            local_24 = (uint32_t *)((intptr_t)local_24 + iVar5);
            local_20 = (uint32_t *)((intptr_t)local_20 + iVar5);
            local_2c = (uint32_t *)((intptr_t)local_2c + iVar5);
          }
          local_5 = local_5 >> 1 | local_5 << 7;
          param_6 = param_6 + 4;
        }
      }
    }
  }
  else if (*(int8_t *)(param_1 + 5) == '\x10') {
    local_14 = unaff_ESI;
    if (param_3 == 0) {
      local_14 = unaff_EDI + 1;
      local_18 = unaff_EDI + 2;
      local_1c = unaff_EDI + 3;
    }
    else {
      local_18 = unaff_EBX;
      if ((*(uint8_t *)(param_1 + 0x140) & 1) == 0) {
        local_1c = (uint32_t *)0;
      }
      else {
        local_1c = (uint32_t *)(uintptr_t)uStack_54;
      }
    }
    if (*(int8_t *)(param_1 + 6) == '\b') {
      if ((*(uint8_t *)(param_1 + 0x141) & 2) == 0) {
        if ((*(uint8_t *)(param_1 + 0x140) & 4) == 0) {
          local_3c = (blit_any_fn)FUN_004f4b04;
        }
        else {
          local_3c = (blit_any_fn)FUN_004f4b5c;
        }
      }
      else if ((*(uint8_t *)(param_1 + 0x140) & 4) == 0) {
        local_3c = (blit_any_fn)FUN_004f4b18;
      }
      else {
        local_3c = (blit_any_fn)FUN_004f4b38;
      }
      if ((*(uint8_t *)(param_1 + 0x140) & 4) == 0) {
        local_44 = (blit_any_fn)FUN_004f4b04;
      }
      else {
        local_44 = (blit_any_fn)FUN_004f4b5c;
      }
      local_10 = unaff_EDI;
      if ((int8_t)(uStack_54 >> 24) == 0) {
        for (; param_5 != 0; param_5 = param_5 + -1) {
          if ((param_4 & local_5) != 0) {
            uVar2 = (uint8_t)(*local_3c)(param_1, (uint8_t)*local_10);
            *(uint8_t *)(param_6 + 1) = uVar2;
            uVar2 = (uint8_t)(*local_3c)(param_1, (uint8_t)*local_14);
            *(uint8_t *)((intptr_t)param_6 + 1) = uVar2;
            uVar2 = (uint8_t)(*local_3c)(param_1, (uint8_t)*local_18);
            *(uint8_t *)param_6 = uVar2;
            local_18 = (uint32_t *)((intptr_t)local_18 + iVar5);
            local_14 = (uint32_t *)((intptr_t)local_14 + iVar5);
            local_10 = (uint32_t *)((intptr_t)local_10 + iVar5);
          }
          local_5 = local_5 >> 1 | local_5 << 7;
          param_6 = (uint16_t *)((intptr_t)param_6 + local_50);
        }
      }
      else {
        for (; param_5 != 0; param_5 = param_5 + -1) {
          if ((param_4 & local_5) != 0) {
            uVar2 = (uint8_t)(*local_3c)(param_1, (uint8_t)*local_10);
            *(uint8_t *)(param_6 + 1) = uVar2;
            uVar2 = (uint8_t)(*local_3c)(param_1, (uint8_t)*local_14);
            *(uint8_t *)((intptr_t)param_6 + 1) = uVar2;
            uVar2 = (uint8_t)(*local_3c)(param_1, (uint8_t)*local_18);
            *(uint8_t *)param_6 = uVar2;
            uVar2 = (uint8_t)(*local_44)(param_1, (uint8_t)*local_1c);
            *(uint8_t *)((intptr_t)param_6 + 3) = uVar2;
            local_18 = (uint32_t *)((intptr_t)local_18 + iVar5);
            local_14 = (uint32_t *)((intptr_t)local_14 + iVar5);
            local_10 = (uint32_t *)((intptr_t)local_10 + iVar5);
            local_1c = (uint32_t *)((intptr_t)local_1c + iVar5);
          }
          local_5 = local_5 >> 1 | local_5 << 7;
          param_6 = param_6 + 2;
        }
      }
    }
    else if (*(int8_t *)(param_1 + 6) == '\x10') {
      if ((*(uint8_t *)(param_1 + 0x140) & 4) == 0) {
        local_4c = (blit_any_fn)FUN_004f4af0;
      }
      else {
        local_4c = (blit_any_fn)FUN_004f4b74;
      }
      if (param_3 == 0) {
        local_14 = unaff_EDI + 1;
        local_10 = unaff_EDI + 2;
        local_1c = unaff_EDI + 3;
      }
      else {
        local_10 = unaff_EBX;
        if ((*(uint8_t *)(param_1 + 0x140) & 1) == 0) {
          local_1c = (uint32_t *)0;
          local_14 = unaff_ESI;
        }
        else {
          local_1c = (uint32_t *)(uintptr_t)uStack_54;
          local_14 = unaff_ESI;
        }
      }
      local_18 = unaff_EDI;
      if ((int8_t)(uStack_54 >> 24) == 0) {
        for (; param_5 != 0; param_5 = param_5 + -1) {
          if ((param_4 & local_5) != 0) {
            uVar3 = (*local_4c)(param_1, (uint16_t)*local_10);
            param_6[2] = uVar3;
            uVar3 = (*local_4c)(param_1, (uint16_t)*local_14);
            param_6[1] = uVar3;
            uVar3 = (*local_4c)(param_1, (uint16_t)*local_18);
            *param_6 = uVar3;
            local_18 = (uint32_t *)((intptr_t)local_18 + iVar5);
            local_14 = (uint32_t *)((intptr_t)local_14 + iVar5);
            local_10 = (uint32_t *)((intptr_t)local_10 + iVar5);
          }
          local_5 = local_5 >> 1 | local_5 << 7;
          param_6 = param_6 + local_50;
        }
      }
      else {
        for (; param_5 != 0; param_5 = param_5 + -1) {
          if ((param_4 & local_5) != 0) {
            uVar3 = (*local_4c)(param_1, (uint16_t)*local_10);
            param_6[2] = uVar3;
            uVar3 = (*local_4c)(param_1, (uint16_t)*local_14);
            param_6[1] = uVar3;
            uVar3 = (*local_4c)(param_1, (uint16_t)*local_18);
            *param_6 = uVar3;
            uVar3 = (*local_4c)(param_1, (uint16_t)*local_1c);
            param_6[3] = uVar3;
            local_18 = (uint32_t *)((intptr_t)local_18 + iVar5);
            local_14 = (uint32_t *)((intptr_t)local_14 + iVar5);
            local_10 = (uint32_t *)((intptr_t)local_10 + iVar5);
            local_1c = (uint32_t *)((intptr_t)local_1c + iVar5);
          }
          local_5 = local_5 >> 1 | local_5 << 7;
          param_6 = param_6 + 4;
        }
      }
    }
  }
  return;
}

/* ------------------------------------------------------------------ */
/* FUN_004f5a5c @ 0x004f5a5c (3099 B) — the palette-8/16 blit path.    */
/* Reads pixels through the FUN_00403498 step counter + FUN_004f4a48   */
/* clamp (8-bit dest) or FUN_004f4a5c scale (16-bit dest), rotating    */
/* the 0x80 mask right each column. The source read is the engine's    */
/* stream; the decompile folds it into FUN_00403498()/FUN_004f4a48().  */
/* ------------------------------------------------------------------ */
void FUN_004f5a5c(int32_t param_1, uint32_t param_2, int32_t param_3,
                  uint8_t param_4, int32_t param_5, uint16_t *param_6)
{
  uint8_t uVar1;
  uint16_t uVar2;
  uint32_t uVar3;
  uint16_t *local_ac;
  uint16_t *local_a8;
  uint8_t local_5;

  for (; -1 < param_3; param_3 = param_3 + -1) {
  }
  local_5 = 0x80;
  uVar3 = (uint32_t)((*(uint8_t *)(param_1 + 0x141) & 1) != 0);
  local_ac = param_6;
  local_a8 = param_6;
  if (*(int8_t *)(param_1 + 5) == '\b') {
    if (*(int8_t *)(param_1 + 6) == '\b') {
      for (; param_5 != 0; param_5 = param_5 + -1) {
        if ((param_4 & local_5) == 0) {
          local_a8 = (uint16_t *)((intptr_t)local_a8 + (int32_t)uVar3 + 3);
        }
        else {
          (void)FUN_00403498();
          uVar1 = (uint8_t)FUN_004f4a48(0);
          *(uint8_t *)local_a8 = uVar1;
          (void)FUN_00403498();
          uVar1 = (uint8_t)FUN_004f4a48(0);
          *(uint8_t *)((intptr_t)local_a8 + 1) = uVar1;
          (void)FUN_00403498();
          uVar1 = (uint8_t)FUN_004f4a48(0);
          *(uint8_t *)(local_a8 + 1) = uVar1;
          local_a8 = (uint16_t *)((intptr_t)(local_a8 + 1) + (int32_t)uVar3 + 1);
        }
        local_5 = local_5 >> 1 | local_5 << 7;
      }
    }
    else if (*(int8_t *)(param_1 + 6) == '\x10') {
      for (; param_5 != 0; param_5 = param_5 + -1) {
        if ((param_4 & local_5) == 0) {
          local_ac = local_ac + uVar3 + 3;
        }
        else {
          (void)FUN_00403498();
          uVar1 = (uint8_t)FUN_004f4a48(0);
          uVar2 = FUN_004f4a5c((uint16_t)uVar1, 0xffff, 0xff);
          *local_ac = uVar2;
          (void)FUN_00403498();
          uVar1 = (uint8_t)FUN_004f4a48(0);
          uVar2 = FUN_004f4a5c((uint16_t)uVar1, 0xffff, 0xff);
          local_ac[1] = uVar2;
          (void)FUN_00403498();
          uVar1 = (uint8_t)FUN_004f4a48(0);
          uVar2 = FUN_004f4a5c((uint16_t)uVar1, 0xffff, 0xff);
          local_ac[2] = uVar2;
          local_ac = local_ac + 2 + uVar3 + 1;
        }
        local_5 = local_5 >> 1 | local_5 << 7;
      }
    }
  }
  else if (*(int8_t *)(param_1 + 5) == '\x10') {
    if (*(int8_t *)(param_1 + 6) == '\b') {
      for (; param_5 != 0; param_5 = param_5 + -1) {
        if ((param_4 & local_5) == 0) {
          local_a8 = (uint16_t *)((intptr_t)local_a8 + (int32_t)uVar3 + 3);
        }
        else {
          (void)FUN_00403498();
          uVar1 = (uint8_t)FUN_004f4a48(0);
          *(uint8_t *)local_a8 = uVar1;
          (void)FUN_00403498();
          uVar1 = (uint8_t)FUN_004f4a48(0);
          *(uint8_t *)((intptr_t)local_a8 + 1) = uVar1;
          (void)FUN_00403498();
          uVar1 = (uint8_t)FUN_004f4a48(0);
          *(uint8_t *)(local_a8 + 1) = uVar1;
          local_a8 = (uint16_t *)((intptr_t)(local_a8 + 1) + (int32_t)uVar3 + 1);
        }
        local_5 = local_5 >> 1 | local_5 << 7;
      }
    }
    else if (*(int8_t *)(param_1 + 6) == '\x10') {
      for (; param_5 != 0; param_5 = param_5 + -1) {
        if ((param_4 & local_5) == 0) {
          local_ac = local_ac + uVar3 + 3;
        }
        else {
          (void)FUN_00403498();
          uVar2 = (uint16_t)FUN_004f4a48(0);
          *local_ac = uVar2 & 0xff;
          (void)FUN_00403498();
          uVar2 = (uint16_t)FUN_004f4a48(0);
          local_ac[1] = uVar2 & 0xff;
          (void)FUN_00403498();
          uVar2 = (uint16_t)FUN_004f4a48(0);
          local_ac[2] = uVar2 & 0xff;
          local_ac = local_ac + 2 + uVar3 + 1;
        }
        local_5 = local_5 >> 1 | local_5 << 7;
      }
    }
  }
  return;
}

/* ------------------------------------------------------------------ */
/* The 0x004f3612 run.                                                 */
/*   swept_p_4f3614 @ 0x004f3614 (125 B) — the machine's tail-exit     */
/*     helper: writes the caller's saved bit-buffer/stride/pointer     */
/*     fields back into the state record and the stream record, then   */
/*     tail-calls FUN_004f1cd8 (the window-drain primitive).           */
/*   swept_p_4f3694 @ 0x004f3694 (2575 B) — the inflate state machine. */
/*   FUN_004f2240 @ 0x004f2240 (49 B) — the state-record allocator     */
/*     (0x1c bytes, the machine's per-block record).                   */
/* ------------------------------------------------------------------ */
extern int32_t FUN_004f1cd8(int32_t a, int32_t b, int32_t c);  /* 0x004f1cd8 */
extern int32_t FUN_004f1df0(int32_t a, int32_t b, int32_t c,
                            int32_t d, int32_t e, int32_t f);  /* 0x004f1df0 */
extern void   *FUN_00402d80(int32_t n);                        /* 0x00402d80 */
extern void    FUN_00402db4(void *p);                          /* 0x00402db4 */

/* swept_p_4f3614 @ 0x004f3614 — the tail-exit helper. The decompile
 * reads the caller's spilled stack fields (in_stack_00000004 offsets);
 * the twin renders them as the explicit argument list they are:
 *   a1 = *(int *)(sp-8)   = the inflate state record
 *   a2 = *(int *)(sp-0x14)= the stream record
 *   a3 = *(int *)(sp-0x20)= FUN_004f1cd8's third argument
 *   a4 = *(int *)(sp-4)   = state->bit-buffer   (written to +0x20)
 *   a5 = *(int *)(sp-0xc) = state->bit-position (written to +0x1c)
 *   a6 = *(int *)(sp-0x10)= stream->avail-in    (written to +4)
 *   a7 = *(int *)(sp-0x18)= stream->next-in     (written to +8)
 *   a8 = *(int *)(sp-0x1c)= state->result code  (written to +0x34)
 */
int32_t swept_p_4f3614(int32_t a1, int32_t a2, int32_t a3, int32_t a4,
                       int32_t a5, int32_t a6, int32_t a7, int32_t a8)
{
  int32_t *piVar1;
  int32_t *s;

  *(int32_t *)(a1 + 0x20) = a4;
  *(int32_t *)(a1 + 0x1c) = a5;
  s = (int32_t *)(intptr_t)a2;
  *(int32_t *)(s + 1) = a6;                       /* stream +4  */
  piVar1 = (int32_t *)(intptr_t)*(int32_t *)(s + 2); /* stream +8 */
  *piVar1 = *piVar1 + (a7 - *piVar1);
  *piVar1 = a7;
  *(int32_t *)(a1 + 0x34) = a8;
  return FUN_004f1cd8(a1, a2, a3);
}


/* ---- the 0x004f3612-region seam (cited decompiled sources) --------- */
extern void    *FUN_00402d80(int32_t n);           /* 0x00402d80 */
extern void     FUN_00402db4(void *p);             /* 0x00402db4 */
extern int32_t  FUN_004f1cd8(int32_t a, int32_t b, int32_t c);   /* 0x004f1cd8 */
extern int32_t  FUN_004f1df0(int32_t a, int32_t b, int32_t c,
                             int32_t d, int32_t e, int32_t f);   /* 0x004f1df0 */
extern void    *PTR_DAT_004f1a1c; /* 0x004f1a1c -> 0x005927f8 */
extern void    *PTR_DAT_004f1a14; /* 0x004f1a14 -> 0x005927f8 */
extern void    *PTR_DAT_004f1a4c; /* 0x004f1a4c -> 0x005927f8 */
extern void    *PTR_DAT_004f1a54; /* 0x004f1a54 -> 0x005927f8 */
extern void    *PTR_DAT_004f1a5c; /* 0x004f1a5c -> 0x005927f8 */
extern void    *PTR_DAT_004f1a64; /* 0x004f1a64 -> 0x005927f8 */
int32_t swept_p_4f3614(int32_t, int32_t, int32_t, int32_t, int32_t, int32_t, int32_t, int32_t);
int32_t FUN_004f2240(int32_t a, int32_t b, int32_t c, int32_t d);    /* 0x004f2240 */
int32_t swept_p_4f3318(uint32_t *o1, uint32_t *o2, uint32_t *o3);    /* 0x004f3318 */
int32_t swept_p_4f317c(uint32_t n1, uint32_t n2, int32_t tree);      /* 0x004f317c */
int32_t swept_p_4f30b0(uint32_t lens, uint32_t flag, int32_t *slots);/* 0x004f30b0 */
int32_t FUN_004f2274(int32_t state, int32_t *rec, int32_t code);     /* 0x004f2274 */

/* swept_p_4f3694 @ 0x004f3694 (2575 B) — the inflate state machine.
 * States: 0 = header, 1 = stored-block length, 2 = stored copy,
 * 3 = dynamic header, 4 = code-length build, 5 = code-length decode,
 * 6 = huffman decode loop, 7 = final flush, 8 = done, 9 = data error.
 * State +0x18 is the final-block flag; +0x1c/+0x20 the bit position
 * and buffer; +0x2c..+0x34 the window ring. The decompile's
 * swept_p_4f3614 tail-exits (the caller's __try returns) are rendered
 * as returns of the helper's FUN_004f1cd8 result. */
extern uint32_t DAT_0058e4c4[];  /* 0x0058e4c4: bit-mask table */
extern uint16_t DAT_0058e6f4[];  /* 0x0058e6f4: code-length order table */

int32_t swept_p_4f3694(uint8_t *param_1, int32_t *param_2, uint32_t param_3)
{
  uint8_t bVar1;
  uint32_t uVar2;
  uint32_t uVar3;
  uint32_t uVar4;
  int32_t iVar5;
  uint32_t *puStack_64;
  uint32_t *puStack_60;
  uint32_t **ppuStack_5c;
  uint32_t local_48;
  int32_t local_44;
  uint32_t *local_3c;
  uint32_t local_38;
  uint32_t local_34;
  uint32_t local_30;
  uint32_t local_2c;
  int32_t local_24;
  uint32_t local_20;
  uint8_t *local_1c;
  int32_t *local_18;
  uint32_t local_14;
  uint32_t local_10;
  uint8_t *local_c;
  uint32_t local_8;

  local_1c = (uint8_t *)(intptr_t)*param_2;
  local_14 = param_2[1];
  local_8 = *(uint32_t *)(param_1 + 0x20);
  local_10 = *(uint32_t *)(param_1 + 0x1c);
  local_20 = *(uint32_t *)(param_1 + 0x34);
  local_24 = param_3;
  local_18 = param_2;
  local_c = param_1;
  if (local_20 < *(uint32_t *)(param_1 + 0x30)) {
    local_2c = (*(uint32_t *)(param_1 + 0x30) - local_20) - 1;
  }
  else {
    local_2c = *(int32_t *)(param_1 + 0x2c) - local_20;
  }
  do {
    switch (*local_c) {
    case 0:
      for (; local_10 < 3; local_10 = local_10 + 8) {
        if (local_14 == 0) {
          puStack_60 = (uint32_t *)0x4f374d;
          ppuStack_5c = (uint32_t **)0;      /* the __try spill, elided */
          return swept_p_4f3614((int32_t)(intptr_t)param_1, (int32_t)(intptr_t)param_2,
                                local_24, local_8, local_10, local_14,
                                (int32_t)(intptr_t)local_1c, (int32_t)(uintptr_t)ppuStack_5c);
        }
        local_24 = 0;
        local_14 = local_14 - 1;
        local_8 = local_8 | (uint32_t)*local_1c << ((uint8_t)local_10 & 0x1f);
        local_1c = local_1c + 1;
      }
      local_c[0x18] = (uint8_t)(local_8 & 7) & 1;
      uVar3 = (local_8 & 7) >> 1;
      if (uVar3 == 0) {
        uVar3 = local_10 - 3 & 7;
        local_8 = (local_8 >> 3) >> (uVar3 & 0x1f);
        local_10 = (local_10 - 3) - uVar3;
        *local_c = 1;
      }
      else if (uVar3 == 1) {
        ppuStack_5c = &local_3c;
        puStack_64 = (uint32_t *)0x4f37d2;
        swept_p_4f3318(&local_30, &local_34, &local_38);
        puStack_64 = local_3c;
        uVar2 = (uint32_t)(intptr_t)FUN_004f2240(local_30, local_34, local_38,
                                                 (int32_t)(intptr_t)local_18);
        *(uint32_t *)(local_c + 0xc) = uVar2;
        if (*(int32_t *)(local_c + 0xc) == 0) {
          local_24 = 0xfffffffc;
          return swept_p_4f3614((int32_t)(intptr_t)param_1, (int32_t)(intptr_t)param_2,
                                local_24, local_8, local_10, local_14,
                                (int32_t)(intptr_t)local_1c, (int32_t)(uintptr_t)ppuStack_5c);
        }
        local_8 = local_8 >> 3;
        local_10 = local_10 - 3;
        *local_c = 6;
      }
      else if (uVar3 == 2) {
        local_8 = local_8 >> 3;
        local_10 = local_10 - 3;
        *local_c = 3;
      }
      else if (uVar3 == 3) {
        local_8 = local_8 >> 3;
        local_10 = local_10 - 3;
        *local_c = 9;
        FUN_00407b0c((void *)&PTR_DAT_004f1a4c, local_18 + 6);
        local_24 = 0xfffffffd;
        return swept_p_4f3614((int32_t)(intptr_t)param_1, (int32_t)(intptr_t)param_2,
                              local_24, local_8, local_10, local_14,
                              (int32_t)(intptr_t)local_1c, (int32_t)(uintptr_t)ppuStack_5c);
      }
      break;
    case 1:
      for (; local_10 < 0x20; local_10 = local_10 + 8) {
        if (local_14 == 0) {
          return swept_p_4f3614((int32_t)(intptr_t)param_1, (int32_t)(intptr_t)param_2,
                                local_24, local_8, local_10, local_14,
                                (int32_t)(intptr_t)local_1c, (int32_t)(uintptr_t)ppuStack_5c);
        }
        local_24 = 0;
        local_14 = local_14 - 1;
        local_8 = local_8 | (uint32_t)*local_1c << ((uint8_t)local_10 & 0x1f);
        local_1c = local_1c + 1;
      }
      if (~local_8 >> 0x10 != (local_8 & 0xffff)) {
        *local_c = 9;
        FUN_00407b0c((void *)&PTR_DAT_004f1a54, local_18 + 6);
        local_24 = 0xfffffffd;
        return swept_p_4f3614((int32_t)(intptr_t)param_1, (int32_t)(intptr_t)param_2,
                              local_24, local_8, local_10, local_14,
                              (int32_t)(intptr_t)local_1c, (int32_t)(uintptr_t)ppuStack_5c);
      }
      *(uint32_t *)(local_c + 4) = local_8 & 0xffff;
      local_10 = 0;
      local_8 = 0;
      if (*(int32_t *)(local_c + 4) == 0) {
        if (local_c[0x18] == 0) {
          *local_c = 0;
        }
        else {
          *local_c = 7;
        }
      }
      else {
        *local_c = 2;
      }
      break;
    case 2:
      if (local_14 == 0) {
        return swept_p_4f3614((int32_t)(intptr_t)param_1, (int32_t)(intptr_t)param_2,
                              local_24, local_8, local_10, local_14,
                              (int32_t)(intptr_t)local_1c, (int32_t)(uintptr_t)ppuStack_5c);
      }
      if (local_2c == 0) {
        if ((*(uint32_t *)(local_c + 0x2c) == local_20) &&
           (*(int32_t *)(local_c + 0x30) != *(int32_t *)(local_c + 0x28))) {
          local_20 = *(uint32_t *)(local_c + 0x28);
          if (local_20 < *(uint32_t *)(local_c + 0x30)) {
            local_2c = (*(int32_t *)(local_c + 0x30) - local_20) - 1;
          }
          else {
            local_2c = *(int32_t *)(local_c + 0x2c) - local_20;
          }
        }
        if (local_2c == 0) {
          *(uint32_t *)(local_c + 0x34) = local_20;
          local_24 = FUN_004f1cd8((int32_t)(intptr_t)local_c, (int32_t)(intptr_t)local_18,
                                  local_24);
          local_20 = *(uint32_t *)(local_c + 0x34);
          if (local_20 < *(uint32_t *)(local_c + 0x30)) {
            local_2c = (*(int32_t *)(local_c + 0x30) - local_20) - 1;
          }
          else {
            local_2c = *(int32_t *)(local_c + 0x2c) - local_20;
          }
          if ((*(uint32_t *)(local_c + 0x2c) == local_20) &&
             (*(int32_t *)(local_c + 0x30) != *(int32_t *)(local_c + 0x28))) {
            local_20 = *(uint32_t *)(local_c + 0x28);
            if (local_20 < *(uint32_t *)(local_c + 0x30)) {
              local_2c = (*(int32_t *)(local_c + 0x30) - local_20) - 1;
            }
            else {
              local_2c = *(int32_t *)(local_c + 0x2c) - local_20;
            }
          }
          if (local_2c == 0) {
            return swept_p_4f3614((int32_t)(intptr_t)param_1, (int32_t)(intptr_t)param_2,
                                  local_24, local_8, local_10, local_14,
                                  (int32_t)(intptr_t)local_1c, (int32_t)(uintptr_t)ppuStack_5c);
          }
        }
      }
      local_24 = 0;
      uVar3 = *(uint32_t *)(local_c + 4);
      if (local_14 < *(uint32_t *)(local_c + 4)) {
        uVar3 = local_14;
      }
      if (local_2c < uVar3) {
        uVar3 = local_2c;
      }
      FUN_004030a8(local_1c, (void *)(uintptr_t)local_20, uVar3);
      local_1c = local_1c + uVar3;
      local_14 = local_14 - uVar3;
      local_20 = local_20 + uVar3;
      local_2c = local_2c - uVar3;
      *(uint32_t *)(local_c + 4) = (uint32_t)(*(int32_t *)(local_c + 4) - uVar3);
      if (*(int32_t *)(local_c + 4) == 0) {
        if (local_c[0x18] == 0) {
          *local_c = 0;
        }
        else {
          *local_c = 7;
        }
      }
      break;
    case 3:
      for (; local_10 < 0xe; local_10 = local_10 + 8) {
        if (local_14 == 0) {
          return swept_p_4f3614((int32_t)(intptr_t)param_1, (int32_t)(intptr_t)param_2,
                                local_24, local_8, local_10, local_14,
                                (int32_t)(intptr_t)local_1c, (int32_t)(uintptr_t)ppuStack_5c);
        }
        local_24 = 0;
        local_14 = local_14 - 1;
        local_8 = local_8 | (uint32_t)*local_1c << ((uint8_t)local_10 & 0x1f);
        local_1c = local_1c + 1;
      }
      uVar3 = local_8 & 0x3fff;
      *(uint32_t *)(local_c + 4) = uVar3;
      if ((0x1d < (local_8 & 0x1f)) || (0x1d < (uVar3 >> 5 & 0x1f))) {
        *local_c = 9;
        FUN_00407b0c((void *)&PTR_DAT_004f1a5c, local_18 + 6);
        local_24 = 0xfffffffd;
        return swept_p_4f3614((int32_t)(intptr_t)param_1, (int32_t)(intptr_t)param_2,
                              local_24, local_8, local_10, local_14,
                              (int32_t)(intptr_t)local_1c, (int32_t)(uintptr_t)ppuStack_5c);
      }
      uVar2 = (uint32_t)(intptr_t)FUN_00402d80((int32_t)(((local_8 & 0x1f) + 0x102 +
               (uVar3 >> 5 & 0x1f)) * 4));
      *(uint32_t *)(local_c + 0xc) = uVar2;
      local_8 = local_8 >> 0xe;
      local_10 = local_10 - 0xe;
      *(uint32_t *)(local_c + 8) = 0;
      *local_c = 4;
      break;
    case 4:
      while (*(uint32_t *)(local_c + 8) < (*(uint32_t *)(local_c + 4) >> 10) + 4) {
        for (; local_10 < 3; local_10 = local_10 + 8) {
          if (local_14 == 0) {
            return swept_p_4f3614((int32_t)(intptr_t)param_1, (int32_t)(intptr_t)param_2,
                                  local_24, local_8, local_10, local_14,
                                  (int32_t)(intptr_t)local_1c, (int32_t)(uintptr_t)ppuStack_5c);
          }
          local_24 = 0;
          local_14 = local_14 - 1;
          local_8 = local_8 | (uint32_t)*local_1c << ((uint8_t)local_10 & 0x1f);
          local_1c = local_1c + 1;
        }
        *(uint32_t *)(*(int32_t *)(local_c + 0xc) +
                 (uint32_t)DAT_0058e6f4[*(int32_t *)(local_c + 8)] * 4) = local_8 & 7;
        *(int32_t *)(local_c + 8) = *(int32_t *)(local_c + 8) + 1;
        local_8 = local_8 >> 3;
        local_10 = local_10 - 3;
      }
      while (*(int32_t *)(local_c + 8) < 0x13) {
        *(uint32_t *)(*(int32_t *)(local_c + 0xc) +
                 (uint32_t)DAT_0058e6f4[*(int32_t *)(local_c + 8)] * 4) = 0;
        *(int32_t *)(local_c + 8) = *(int32_t *)(local_c + 8) + 1;
      }
      *(uint32_t *)(local_c + 0x10) = 7;
      iVar5 = swept_p_4f30b0(*(uint32_t *)(local_c + 0xc), 0x1ffffffe,
                             (int32_t *)(local_c + 0x10));
      if (iVar5 != 0) {
        FUN_00402db4((void *)(uintptr_t)*(uint32_t *)(local_c + 0xc));
        if (iVar5 == -3) {
          *local_c = 9;
        }
        local_24 = iVar5;
        return swept_p_4f3614((int32_t)(intptr_t)param_1, (int32_t)(intptr_t)param_2,
                              local_24, local_8, local_10, local_14,
                              (int32_t)(intptr_t)local_1c, (int32_t)(uintptr_t)ppuStack_5c);
      }
      *(uint32_t *)(local_c + 8) = 0;
      *local_c = 5;
      break;
    case 5:
      while (*(int32_t *)(local_c + 8) <
             (int32_t)((*(uint32_t *)(local_c + 4) & 0x1f) + 0x102 +
                       (*(uint32_t *)(local_c + 4) >> 5 & 0x1f))) {
        for (; local_10 < *(uint32_t *)(local_c + 0x10); local_10 = local_10 + 8) {
          if (local_14 == 0) {
            return swept_p_4f3614((int32_t)(intptr_t)param_1, (int32_t)(intptr_t)param_2,
                                  local_24, local_8, local_10, local_14,
                                  (int32_t)(intptr_t)local_1c, (int32_t)(uintptr_t)ppuStack_5c);
          }
          local_24 = 0;
          local_14 = local_14 - 1;
          local_8 = local_8 | (uint32_t)*local_1c << ((uint8_t)local_10 & 0x1f);
          local_1c = local_1c + 1;
        }
        iVar5 = *(int32_t *)(local_c + 0x14) +
                (int32_t)((DAT_0058e4c4[*(uint32_t *)(local_c + 0x10)] & local_8) * 8);
        bVar1 = *(uint8_t *)(iVar5 + 1);
        uVar4 = (uint32_t)bVar1;
        uVar3 = *(uint32_t *)(iVar5 + 4);
        if (uVar3 < 0x10) {
          local_8 = local_8 >> (bVar1 & 0x1f);
          local_10 = local_10 - uVar4;
          *(uint32_t *)(*(int32_t *)(local_c + 0xc) + *(int32_t *)(local_c + 8) * 4) = uVar3;
          *(int32_t *)(local_c + 8) = *(int32_t *)(local_c + 8) + 1;
        }
        else {
          if (uVar3 == 0x10) {
            local_48 = *(uint32_t *)(*(int32_t *)(local_c + 0xc) + -4 + iVar5 * 4);
          }
          else {
            local_48 = 0;
          }
          do {
            *(uint32_t *)(*(int32_t *)(local_c + 0xc) + iVar5 * 4) = local_48;
            iVar5 = iVar5 + 1;
            local_44 = local_44 + -1;
          } while (local_44 != 0);
          *(int32_t *)(local_c + 8) = iVar5;
        }
      }
      *(uint32_t *)(local_c + 0x14) = 0;
      local_30 = 9;
      local_34 = 6;
      iVar5 = swept_p_4f317c((*(uint32_t *)(local_c + 4) & 0x1f) + 0x101,
                             (*(uint32_t *)(local_c + 4) >> 5 & 0x1f) + 1,
                             (int32_t)*(uint32_t *)(local_c + 0xc));
      FUN_00402db4((void *)(uintptr_t)*(uint32_t *)(local_c + 0xc));
      if (iVar5 != 0) {
        if (iVar5 == -3) {
          *local_c = 9;
        }
        local_24 = iVar5;
        return swept_p_4f3614((int32_t)(intptr_t)param_1, (int32_t)(intptr_t)param_2,
                              local_24, local_8, local_10, local_14,
                              (int32_t)(intptr_t)local_1c, (int32_t)(uintptr_t)ppuStack_5c);
      }
      iVar5 = FUN_004f2240(local_30, local_34, local_38, (int32_t)(intptr_t)local_18);
      if (iVar5 == 0) {
        local_24 = 0xfffffffc;
        return swept_p_4f3614((int32_t)(intptr_t)param_1, (int32_t)(intptr_t)param_2,
                              local_24, local_8, local_10, local_14,
                              (int32_t)(intptr_t)local_1c, (int32_t)(uintptr_t)ppuStack_5c);
      }
      *(int32_t *)(local_c + 0xc) = iVar5;
      *local_c = 6;
      break;
    case 6:
      *(uint32_t *)(local_c + 0x20) = local_8;
      *(uint32_t *)(local_c + 0x1c) = local_10;
      local_18[1] = local_14;
      local_18[2] = (int32_t)(intptr_t)local_1c;
      *(uint32_t *)(local_c + 0x34) = local_20;
      local_24 = FUN_004f2274((int32_t)(intptr_t)local_c, local_18, local_24);
      if (local_24 != 1) {
        FUN_00407b0c((void *)&PTR_DAT_004f1a4c, local_18 + 6);
        local_24 = 0xfffffffd;
        return swept_p_4f3614((int32_t)(intptr_t)param_1, (int32_t)(intptr_t)param_2,
                              local_24, local_8, local_10, local_14,
                              (int32_t)(intptr_t)local_1c, (int32_t)(uintptr_t)ppuStack_5c);
      }
      local_24 = 0;
      FUN_00402db4((void *)(uintptr_t)*(uint32_t *)(local_c + 0xc));
      local_1c = (uint8_t *)(intptr_t)*local_18;
      local_14 = local_18[1];
      local_8 = *(uint32_t *)(local_c + 0x20);
      local_10 = *(uint32_t *)(local_c + 0x1c);
      local_20 = *(uint32_t *)(local_c + 0x34);
      if (local_20 < *(uint32_t *)(local_c + 0x30)) {
        local_2c = (*(int32_t *)(local_c + 0x30) - local_20) - 1;
      }
      else {
        local_2c = *(int32_t *)(local_c + 0x2c) - local_20;
      }
      if (local_c[0x18] == 0) {
        *local_c = 0;
      }
      else {
        *local_c = 7;
      }
      break;
    case 7:
      *(uint32_t *)(local_c + 0x34) = local_20;
      local_24 = FUN_004f1cd8((int32_t)(intptr_t)local_c, (int32_t)(intptr_t)local_18, local_24);
      local_20 = *(uint32_t *)(local_c + 0x34);
      if (*(int32_t *)(local_c + 0x30) != *(int32_t *)(local_c + 0x34)) {
        return swept_p_4f3614((int32_t)(intptr_t)param_1, (int32_t)(intptr_t)param_2,
                              local_24, local_8, local_10, local_14,
                              (int32_t)(intptr_t)local_1c, (int32_t)(uintptr_t)ppuStack_5c);
      }
      *local_c = 8;
      break;
    case 8:
      local_24 = 1;
      return swept_p_4f3614((int32_t)(intptr_t)param_1, (int32_t)(intptr_t)param_2,
                            local_24, local_8, local_10, local_14,
                            (int32_t)(intptr_t)local_1c, (int32_t)(uintptr_t)ppuStack_5c);
    case 9:
      local_24 = 0xfffffffd;
      return swept_p_4f3614((int32_t)(intptr_t)param_1, (int32_t)(intptr_t)param_2,
                            local_24, local_8, local_10, local_14,
                            (int32_t)(intptr_t)local_1c, (int32_t)(uintptr_t)ppuStack_5c);
    default:
      local_24 = 0xfffffffe;
      return swept_p_4f3614((int32_t)(intptr_t)param_1, (int32_t)(intptr_t)param_2,
                            local_24, local_8, local_10, local_14,
                            (int32_t)(intptr_t)local_1c, (int32_t)(uintptr_t)ppuStack_5c);
    }
  } while (1);
}

/* ------------------------------------------------------------------ */
/* FUN_004f2274 @ 0x004f2274 (2535 B) — the block-decode state machine */
/* (FUN_004f360b's successor; the decompile's switch over *puVar3 with */
/* window ring at param_1+0x28..0x34 and the bit reader at +0x1c/0x20).*/
/* ------------------------------------------------------------------ */
int32_t FUN_004f2274(int32_t param_1, int32_t *param_2, int32_t param_3)
{
  uint8_t *pbVar1;
  uint8_t bVar2;
  uint8_t *puVar3;
  uint32_t uVar4;
  int32_t uVar5;
  uint8_t *pbVar6;
  uint32_t uVar7;
  int32_t local_3c;
  uint32_t local_28;
  uint32_t local_24;
  uint8_t *local_20;
  uint8_t *local_1c;
  uint8_t *local_18;

  puVar3 = *(uint8_t **)(param_1 + 0xc);
  pbVar6 = (uint8_t *)(intptr_t)*param_2;
  local_24 = param_2[1];
  local_28 = *(uint32_t *)(param_1 + 0x20);
  uVar7 = *(uint32_t *)(param_1 + 0x1c);
  local_20 = *(uint8_t **)(param_1 + 0x34);
  local_3c = param_3;
  if (local_20 < *(uint8_t **)(param_1 + 0x30)) {
    local_1c = *(uint8_t **)(param_1 + 0x30) + (-1 - (intptr_t)local_20);
  }
  else {
    local_1c = (uint8_t *)(intptr_t)(*(int32_t *)(param_1 + 0x2c) - (intptr_t)local_20);
  }
  do {
    switch (*puVar3) {
    case 0:
      if (((intptr_t)local_1c > 0x101) && (9 < local_24)) {
        *(uint32_t *)(param_1 + 0x20) = local_28;
        *(uint32_t *)(param_1 + 0x1c) = uVar7;
        param_2[1] = local_24;
        param_2[2] = (int32_t)(intptr_t)(pbVar6 + (param_2[2] - *param_2));
        *param_2 = (int32_t)(intptr_t)pbVar6;
        *(uint8_t **)(param_1 + 0x34) = local_20;
        local_3c = FUN_004f1df0(puVar3[0x10], puVar3[0x11],
                                *(int32_t *)(puVar3 + 0x14), (int32_t)(intptr_t)param_2,
                                param_1, *(int32_t *)(puVar3 + 0x18));
        pbVar6 = (uint8_t *)(intptr_t)*param_2;
        local_24 = param_2[1];
        local_28 = *(uint32_t *)(param_1 + 0x20);
        uVar7 = *(uint32_t *)(param_1 + 0x1c);
        local_20 = *(uint8_t **)(param_1 + 0x34);
        if (local_20 < *(uint8_t **)(param_1 + 0x30)) {
          local_1c = *(uint8_t **)(param_1 + 0x30) + (-1 - (intptr_t)local_20);
        }
        else {
          local_1c = (uint8_t *)(intptr_t)(*(int32_t *)(param_1 + 0x2c) - (intptr_t)local_20);
        }
        if (local_3c != 0) {
          if (local_3c == 1) {
            *puVar3 = 7;
          }
          else {
            *puVar3 = 9;
          }
          break;
        }
      }
      *(uint32_t *)(puVar3 + 0xc) = (uint32_t)(uint8_t)puVar3[0x10];
      *(uint32_t *)(puVar3 + 8) = *(uint32_t *)(puVar3 + 0x14);
      *puVar3 = 1;
      break;
    case 1:
      for (; uVar7 < *(uint32_t *)(puVar3 + 0xc); uVar7 = uVar7 + 8) {
        if (local_24 == 0) {
          *(uint32_t *)(param_1 + 0x20) = local_28;
          *(uint32_t *)(param_1 + 0x1c) = uVar7;
          param_2[1] = 0;
          param_2[2] = (int32_t)(intptr_t)(pbVar6 + (param_2[2] - *param_2));
          *param_2 = (int32_t)(intptr_t)pbVar6;
          *(uint8_t **)(param_1 + 0x34) = local_20;
          return FUN_004f1cd8(param_1, (int32_t)(intptr_t)param_2, local_3c);
        }
        local_3c = 0;
        local_24 = local_24 - 1;
        local_28 = local_28 | (uint32_t)*pbVar6 << ((uint8_t)uVar7 & 0x1f);
        pbVar6 = pbVar6 + 1;
      }
      pbVar1 = (uint8_t *)(*(int32_t *)(puVar3 + 8) +
               (DAT_0058e4c4[*(uint32_t *)(puVar3 + 0xc)] & local_28) * 8);
      local_28 = local_28 >> (pbVar1[1] & 0x1f);
      uVar7 = uVar7 - pbVar1[1];
      bVar2 = *pbVar1;
      uVar4 = (uint32_t)bVar2;
      if (uVar4 == 0) {
        *(uint32_t *)(puVar3 + 8) = *(uint32_t *)(pbVar1 + 4);
        *puVar3 = 6;
      }
      else if ((bVar2 & 0x10) == 0) {
        if ((bVar2 & 0x40) == 0) {
          *(uint32_t *)(puVar3 + 0xc) = uVar4;
          *(uint8_t **)(puVar3 + 8) = pbVar1 + *(int32_t *)(pbVar1 + 4) * 8;
        }
        else {
          if ((bVar2 & 0x20) == 0) {
            *puVar3 = 9;
            FUN_00407b0c(&PTR_DAT_004f1a1c, param_2 + 6);
            *(uint32_t *)(param_1 + 0x20) = local_28;
            *(uint32_t *)(param_1 + 0x1c) = uVar7;
            param_2[1] = local_24;
            param_2[2] = (int32_t)(intptr_t)(pbVar6 + (param_2[2] - *param_2));
            *param_2 = (int32_t)(intptr_t)pbVar6;
            *(uint8_t **)(param_1 + 0x34) = local_20;
            return FUN_004f1cd8(param_1, (int32_t)(intptr_t)param_2, 0xfffffffd);
          }
          *puVar3 = 7;
        }
      }
      else {
        *(uint32_t *)(puVar3 + 8) = uVar4 & 0xf;
        *(uint32_t *)(puVar3 + 4) = *(uint32_t *)(pbVar1 + 4);
        *puVar3 = 2;
      }
      break;
    case 2:
      uVar4 = *(uint32_t *)(puVar3 + 8);
      for (; uVar7 < uVar4; uVar7 = uVar7 + 8) {
        if (local_24 == 0) {
          *(uint32_t *)(param_1 + 0x20) = local_28;
          *(uint32_t *)(param_1 + 0x1c) = uVar7;
          param_2[1] = 0;
          param_2[2] = (int32_t)(intptr_t)(pbVar6 + (param_2[2] - *param_2));
          *param_2 = (int32_t)(intptr_t)pbVar6;
          *(uint8_t **)(param_1 + 0x34) = local_20;
          return FUN_004f1cd8(param_1, (int32_t)(intptr_t)param_2, local_3c);
        }
        local_3c = 0;
        local_24 = local_24 - 1;
        local_28 = local_28 | (uint32_t)*pbVar6 << ((uint8_t)uVar7 & 0x1f);
        pbVar6 = pbVar6 + 1;
      }
      *(uint32_t *)(puVar3 + 4) =
           (uint32_t)(*(int32_t *)(puVar3 + 4) + (DAT_0058e4c4[uVar4 / 4] & local_28));
      local_28 = local_28 >> ((uint8_t)uVar4 & 0x1f);
      uVar7 = uVar7 - uVar4;
      *(uint32_t *)(puVar3 + 0xc) = (uint32_t)(uint8_t)puVar3[0x11];
      *(uint32_t *)(puVar3 + 8) = *(uint32_t *)(puVar3 + 0x18);
      *puVar3 = 3;
      break;
    case 3:
      for (; uVar7 < *(uint32_t *)(puVar3 + 0xc); uVar7 = uVar7 + 8) {
        if (local_24 == 0) {
          *(uint32_t *)(param_1 + 0x20) = local_28;
          *(uint32_t *)(param_1 + 0x1c) = uVar7;
          param_2[1] = 0;
          param_2[2] = (int32_t)(intptr_t)(pbVar6 + (param_2[2] - *param_2));
          *param_2 = (int32_t)(intptr_t)pbVar6;
          *(uint8_t **)(param_1 + 0x34) = local_20;
          return FUN_004f1cd8(param_1, (int32_t)(intptr_t)param_2, local_3c);
        }
        local_3c = 0;
        local_24 = local_24 - 1;
        local_28 = local_28 | (uint32_t)*pbVar6 << ((uint8_t)uVar7 & 0x1f);
        pbVar6 = pbVar6 + 1;
      }
      pbVar1 = (uint8_t *)(*(int32_t *)(puVar3 + 8) +
               (DAT_0058e4c4[*(uint32_t *)(puVar3 + 0xc) / 4] & local_28) * 8);
      local_28 = local_28 >> (pbVar1[1] & 0x1f);
      uVar7 = uVar7 - pbVar1[1];
      bVar2 = *pbVar1;
      if ((bVar2 & 0x10) == 0) {
        if ((bVar2 & 0x40) != 0) {
          *puVar3 = 9;
          FUN_00407b0c(&PTR_DAT_004f1a14, param_2 + 6);
          *(uint32_t *)(param_1 + 0x20) = local_28;
          *(uint32_t *)(param_1 + 0x1c) = uVar7;
          param_2[1] = local_24;
          param_2[2] = (int32_t)(intptr_t)(pbVar6 + (param_2[2] - *param_2));
          *param_2 = (int32_t)(intptr_t)pbVar6;
          *(uint8_t **)(param_1 + 0x34) = local_20;
          return FUN_004f1cd8(param_1, (int32_t)(intptr_t)param_2, 0xfffffffd);
        }
        *(uint32_t *)(puVar3 + 0xc) = (uint32_t)bVar2;
        *(uint8_t **)(puVar3 + 8) = pbVar1 + *(int32_t *)(pbVar1 + 4) * 8;
      }
      else {
        *(uint32_t *)(puVar3 + 8) = bVar2 & 0xf;
        *(uint32_t *)(puVar3 + 0xc) = *(uint32_t *)(pbVar1 + 4);
        *puVar3 = 4;
      }
      break;
    case 4:
      uVar4 = *(uint32_t *)(puVar3 + 8);
      for (; uVar7 < uVar4; uVar7 = uVar7 + 8) {
        if (local_24 == 0) {
          *(uint32_t *)(param_1 + 0x20) = local_28;
          *(uint32_t *)(param_1 + 0x1c) = uVar7;
          param_2[1] = 0;
          param_2[2] = (int32_t)(intptr_t)(pbVar6 + (param_2[2] - *param_2));
          *param_2 = (int32_t)(intptr_t)pbVar6;
          *(uint8_t **)(param_1 + 0x34) = local_20;
          return FUN_004f1cd8(param_1, (int32_t)(intptr_t)param_2, local_3c);
        }
        local_3c = 0;
        local_24 = local_24 - 1;
        local_28 = local_28 | (uint32_t)*pbVar6 << ((uint8_t)uVar7 & 0x1f);
        pbVar6 = pbVar6 + 1;
      }
      *(uint32_t *)(puVar3 + 0xc) =
           (uint32_t)(*(int32_t *)(puVar3 + 0xc) + (DAT_0058e4c4[uVar4 / 4] & local_28));
      local_28 = local_28 >> ((uint8_t)uVar4 & 0x1f);
      uVar7 = uVar7 - uVar4;
      *puVar3 = 5;
      break;
    case 5:
      local_18 = local_20 + -*(int32_t *)(puVar3 + 0xc);
      if ((uint32_t)((intptr_t)local_20 - *(int32_t *)(param_1 + 0x28)) <
          *(uint32_t *)(puVar3 + 0xc)) {
        local_18 = (uint8_t *)(intptr_t)
                   (*(int32_t *)(param_1 + 0x2c) -
                    (*(int32_t *)(puVar3 + 0xc) -
                     ((int32_t)local_20 - *(int32_t *)(param_1 + 0x28))));
      }
      while (*(int32_t *)(puVar3 + 4) != 0) {
        if (local_1c == (uint8_t *)0) {
          if ((*(uint8_t **)(param_1 + 0x2c) == local_20) &&
              (*(int32_t *)(param_1 + 0x30) != *(int32_t *)(param_1 + 0x28))) {
            local_20 = *(uint8_t **)(param_1 + 0x28);
            if (local_20 < *(uint8_t **)(param_1 + 0x30)) {
              local_1c = *(uint8_t **)(param_1 + 0x30) + (-1 - (intptr_t)local_20);
            }
            else {
              local_1c = (uint8_t *)(intptr_t)(*(int32_t *)(param_1 + 0x2c) - (intptr_t)local_20);
            }
          }
          if (local_1c == (uint8_t *)0) {
            *(uint32_t *)(param_1 + 0x20) = local_28;
            *(uint32_t *)(param_1 + 0x1c) = uVar7;
            param_2[1] = local_24;
            param_2[2] = (int32_t)(intptr_t)(pbVar6 + (param_2[2] - *param_2));
            *(uint8_t **)(param_1 + 0x34) = local_20;
            return (int32_t)FUN_004f1cd8(param_1, (int32_t)(intptr_t)param_2, local_3c);
          }
        }
        local_3c = 0;
        *local_20 = *local_18;
        local_20 = local_20 + 1;
        local_18 = local_18 + 1;
        local_1c = local_1c + -1;
        *(int32_t *)(puVar3 + 4) = *(int32_t *)(puVar3 + 4) + -1;
      }
      *puVar3 = 0;
      break;
    case 6:
      if (local_1c == (uint8_t *)0) {
        if ((*(uint8_t **)(param_1 + 0x2c) == local_20) &&
            (*(int32_t *)(param_1 + 0x30) != *(int32_t *)(param_1 + 0x28))) {
          local_20 = *(uint8_t **)(param_1 + 0x28);
          if (local_20 < *(uint8_t **)(param_1 + 0x30)) {
            local_1c = *(uint8_t **)(param_1 + 0x30) + (-1 - (intptr_t)local_20);
          }
          else {
            local_1c = (uint8_t *)(intptr_t)(*(int32_t *)(param_1 + 0x2c) - (intptr_t)local_20);
          }
        }
        if (local_1c == (uint8_t *)0) {
          *(uint32_t *)(param_1 + 0x20) = local_28;
          *(uint32_t *)(param_1 + 0x1c) = uVar7;
          param_2[1] = local_24;
          param_2[2] = (int32_t)(intptr_t)(pbVar6 + (param_2[2] - *param_2));
          *(uint8_t **)(param_1 + 0x34) = local_20;
          return (int32_t)FUN_004f1cd8(param_1, (int32_t)(intptr_t)param_2, local_3c);
        }
      }
      local_3c = 0;
      *local_20 = puVar3[8];
      local_20 = local_20 + 1;
      local_1c = local_1c + -1;
      *puVar3 = 0;
      break;
    case 7:
      if (7 < uVar7) {
        uVar7 = uVar7 - 8;
        local_24 = local_24 + 1;
        pbVar6 = pbVar6 + -1;
      }
      *(uint8_t **)(param_1 + 0x34) = local_20;
      local_3c = FUN_004f1cd8(param_1, (int32_t)(intptr_t)param_2, local_3c);
      local_20 = *(uint8_t **)(param_1 + 0x34);
      if (local_20 < *(uint8_t **)(param_1 + 0x30)) {
        local_1c = *(uint8_t **)(param_1 + 0x30) + (-1 - (intptr_t)local_20);
      }
      else {
        local_1c = (uint8_t *)(intptr_t)(*(int32_t *)(param_1 + 0x2c) - (intptr_t)local_20);
      }
      if (*(int32_t *)(param_1 + 0x34) != *(int32_t *)(param_1 + 0x30)) {
        *(uint32_t *)(param_1 + 0x20) = local_28;
        *(uint32_t *)(param_1 + 0x1c) = uVar7;
        param_2[1] = local_24;
        param_2[2] = (int32_t)(intptr_t)(pbVar6 + (param_2[2] - *param_2));
        *param_2 = (int32_t)(intptr_t)pbVar6;
        *(uint8_t **)(param_1 + 0x34) = local_20;
        return (int32_t)FUN_004f1cd8(param_1, (int32_t)(intptr_t)param_2, local_3c);
      }
      *puVar3 = 8;
      break;
    case 8:
      *(uint32_t *)(param_1 + 0x20) = local_28;
      *(uint32_t *)(param_1 + 0x1c) = uVar7;
      param_2[1] = local_24;
      param_2[2] = (int32_t)(intptr_t)(pbVar6 + (param_2[2] - *param_2));
      *param_2 = (int32_t)(intptr_t)pbVar6;
      *(uint8_t **)(param_1 + 0x34) = local_20;
      return (int32_t)FUN_004f1cd8(param_1, (int32_t)(intptr_t)param_2, 1);
    case 9:
      *(uint32_t *)(param_1 + 0x20) = local_28;
      *(uint32_t *)(param_1 + 0x1c) = uVar7;
      param_2[1] = local_24;
      param_2[2] = (int32_t)(intptr_t)(pbVar6 + (param_2[2] - *param_2));
      *param_2 = (int32_t)(intptr_t)pbVar6;
      *(uint8_t **)(param_1 + 0x34) = local_20;
      return (int32_t)FUN_004f1cd8(param_1, (int32_t)(intptr_t)param_2, 0xfffffffd);
    default:
      *(uint32_t *)(param_1 + 0x20) = local_28;
      *(uint32_t *)(param_1 + 0x1c) = uVar7;
      param_2[1] = local_24;
      param_2[2] = (int32_t)(intptr_t)(pbVar6 + (param_2[2] - *param_2));
      *param_2 = (int32_t)(intptr_t)pbVar6;
      *(uint8_t **)(param_1 + 0x34) = local_20;
      return (int32_t)FUN_004f1cd8(param_1, (int32_t)(intptr_t)param_2, 0xfffffffe);
    }
  } while (1);
}

/* ------------------------------------------------------------------ */
/* The 0x004caff5 run — FUN_004caff8's swept body (2687 B at           */
/* 004caff8-004cb9a5): the TToolBar/TToolButton font-message dispatch. */
/* Messages: -0x2c1 CN_DESTROY-ish, -0x2cb, -0x2c6 (font change),      */
/* -0x2c4 (finalize), -0x2c3 (measure), -0x2c2 (reset), -0x2c0         */
/* (toolbar font apply), -0x2bf (begin), -700 (custom measure),        */
/* -0xc (CN_DRAWITEM family: 1..4), 0x10001..0x10004 (sub-dispatch).   */
/* ------------------------------------------------------------------ */
extern void   FUN_004ccdf4(int32_t a);                        /* 0x004ccdf4 */
extern int32_t FUN_004c4124(void);                            /* 0x004c4124 */
extern void   FUN_004cd7b0(int32_t a, uint32_t b);            /* 0x004cd7b0 */
extern void   FUN_004cb9ac(int32_t a);                        /* 0x004cb9ac */
extern int32_t FUN_00454990(int32_t a, int32_t b, int32_t c); /* 0x00454990 */
extern void   FUN_00404c2c(int32_t a);                        /* 0x00404c2c */
extern uint32_t TToolButton__vmt11(void *vmt, int32_t a, int32_t b);
extern void   FUN_004c7f7c(int32_t a, int32_t b);             /* 0x004c7f7c */
extern void   FUN_0041b2dc(int32_t a, int32_t b, int32_t c);  /* 0x0041b2dc */
extern uint32_t FUN_004cd544(int32_t a, int32_t b);           /* 0x004cd544 */
extern void   FUN_0042b808(int32_t a);                        /* 0x0042b808 */
extern void   FUN_0042bd70(int32_t a, int32_t b);             /* 0x0042bd70 */
extern void   FUN_0042bbdc(int32_t a);                        /* 0x0042bbdc */
extern void   FUN_0042bbf8(int32_t a);                        /* 0x0042bbf8 */
extern void   FUN_0042bbb4(int32_t a);                        /* 0x0042bbb4 */
extern uint32_t FUN_0042a1b8(int32_t a);                      /* 0x0042a1b8 */
extern void   FUN_0042b06c(int32_t a);                        /* 0x0042b06c */
extern void  *FUN_0042a6c4(int32_t a);                        /* 0x0042a6c4 */
extern void   FUN_00405350(void);                             /* 0x00405350 */
extern int32_t FUN_004c9610(uint8_t *self, int32_t value);            /* 0x004c9610 */
extern int32_t FUN_0041b260(int32_t a, int32_t b);            /* 0x0041b260 */
extern int32_t FUN_0040360c(int32_t a);                       /* 0x0040360c */
extern uint8_t DAT_0058d64e;                                  /* 0x0058d64e */
extern uint8_t DAT_004cb9a8;                                  /* 0x004cb9a8 */
extern void   *PTR_vmt_TToolButton_004c2778;                  /* 0x004c2778 */

typedef struct {  /* LOGFONTA (wingdi.h) */
  int32_t  lfHeight, lfWidth, lfEscapement, lfOrientation, lfWeight;
  uint8_t  lfItalic, lfUnderline, lfStrikeOut, lfCharSet, lfOutPrecision,
           lfClipPrecision, lfQuality, lfPitchAndFamily;
  uint8_t  lfFaceName[32];
} LOGFONTA;
typedef void *HANDLE, *HFONT, *HGDIOBJ, *HDC;
extern int32_t GetObjectA(void *obj, int32_t size, void *buf);      /* kernel32/GDI */
extern void  *SelectObject(HDC dc, HFONT obj);                      /* GDI */
extern HFONT CreateFontIndirectA(const LOGFONTA *lf);               /* GDI */

void swept_p_4caff8(int32_t *param_1, int32_t param_2)
{
  int32_t iVar1;
  uint8_t *puVar2;
  int8_t cVar3;
  uint32_t uVar4;
  HANDLE h;
  HFONT h_00;
  HGDIOBJ pvVar5;
  uint32_t uVar6;
  int32_t iVar7;
  int32_t iVar8;
  LOGFONTA *pv;
  uint8_t *pbVar9;
  int32_t iStack_80;
  uint8_t *local_7c;
  uint8_t *local_78;
  int32_t iStack_74;
  uint8_t *puStack_70;
  uint8_t *puStack_6c;
  LOGFONTA local_60;
  uint8_t local_24[16];
  int32_t local_14;
  uint8_t local_d;
  int32_t local_c;
  int32_t *local_8;

  iVar7 = *(int32_t *)(param_2 + 8);
  iVar8 = *(int32_t *)(iVar7 + 8);
  local_c = param_2;
  local_8 = param_1;
  if (iVar8 < -0x2c0) {
    if (iVar8 == -0x2c1) {
      *(uint8_t *)(param_1 + 0xaf) = 1;
      FUN_004cd7b0((int32_t)(intptr_t)param_1, 0);
      FUN_004cb9ac((int32_t)(intptr_t)local_8);
      *(uint8_t *)(local_8 + 0xaf) = 0;
      return;
    }
    switch (iVar8) {
    case -0x2cb:
      goto switchD_caseD_fffffd35;
    default:
      return;
    case -0x2c6:
      iVar8 = FUN_00454990((int32_t)(intptr_t)param_1, 0x417, *(int32_t *)(iVar7 + 0xc));
      if (iVar8 == 0) {
        return;
      }
      if (*(int32_t *)(iVar7 + 0x1c) == 0) {
        return;
      }
      FUN_00404c2c(*(int32_t *)(iVar7 + 0x1c));
      return;
    case -0x2c4:
      if (*(int8_t *)(param_1 + 0x276) == 0) {
        FUN_004cb9ac((int32_t)(intptr_t)param_1);
      }
      if (*(int16_t *)(local_8 + 0x30a) == 0) {
        return;
      }
      (*(blit_any_fn)local_8[0xc2])(local_8[0xc3], local_8);
      return;
    case -0x2c3:
      uVar6 = (*(blit_any_fn)(*(int32_t *)(*param_1) + 0xf0))(param_1, *(int32_t *)(iVar7 + 0xc));
      *(uint32_t *)(local_c + 0xc) = uVar6 & 0x7f;
      if (*(int8_t *)(local_8 + 0x276) != 0) {
        return;
      }
      local_8[0xa3] = *(int32_t *)(iVar7 + 0xc);
      return;
    case -0x2c2:
      if ((*(int8_t *)(param_1 + 0x276) == 0) &&
          (*(int32_t *)(iVar7 + 0xc) == local_8[0xa3])) {
        *(uint32_t *)(param_2 + 0xc) = 0;
      }
      else {
        uVar6 = (*(blit_any_fn)(*(int32_t *)(*param_1) + 0xec))(param_1, *(int32_t *)(iVar7 + 0xc));
        *(uint32_t *)(local_c + 0xc) = uVar6 & 0x7f;
        if ((*(int32_t *)(iVar7 + 0x1c) == 0) &&
            (*(uint8_t *)(iVar7 + 0x19) == DAT_0058d64e)) {
          uVar4 = TToolButton__vmt11(PTR_vmt_TToolButton_004c2778, 1, local_8[1]);
          FUN_004c7f7c((int32_t)uVar4, 3);
          FUN_0041b2dc(local_8[0x9a], *(int32_t *)(iVar7 + 0xc), (int32_t)uVar4);
          local_8[0xb2] = local_8[0xb2] + 1;
        }
      }
      local_8[0xa3] = -1;
      return;
    }
  }
  if (iVar8 == -0x2c0) {
    if ((int8_t)param_1[0xaf] == 0) {
      FUN_004cb9ac((int32_t)(intptr_t)param_1);
      *(uint8_t *)(local_8 + 0x276) = 0;
    }
    else if (*(int16_t *)(param_1 + 0x32a) != 0) {
      (*(blit_any_fn)param_1[0xca])(param_1[0xcb], param_1);
    }
    *(uint8_t *)(local_8 + 0xaf) = 0;
    return;
  }
  if (iVar8 == -0x2bf) {
    *(uint8_t *)(param_1 + 0x276) = 1;
    param_1[0xb2] = 0;
    if (*(int16_t *)(param_1 + 0x322) != 0) {
      (*(blit_any_fn)param_1[200])(param_1[0xc9], param_1);
    }
    if ((int8_t)local_8[0xaf] != 0) {
      return;
    }
    FUN_004cd7b0((int32_t)(intptr_t)local_8, 1);
    return;
  }
  if (iVar8 == -700) {
    if (*(int8_t *)(param_1 + 0x276) == 0) {
      return;
    }
    uVar6 = FUN_004cd544((int32_t)(intptr_t)param_1, iVar7);
    *(uint32_t *)(local_c + 0xc) = uVar6 & 0x7f;
    return;
  }
  if (iVar8 != -0xc) {
    return;
  }
  iStack_74 = 0;                      /* the FS:[0] frame save, elided */
  local_14 = iVar7;
  FUN_0042b808(param_1[0x9c]);
  *(uint32_t *)(local_c + 0xc) = 0;
  if ((*(uint8_t *)(local_14 + 0xe) & 1) != 0) {
    iVar7 = 0;
    local_7c = *(uint8_t **)(local_14 + 0x24);
    pbVar9 = *(uint8_t **)(local_8[0x9a] + 8);
    if ((int32_t)(intptr_t)pbVar9 < 0) {
      if (0 < (int32_t)(intptr_t)pbVar9 >> 0x1f) goto LAB_004cb36c;
    }
    else if (local_7c < pbVar9) {
LAB_004cb36c:
      iVar7 = FUN_004c9610((uint8_t *)(intptr_t)local_8, (int32_t)(intptr_t)local_7c);
    }
    if (iVar7 == 0) {
      FUN_00405350();
      return;
    }
    iVar8 = *(int32_t *)(local_14 + 0xc);
    if (iVar8 == 0x10001) {
      FUN_0042bd70(local_8[0x9c], *(int32_t *)(local_14 + 0x10));
      FUN_0042bbdc(local_8[0x9c]);
      FUN_0042bbf8(local_8[0x9c]);
      iVar8 = local_8[0x9c];
      iVar1 = *(int32_t *)(iVar8 + 0xc);
      *(int32_t *)(iVar1 + 0xc) = (int32_t)(intptr_t)local_8;
      *(uint32_t *)(iVar1 + 8) = 0x4cc024;
      iVar8 = *(int32_t *)(iVar8 + 0x14);
      *(int32_t *)(iVar8 + 0xc) = (int32_t)(intptr_t)local_8;
      *(uint32_t *)(iVar8 + 8) = 0x4cc024;
      *(uint8_t *)(local_8 + 0x9d) = 0;
      local_d = DAT_004cb9a8;
      cVar3 = (int8_t)(*(blit_any_fn)(*(int32_t *)(*local_8) + 0xe8))
                       (local_8, iVar7, *(int16_t *)(local_14 + 0x28), &local_d, 0);
      if ((cVar3 != 0) && (*(int8_t *)(local_8 + 0x279) == 1)) {
        local_d = DAT_004cb9a8;
        cVar3 = (int8_t)(*(blit_any_fn)(*(int32_t *)(*local_8) + 0xe0))
                         (local_8, iVar7, *(int16_t *)(local_14 + 0x28), &local_d);
      }
      if ((local_d & 1) != 0) {
        *(uint32_t *)(local_c + 0xc) |= 0x10000;
      }
      if ((local_d & 2) != 0) {
        *(uint32_t *)(local_c + 0xc) |= 0x20000;
      }
      if ((local_d & 4) != 0) {
        *(uint32_t *)(local_c + 0xc) |= 0x40000;
      }
      if ((local_d & 8) != 0) {
        *(uint32_t *)(local_c + 0xc) |= 0x80000;
      }
      if ((local_d & 0x10) != 0) {
        *(uint32_t *)(local_c + 0xc) |= 0x100000;
      }
      uVar4 = FUN_0042a1b8(*(int32_t *)(*(int32_t *)(local_8[0x9c] + 0xc) + 0x18));
      *(uint32_t *)(local_14 + 0x3c) = uVar4;
      FUN_0042b06c(*(int32_t *)(local_8[0x9c] + 0x14));
      uVar4 = FUN_0042a1b8(0);
      *(uint32_t *)(local_14 + 0x48) = uVar4;
      if (cVar3 == 0) {
        *(uint32_t *)(local_c + 0xc) |= 4;
        FUN_00405350();
        FUN_00405350();
        return;
      }
      if ((int8_t)local_8[0x9d] != 0) {
        *(uint8_t *)(local_8 + 0x9d) = 0;
        iVar7 = local_8[0x9c];
        iVar8 = *(int32_t *)(iVar7 + 0xc);
        *(uint32_t *)(iVar8 + 8) = 0;
        *(uint32_t *)(iVar8 + 0xc) = 0;
        iVar8 = *(int32_t *)(iVar7 + 0x14);
        *(uint32_t *)(iVar8 + 8) = 0;
        *(uint32_t *)(iVar8 + 0xc) = 0;
        pv = &local_60;
        iVar8 = 0x3c;
        h = FUN_0042a6c4(*(int32_t *)(iVar7 + 0xc));
        iVar7 = GetObjectA(h, iVar8, pv);
        if (iVar7 != 0) {
          FUN_0042bd70(local_8[0x9c], 0);
          h_00 = CreateFontIndirectA(&local_60);
          local_8[0xd4] = (int32_t)(intptr_t)h_00;
          pvVar5 = SelectObject((HDC)*(int32_t *)(local_14 + 0x10), h_00);
          local_8[0xd5] = (int32_t)(intptr_t)pvVar5;
          *(uint32_t *)(local_c + 0xc) |= 2;
        }
      }
      cVar3 = (int8_t)(*(blit_any_fn)(*(int32_t *)(*local_8) + 0xf4))(local_8, 1, 1);
      if (cVar3 != 0) {
        *(uint32_t *)(local_c + 0xc) |= 0x10;
      }
      FUN_0042bd70(local_8[0x9c], 0);
      return;
    }
    if (iVar8 == 0x10002) {
      FUN_0042bd70(local_8[0x9c], *(int32_t *)(local_14 + 0x10));
      FUN_0042bbdc(local_8[0x9c]);
      FUN_0042bbf8(local_8[0x9c]);
      if (iVar7 != 0) {
        (void)(*(blit_any_fn)(*(int32_t *)(*local_8) + 0xe8))
              (local_8, iVar7, *(int16_t *)(local_14 + 0x28), &local_d, 1);
      }
      FUN_0042bd70(local_8[0x9c], 0);
      return;
    }
    if (iVar8 == 0x10003) {
      if (iVar7 != 0) {
        (void)(*(blit_any_fn)(*(int32_t *)(*local_8) + 0xe8))
              (local_8, iVar7, *(int16_t *)(local_14 + 0x28));
      }
    }
    else if ((iVar8 == 0x10004) && (iVar7 != 0)) {
      (void)(*(blit_any_fn)(*(int32_t *)(*local_8) + 0xe8))
            (local_8, iVar7, *(int16_t *)(local_14 + 0x28));
    }
    goto LAB_004cb71f;
  }
  (void)(*(blit_any_fn)(*(int32_t *)(*local_8) + 0x44))(local_8, local_24);
  iVar7 = *(int32_t *)(local_14 + 0xc);
  if (iVar7 != 1) {
    if (iVar7 == 2) {
      cVar3 = (int8_t)(*(blit_any_fn)(*(int32_t *)(*local_8) + 0xf4))(local_8, 0, 1);
      if (cVar3 != 0) {
        (void)(*(blit_any_fn)(*(int32_t *)(*local_8) + 0xe4))(local_8, local_24, 1);
      }
    }
    else if (iVar7 == 3) {
      cVar3 = (int8_t)(*(blit_any_fn)(*(int32_t *)(*local_8) + 0xf4))(local_8, 0, 2);
      if (cVar3 != 0) {
        (void)(*(blit_any_fn)(*(int32_t *)(*local_8) + 0xe4))(local_8, local_24, 2);
      }
    }
    else if (iVar7 == 4) {
      cVar3 = (int8_t)(*(blit_any_fn)(*(int32_t *)(*local_8) + 0xf4))(local_8, 0, 3);
      if (cVar3 != 0) {
        (void)(*(blit_any_fn)(*(int32_t *)(*local_8) + 0xe4))(local_8, local_24, 3);
      }
    }
    goto LAB_004cb71f;
  }
  cVar3 = (int8_t)(*(blit_any_fn)(*(int32_t *)(*local_8) + 0xf4))(local_8, 0, 0);
  if ((cVar3 != 0) || (*(int8_t *)(local_8 + 0x279) == 1)) {
    FUN_0042bd70(local_8[0x9c], *(int32_t *)(local_14 + 0x10));
    FUN_0042bbdc(local_8[0x9c]);
    FUN_0042bbf8(local_8[0x9c]);
    if (cVar3 == 0) {
      cVar3 = (int8_t)(*(blit_any_fn)(*(int32_t *)(*local_8) + 0xdc))(local_8, local_24);
    }
    else {
      cVar3 = (int8_t)(*(blit_any_fn)(*(int32_t *)(*local_8) + 0xe4))(local_8, local_24, 0);
    }
    if (cVar3 == 0) {
      *(uint32_t *)(local_c + 0xc) = 4;
      FUN_00405350();
      FUN_00405350();
      return;
    }
    uVar4 = FUN_0042a1b8(*(int32_t *)(*(int32_t *)(local_8[0x9c] + 0xc) + 0x18));
    *(uint32_t *)(local_14 + 0x3c) = uVar4;
    FUN_0042b06c(*(int32_t *)(local_8[0x9c] + 0x14));
    uVar4 = FUN_0042a1b8(0);
    *(uint32_t *)(local_14 + 0x48) = uVar4;
    FUN_0042bd70(local_8[0x9c], 0);
    return;
  }
  cVar3 = (int8_t)(*(blit_any_fn)(*(int32_t *)(*local_8) + 0xf4))(local_8, 1, 0);
  if (cVar3 == 0) {
    cVar3 = (int8_t)(*(blit_any_fn)(*(int32_t *)(*local_8) + 0xf4))(local_8, 1, 2);
    if (cVar3 == 0) {
      cVar3 = (int8_t)(*(blit_any_fn)(*(int32_t *)(*local_8) + 0xf4))(local_8, 1, 2);
      if ((cVar3 == 0) && (*(int8_t *)(local_8 + 0x279) != 1)) {
        cVar3 = 0;
        goto after_flags;
      }
    }
    *(uint32_t *)(local_c + 0xc) |= 0x20;
after_flags: ;
  }
  else {
    *(uint32_t *)(local_c + 0xc) |= 0x20;
  }
  cVar3 = (int8_t)(*(blit_any_fn)(*(int32_t *)(*local_8) + 0xf4))(local_8, 1, 1);
  if (cVar3 != 0) {
    *(uint32_t *)(local_c + 0xc) |= 0x10;
  }
  cVar3 = (int8_t)(*(blit_any_fn)(*(int32_t *)(*local_8) + 0xf4))(local_8, 1, 3);
  if (cVar3 != 0) {
    *(uint32_t *)(local_c + 0xc) |= 0x40;
  }
LAB_004cb71f:
  FUN_0042bbb4(local_8[0x9c]);
  return;
switchD_caseD_fffffd35:
  if (*(int8_t *)(param_1 + 0x276) == 0) {
    return;
  }
  if ((int8_t)param_1[0xaf] != 0) {
    return;
  }
  if (*(int16_t *)(param_1 + 0x312) == 0) {
    return;
  }
  uVar4 = FUN_0041b260(param_1[0x9a], *(int32_t *)(*(int32_t *)(param_2 + 8) + 0xc));
  (*(blit_any_fn)local_8[0xc4])(local_8[0xc5], (int32_t)(intptr_t)local_8, uVar4);
}
