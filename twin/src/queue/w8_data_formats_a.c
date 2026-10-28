/* w8_data_formats_a.c — wave 8's data-format batch A (twin model):
 * the deflate bit-writer, the zlib/PNG chunk writers, the CRC-32,
 * the string/blob stream helpers and the room-grid helpers.
 *
 * Twenty functions transcribed from decompile/out/decompiled/, each
 * cited to its address. Substitutions (the w5/w6 conventions):
 *   undefined4 -> uint32_t/int32_t/void* (per use),
 *   undefined1 -> uint8_t/void*, undefined2 -> uint16_t,
 *   uint -> uint32_t, byte -> uint8_t, char stays char,
 *   code -> the `code` callable typedef, Ghidra's extraout/spill
 *   registers are modelled explicitly where the caller consumes them
 *   (the edx:eax Int64 vtable results, FUN_00404d54's ecx/dl outs),
 *   and the FS:[0] frame chain uses the w7_collision_a local-slot
 *   emulation. Ghidra's CONCATn_i helpers are local C99 functions.
 * Arity artefacts the decompile shows (FUN_004875a4's trailing stack
 * junk, FUN_0048a4f0's 24-slot call, FUN_00402db4's trailing
 * return-address slot) are called as the binary calls them, via
 * unprototyped externs or the in-batch arity, noted inline.
 * Control flow is otherwise the decompile's, exactly.
 */

#include <stdbool.h>
#include <stdint.h>
#include <stddef.h>

/* Ghidra's `code`: any callable. */
typedef void code;
/* vtable-call forms: Delphi virtual-method slots (the w3/w6 idiom). */
typedef int32_t (*eax_fn)();
/* TStream.Size/Seek return Int64 in edx:eax. */
typedef int64_t (*edx_eax_fn)();

/* --- in-batch prototypes (defined below) ---------------------------- */

void FUN_004a459c(int32_t param_1, char param_2, char param_3,
                  double in_stack_00000010, double in_stack_00000018,
                  double in_stack_00000020, double in_stack_00000028);
void FUN_004804f4(int32_t param_1);
uint8_t FUN_0048a9f4(int32_t param_1, double in_stack_0000000c);
uint32_t FUN_004a4d84(int32_t param_1, int32_t param_2, uint32_t *param_3,
                      uint32_t param_4, uint32_t param_5, uint32_t param_6,
                      uint32_t param_7, uint32_t param_8, uint32_t param_9,
                      uint32_t param_10, uint32_t param_11, uint32_t *param_12,
                      int32_t param_13, int32_t param_14, uint32_t param_15,
                      uint32_t param_16, uint32_t param_17, uint32_t param_18,
                      uint32_t param_19, uint32_t param_20, uint32_t param_21,
                      uint32_t param_22);
void FUN_0041dfdc(uint32_t param_1, uint32_t *param_2, uint32_t param_3,
                  uint32_t param_4, int32_t param_5);
void FUN_00480438(int32_t param_1, uint32_t param_2, uint32_t param_3,
                  uint16_t param_4);
void FUN_004810b4(int32_t param_1, void *param_2, int32_t param_3,
                  int32_t param_4);
void FUN_0048140c(uint32_t param_1, int32_t param_2);
void FUN_00488020(int32_t param_1);
uint32_t FUN_004875a4(uint32_t param_1, uint8_t param_2);
void FUN_00487ee0(int32_t param_1, void *param_2);
void FUN_00487d10(void *param_1, uint32_t param_2, uint32_t param_3);
uint32_t FUN_00487ac0();
void FUN_00487ca4(void *param_1, uint32_t param_2);
void FUN_00487c08(uint32_t *param_1, uint32_t *param_2);
uint32_t FUN_00487bc8(uint32_t *param_1);
void FUN_00487b8c(uint32_t param_1, uint32_t param_2, uint32_t param_3,
                  uint32_t param_4, uint32_t param_5);
void FUN_00487c4c(uint32_t *param_1, uint32_t *param_2);
int32_t FUN_0048814c(int32_t param_1, char param_2, uint32_t param_3);
void FUN_004888a0(uint32_t param_1, void *param_2);

/* --- out-of-batch callees (cited addresses/signatures) --------------- */

/* FUN_004a3364 (out-of-batch): the layer-slot validity probe
 * (-1 < id < DAT_0058d3d0 and the +0x14 byte set). */
extern char FUN_004a3364(int32_t param_1);                        /* 0x004a3364 */
/* FUN_00403498 @ 0x00403498 (44 B): the x87 edx:eax helper (fild qword[esp],
 * pop eax/edx). The decompile shows it with varying arity; the binary
 * calls it unprototyped. */
extern uint32_t FUN_00403498();
/* FUN_004238e8 @ 0x004238e8: the x87 double -> int round (also shows a
 * varying arity in the decompile). */
extern int32_t FUN_004238e8();
/* FUN_00403454 @ 0x00403454 (13 B): fsin of the pushed tbyte (rendered as a
 * no-arg call). */
extern void FUN_00403454(void);                                   /* 0x00403454 */
/* FUN_00403444 @ 0x00403444 (13 B): fcos of the pushed tbyte. */
extern void FUN_00403444(void);                                   /* 0x00403444 */
/* FUN_00480fd8 @ 0x00480fd8: the deflate window/output flush. */
extern void FUN_00480fd8(int32_t param_1);                        /* 0x00480fd8 */
/* FUN_0048104c @ 0x0048104c: the deflate block-header pre-step. */
extern void FUN_0048104c(int32_t param_1);                        /* 0x0048104c */
/* FUN_0048a4f0 @ 0x0048a4f0 (1260 B): the two-grid collision walker; the
 * decompile gives it an 18-slot prototype but the caller (FUN_004a4d84)
 * pushes 24 slots, so the binary calls it unprototyped. */
extern uint8_t FUN_0048a4f0();                                    /* 0x0048a4f0 */
/* FUN_00402d98 @ 0x00402d98 (27 B): the memory allocator (GetMem;
 * edx:eax in, eax out). */
extern void *FUN_00402d98();                                      /* 0x00402d98 */
/* FUN_00402db4 @ 0x00402db4 (23 B): the memory free (FreeMem; the trailing
 * slot in FUN_0041dfdc's call is the captured return address). */
extern void FUN_00402db4();                                       /* 0x00402db4 */
/* FUN_0041dd40 @ 0x0041dd40: the stream position save (TStream vtable slot). */
extern void FUN_0041dd40();                                       /* 0x0041dd40 */
/* FUN_0041dd60 @ 0x0041dd60: the stream seek (TStream.Seek wrapper). */
extern void FUN_0041dd60();                                       /* 0x0041dd60 */
/* FUN_0041df6c @ 0x0041df6c: TStream.ReadBuffer (stream, buf, n). */
extern void FUN_0041df6c(uint32_t *param_1, uint32_t param_2,
                         uint32_t param_3);                       /* 0x0041df6c */
/* FUN_0041dfa4 @ 0x0041dfa4: TStream.WriteBuffer (stream, buf, n). */
extern void FUN_0041dfa4(uint32_t param_1, void *param_2,
                         uint32_t param_3);                       /* 0x0041dfa4 */
