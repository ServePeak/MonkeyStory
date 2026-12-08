/* w3_engine_a.c — Wave-3 batch, engine wave A.
 *
 * Mechanical transcription from decompile/out/decompiled/; each
 * function cites its source below. Substitutions only:
 *   undefined4 -> int32_t, uint -> uint32_t, undefined1/2 ->
 *   uint8_t/uint16_t, byte -> uint8_t, float10 -> long double;
 *   the decompile's (**(void **)(slot))() vtable-call idiom is the
 *   twin's (*(eax_fn *)(slot))() / (*(st_fn *)(slot))() (st_fn =
 *   the x87 float-return slots the decompile renders as
 *   (double)in_ST0 stores); the FS:[0] exception-frame chain and
 *   Ghidra stack anchors are rendered as marked real locals.
 * Control flow is otherwise the decompile's, exactly.
 *
 *   FUN_00517500 @ 0x00517500 (3688 B) — opcode-result dispatcher
 *   FUN_00515eec @ 0x00515eec (3512 B) — same dispatcher, string path
 *   FUN_00444188 @ 0x00444188 (1388 B) — VCL message form builder
 *   FUN_0042fc20 @ 0x0042fc20 (856 B)  — DIB bitmap allocator
 */
#include <stdint.h>

/* Ghidra's `code`: any callable (its thunks/handlers). */
typedef void code;
/* vtable-call forms: Delphi virtual-method slots. eax_fn returns
 * the EAX integer; st_fn the x87 ST(0) float. */
typedef int32_t (*eax_fn)();
typedef double  (*st_fn)();

/* Win32 GDI backbone the batch writes through (wingdi.h shapes). */
typedef struct {
    uint32_t biSize; int32_t biWidth, biHeight;
    uint16_t biPlanes, biBitCount;
    uint32_t biCompression, biSizeImage;
    int32_t  biXPelsPerMeter, biYPelsPerMeter;
    uint32_t biClrUsed, biClrImportant;
} BMIHEADER_T;
typedef struct { uint8_t rgbBlue, rgbGreen, rgbRed, rgbReserved; } RGBQUAD_T;
typedef struct { BMIHEADER_T bmiHeader; RGBQUAD_T bmiColors[1]; } BITMAPINFO;
typedef BITMAPINFO *LPBITMAPINFO;
typedef struct { int32_t left, top, right, bottom; } tagRECT;
typedef char *LPCSTR;
typedef void *HDC, *HICON, *HINSTANCE, *HGDIOBJ, *HBITMAP, *HWND,
             *HANDLE, *LPVOID;
typedef int32_t LONG;
typedef uint32_t UINT, DWORD;

/* --- globals (addresses per decompile) ---------------------------- */
extern int32_t DAT_006c8d90;       /* 0x006c8d90 engine class-record base */
extern void *PTR_vmt_TMessageForm_00443b14;
extern void *PTR_vmt_TImage_0043f270;
extern void *PTR_vmt_TLabel_00433a14;
extern void *PTR_vmt_TButton_00436018;
extern void *PTR_DAT_0058f944;     /* Application */
extern void *PTR_DAT_0058fc50;     /* Screen      */
extern void *PTR_PTR_0058a630;     /* button-caption strings   */
extern void *PTR_PTR_0058a5dc;     /* form-caption strings     */
extern void  *DAT_0058a5f0;        /* icon-name table base     */
extern int32_t DAT_005934a0;       /* measured button widths   */
extern int32_t DAT_0058a65c;       /* per-button modal results */
extern void *PTR_DAT_0058a604;     /* per-button name strings  */
extern code  *orphan_00443d2c;     /* form event handler   */
extern code  *orphan_00443d14;     /* button-10 handler    */
extern code  *orphan_004446fb;     /* form after-handler   */
extern code  *thunk_FUN_004051c4;  /* frame cleanup thunk  */

/* --- out-of-batch callees (unprototyped externs, cited) ------------ */
extern void FUN_00405b2c();        /* 0x00405b2c: (rec+4, v[, edi]) */
extern char FUN_00404c2c();        /* 0x00404c2c: returns the flag char */
extern void *FUN_0042c0ec();       /* 0x0042c0ec: DC/handle factory */
extern void FUN_0042f7dc();
extern void FUN_0042bfcc();
extern void FUN_0042bbdc();
extern void *FUN_00443c9c();
extern void FUN_00469eb4();
extern int32_t FUN_0046a290();
extern void FUN_0046a7cc();
extern void FUN_00443ac0();
extern void FUN_00419e08();
extern uint32_t FUN_0045605c();
extern void FUN_00407b0c();
extern void *FUN_00405df8(void *s);
extern void *FUN_0042bce8();
extern uint32_t FUN_0046e5b4();
extern uint32_t FUN_0046e5a8();
extern void FUN_00469094();
extern void FUN_004690c8();
extern void FUN_0046dddc();
extern void FUN_0046de18();
extern void FUN_004709cc();
extern void FUN_00453700();
extern int32_t FUN_0045303c();
extern void FUN_0046b5e8();
extern void FUN_0043a978();
extern uint32_t FUN_0042dd70();
extern void FUN_00432600();
extern void FUN_00437394();
extern void FUN_00453000();
extern void *TImage__vmt11();
extern void *TLabel__vmt11();
extern void *TButton__vmt11();
extern void FUN_00405958();
extern uint32_t FUN_0042ff7f();
extern uint32_t FUN_00430275();
extern void *FUN_00402d98();
extern uint32_t FUN_00402db4();
extern void FUN_0042c888();
extern void FUN_0042fbd4();
extern void FUN_004030a8();
extern void FUN_00405350();
extern void FUN_0042c044();
extern void *TMessageForm__vmt11();

/* --- Win32 imports (the decompile's call shapes) ------------------- */
extern int32_t MulDiv();
extern int32_t DrawTextA();
extern void SetRect();
extern void *LoadIconA();
extern int32_t GetObjectA();
extern void *GetDC();
extern void *CreateCompatibleDC();
extern void *CreateBitmap();
extern void *CreateCompatibleBitmap();
extern int32_t GetDeviceCaps();
extern void *CreateDIBSection();
extern int32_t GetDIBits();
extern uint32_t GetDIBColorTable();
extern void *SelectObject();