/* FUN_00404a00 @ 0x00404a00: construct the object at vmt (flag = 1: owner). */
extern void *FUN_00404a00(void *vmt, int32_t flag);               /* 0x00404a00 */
/* FUN_00404a30 @ 0x00404a30 (the object free: vtable -4 / Free). */
extern void FUN_00404a30(void *param_1);                          /* 0x00404a30 */
/* FUN_0041e45c @ 0x0041e45c: save the stream's payload to the named file. */
extern void FUN_0041e45c(void *stream, void *filename);           /* 0x0041e45c */
/* FUN_00487cf0 @ 0x00487cf0: write the PNG signature (8 bytes). */
extern void FUN_00487cf0(void *param_1);                          /* 0x00487cf0 */
/* FUN_00487c90 @ 0x00487c90 (24 B): write one byte (byte in dl) through
 * FUN_0041dfa4; the decompile renders param_1 as the stream value while the
 * FUN_00487d10/FUN_00487ee0 callers pass the stream variable's address, so
 * it derefs one level (mov eax,[eax] @ 0x00487c96). */
extern void FUN_00487c90(void *param_1, uint32_t param_2);        /* 0x00487c90 */
/* FUN_00487d90 @ 0x00487d90: write the scanline data (the IDAT body). */
extern void FUN_00487d90(void *param_1, int32_t param_2);         /* 0x00487d90 */
/* FUN_00487eb8 @ 0x00487eb8: finish the deflate stream (zlib trailer). */
extern void FUN_00487eb8(void *param_1);                          /* 0x00487eb8 */
/* FUN_00487f73 @ 0x00487f73: the CStream free/finally helper. */
extern void FUN_00487f73();                                       /* 0x00487f73 */
/* FUN_00404f10 @ 0x00404f10: the stream destroy thunk's target. */
extern void thunk_FUN_00404f10(void);                             /* 0x00404f10 */
/* FUN_00405de8 @ 0x00405de8: the string refcount touch (AddRef). */
extern void FUN_00405de8(void *param_1);                          /* 0x00405de8 */
/* FUN_00405934 @ 0x00405934: the frame's string-slot cleanup
 * (slot, saved FS, captured return address). */
extern void FUN_00405934(void *frame, uint32_t fs_save, void *ret_addr);
/* thunk_FUN_004051c4 @ 0x004051c4: the frame's cleanup thunk. */
extern void thunk_FUN_004051c4(void);
/* FUN_0047b0cc @ 0x0047b0cc: copy the stream's remaining bytes
 * (src, dst, mode). */
extern void FUN_0047b0cc(void *src, void *dst, uint8_t mode);     /* 0x0047b0cc */
/* FUN_00487600 @ 0x00487600: the CRC-32 register seed/reset. */
extern void FUN_00487600(uint32_t param_1);                       /* 0x00487600 */
/* FUN_0048851c @ 0x0048851c: the grid/canvas field init (obj, style). */
extern void FUN_0048851c(int32_t param_1, uint32_t param_2);      /* 0x0048851c */
/* FUN_00404dac @ 0x00404dac: the temporary-object release. */
extern void FUN_00404dac(int32_t param_1);                        /* 0x00404dac */
/* FUN_00404d54 @ 0x00404d54 (41 B): the temporary-instance constructor —
 * returns eax = the new object, ecx = a second out-value and dl = the
 * owner flag. FUN_0048814c consumes ecx/dl, so they are modelled as
 * explicit out-params (the binary's register returns). */
extern int32_t FUN_00404d54(int32_t *extraout_ECX, uint8_t *extraout_DL);
/* FUN_004238e8's twin returns (see above); the orphans are the decompile's
 * exception-filter neighbours, cited at their addresses. */
extern void orphan_0041e0bf(void);                                /* 0x0041e0bf */
extern void orphan_004814a1(void);                                /* 0x004814a1 */
extern void orphan_004888e9(void);                                /* 0x004888e9 */

/* --- data (each cites its data.csv row / PE bytes) -------------------- */

/* 0x0058c738 (.data, 2 B): the deflate bit writer's pending code word. */
uint16_t DAT_0058c738 = 0x0000;
/* 0x0058c73a (.data, 2 B): its bit length. */
uint16_t DAT_0058c73a = 0x0007;
/* 0x0058cdf0 (.data, 1024 B): the CRC-32 table (the standard zlib table;
 * read from MonkeyStoryv400.pe.bin at RVA 0x18cdf0). */
const uint32_t DAT_0058cdf0[256] = {
    0x00000000U, 0x77073096U, 0xee0e612cU, 0x990951baU, 0x076dc419U, 0x706af48fU, 0xe963a535U, 0x9e6495a3U,
    0x0edb8832U, 0x79dcb8a4U, 0xe0d5e91eU, 0x97d2d988U, 0x09b64c2bU, 0x7eb17cbdU, 0xe7b82d07U, 0x90bf1d91U,
    0x1db71064U, 0x6ab020f2U, 0xf3b97148U, 0x84be41deU, 0x1adad47dU, 0x6ddde4ebU, 0xf4d4b551U, 0x83d385c7U,
    0x136c9856U, 0x646ba8c0U, 0xfd62f97aU, 0x8a65c9ecU, 0x14015c4fU, 0x63066cd9U, 0xfa0f3d63U, 0x8d080df5U,
    0x3b6e20c8U, 0x4c69105eU, 0xd56041e4U, 0xa2677172U, 0x3c03e4d1U, 0x4b04d447U, 0xd20d85fdU, 0xa50ab56bU,
    0x35b5a8faU, 0x42b2986cU, 0xdbbbc9d6U, 0xacbcf940U, 0x32d86ce3U, 0x45df5c75U, 0xdcd60dcfU, 0xabd13d59U,
    0x26d930acU, 0x51de003aU, 0xc8d75180U, 0xbfd06116U, 0x21b4f4b5U, 0x56b3c423U, 0xcfba9599U, 0xb8bda50fU,
    0x2802b89eU, 0x5f058808U, 0xc60cd9b2U, 0xb10be924U, 0x2f6f7c87U, 0x58684c11U, 0xc1611dabU, 0xb6662d3dU,
    0x76dc4190U, 0x01db7106U, 0x98d220bcU, 0xefd5102aU, 0x71b18589U, 0x06b6b51fU, 0x9fbfe4a5U, 0xe8b8d433U,
    0x7807c9a2U, 0x0f00f934U, 0x9609a88eU, 0xe10e9818U, 0x7f6a0dbbU, 0x086d3d2dU, 0x91646c97U, 0xe6635c01U,
    0x6b6b51f4U, 0x1c6c6162U, 0x856530d8U, 0xf262004eU, 0x6c0695edU, 0x1b01a57bU, 0x8208f4c1U, 0xf50fc457U,
    0x65b0d9c6U, 0x12b7e950U, 0x8bbeb8eaU, 0xfcb9887cU, 0x62dd1ddfU, 0x15da2d49U, 0x8cd37cf3U, 0xfbd44c65U,
    0x4db26158U, 0x3ab551ceU, 0xa3bc0074U, 0xd4bb30e2U, 0x4adfa541U, 0x3dd895d7U, 0xa4d1c46dU, 0xd3d6f4fbU,
    0x4369e96aU, 0x346ed9fcU, 0xad678846U, 0xda60b8d0U, 0x44042d73U, 0x33031de5U, 0xaa0a4c5fU, 0xdd0d7cc9U,
    0x5005713cU, 0x270241aaU, 0xbe0b1010U, 0xc90c2086U, 0x5768b525U, 0x206f85b3U, 0xb966d409U, 0xce61e49fU,
    0x5edef90eU, 0x29d9c998U, 0xb0d09822U, 0xc7d7a8b4U, 0x59b33d17U, 0x2eb40d81U, 0xb7bd5c3bU, 0xc0ba6cadU,
    0xedb88320U, 0x9abfb3b6U, 0x03b6e20cU, 0x74b1d29aU, 0xead54739U, 0x9dd277afU, 0x04db2615U, 0x73dc1683U,
    0xe3630b12U, 0x94643b84U, 0x0d6d6a3eU, 0x7a6a5aa8U, 0xe40ecf0bU, 0x9309ff9dU, 0x0a00ae27U, 0x7d079eb1U,
    0xf00f9344U, 0x8708a3d2U, 0x1e01f268U, 0x6906c2feU, 0xf762575dU, 0x806567cbU, 0x196c3671U, 0x6e6b06e7U,
    0xfed41b76U, 0x89d32be0U, 0x10da7a5aU, 0x67dd4accU, 0xf9b9df6fU, 0x8ebeeff9U, 0x17b7be43U, 0x60b08ed5U,
    0xd6d6a3e8U, 0xa1d1937eU, 0x38d8c2c4U, 0x4fdff252U, 0xd1bb67f1U, 0xa6bc5767U, 0x3fb506ddU, 0x48b2364bU,
    0xd80d2bdaU, 0xaf0a1b4cU, 0x36034af6U, 0x41047a60U, 0xdf60efc3U, 0xa867df55U, 0x316e8eefU, 0x4669be79U,
    0xcb61b38cU, 0xbc66831aU, 0x256fd2a0U, 0x5268e236U, 0xcc0c7795U, 0xbb0b4703U, 0x220216b9U, 0x5505262fU,
    0xc5ba3bbeU, 0xb2bd0b28U, 0x2bb45a92U, 0x5cb36a04U, 0xc2d7ffa7U, 0xb5d0cf31U, 0x2cd99e8bU, 0x5bdeae1dU,
    0x9b64c2b0U, 0xec63f226U, 0x756aa39cU, 0x026d930aU, 0x9c0906a9U, 0xeb0e363fU, 0x72076785U, 0x05005713U,
    0x95bf4a82U, 0xe2b87a14U, 0x7bb12baeU, 0x0cb61b38U, 0x92d28e9bU, 0xe5d5be0dU, 0x7cdcefb7U, 0x0bdbdf21U,
    0x86d3d2d4U, 0xf1d4e242U, 0x68ddb3f8U, 0x1fda836eU, 0x81be16cdU, 0xf6b9265bU, 0x6fb077e1U, 0x18b74777U,
    0x88085ae6U, 0xff0f6a70U, 0x66063bcaU, 0x11010b5cU, 0x8f659effU, 0xf862ae69U, 0x616bffd3U, 0x166ccf45U,
    0xa00ae278U, 0xd70dd2eeU, 0x4e048354U, 0x3903b3c2U, 0xa7672661U, 0xd06016f7U, 0x4969474dU, 0x3e6e77dbU,
    0xaed16a4aU, 0xd9d65adcU, 0x40df0b66U, 0x37d83bf0U, 0xa9bcae53U, 0xdebb9ec5U, 0x47b2cf7fU, 0x30b5ffe9U,
    0xbdbdf21cU, 0xcabac28aU, 0x53b39330U, 0x24b4a3a6U, 0xbad03605U, 0xcdd70693U, 0x54de5729U, 0x23d967bfU,
    0xb3667a2eU, 0xc4614ab8U, 0x5d681b02U, 0x2a6f2b94U, 0xb40bbe37U, 0xc30c8ea1U, 0x5a05df1bU, 0x2d02ef8dU
};
/* 0x0058fbe4 (.data, 4 B) -> 0x0058d388: the D3D device (owned by
 * w6_defs.c). */