/* ==== FUN @ 0x0000517500 — decompile/out/decompiled/00517500_FUN_00517500.c ==== */

void FUN_00517500(int param_1,int param_2,int param_3,int *param_4,int param_5,int param_6)

{
  int iVar1;
  uint32_t uVar2;
  int32_t uVar3;
  int iVar4;
  uint32_t unaff_EDI;
  long double in_ST0;
  
  for (; -1 < param_5; param_5 = param_5 + -1) {
    unaff_EDI = *(uint32_t *)(param_6 + param_5 * 4);
  }
  for (iVar4 = param_3 * 2 + 1; -1 < iVar4; iVar4 = iVar4 + -1) {
    unaff_EDI = *(uint32_t *)((int32_t *)param_2 + iVar4);
  }
  iVar4 = (int32_t)((uint8_t *)0 + (uintptr_t)DAT_006c8d90 - (uintptr_t)(uint8_t *)0 + param_1 * 0x60);
  if (*(int *)(iVar4 + 0x5c) == 0) {
    uVar2 = 1;
  }
  else {
    uVar2 = 2;
  }
  iVar1 = *(int *)(iVar4 + 0x14);
  if (0 < iVar1) {
    if (*(int *)(iVar4 + 0x18) == 0) {
      uVar2 = uVar2 + 10;
    }
    else {
      uVar2 = uVar2 + 0x14;
    }
  }
  if (1 < iVar1) {
    if (*(int *)(iVar4 + 0x1c) == 0) {
      uVar2 = uVar2 + 100;
    }
    else {
      uVar2 = uVar2 + 200;
    }
  }
  if (2 < iVar1) {
    if (*(int *)(iVar4 + 0x20) == 0) {
      uVar2 = uVar2 + 1000;
    }
    else {
      uVar2 = uVar2 + 2000;
    }
  }
  if (3 < iVar1) {
    if (*(int *)(iVar4 + 0x24) == 0) {
      uVar2 = uVar2 + 10000;
    }
    else {
      uVar2 = uVar2 + 20000;
    }
  }
  *param_4 = *(int *)(iVar4 + 0x5c);
  if (uVar2 < 0x2b69) {
    if (uVar2 == 0x2b68) {
      uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
      FUN_00405b2c(param_4 + 4,uVar3);
    }
    else if (uVar2 < 0x459) {
      if (uVar2 == 0x458) {
        uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
        FUN_00405b2c(param_4 + 4,uVar3);
      }
      else if (uVar2 < 0x71) {
        if (uVar2 == 0x70) {
          uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
          FUN_00405b2c(param_4 + 4,uVar3);
        }
        else if (uVar2 < 0xd) {
          if (uVar2 == 0xc) {
            uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
            FUN_00405b2c(param_4 + 4,uVar3);
          }
          else if (uVar2 == 1) {
            *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
            
          }
          else if (uVar2 == 2) {
            uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
            FUN_00405b2c(param_4 + 4,uVar3);
          }
          else if (uVar2 == 0xb) {
            *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
            
          }
        }
        else if (uVar2 == 0x15) {
          *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
          
        }
        else if (uVar2 == 0x16) {
          uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
          FUN_00405b2c(param_4 + 4,uVar3,unaff_EDI);
        }
        else if (uVar2 == 0x6f) {
          *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
          
        }
      }
      else if (uVar2 < 0xd5) {
        if (uVar2 == 0xd4) {
          uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
          FUN_00405b2c(param_4 + 4,uVar3);
        }
        else if (uVar2 == 0x79) {
          *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
          
        }
        else if (uVar2 == 0x7a) {
          uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
          FUN_00405b2c(param_4 + 4,uVar3);
        }
        else if (uVar2 == 0xd3) {
          *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
          
        }
      }
      else if (uVar2 == 0xdd) {
        *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
        
      }
      else if (uVar2 == 0xde) {
        uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
        FUN_00405b2c(param_4 + 4,uVar3);
      }
      else if (uVar2 == 0x457) {
        *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
        
      }
    }
    else if (uVar2 < 0x841) {
      if (uVar2 == 0x840) {
        uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
        FUN_00405b2c(param_4 + 4,uVar3);
      }
      else if (uVar2 < 0x4bd) {
        if (uVar2 == 0x4bc) {
          uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
          FUN_00405b2c(param_4 + 4,uVar3);
        }
        else if (uVar2 == 0x461) {
          *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
          
        }
        else if (uVar2 == 0x462) {
          uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
          FUN_00405b2c(param_4 + 4,uVar3);
        }
        else if (uVar2 == 0x4bb) {
          *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
          
        }
      }
      else if (uVar2 == 0x4c5) {
        *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
        
      }
      else if (uVar2 == 0x4c6) {
        uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
        FUN_00405b2c(param_4 + 4,uVar3);
      }
      else if (uVar2 == 0x83f) {
        *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
        
      }
    }
    else if (uVar2 < 0x8a5) {
      if (uVar2 == 0x8a4) {
        uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
        FUN_00405b2c(param_4 + 4,uVar3);
      }
      else if (uVar2 == 0x849) {
        *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
        
      }
      else if (uVar2 == 0x84a) {
        uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
        FUN_00405b2c(param_4 + 4,uVar3);
      }
      else if (uVar2 == 0x8a3) {
        *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
        
      }
    }
    else if (uVar2 == 0x8ad) {
      *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
      
    }
    else if (uVar2 == 0x8ae) {
      uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
      FUN_00405b2c(param_4 + 4,uVar3);
    }
    else if (uVar2 == 0x2b67) {
      *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
      
    }
  }
  else if (uVar2 < 0x5279) {
    if (uVar2 == 0x5278) {
      uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
      FUN_00405b2c(param_4 + 4,uVar3);
    }
    else if (uVar2 < 0x2f51) {
      if (uVar2 == 0x2f50) {
        uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
        FUN_00405b2c(param_4 + 4,uVar3);
      }
      else if (uVar2 < 0x2bcd) {
        if (uVar2 == 0x2bcc) {
          uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
          FUN_00405b2c(param_4 + 4,uVar3);
        }
        else if (uVar2 == 0x2b71) {
          *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
          
        }
        else if (uVar2 == 0x2b72) {
          uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
          FUN_00405b2c(param_4 + 4,uVar3);
        }
        else if (uVar2 == 0x2bcb) {
          *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
          
        }
      }
      else if (uVar2 == 0x2bd5) {
        *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
        
      }
      else if (uVar2 == 0x2bd6) {
        uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
        FUN_00405b2c(param_4 + 4,uVar3);
      }
      else if (uVar2 == 0x2f4f) {
        *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
        
      }
    }
    else if (uVar2 < 0x2fb5) {
      if (uVar2 == 0x2fb4) {
        uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
        FUN_00405b2c(param_4 + 4,uVar3);
      }
      else if (uVar2 == 0x2f59) {
        *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
        
      }
      else if (uVar2 == 0x2f5a) {
        uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
        FUN_00405b2c(param_4 + 4,uVar3);
      }
      else if (uVar2 == 0x2fb3) {
        *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
        
      }
    }
    else if (uVar2 == 0x2fbd) {
      *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
      
    }
    else if (uVar2 == 0x2fbe) {
      uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
      FUN_00405b2c(param_4 + 4,uVar3);
    }
    else if (uVar2 == 0x5277) {
      *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
      
    }
  }
  else if (uVar2 < 0x5661) {
    if (uVar2 == 0x5660) {
      uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
      FUN_00405b2c(param_4 + 4,uVar3);
    }
    else if (uVar2 < 0x52dd) {
      if (uVar2 == 0x52dc) {
        uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
        FUN_00405b2c(param_4 + 4,uVar3);
      }
      else if (uVar2 == 0x5281) {
        *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
        
      }
      else if (uVar2 == 0x5282) {
        uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
        FUN_00405b2c(param_4 + 4,uVar3);
      }
      else if (uVar2 == 0x52db) {
        *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
        
      }
    }
    else if (uVar2 == 0x52e5) {
      *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
      
    }
    else if (uVar2 == 0x52e6) {
      uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
      FUN_00405b2c(param_4 + 4,uVar3);
    }
    else if (uVar2 == 0x565f) {
      *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
      
    }
  }
  else if (uVar2 < 0x56c5) {
    if (uVar2 == 0x56c4) {
      uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
      FUN_00405b2c(param_4 + 4,uVar3);
    }
    else if (uVar2 == 0x5669) {
      *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
      
    }
    else if (uVar2 == 0x566a) {
      uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
      FUN_00405b2c(param_4 + 4,uVar3);
    }
    else if (uVar2 == 0x56c3) {
      *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
      
    }
  }
  else if (uVar2 == 0x56cd) {
    *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
    
  }
  else if (uVar2 == 0x56ce) {
    uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
    FUN_00405b2c(param_4 + 4,uVar3);
  }
  return;
}


/* ==== FUN @ 0x0000515eec — decompile/out/decompiled/00515eec_FUN_00515eec.c ==== */

void FUN_00515eec(int param_1,int32_t param_2,int param_3,int *param_4,int param_5)

{
  int iVar1;
  uint32_t uVar2;
  int32_t uVar3;
  int iVar4;
  long double in_ST0;
  uint8_t *puStack0000000c;
  
  for (; -1 < param_5; param_5 = param_5 + -1) {
  }
  puStack0000000c = (void *)0 /* frame slot per decompile */;
  for (iVar4 = param_3 * 2 + 1; -1 < iVar4; iVar4 = iVar4 + -1) {
  }
  iVar4 = (int32_t)((uint8_t *)0 + (uintptr_t)DAT_006c8d90 - (uintptr_t)(uint8_t *)0 + param_1 * 0x60);
  if (*(int *)(iVar4 + 0x5c) == 0) {
    uVar2 = 1;
  }
  else {
    uVar2 = 2;
  }
  iVar1 = *(int *)(iVar4 + 0x14);
  if (0 < iVar1) {
    if (*(int *)(iVar4 + 0x18) == 0) {
      uVar2 = uVar2 + 10;
    }
    else {
      uVar2 = uVar2 + 0x14;
    }
  }
  if (1 < iVar1) {
    if (*(int *)(iVar4 + 0x1c) == 0) {
      uVar2 = uVar2 + 100;
    }
    else {
      uVar2 = uVar2 + 200;
    }
  }
  if (2 < iVar1) {
    if (*(int *)(iVar4 + 0x20) == 0) {
      uVar2 = uVar2 + 1000;
    }
    else {
      uVar2 = uVar2 + 2000;
    }
  }
  if (3 < iVar1) {
    if (*(int *)(iVar4 + 0x24) == 0) {
      uVar2 = uVar2 + 10000;
    }
    else {
      uVar2 = uVar2 + 20000;
    }
  }
  *param_4 = *(int *)(iVar4 + 0x5c);
  if (uVar2 < 0x2b69) {
    if (uVar2 == 0x2b68) {
      puStack0000000c = (void *)0 /* frame slot per decompile */;
      uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
      FUN_00405b2c(param_4 + 4,uVar3);
    }
    else if (uVar2 < 0x459) {
      if (uVar2 == 0x458) {
        puStack0000000c = (void *)0 /* frame slot per decompile */;
        uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
        FUN_00405b2c(param_4 + 4,uVar3);
      }
      else if (uVar2 < 0x71) {
        if (uVar2 == 0x70) {
          puStack0000000c = (void *)0 /* frame slot per decompile */;
          uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
          FUN_00405b2c(param_4 + 4,uVar3);
        }
        else if (uVar2 < 0xd) {
          if (uVar2 == 0xc) {
            puStack0000000c = (void *)0 /* frame slot per decompile */;
            uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
            FUN_00405b2c(param_4 + 4,uVar3);
          }
          else if (uVar2 == 1) {
            puStack0000000c = (void *)0 /* frame slot per decompile */;
            *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
            
          }
          else if (uVar2 == 2) {
            puStack0000000c = (void *)0 /* frame slot per decompile */;
            uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
            FUN_00405b2c(param_4 + 4,uVar3);
          }
          else if (uVar2 == 0xb) {
            puStack0000000c = (void *)0 /* frame slot per decompile */;
            *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
            
          }
        }
        else if (uVar2 == 0x15) {
          puStack0000000c = (void *)0 /* frame slot per decompile */;
          *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
          
        }
        else if (uVar2 == 0x16) {
          puStack0000000c = (void *)0 /* frame slot per decompile */;
          uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
          FUN_00405b2c(param_4 + 4,uVar3);
        }
        else if (uVar2 == 0x6f) {
          puStack0000000c = (void *)0 /* frame slot per decompile */;
          *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
          
        }
      }
      else if (uVar2 < 0xd5) {
        if (uVar2 == 0xd4) {
          puStack0000000c = (void *)0 /* frame slot per decompile */;
          uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
          FUN_00405b2c(param_4 + 4,uVar3);
        }
        else if (uVar2 == 0x79) {
          puStack0000000c = (void *)0 /* frame slot per decompile */;
          *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
          
        }
        else if (uVar2 == 0x7a) {
          puStack0000000c = (void *)0 /* frame slot per decompile */;
          uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
          FUN_00405b2c(param_4 + 4,uVar3);
        }
        else if (uVar2 == 0xd3) {
          puStack0000000c = (void *)0 /* frame slot per decompile */;
          *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
          
        }
      }
      else if (uVar2 == 0xdd) {
        puStack0000000c = (void *)0 /* frame slot per decompile */;
        *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
        
      }
      else if (uVar2 == 0xde) {
        puStack0000000c = (void *)0 /* frame slot per decompile */;
        uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
        FUN_00405b2c(param_4 + 4,uVar3);
      }
      else if (uVar2 == 0x457) {
        puStack0000000c = (void *)0 /* frame slot per decompile */;
        *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
        
      }
    }
    else if (uVar2 < 0x841) {
      if (uVar2 == 0x840) {
        puStack0000000c = (void *)0 /* frame slot per decompile */;
        uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
        FUN_00405b2c(param_4 + 4,uVar3);
      }
      else if (uVar2 < 0x4bd) {
        if (uVar2 == 0x4bc) {
          puStack0000000c = (void *)0 /* frame slot per decompile */;
          uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
          FUN_00405b2c(param_4 + 4,uVar3);
        }
        else if (uVar2 == 0x461) {
          puStack0000000c = (void *)0 /* frame slot per decompile */;
          *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
          
        }
        else if (uVar2 == 0x462) {
          puStack0000000c = (void *)0 /* frame slot per decompile */;
          uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
          FUN_00405b2c(param_4 + 4,uVar3);
        }
        else if (uVar2 == 0x4bb) {
          puStack0000000c = (void *)0 /* frame slot per decompile */;
          *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
          
        }
      }
      else if (uVar2 == 0x4c5) {
        puStack0000000c = (void *)0 /* frame slot per decompile */;
        *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
        
      }
      else if (uVar2 == 0x4c6) {
        puStack0000000c = (void *)0 /* frame slot per decompile */;
        uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
        FUN_00405b2c(param_4 + 4,uVar3);
      }
      else if (uVar2 == 0x83f) {
        puStack0000000c = (void *)0 /* frame slot per decompile */;
        *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
        
      }
    }
    else if (uVar2 < 0x8a5) {
      if (uVar2 == 0x8a4) {
        puStack0000000c = (void *)0 /* frame slot per decompile */;
        uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
        FUN_00405b2c(param_4 + 4,uVar3);
      }
      else if (uVar2 == 0x849) {
        puStack0000000c = (void *)0 /* frame slot per decompile */;
        *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
        
      }
      else if (uVar2 == 0x84a) {
        puStack0000000c = (void *)0 /* frame slot per decompile */;
        uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
        FUN_00405b2c(param_4 + 4,uVar3);
      }
      else if (uVar2 == 0x8a3) {
        puStack0000000c = (void *)0 /* frame slot per decompile */;
        *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
        
      }
    }
    else if (uVar2 == 0x8ad) {
      puStack0000000c = (void *)0 /* frame slot per decompile */;
      *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
      
    }
    else if (uVar2 == 0x8ae) {
      puStack0000000c = (void *)0 /* frame slot per decompile */;
      uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
      FUN_00405b2c(param_4 + 4,uVar3);
    }
    else if (uVar2 == 0x2b67) {
      puStack0000000c = (void *)0 /* frame slot per decompile */;
      *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
      
    }
  }
  else if (uVar2 < 0x5279) {
    if (uVar2 == 0x5278) {
      puStack0000000c = (void *)0 /* frame slot per decompile */;
      uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
      FUN_00405b2c(param_4 + 4,uVar3);
    }
    else if (uVar2 < 0x2f51) {
      if (uVar2 == 0x2f50) {
        puStack0000000c = (void *)0 /* frame slot per decompile */;
        uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
        FUN_00405b2c(param_4 + 4,uVar3);
      }
      else if (uVar2 < 0x2bcd) {
        if (uVar2 == 0x2bcc) {
          puStack0000000c = (void *)0 /* frame slot per decompile */;
          uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
          FUN_00405b2c(param_4 + 4,uVar3);
        }
        else if (uVar2 == 0x2b71) {
          puStack0000000c = (void *)0 /* frame slot per decompile */;
          *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
          
        }
        else if (uVar2 == 0x2b72) {
          puStack0000000c = (void *)0 /* frame slot per decompile */;
          uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
          FUN_00405b2c(param_4 + 4,uVar3);
        }
        else if (uVar2 == 0x2bcb) {
          puStack0000000c = (void *)0 /* frame slot per decompile */;
          *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
          
        }
      }
      else if (uVar2 == 0x2bd5) {
        puStack0000000c = (void *)0 /* frame slot per decompile */;
        *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
        
      }
      else if (uVar2 == 0x2bd6) {
        puStack0000000c = (void *)0 /* frame slot per decompile */;
        uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
        FUN_00405b2c(param_4 + 4,uVar3);
      }
      else if (uVar2 == 0x2f4f) {
        puStack0000000c = (void *)0 /* frame slot per decompile */;
        *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
        
      }
    }
    else if (uVar2 < 0x2fb5) {
      if (uVar2 == 0x2fb4) {
        puStack0000000c = (void *)0 /* frame slot per decompile */;
        uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
        FUN_00405b2c(param_4 + 4,uVar3);
      }
      else if (uVar2 == 0x2f59) {
        puStack0000000c = (void *)0 /* frame slot per decompile */;
        *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
        
      }
      else if (uVar2 == 0x2f5a) {
        puStack0000000c = (void *)0 /* frame slot per decompile */;
        uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
        FUN_00405b2c(param_4 + 4,uVar3);
      }
      else if (uVar2 == 0x2fb3) {
        puStack0000000c = (void *)0 /* frame slot per decompile */;
        *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
        
      }
    }
    else if (uVar2 == 0x2fbd) {
      puStack0000000c = (void *)0 /* frame slot per decompile */;
      *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
      
    }
    else if (uVar2 == 0x2fbe) {
      puStack0000000c = (void *)0 /* frame slot per decompile */;
      uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
      FUN_00405b2c(param_4 + 4,uVar3);
    }
    else if (uVar2 == 0x5277) {
      puStack0000000c = (void *)0 /* frame slot per decompile */;
      *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
      
    }
  }
  else if (uVar2 < 0x5661) {
    if (uVar2 == 0x5660) {
      puStack0000000c = (void *)0 /* frame slot per decompile */;
      uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
      FUN_00405b2c(param_4 + 4,uVar3);
    }
    else if (uVar2 < 0x52dd) {
      if (uVar2 == 0x52dc) {
        puStack0000000c = (void *)0 /* frame slot per decompile */;
        uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
        FUN_00405b2c(param_4 + 4,uVar3);
      }
      else if (uVar2 == 0x5281) {
        puStack0000000c = (void *)0 /* frame slot per decompile */;
        *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
        
      }
      else if (uVar2 == 0x5282) {
        puStack0000000c = (void *)0 /* frame slot per decompile */;
        uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
        FUN_00405b2c(param_4 + 4,uVar3);
      }
      else if (uVar2 == 0x52db) {
        puStack0000000c = (void *)0 /* frame slot per decompile */;
        *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
        
      }
    }
    else if (uVar2 == 0x52e5) {
      puStack0000000c = (void *)0 /* frame slot per decompile */;
      *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
      
    }
    else if (uVar2 == 0x52e6) {
      puStack0000000c = (void *)0 /* frame slot per decompile */;
      uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
      FUN_00405b2c(param_4 + 4,uVar3);
    }
    else if (uVar2 == 0x565f) {
      puStack0000000c = (void *)0 /* frame slot per decompile */;
      *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
      
    }
  }
  else if (uVar2 < 0x56c5) {
    if (uVar2 == 0x56c4) {
      puStack0000000c = (void *)0 /* frame slot per decompile */;
      uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
      FUN_00405b2c(param_4 + 4,uVar3);
    }
    else if (uVar2 == 0x5669) {
      puStack0000000c = (void *)0 /* frame slot per decompile */;
      *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
      
    }
    else if (uVar2 == 0x566a) {
      puStack0000000c = (void *)0 /* frame slot per decompile */;
      uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
      FUN_00405b2c(param_4 + 4,uVar3);
    }
    else if (uVar2 == 0x56c3) {
      puStack0000000c = (void *)0 /* frame slot per decompile */;
      *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
      
    }
  }
  else if (uVar2 == 0x56cd) {
    *(double *)(param_4 + 2) = (*(st_fn *)(iVar4 + 0xc))();
    
  }
  else if (uVar2 == 0x56ce) {
    puStack0000000c = (void *)0 /* frame slot per decompile */;
    uVar3 = (*(eax_fn *)(iVar4 + 0xc))();
    FUN_00405b2c(param_4 + 4,uVar3);
  }
  return;
}