extern void *PTR_DAT_0058fbe4;
/* 0x0048127c (.data, 4 B) -> 0x004812c8: the CStream vmt. */
void *PTR_vmt_CStream_0048127c = (void *)0x004812c8;
/* 0x0048ab3c (.text tail, 4 B as a single): the compare operand of
 * fcomp dword [0x0048ab3c] in FUN_0048a9f4 — the single 0.0f (Ghidra
 * renders the compare as a double against _DAT_0048ab3c). */
float _DAT_0048ab3c = 0.0f;

/* Ghidra's CONCATn_i helpers: `hi` occupies the high bytes, `lo` the low. */
static uint32_t CONCAT11(uint8_t hi, uint8_t lo) {
    return ((uint32_t)hi << 8) | lo;
}
static uint32_t CONCAT21(uint16_t hi, uint8_t lo) {
    return ((uint32_t)hi << 8) | lo;
}
static uint32_t CONCAT31(uint32_t hi, uint8_t lo) {
    return ((hi & 0xffffffU) << 8) | lo;
}
static uint32_t CONCAT13(uint8_t hi, uint32_t lo) {
    return ((uint32_t)hi << 24) | (lo & 0xffffffU);
}

/* =====================================================================
 * FUN_004a459c @ 0x004a459c (body 0x004a459c-0x004a4974, 985 B):
 * fill a tile selection with random cells — after the layer probe and
 * the D3D device's vtable resets (+0xfc, +0xfc, +0xf4, +0x130), draw
 * the wrapped-random grid positions (the two alignment loops clamp the
 * random starts) and emit each in-range cell through the device's
 * +0x120 slot; the +0x28/... stacked doubles are the caller's rect
 * (x, y, w, h) pushed by value.
 * ===================================================================== */
void FUN_004a459c(int32_t param_1, char param_2, char param_3,
                  double in_stack_00000010, double in_stack_00000018,
                  double in_stack_00000020, double in_stack_00000028)
{
    char cVar1;
    int32_t iVar2;
    int32_t iVar3;
    int32_t iVar4;
    int32_t iVar5;

    cVar1 = FUN_004a3364(param_1);
    if (cVar1 != '\0') {
        iVar2 = FUN_00403498();
        iVar3 = FUN_00403498();
        if ((0 < iVar2) && (0 < iVar3)) {
            FUN_00403498();
            (*(eax_fn *)(**(int32_t **)PTR_DAT_0058fbe4 + 0xfc))();
            (*(eax_fn *)(**(int32_t **)PTR_DAT_0058fbe4 + 0xfc))();
            (*(eax_fn *)(**(int32_t **)PTR_DAT_0058fbe4 + 0xf4))();
            (*(eax_fn *)(**(int32_t **)PTR_DAT_0058fbe4 + 0x130))();
            iVar4 = FUN_00403498();
            if (param_2 != '\0') {
                iVar4 = iVar4 - (iVar4 / iVar2) * iVar2;
                if (0 < iVar4) {
                    iVar4 = iVar4 - iVar2;
                }
                for (; (double)(iVar2 + iVar4) < in_stack_00000028; iVar4 = iVar4 + iVar2) {
                }
            }
            for (; (double)iVar4 < in_stack_00000028 + in_stack_00000018; iVar4 = iVar4 + iVar2) {
                iVar5 = FUN_00403498();
                if (param_3 != '\0') {
                    iVar5 = iVar5 - (iVar5 / iVar3) * iVar3;
                    if (0 < iVar5) {
                        iVar5 = iVar5 - iVar3;
                    }
                    for (; (double)(iVar3 + iVar5) < in_stack_00000020; iVar5 = iVar5 + iVar3) {
                    }
                }
                while (((double)iVar5 < in_stack_00000020 + in_stack_00000010 &&
                       ((*(eax_fn *)(**(int32_t **)PTR_DAT_0058fbe4 + 0x120))(), param_3 != '\0'))) {
                    iVar5 = iVar5 + iVar3;
                }
                if (param_2 == '\0') {
                    return;
                }
            }
        }
    }
    return;
}

/* =====================================================================
 * FUN_004804f4 @ 0x004804f4 (body 0x004804f4-0x004807bc, 713 B): the
 * deflate bit writer — emit DAT_0058c738 (DAT_0058c73a bits) into the
 * bit buffer at +0x16b0 (count at +0x16b4), flushing the 16-bit buffer
 * into the output buffer (+8) at position +0x14 two bytes at a time
 * when the pending count exceeds the buffer, then the flush step
 * FUN_00480fd8 and the repeated emit if the block headroom
 * (+0x16ac + 0xb) needs it, ending with the state word +0x16ac = 7.
 * ===================================================================== */
void FUN_004804f4(int32_t param_1)
{
    int32_t iVar1;
    uint32_t uVar2;
    uint32_t uVar3;

    if (*(int32_t *)(param_1 + 0x16b4) < 0xe) {
        *(uint16_t *)(param_1 + 0x16b0) =
             *(uint16_t *)(param_1 + 0x16b0) |
             (uint16_t)(2 << ((uint8_t)*(uint32_t *)(param_1 + 0x16b4) & 0x1f));
        *(int32_t *)(param_1 + 0x16b4) = *(int32_t *)(param_1 + 0x16b4) + 3;
    }
    else {
        *(uint16_t *)(param_1 + 0x16b0) =
             *(uint16_t *)(param_1 + 0x16b0) |
             (uint16_t)(2 << ((uint8_t)*(int32_t *)(param_1 + 0x16b4) & 0x1f));
        iVar1 = *(int32_t *)(param_1 + 0x14);
        *(int32_t *)(param_1 + 0x14) = *(int32_t *)(param_1 + 0x14) + 1;
        *(uint8_t *)(*(int32_t *)(param_1 + 8) + iVar1) = *(uint8_t *)(param_1 + 0x16b0);
        iVar1 = *(int32_t *)(param_1 + 0x14);
        *(int32_t *)(param_1 + 0x14) = *(int32_t *)(param_1 + 0x14) + 1;
        *(char *)(*(int32_t *)(param_1 + 8) + iVar1) =
             (char)((uint16_t)*(uint16_t *)(param_1 + 0x16b0) >> 8);
        *(int16_t *)(param_1 + 0x16b0) =
             (int16_t)(2 >> (0x10U - (uint8_t)*(uint32_t *)(param_1 + 0x16b4) & 0x1f));
        *(int32_t *)(param_1 + 0x16b4) = *(int32_t *)(param_1 + 0x16b4) + -0xd;
    }
    uVar2 = (uint32_t)DAT_0058c73a;
    if ((int32_t)(0x10 - uVar2) < *(int32_t *)(param_1 + 0x16b4)) {
        uVar3 = (uint32_t)DAT_0058c738;
        *(uint16_t *)(param_1 + 0x16b0) =
             *(uint16_t *)(param_1 + 0x16b0) |
             (uint16_t)(DAT_0058c738 << ((uint8_t)*(int32_t *)(param_1 + 0x16b4) & 0x1f));
        iVar1 = *(int32_t *)(param_1 + 0x14);
        *(int32_t *)(param_1 + 0x14) = *(int32_t *)(param_1 + 0x14) + 1;
        *(uint8_t *)(*(int32_t *)(param_1 + 8) + iVar1) = *(uint8_t *)(param_1 + 0x16b0);
        iVar1 = *(int32_t *)(param_1 + 0x14);
        *(int32_t *)(param_1 + 0x14) = *(int32_t *)(param_1 + 0x14) + 1;
        *(char *)(*(int32_t *)(param_1 + 8) + iVar1) =
             (char)((uint16_t)*(uint16_t *)(param_1 + 0x16b0) >> 8);
        *(int16_t *)(param_1 + 0x16b0) =
             (int16_t)((int32_t)uVar3 >> (0x10U - (uint8_t)*(uint32_t *)(param_1 + 0x16b4) & 0x1f));
        *(uint32_t *)(param_1 + 0x16b4) = (uVar2 - 0x10) + *(int32_t *)(param_1 + 0x16b4);
    }
    else {
        *(uint16_t *)(param_1 + 0x16b0) =
             *(uint16_t *)(param_1 + 0x16b0) |
             (uint16_t)(DAT_0058c738 << ((uint8_t)*(uint32_t *)(param_1 + 0x16b4) & 0x1f));
        *(int32_t *)(param_1 + 0x16b4) = *(int32_t *)(param_1 + 0x16b4) + uVar2;
    }
    FUN_00480fd8(param_1);
    iVar1 = *(int32_t *)(param_1 + 0x16b4);
    if ((*(int32_t *)(param_1 + 0x16ac) + 0xb) - iVar1 < 9) {
        if (iVar1 < 0xe) {
            *(uint16_t *)(param_1 + 0x16b0) =
                 *(uint16_t *)(param_1 + 0x16b0) |
                 (uint16_t)(2 << ((uint8_t)*(uint32_t *)(param_1 + 0x16b4) & 0x1f));
            *(int32_t *)(param_1 + 0x16b4) = *(int32_t *)(param_1 + 0x16b4) + 3;
        }
        else {
            *(uint16_t *)(param_1 + 0x16b0) =
                 *(uint16_t *)(param_1 + 0x16b0) |
                 (uint16_t)(2 << ((uint8_t)iVar1 & 0x1f));
            iVar1 = *(int32_t *)(param_1 + 0x14);
            *(int32_t *)(param_1 + 0x14) = *(int32_t *)(param_1 + 0x14) + 1;
            *(uint8_t *)(*(int32_t *)(param_1 + 8) + iVar1) = *(uint8_t *)(param_1 + 0x16b0);
            iVar1 = *(int32_t *)(param_1 + 0x14);
            *(int32_t *)(param_1 + 0x14) = *(int32_t *)(param_1 + 0x14) + 1;
            *(char *)(*(int32_t *)(param_1 + 8) + iVar1) =
                 (char)((uint16_t)*(uint16_t *)(param_1 + 0x16b0) >> 8);
            *(int16_t *)(param_1 + 0x16b0) =
                 (int16_t)(2 >> (0x10U - (uint8_t)*(uint32_t *)(param_1 + 0x16b4) & 0x1f));
            *(int32_t *)(param_1 + 0x16b4) = *(int32_t *)(param_1 + 0x16b4) + -0xd;
        }
        uVar2 = (uint32_t)DAT_0058c73a;
        if ((int32_t)(0x10 - uVar2) < *(int32_t *)(param_1 + 0x16b4)) {
            uVar3 = (uint32_t)DAT_0058c738;
            *(uint16_t *)(param_1 + 0x16b0) =
                 *(uint16_t *)(param_1 + 0x16b0) |
                 (uint16_t)(DAT_0058c738 << ((uint8_t)*(int32_t *)(param_1 + 0x16b4) & 0x1f));
            iVar1 = *(int32_t *)(param_1 + 0x14);
            *(int32_t *)(param_1 + 0x14) = *(int32_t *)(param_1 + 0x14) + 1;
            *(uint8_t *)(*(int32_t *)(param_1 + 8) + iVar1) = *(uint8_t *)(param_1 + 0x16b0);
            iVar1 = *(int32_t *)(param_1 + 0x14);
            *(int32_t *)(param_1 + 0x14) = *(int32_t *)(param_1 + 0x14) + 1;
            *(char *)(*(int32_t *)(param_1 + 8) + iVar1) =
                 (char)((uint16_t)*(uint16_t *)(param_1 + 0x16b0) >> 8);
            *(int16_t *)(param_1 + 0x16b0) =
                 (int16_t)((int32_t)uVar3 >> (0x10U - (uint8_t)*(uint32_t *)(param_1 + 0x16b4) & 0x1f));
            *(uint32_t *)(param_1 + 0x16b4) = (uVar2 - 0x10) + *(int32_t *)(param_1 + 0x16b4);
        }
        else {
            *(uint16_t *)(param_1 + 0x16b0) =
                 *(uint16_t *)(param_1 + 0x16b0) |
                 (uint16_t)(DAT_0058c738 << ((uint8_t)*(uint32_t *)(param_1 + 0x16b4) & 0x1f));
            *(int32_t *)(param_1 + 0x16b4) = *(int32_t *)(param_1 + 0x16b4) + uVar2;
        }
        FUN_00480fd8(param_1);
    }
    *(uint32_t *)(param_1 + 0x16ac) = 7;
    return;
}