/* ==== FUN @ 0x0000444188 — decompile/out/decompiled/00444188_FUN_00444188.c ==== */

void FUN_00444188(int param_1,uint8_t param_2,uint16_t param_3,uint8_t param_4)

{
  void *pcVar1;
  char cVar2;
  uint8_t bVar3;
  int32_t uVar4;
  uint32_t uVar5;
  LPCSTR pCVar6;
  HDC pHVar7;
  int iVar8;
  HICON pHVar9;
  uint32_t uVar10;
  int *piVar11;
  LONG LVar12;
  uint8_t **ppuVar13;
  int32_t fs_parent = 0; void **in_FS_OFFSET = (void **)&fs_parent;
  int bVar14;
  int iVar15;
  tagRECT *ptVar16;
  int iVar17;
  void *pcStack_8c;
  void *pcStack_88;
  uint8_t *puStack_84;
  int32_t local_74;
  int32_t local_70;
  int32_t local_6c;
  int32_t local_68;
  tagRECT local_64;
  int *local_54;
  uint8_t **local_50;
  int *local_4c;
  int *local_48;
  uint8_t local_41;
  int local_40;
  int local_3c;
  int local_38;
  int local_34;
  int local_30;
  int local_2c;
  int local_28;
  int local_24;
  int local_20;
  int local_1c;
  int local_18;
  int local_14;
  int *local_10;
  uint16_t local_b;
  uint8_t local_9;
  int local_8;
  
  puStack_84 = (void *)0 /* frame slot per decompile */;
  local_74 = 0;
  local_70 = 0;
  local_6c = 0;
  local_68 = 0;
  pcStack_88 = thunk_FUN_004051c4;
  pcStack_8c = (void *)(uintptr_t)*in_FS_OFFSET;
  *in_FS_OFFSET = (void *)(uintptr_t)&pcStack_8c;
  local_b = param_3;
  local_9 = param_2;
  local_8 = param_1;
  local_10 = (int *)FUN_00443c9c(PTR_vmt_TMessageForm_00443b14,1,*(int32_t *)PTR_DAT_0058f944);
  (*(eax_fn *)(*local_10 + 0x74))(local_10,*(uint8_t *)(*(int *)PTR_DAT_0058f944 + 0x34));
  FUN_00469eb4(local_10,3);
  uVar4 = FUN_0046a290(local_10);
  FUN_0042bbdc(uVar4,local_10[0x1a]);
  *(uint8_t *)((int)local_10 + 0x275) = 1;
  FUN_0046a7cc(local_10,0);
  local_10[0x83] = (int)local_10;
  local_10[0x82] = (int)orphan_00443d2c;
  uVar4 = FUN_0046a290(local_10);
  FUN_00443ac0(uVar4,&local_18);
  iVar15 = local_18;
  local_1c = MulDiv(8,local_18,4);
  iVar17 = local_14;
  local_20 = MulDiv(8,local_14,8);
  local_24 = MulDiv(10,iVar15,4);
  local_28 = MulDiv(10,iVar17,8);
  local_2c = MulDiv(0x32,iVar15,4);
  uVar10 = 0;
  piVar11 = &DAT_005934a0;
  local_50 = &PTR_PTR_0058a630;
  do {
    bVar14 = (uint8_t)uVar10 < 0xf;
    if ((uint8_t)uVar10 < 0x10) {
      bVar14 = (*(uint8_t *)((int)&local_b + ((int)(uVar10 & 0x7f) >> 3)) >> (uVar10 & 7) & 1) != 0;
    }
    if (bVar14) {
      if (*piVar11 == 0) {
        FUN_00419e08(0,0,0,&local_64,0);
        uVar5 = FUN_0045605c(local_10);
        uVar5 = uVar5 | 0x420;
        ptVar16 = &local_64;
        iVar15 = -1;
        FUN_00407b0c(*local_50,&local_68);
        pCVar6 = (LPCSTR)FUN_00405df8((void *)(intptr_t)local_68);
        FUN_0046a290(local_10);
        pHVar7 = (HDC)FUN_0042bce8();
        DrawTextA(pHVar7,pCVar6,iVar15,ptVar16,uVar5);
        *piVar11 = (local_64.right - local_64.left) + 8;
      }
      if (local_2c < *piVar11) {
        local_2c = *piVar11;
      }
    }
    uVar10 = uVar10 + 1;
    local_50 = local_50 + 1;
    piVar11 = piVar11 + 1;
  } while ((char)uVar10 != '\v');
  local_30 = MulDiv(0xe,local_14,8);
  local_34 = MulDiv(4,local_18,4);
  iVar17 = 0;
  uVar10 = FUN_0046e5b4(*(int32_t *)PTR_DAT_0058fc50);
  iVar15 = (int)uVar10 >> 1;
  if (iVar15 < 0) {
    iVar15 = iVar15 + (uint32_t)((uVar10 & 1) != 0);
  }
  SetRect(&local_64,0,0,iVar15,iVar17);
  iVar15 = 0;
  if (local_8 != 0) {
    iVar15 = *(int *)(local_8 + -4);
  }
  uVar10 = FUN_0045605c(local_10);
  uVar10 = uVar10 | 0x450;
  ptVar16 = &local_64;
  iVar15 = iVar15 + 1;
  pCVar6 = (LPCSTR)FUN_00405df8((void *)(intptr_t)local_8);
  FUN_0046a290(local_10);
  pHVar7 = (HDC)FUN_0042bce8();
  DrawTextA(pHVar7,pCVar6,iVar15,ptVar16,uVar10);
  pCVar6 = *(LPCSTR *)(&DAT_0058a5f0 + (uint32_t)local_9 * 4);
  local_38 = local_64.bottom;
  LVar12 = local_64.right;
  if ((pCVar6 != (LPCSTR)0x0) && (LVar12 = local_64.right + local_24 + 0x20, local_64.bottom < 0x20)
     ) {
    local_38 = 0x20;
  }
  iVar15 = 0;
  uVar10 = 0;
  do {
    bVar14 = (uint8_t)uVar10 < 0xf;
    if ((uint8_t)uVar10 < 0x10) {
      bVar14 = (*(uint8_t *)((int)&local_b + ((int)(uVar10 & 0x7f) >> 3)) >> (uVar10 & 7) & 1) != 0;
    }
    if (bVar14) {
      iVar15 = iVar15 + 1;
    }
    uVar10 = uVar10 + 1;
  } while ((char)uVar10 != '\v');
  iVar17 = 0;
  if (iVar15 != 0) {
    iVar17 = local_2c * iVar15 + (iVar15 + -1) * local_34;
  }
  iVar15 = iVar17;
  if (iVar17 < LVar12) {
    iVar15 = LVar12;
  }
  FUN_00469094(local_10,local_1c * 2 + iVar15);
  FUN_004690c8(local_10,local_38 + local_30 + local_28 + local_20 * 2);
  uVar10 = FUN_0046e5b4(*(int32_t *)PTR_DAT_0058fc50);
  iVar15 = (int)uVar10 >> 1;
  if (iVar15 < 0) {
    iVar15 = iVar15 + (uint32_t)((uVar10 & 1) != 0);
  }
  iVar8 = local_10[0x12] >> 1;
  if (iVar8 < 0) {
    iVar8 = iVar8 + (uint32_t)((local_10[0x12] & 1U) != 0);
  }
  FUN_0046dddc(local_10,iVar15 - iVar8);
  uVar10 = FUN_0046e5a8(*(int32_t *)PTR_DAT_0058fc50);
  iVar15 = (int)uVar10 >> 1;
  if (iVar15 < 0) {
    iVar15 = iVar15 + (uint32_t)((uVar10 & 1) != 0);
  }
  iVar8 = local_10[0x13] >> 1;
  if (iVar8 < 0) {
    iVar8 = iVar8 + (uint32_t)((local_10[0x13] & 1U) != 0);
  }
  FUN_0046de18(local_10,iVar15 - iVar8);
  if (local_9 == 4) {
    FUN_004709cc(*(int32_t *)PTR_DAT_0058f944,&local_70);
    FUN_00453700(local_10,local_70);
  }
  else {
    FUN_00407b0c((&PTR_PTR_0058a5dc)[local_9],&local_6c);
    FUN_00453700(local_10,local_6c);
  }
  if (pCVar6 != (LPCSTR)0x0) {
    local_4c = (int *)TImage__vmt11(PTR_vmt_TImage_0043f270,1,local_10);
    (*(eax_fn *)(*local_4c + 0x18))(local_4c,"Image");
    (*(eax_fn *)(*local_4c + 0x6c))(local_4c,local_10);
    pHVar9 = LoadIconA((HINSTANCE)0x0,pCVar6);
    uVar4 = FUN_0042dd70(local_4c[0x66]);
    FUN_00432600(uVar4,pHVar9);
    (*(eax_fn *)(*local_4c + 0x88))(local_4c,local_1c,local_20,0x20,0x20);
  }
  piVar11 = (int *)TLabel__vmt11(PTR_vmt_TLabel_00433a14,1,local_10);
  local_10[0xd8] = (int)piVar11;
  (*(eax_fn *)(*piVar11 + 0x18))(piVar11,"Message");
  (*(eax_fn *)(*piVar11 + 0x6c))(piVar11,local_10);
  FUN_00437394(piVar11,1);
  FUN_00453700(piVar11,local_8);
  FUN_00453000(piVar11,&local_64);
  (*(eax_fn *)(*piVar11 + 0x74))(piVar11,*(uint8_t *)((int)local_10 + 0x5f));
  local_40 = (LVar12 - local_64.right) + local_1c;
  cVar2 = FUN_00404c2c(piVar11);
  if (cVar2 != '\0') {
    iVar15 = FUN_0045303c(local_10);
    local_40 = (iVar15 - local_40) - piVar11[0x12];
  }
  (*(eax_fn *)(*piVar11 + 0x88))(piVar11,local_40,local_20,local_64.bottom,local_64.right);
  if ((local_b & 8) == 0) {
    if ((local_b & 2) == 0) {
      local_41 = 2;
    }
    else {
      local_41 = 1;
    }
  }
  else {
    local_41 = 3;
  }
  iVar15 = FUN_0045303c(local_10);
  local_3c = iVar15 - iVar17 >> 1;
  if (local_3c < 0) {
    local_3c = local_3c + (uint32_t)((iVar15 - iVar17 & 1U) != 0);
  }
  uVar10 = 0;
  local_50 = &PTR_DAT_0058a604;
  ppuVar13 = &PTR_PTR_0058a630;
  local_54 = &DAT_0058a65c;
  iVar15 = local_64.bottom;
  do {
    bVar3 = (uint8_t)uVar10;
    bVar14 = bVar3 < 0xf;
    if (bVar3 < 0x10) {
      bVar14 = (*(uint8_t *)((int)&local_b + ((int)(uVar10 & 0x7f) >> 3)) >> (uVar10 & 7) & 1) != 0;
    }
    if (bVar14) {
      local_48 = (int *)TButton__vmt11(PTR_vmt_TButton_00436018,1,local_10);
      (*(eax_fn *)(*local_48 + 0x18))(local_48,*local_50);
      (*(eax_fn *)(*local_48 + 0x6c))(local_48,local_10);
      FUN_00407b0c(*ppuVar13,&local_74);
      FUN_00453700(local_48,local_74);
      local_48[0x97] = *local_54;
      if (bVar3 == param_4) {
        FUN_0043a978(local_48,1);
        FUN_0046b5e8(local_10,local_48);
      }
      if (bVar3 == local_41) {
        *(uint8_t *)((int)local_48 + 0x259) = 1;
      }
      (*(eax_fn *)(*local_48 + 0x88))(local_48,local_3c,local_38 + local_20 + local_28,local_30,local_2c);
      local_3c = local_3c + local_2c + local_34;
      if (bVar3 == 10) {
        local_48[0x45] = (int)local_10;
        local_48[0x44] = (int)orphan_00443d14;
      }
    }
    pcVar1 = pcStack_8c;
    uVar10 = uVar10 + 1;
    local_54 = local_54 + 1;
    ppuVar13 = ppuVar13 + 1;
    local_50 = local_50 + 1;
  } while ((char)uVar10 != '\v');
  *in_FS_OFFSET = (void *)(uintptr_t)iVar15;
  pcStack_8c = orphan_004446fb;
  FUN_00405958(&local_74,4,pcVar1);
  return;
}