/* =====================================================================
 * FUN_0048a9f4 @ 0x0048a9f4 (body 0x0048a9f4-0x0048ab39, 326 B): the
 * room-grid cell read — the stacked double compares against the
 * 0x0048ab3c constant (the fcomp dword 0.0f branch takes the straight
 * FUN_004238e8 rounds, the other side recomputes through FUN_00403454 /
 * FUN_00403444), then bounds-checks x against +4, y against +8 and
 * reads the cell through the +0xc row table.
 * ===================================================================== */
uint8_t FUN_0048a9f4(int32_t param_1, double in_stack_0000000c)
{
    int32_t iVar1;
    int32_t iVar2;
    uint8_t uVar3;

    uVar3 = 0;
    if (in_stack_0000000c == (double)_DAT_0048ab3c) {
        iVar1 = FUN_004238e8();
        iVar2 = FUN_004238e8();
    }
    else {
        FUN_00403454();
        FUN_00403444();
        iVar1 = FUN_004238e8();
        iVar2 = FUN_004238e8();
    }
    if ((((-1 < iVar1) && (iVar1 < *(int32_t *)(param_1 + 4))) && (-1 < iVar2)) &&
        (iVar2 < *(int32_t *)(param_1 + 8))) {
        uVar3 = *(uint8_t *)(*(int32_t *)(*(int32_t *)(param_1 + 0xc) + iVar1 * 4) + iVar2);
    }
    return uVar3;
}

/* =====================================================================
 * FUN_004a4d84 @ 0x004a4d84 (body 0x004a4d84-0x004a4e68, 229 B): the
 * tiled draw dispatcher — wrap the source column (param_2) and row
 * (param_13) into the +4 extents unless the +0x28 wrap flag is clear,
 * copy the 16-byte rect blocks from param_12/param_3 to the stack, and
 * hand all 24 slots to FUN_0048a4f0's unprototyped walker.
 * ===================================================================== */
uint32_t FUN_004a4d84(int32_t param_1, int32_t param_2, uint32_t *param_3,
                      uint32_t param_4, uint32_t param_5, uint32_t param_6,
                      uint32_t param_7, uint32_t param_8, uint32_t param_9,
                      uint32_t param_10, uint32_t param_11, uint32_t *param_12,
                      int32_t param_13, int32_t param_14, uint32_t param_15,
                      uint32_t param_16, uint32_t param_17, uint32_t param_18,
                      uint32_t param_19, uint32_t param_20, uint32_t param_21,
                      uint32_t param_22)
{
    uint32_t uVar1;
    uint32_t local_24;
    uint32_t uStack_20;
    uint32_t uStack_1c;
    uint32_t uStack_18;
    uint32_t local_14;
    uint32_t uStack_10;
    uint32_t uStack_c;
    uint32_t uStack_8;

    local_24 = *param_12;
    uStack_20 = param_12[1];
    uStack_1c = param_12[2];
    uStack_18 = param_12[3];
    local_14 = *param_3;
    uStack_10 = param_3[1];
    uStack_c = param_3[2];
    uStack_8 = param_3[3];
    uVar1 = 0;
    if (((param_14 != 0) && (0 < *(int32_t *)(param_1 + 4))) && (0 < *(int32_t *)(param_14 + 4))) {
        param_2 = param_2 % *(int32_t *)(param_1 + 4);
        if (param_2 < 0) {
            param_2 = param_2 + *(int32_t *)(param_1 + 4);
        }
        if (*(char *)(param_1 + 0x28) == '\0') {
            param_2 = 0;
        }
        param_13 = param_13 % *(int32_t *)(param_14 + 4);
        if (param_13 < 0) {
            param_13 = param_13 + *(int32_t *)(param_14 + 4);
        }
        if (*(char *)(param_14 + 0x28) == '\0') {
            param_13 = 0;
        }
        uVar1 = FUN_0048a4f0(
            *(uint32_t *)(*(int32_t *)(param_1 + 0x24) + param_2 * 4), &local_14, param_22,
            param_4, param_5, param_6, param_7, param_8, param_9,
            *(uint32_t *)(param_14 + 0x10), *(uint32_t *)(param_14 + 0xc), param_10,
            param_11, &local_24,
            *(uint32_t *)(*(int32_t *)(param_14 + 0x24) + param_13 * 4), param_15, param_16,
            param_17, param_18, param_19, param_20, *(uint32_t *)(param_1 + 0x10),
            *(uint32_t *)(param_1 + 0xc), param_21);
    }
    return uVar1;
}

/* =====================================================================
 * FUN_0041dfdc @ 0x0041dfdc (body 0x0041dfdc-0x0041e0b7, 220 B): the
 * chunked copy — when no size was given, take it from the stream
 * (the vtable slot 0 returns Int64 in edx:eax; param_4 = eax,
 * param_5 = edx), clamp the chunk to 0xf000, GetMem the buffer, and
 * loop ReadBuffer/FUN_0041df6c + WriteBuffer/FUN_0041dfa4 until the
 * remaining edx:eax counter reaches zero, freeing the buffer on the
 * way out (the FS:[0] frame chain is the w7 local-slot emulation).
 * ===================================================================== */
void FUN_0041dfdc(uint32_t param_1, uint32_t *param_2, uint32_t param_3,
                  uint32_t param_4, int32_t param_5)
{
    code *pcVar1;
    uint32_t uVar2;
    uint32_t uVar3;
    int32_t fs_parent = 0;
    void **in_FS_OFFSET = (void **)&fs_parent;
    bool bVar4;
    uint32_t uStack_34;
    code *pcStack_30;
    code *pcStack_2c;
    uint32_t local_18;

    if ((param_5 == 0) && (param_4 == 0)) {
        pcStack_2c = (code *)0x0;
        pcStack_30 = (code *)0x0;
        uStack_34 = 0x41e001;
        FUN_0041dd60(param_2);
        pcStack_2c = (code *)0x41e007;
        /* the decompile's param_4 = call() + param_5 = extraout_EDX:
         * the TStream slot returns Int64 in edx:eax. */
        {
            int64_t size64 = (*(edx_eax_fn *)(**(int32_t **)param_2))();
            param_4 = (uint32_t)(uint64_t)size64;
            param_5 = (int32_t)(uint32_t)((uint64_t)size64 >> 32);
        }
    }
    if (param_5 == 0) {
        if (param_4 < 0xf001) {
LAB_0041e035:
            local_18 = param_4;
            goto LAB_0041e03b;
        }
    }
    else if (param_5 < 1) goto LAB_0041e035;
    local_18 = 0xf000;
LAB_0041e03b:
    pcStack_2c = (code *)0x41e043;
    uVar2 = (uint32_t)(uintptr_t)FUN_00402d98(local_18);
    pcStack_30 = thunk_FUN_004051c4;
    uStack_34 = (uint32_t)(uintptr_t)*in_FS_OFFSET;
    *in_FS_OFFSET = &uStack_34;
    pcStack_2c = (code *)&local_18;            /* decompile: &stack0xfffffffc */
    do {
        pcVar1 = pcStack_2c;
        if ((param_5 == 0) && (param_4 == 0)) {
            *in_FS_OFFSET = (void *)(uintptr_t)uStack_34;
            pcStack_2c = (code *)orphan_0041e0bf;
            pcStack_30 = (code *)0x41e0b7;
            FUN_00402db4(uVar2, local_18, pcVar1);
            return;
        }
        uVar3 = local_18;
        if ((int32_t)local_18 >> 0x1f == param_5) {
            if (param_4 <= local_18) {
LAB_0041e06d:
                uVar3 = param_4;
            }
        }
        else if (param_5 <= (int32_t)local_18 >> 0x1f) goto LAB_0041e06d;
        FUN_0041df6c(param_2, uVar2, uVar3);
        FUN_0041dfa4(param_1, (void *)(uintptr_t)uVar2, uVar3);
        bVar4 = param_4 < uVar3;
        param_4 = param_4 - uVar3;
        param_5 = (param_5 - ((int32_t)uVar3 >> 0x1f)) - (int32_t)bVar4;
    } while (true);
}

/* =====================================================================
 * FUN_00480438 @ 0x00480438 (body 0x00480438-0x004804f2, 187 B): emit
 * the 3-bit stored-block header (param_4 into the bit buffer, flushing
 * as in FUN_004804f4) and then the stored block body via FUN_004810b4
 * with the header flag set.
 * ===================================================================== */
void FUN_00480438(int32_t param_1, uint32_t param_2, uint32_t param_3,
                  uint16_t param_4)
{
    int32_t iVar1;

    if (*(int32_t *)(param_1 + 0x16b4) < 0xe) {
        *(uint16_t *)(param_1 + 0x16b0) =
             *(uint16_t *)(param_1 + 0x16b0) |
             (uint16_t)(param_4 << ((uint8_t)*(uint32_t *)(param_1 + 0x16b4) & 0x1f));
        *(int32_t *)(param_1 + 0x16b4) = *(int32_t *)(param_1 + 0x16b4) + 3;
    }
    else {
        *(uint16_t *)(param_1 + 0x16b0) =
             *(uint16_t *)(param_1 + 0x16b0) |
             (uint16_t)(param_4 << ((uint8_t)*(int32_t *)(param_1 + 0x16b4) & 0x1f));
        iVar1 = *(int32_t *)(param_1 + 0x14);
        *(int32_t *)(param_1 + 0x14) = *(int32_t *)(param_1 + 0x14) + 1;
        *(uint8_t *)(*(int32_t *)(param_1 + 8) + iVar1) = *(uint8_t *)(param_1 + 0x16b0);
        iVar1 = *(int32_t *)(param_1 + 0x14);
        *(int32_t *)(param_1 + 0x14) = *(int32_t *)(param_1 + 0x14) + 1;
        *(char *)(*(int32_t *)(param_1 + 8) + iVar1) =
             (char)((uint16_t)*(uint16_t *)(param_1 + 0x16b0) >> 8);
        *(int16_t *)(param_1 + 0x16b0) =
             (int16_t)((int32_t)(uint32_t)param_4 >>
                       (0x10U - (uint8_t)*(uint32_t *)(param_1 + 0x16b4) & 0x1f));
        *(int32_t *)(param_1 + 0x16b4) = *(int32_t *)(param_1 + 0x16b4) + -0xd;
    }
    FUN_004810b4(param_1, (void *)(uintptr_t)param_2, (int32_t)param_3, 1);
    return;
}

/* =====================================================================
 * FUN_004810b4 @ 0x004810b4 (body 0x004810b4-0x0048114f, 156 B): write
 * a stored deflate block — the FUN_0048104c header pre-step, the state
 * word +0x16ac = 8, then when param_4 is set the 4-byte length/
 * ones-complement trailer (param_3 low, high, ~low, ~high), then the
 * param_3 payload bytes one at a time into the +8 buffer at +0x14.
 * ===================================================================== */
void FUN_004810b4(int32_t param_1, void *param_2, int32_t param_3,
                  int32_t param_4)
{
    int32_t iVar1;
    uint8_t bVar2;

    FUN_0048104c(param_1);
    *(uint32_t *)(param_1 + 0x16ac) = 8;
    if (param_4 != 0) {
        iVar1 = *(int32_t *)(param_1 + 0x14);
        *(int32_t *)(param_1 + 0x14) = *(int32_t *)(param_1 + 0x14) + 1;
        *(uint8_t *)(*(int32_t *)(param_1 + 8) + iVar1) = (uint8_t)param_3;
        iVar1 = *(int32_t *)(param_1 + 0x14);
        *(int32_t *)(param_1 + 0x14) = *(int32_t *)(param_1 + 0x14) + 1;
        bVar2 = (uint8_t)((uint32_t)param_3 >> 8);
        *(uint8_t *)(*(int32_t *)(param_1 + 8) + iVar1) = bVar2;
        iVar1 = *(int32_t *)(param_1 + 0x14);
        *(int32_t *)(param_1 + 0x14) = *(int32_t *)(param_1 + 0x14) + 1;
        *(uint8_t *)(*(int32_t *)(param_1 + 8) + iVar1) = ~(uint8_t)param_3;
        iVar1 = *(int32_t *)(param_1 + 0x14);
        *(int32_t *)(param_1 + 0x14) = *(int32_t *)(param_1 + 0x14) + 1;
        *(uint8_t *)(*(int32_t *)(param_1 + 8) + iVar1) = ~bVar2;
    }
    while (param_3 != 0) {
        iVar1 = *(int32_t *)(param_1 + 0x14);
        *(int32_t *)(param_1 + 0x14) = *(int32_t *)(param_1 + 0x14) + 1;
        *(uint8_t *)(*(int32_t *)(param_1 + 8) + iVar1) = *(uint8_t *)param_2;
        param_2 = (uint8_t *)param_2 + 1;
        param_3 = param_3 + -1;
    }
    return;
}

/* =====================================================================
 * FUN_0048140c @ 0x0048140c (body 0x0048140c-0x00481499, 142 B): write
 * the length-prefixed blob — AddRef (FUN_00405de8), the 4-byte length
 * from the -4 header through FUN_0041dfa4, then the payload bytes one
 * at a time, releasing the reference through FUN_00405934's frame on
 * the way out (the FS:[0] local-slot emulation).
 * ===================================================================== */