/* ==== FUN @ 0x000042fc20 — decompile/out/decompiled/0042fc20_FUN_0042fc20.c ==== */

int32_t
FUN_0042fc20(HBITMAP param_1,int32_t param_2,int param_3,int32_t param_4,int param_5)

{
  int iVar1;
  int32_t uVar2;
  int iVar3;
  UINT UVar4;
  uint32_t uVar5;
  DWORD *pDVar6;
  LPBITMAPINFO ptVar7;
  int32_t fs_parent = 0; void **in_FS_OFFSET = (void **)&fs_parent;
  uint8_t bVar8;
  uint8_t *puVar9;
  uint8_t *puVar10;
  uint8_t local_8c [4];
  int local_88;
  int local_84;
  int local_78;
  int local_74;
  LPVOID local_2c;
  LPBITMAPINFO local_28;
  HDC local_20;
  HDC local_1c;
  HGDIOBJ local_18;
  int32_t local_14;
  int local_10;
  void *local_c;
  HBITMAP local_8;
  
  bVar8 = 0;
  puVar9 = (void *)0 /* frame slot per decompile */;
  local_14 = 0;
  if (((*(int *)(param_5 + 0x18) != 0) &&
      ((*(int *)(param_5 + 0x1c) == 0 || (*(int *)(param_5 + 0x20) == 0)))) ||
     ((*(int *)(param_5 + 0x18) == 0 &&
      ((*(int *)(param_5 + 4) == 0 || (*(int *)(param_5 + 8) == 0)))))) {
    return 0;
  }
  local_10 = param_3;
  local_c = (void *)(uintptr_t)param_2;
  local_8 = param_1;
  FUN_0042f7dc(param_1);
  local_74 = 0;
  if (local_8 != (HBITMAP)0x0) {
    iVar1 = GetObjectA(local_8,0x54,local_8c);
    if (iVar1 < 0x18) {
      FUN_0042bfcc();
    }
  }
  GetDC((HWND)0x0);
  local_1c = FUN_0042c0ec();
  CreateCompatibleDC(local_1c);
  local_20 = FUN_0042c0ec();
  *in_FS_OFFSET = (void *)0 /* frame slot per decompile */;
  if (*(uint32_t *)(param_5 + 0x18) < 0x28) {
    if ((*(uint16_t *)(param_5 + 0x10) | *(uint16_t *)(param_5 + 0x12)) == 1) {
      CreateBitmap(*(int *)(param_5 + 4),*(int *)(param_5 + 8),1,1,(void *)0x0);
      local_14 = (int32_t)(uintptr_t)FUN_0042c0ec();
      uVar2 = FUN_0042ff7f();
      return uVar2;
    }
    CreateCompatibleBitmap(local_1c,*(int *)(param_5 + 4),*(int *)(param_5 + 8));
    local_14 = (int32_t)(uintptr_t)FUN_0042c0ec();
    uVar2 = FUN_0042ff7f();
    return uVar2;
  }
  local_28 = (LPBITMAPINFO)FUN_00402d98(0x42c);
  uVar2 = (uint32_t)(uintptr_t)*in_FS_OFFSET;
  *in_FS_OFFSET = (void *)0 /* frame slot per decompile */;
  *(int32_t *)(param_5 + 0x18) = 0x28;
  *(uint16_t *)(param_5 + 0x24) = 1;
  puVar10 = (void *)0 /* frame slot per decompile */;
  if (*(short *)(param_5 + 0x26) == 0) {
    iVar1 = GetDeviceCaps(local_1c,0xc);
    iVar3 = GetDeviceCaps(local_1c,0xe);
    *(short *)(param_5 + 0x26) = (short)iVar1 * (short)iVar3;
    puVar10 = puVar9;
  }
  pDVar6 = (DWORD *)(param_5 + 0x18);
  ptVar7 = local_28;
  for (iVar1 = 10; iVar1 != 0; iVar1 = iVar1 + -1) {
    (ptVar7->bmiHeader).biSize = *pDVar6;
    pDVar6 = pDVar6 + (uint32_t)bVar8 * -2 + 1;
    ptVar7 = (LPBITMAPINFO)((int)ptVar7 + (uint32_t)bVar8 * -8 + 4);
  }
  *(int32_t *)(param_5 + 4) = *(int32_t *)(param_5 + 0x1c);
  *(int32_t *)(param_5 + 8) = *(int32_t *)(param_5 + 0x20);
  if (*(uint16_t *)(param_5 + 0x26) < 9) {
    if ((*(short *)(param_5 + 0x26) == 1) && ((local_8 == (HBITMAP)0x0 || (local_78 == 0)))) {
      local_28->bmiColors[0].rgbBlue = '\0';
      local_28->bmiColors[0].rgbGreen = '\0';
      local_28->bmiColors[0].rgbRed = '\0';
      local_28->bmiColors[0].rgbReserved = '\0';
      local_28[1].bmiHeader.biSize = 0xffffff;
    }
    else if (local_10 == 0) {
      if (local_8 != (HBITMAP)0x0) {
        local_18 = SelectObject(local_20,local_8);
        if ((local_74 == 0) || (local_78 == 0)) {
          uVar5 = (int)*(uint32_t *)(param_5 + 0x20) >> 0x1f;
          GetDIBits(local_20,local_8,0,(*(uint32_t *)(param_5 + 0x20) ^ uVar5) - uVar5,(LPVOID)0x0,
                    local_28,0);
        }
        else {
          UVar4 = GetDIBColorTable(local_20,0,0x100,local_28->bmiColors);
          *(UINT *)(param_5 + 0x38) = UVar4;
        }
        SelectObject(local_20,local_18);
      }
    }
    else {
      FUN_0042c888(local_10,local_28->bmiColors,0xff);
    }
  }
  else if (((*(short *)(param_5 + 0x26) == 0x10) || (*(short *)(param_5 + 0x26) == 0x20)) &&
          ((*(uint8_t *)(param_5 + 0x28) & 3) != 0)) {
    FUN_0042fbd4(param_5,param_5);
    FUN_004030a8(param_5 + 0x40,local_28->bmiColors,0xc);
  }
  CreateDIBSection(local_1c,local_28,0,&local_2c,(HANDLE)0x0,0);
  local_14 = (int32_t)(uintptr_t)FUN_0042c0ec();
  if (local_2c == (LPVOID)0x0) {
    FUN_0042c044();
  }
  if ((((local_8 != (HBITMAP)0x0) && (*(int *)(param_5 + 0x1c) == local_88)) &&
      (*(int *)(param_5 + 0x20) == local_84)) && (8 < *(uint16_t *)(param_5 + 0x26))) {
    uVar5 = (int)*(uint32_t *)(param_5 + 0x20) >> 0x1f;
    GetDIBits(local_20,local_8,0,(*(uint32_t *)(param_5 + 0x20) ^ uVar5) - uVar5,local_2c,local_28,0);
    FUN_00405350();
    FUN_00405350();
    uVar2 = FUN_00430275();
    return uVar2;
  }
  *in_FS_OFFSET = (void *)(uintptr_t)uVar2;
  uVar2 = FUN_00402db4(local_28,uVar2,puVar10);
  return uVar2;
}