void FUN_0048140c(uint32_t param_1, int32_t param_2)
{
    code *pcVar1;
    int32_t iVar2;
    int32_t iVar3;
    int32_t fs_parent = 0;
    void **in_FS_OFFSET = (void **)&fs_parent;
    uint32_t uStack_28;
    code *pcStack_24;
    code *pcStack_20;
    uint8_t local_d;
    uint32_t local_c;
    int32_t local_8;

    pcStack_20 = (code *)0x481422;
    local_8 = param_2;
    FUN_00405de8((void *)(uintptr_t)param_2);
    iVar3 = local_8;
    pcStack_24 = thunk_FUN_004051c4;
    uStack_28 = (uint32_t)(uintptr_t)*in_FS_OFFSET;
    *in_FS_OFFSET = &uStack_28;
    local_c = 0;
    if (local_8 != 0) {
        local_c = *(uint32_t *)(local_8 + -4);
    }
    pcStack_20 = (code *)&local_8;             /* decompile: &stack0xfffffffc */
    FUN_0041dfa4(param_1, &local_c, 4);
    iVar2 = 0;
    if (iVar3 != 0) {
        iVar2 = *(int32_t *)(iVar3 + -4);
    }
    if (0 < iVar2) {
        iVar3 = 1;
        do {
            local_d = *(uint8_t *)(local_8 + -1 + iVar3);
            FUN_0041dfa4(param_1, &local_d, 1);
            iVar3 = iVar3 + 1;
            iVar2 = iVar2 + -1;
        } while (iVar2 != 0);
    }
    pcVar1 = pcStack_20;
    *in_FS_OFFSET = (void *)(uintptr_t)uStack_28;
    pcStack_20 = (code *)orphan_004814a1;
    pcStack_24 = (code *)0x481499;
    FUN_00405934(&local_8, uStack_28, pcVar1);
    return;
}

/* =====================================================================
 * FUN_00488020 @ 0x00488020 (body 0x00488020-0x00488068, 73 B): the
 * grid alpha sweep — scan the w*h (+4 * +8) rows' +3 flags; if none is
 * set, set them all to 0xff.
 * ===================================================================== */
void FUN_00488020(int32_t param_1)
{
    bool bVar1;
    int32_t iVar2;
    int32_t iVar3;

    bVar1 = false;
    iVar3 = *(int32_t *)(param_1 + 4) * *(int32_t *)(param_1 + 8);
    if (-1 < iVar3 + -1) {
        iVar2 = 0;
        do {
            if (*(char *)(*(int32_t *)(param_1 + 0xc) + 3 + iVar2 * 4) != '\0') {
                bVar1 = true;
                break;
            }
            iVar2 = iVar2 + 1;
            iVar3 = iVar3 + -1;
        } while (iVar3 != 0);
    }
    if ((!bVar1) && (iVar3 = *(int32_t *)(param_1 + 4) * *(int32_t *)(param_1 + 8),
                     -1 < iVar3 + -1)) {
        iVar2 = 0;
        do {
            *(uint8_t *)(*(int32_t *)(param_1 + 0xc) + 3 + iVar2 * 4) = 0xff;
            iVar2 = iVar2 + 1;
            iVar3 = iVar3 + -1;
        } while (iVar3 != 0);
    }
    return;
}

/* =====================================================================
 * FUN_004875a4 @ 0x004875a4 (body 0x004875a4-0x004875cd, 42 B): pack
 * param_1's low three bytes and param_2 (in dl) into a dword — the
 * decompile's CONCAT13/CONCAT31/CONCAT21 chain.
 * ===================================================================== */
uint32_t FUN_004875a4(uint32_t param_1, uint8_t param_2)
{
    return CONCAT13(param_2,
                    (uint32_t)CONCAT31(CONCAT21((uint16_t)param_1,
                                                (uint8_t)((uint32_t)param_1 >> 8)),
                                       (uint8_t)((uint32_t)param_1 >> 0x10)));
}

/* =====================================================================
 * FUN_00487ee0 @ 0x00487ee0 (body 0x00487ee0-0x00487f61, 130 B): save
 * the grid (param_1) as a PNG to the named stream/file (param_2) —
 * AddRef the name, build the CStream (FUN_00404a00 at
 * PTR_vmt_CStream_0048127c), write the signature (FUN_00487cf0), the
 * IHDR (FUN_00487d10 with +4/+8), the scanline data (FUN_00487d90),
 * the IEND/trailer (FUN_00487eb8), then flush it through FUN_0041e45c
 * and release it (FUN_00487f73). The two FS:[0] frames are the
 * local-slot emulation.
 * ===================================================================== */
void FUN_00487ee0(int32_t param_1, void *param_2)
{
    int32_t fs_parent = 0;
    void **in_FS_OFFSET = (void **)&fs_parent;
    uint32_t uStack_34;
    code *pcStack_30;
    void *puStack_2c;
    uint32_t local_28;
    code *pcStack_24;
    void *puStack_20;
    void *local_10;
    uint8_t local_9;
    void *local_8;

    puStack_20 = (void *)0x487ef6;
    local_8 = param_2;
    FUN_00405de8(param_2);
    pcStack_24 = thunk_FUN_004051c4;
    local_28 = (uint32_t)(uintptr_t)*in_FS_OFFSET;
    *in_FS_OFFSET = &local_28;
    local_9 = 0;
    puStack_2c = (void *)0x487f14;
    puStack_20 = &local_8;                     /* decompile: &stack0xfffffffc */
    local_10 = FUN_00404a00(PTR_vmt_CStream_0048127c, 1);
    puStack_2c = (void *)0x487f1f;
    FUN_00487cf0(&local_10);
    puStack_2c = (void *)0x487f2d;
    FUN_00487d10(&local_10, *(uint32_t *)(param_1 + 4), *(uint32_t *)(param_1 + 8));
    puStack_2c = (void *)0x487f37;
    FUN_00487d90(&local_10, param_1);
    puStack_2c = (void *)0x487f3f;
    FUN_00487eb8(&local_10);
    pcStack_30 = thunk_FUN_00404f10;
    uStack_34 = (uint32_t)(uintptr_t)*in_FS_OFFSET;
    *in_FS_OFFSET = &uStack_34;
    puStack_2c = &local_8;                     /* decompile: &stack0xfffffffc */
    FUN_0041e45c(local_10, local_8);
    *in_FS_OFFSET = (void *)(uintptr_t)uStack_34;
    FUN_00487f73(0, uStack_34, puStack_2c);
    return;
}

/* =====================================================================
 * FUN_00487d10 @ 0x00487d10 (body 0x00487d10-0x00487d8e, 127 B): the
 * IHDR chunk — the length 0xd through FUN_00487ca4, then build a
 * scratch CStream (FUN_00404a00) holding "IHDR", width (param_2),
 * height (param_3) and the 0x0806000 bit-depth/colour/flags dword,
 * write one 0 byte (FUN_00487c90), deflate it into the output through
 * FUN_00487c08, then the CRC-32 (FUN_00487bc8) and free the scratch.
 * ===================================================================== */
void FUN_00487d10(void *param_1, uint32_t param_2, uint32_t param_3)
{
    uint32_t uVar1;
    void *local_10;

    FUN_00487ca4(param_1, 0xd);
    local_10 = FUN_00404a00(PTR_vmt_CStream_0048127c, 1);
    FUN_00487ca4(&local_10, 0x49484452);
    FUN_00487ca4(&local_10, param_2);
    FUN_00487ca4(&local_10, param_3);
    FUN_00487ca4(&local_10, 0x8060000);
    FUN_00487c90(&local_10, 0);
    FUN_00487c08((uint32_t *)param_1, (uint32_t *)&local_10);
    uVar1 = FUN_00487bc8((uint32_t *)local_10);
    FUN_00487ca4(param_1, uVar1);
    FUN_00404a30(local_10);
    return;
}

/* =====================================================================
 * FUN_00487ac0 @ 0x00487ac0 (body 0x00487ac0-0x00487b84, 197 B): read
 * four bytes (the FUN_00403498 x87 helper's byte results) and pack
 * them little-endian into the dword.
 * ===================================================================== */
uint32_t FUN_00487ac0(void)
{
    uint8_t uVar1;
    uint8_t uVar2;
    uint8_t uVar3;
    uint8_t uVar4;
    uint32_t local_10;

    uVar1 = (uint8_t)FUN_00403498();
    uVar2 = (uint8_t)FUN_00403498();
    uVar3 = (uint8_t)FUN_00403498();
    uVar4 = (uint8_t)FUN_00403498();
    local_10 = CONCAT13(uVar4, (uint32_t)CONCAT21((uint16_t)CONCAT11(uVar1, uVar2), uVar3));
    return local_10;
}

/* =====================================================================
 * FUN_00487ca4 @ 0x00487ca4 (body 0x00487ca4-0x00487cee, 75 B): write
 * a dword big-endian (PNG chunk order) as four bytes through
 * FUN_00487c90.
 * ===================================================================== */
void FUN_00487ca4(void *param_1, uint32_t param_2)
{
    FUN_00487c90(param_1, param_2 >> 0x18);
    FUN_00487c90(param_1, (param_2 & 0xff0000) >> 0x10);
    FUN_00487c90(param_1, (param_2 & 0xff00) >> 8);
    FUN_00487c90(param_1, param_2);
    return;
}

/* =====================================================================
 * FUN_00487c08 @ 0x00487c08 (body 0x00487c08-0x00487c48, 65 B): deflate
 * the scratch stream *param_2 into *param_1 — save the source position
 * (FUN_0041dd40), seek to 0 (FUN_0041dd60), read the size (the stream
 * vtable slot 0; eax only, the caller sign-extends through cdq), then
 * the chunked copy FUN_0041dfdc and the seek back (FUN_0041dd60).
 * ===================================================================== */
void FUN_00487c08(uint32_t *param_1, uint32_t *param_2)
{
    int32_t iVar1;

    FUN_0041dd40(param_2);
    FUN_0041dd60(param_2);
    iVar1 = (*(eax_fn *)(**(int32_t **)param_2))();
    FUN_0041dfdc(*param_1, param_2, (uint32_t)iVar1, (uint32_t)iVar1,
                 (int32_t)((uint32_t)iVar1 >> 0x1f));
    FUN_0041dd60(param_2);
    return;
}

/* =====================================================================
 * FUN_00487bc8 @ 0x00487bc8 (body 0x00487bc8-0x00487c05, 62 B): the
 * CRC-32 — seed 0xffffffff, run the DAT_0058cdf0 table over the
 * stream's payload (the vtable slot 0 size, the data pointer at +4)
 * and return the complement.
 * ===================================================================== */
uint32_t FUN_00487bc8(uint32_t *param_1)
{
    int32_t iVar1;
    uint32_t uVar2;
    uint8_t *pbVar3;

    uVar2 = 0xffffffff;
    pbVar3 = (uint8_t *)param_1[1];
    iVar1 = (*(eax_fn *)(**(int32_t **)param_1))();
    if (-1 < iVar1 + -1) {
        do {
            uVar2 = DAT_0058cdf0[((uint32_t)*pbVar3 ^ uVar2 & 0xff)] ^ uVar2 >> 8;
            pbVar3 = pbVar3 + 1;
            iVar1 = iVar1 + -1;
        } while (iVar1 != 0);
    }
    return ~uVar2;
}

/* =====================================================================
 * FUN_00487b8c @ 0x00487b8c (body 0x00487b8c-0x00487bc6, 59 B): pack
 * both colours (the dl=0xff byte of FUN_004875a4) and re-seed the CRC
 * register through FUN_00487600. The decompile renders the
 * FUN_004875a4 calls with trailing stack slots (param_3..param_5) and
 * gives FUN_00487ac0 two register args; the disassembly
 * (0x00487b96-0x00487bb0) shows those slots are pushed junk the
 * callees never read, so the calls use the consumed arity.
 * ===================================================================== */
void FUN_00487b8c(uint32_t param_1, uint32_t param_2, uint32_t param_3,
                  uint32_t param_4, uint32_t param_5)
{
    uint32_t uVar1;
    uint32_t uVar2;

    uVar1 = FUN_004875a4(param_2, 0xff);       /* decompile adds param_3..param_5 */
    uVar2 = FUN_004875a4(param_1, 0xff);
    uVar1 = FUN_00487ac0();                    /* decompile adds (uVar2, uVar1) */
    FUN_00487600(uVar1);
    (void)uVar2;
    (void)param_3;
    (void)param_4;
    (void)param_5;
    return;
}

/* =====================================================================
 * FUN_00487c4c @ 0x00487c4c (body 0x00487c4c-0x00487c8c, 65 B): copy
 * the scratch stream into the output — save/seek the source
 * (FUN_0041dd40/FUN_0041dd60), the mode-2 copy FUN_0047b0cc, then
 * seek both back (FUN_0041dd60).
 * ===================================================================== */
void FUN_00487c4c(uint32_t *param_1, uint32_t *param_2)
{
    FUN_0041dd40(param_2);
    FUN_0041dd60(param_2);
    FUN_0047b0cc(param_2, param_1, 2);
    FUN_0041dd60(param_1);
    FUN_0041dd60(param_2);
    return;
}

/* =====================================================================
 * FUN_0048814c @ 0x0048814c (body 0x0048814c-0x0048818f, 68 B): build
 * the grid canvas — when param_2 is set construct a temporary instance
 * through FUN_00404d54 (its ecx/dl register outs are consumed), clear
 * the +4/+8/+0xc fields, run the FUN_0048851c init and release the
 * temporary through FUN_00404dac when owned.
 * ===================================================================== */
int32_t FUN_0048814c(int32_t param_1, char param_2, uint32_t param_3)
{
    int32_t extraout_ECX;
    uint8_t extraout_DL;
    char cVar1;

    cVar1 = '\0';
    if (param_2 != '\0') {
        param_1 = FUN_00404d54(&extraout_ECX, &extraout_DL);
        param_3 = (uint32_t)extraout_ECX;
        cVar1 = (char)extraout_DL;
    }
    *(uint32_t *)(param_1 + 4) = 0;
    *(uint32_t *)(param_1 + 8) = 0;
    *(uint32_t *)(param_1 + 0xc) = 0;
    FUN_0048851c(param_1, param_3);
    if (cVar1 != '\0') {
        FUN_00404dac(param_1);
    }
    return param_1;
}

/* =====================================================================
 * FUN_004888a0 @ 0x004888a0 (body 0x004888a0-0x004888e1, 66 B): the
 * grid-save wrapper — AddRef the filename (FUN_00405de8), save through
 * FUN_00487ee0 inside the FS:[0] frame, then release the reference
 * through FUN_00405934.
 * ===================================================================== */
void FUN_004888a0(uint32_t param_1, void *param_2)
{
    code *pcVar1;
    int32_t fs_parent = 0;
    void **in_FS_OFFSET = (void **)&fs_parent;
    uint32_t uStack_18;
    code *pcStack_14;
    code *pcStack_10;
    void *local_8;

    pcStack_10 = (code *)0x4888b2;
    local_8 = param_2;
    FUN_00405de8(param_2);
    pcStack_14 = thunk_FUN_004051c4;
    uStack_18 = (uint32_t)(uintptr_t)*in_FS_OFFSET;
    *in_FS_OFFSET = &uStack_18;
    pcStack_10 = (code *)&local_8;             /* decompile: &stack0xfffffffc */
    FUN_00487ee0((int32_t)param_1, local_8);
    pcVar1 = pcStack_10;
    *in_FS_OFFSET = (void *)(uintptr_t)uStack_18;
    pcStack_10 = (code *)orphan_004888e9;
    pcStack_14 = (code *)0x4888e1;
    FUN_00405934(&local_8, uStack_18, pcVar1);
    return;
}
