/* w6_render_leaves's engine-state definitions (each cites its data.csv row;
 * the twin's values are the placeholders the other waves also use — the
 * owning waves bind them at boot). */
#include <stdint.h>

int32_t  DAT_0058d2fc;   /* 0x0058d2fc: the texture-page object   */
int8_t   DAT_0058d300;   /* 0x0058d300: the video-mode flag       */
int8_t   DAT_0058d304;   /* 0x0058d304: the resize flag           */
int8_t   DAT_0058d308;   /* 0x0058d308: the fullscreen override   */
int8_t   DAT_0058d30c;   /* 0x0058d30c: the windowed flag         */
int32_t  DAT_0058d310;   /* 0x0058d310: the x indent              */
int32_t  DAT_0058d314;   /* 0x0058d314: the y indent              */
int32_t  DAT_0058d318;   /* 0x0058d318: 640, the max page width   */
int32_t  DAT_0058d31c;   /* 0x0058d31c: 480, the max page height  */
int32_t  DAT_0058d320;   /* 0x0058d320: 640, the page width       */
int32_t  DAT_0058d324;   /* 0x0058d324: 480, the page height      */
uint64_t DAT_0058d328;   /* 0x0058d328: the last page ratio (low+high) */
uint32_t DAT_0058d32c;
int8_t   DAT_0058d330;   /* 0x0058d330: the video-mode-busy flag  */
int32_t  DAT_0058d3d0;   /* 0x0058d3d0: the layer count           */
/* 0x00593904: the drawing-surface table — 32 entries of 0x50 bytes, as
 * the runner's FUN_0049b8b4/FUN_0049b984 readers index it. */
uint8_t DAT_00593904[32 * 0x50];
int32_t DAT_0058d33c;   /* 0x0058d33c: number of registered surfaces */
int32_t *DAT_006c7320;   /* 0x006c7320: the layer-table pointer   */
uint32_t DAT_006c7324;   /* 0x006c7324..0x006c7380: the vertex stream */
uint32_t DAT_006c7328;
uint32_t DAT_006c732c;
uint32_t DAT_006c7330;
uint32_t DAT_006c7334;
uint32_t DAT_006c7338;
uint32_t DAT_006c733c;
uint32_t DAT_006c7340;
uint32_t DAT_006c7344;
uint32_t DAT_006c7348;
uint32_t DAT_006c734c;
uint32_t DAT_006c7350;
uint32_t DAT_006c7354;
uint32_t DAT_006c7358;
uint32_t DAT_006c735c;
uint32_t DAT_006c7360;
uint32_t DAT_006c7364;
uint32_t DAT_006c7368;
uint32_t DAT_006c736c;
uint32_t DAT_006c7370;
uint32_t DAT_006c7374;
uint32_t DAT_006c7378;
uint32_t DAT_006c737c;
uint32_t DAT_006c7380;
void *PTR_DAT_004a2f88;   /* 0x004a2f88: the layer nil-filler      */
void *PTR_DAT_0058f580;   /* 0x0058f580: the D3DX surface loader   */
void *PTR_DAT_0058f820;   /* 0x0058f820: the D3DX texture creator  */
/* 0x0058d360: the layer z value. PTR_DAT_0058f904 is a static pointer to
 * it in the runner (data.csv: 0058f904 -> 0058d360); leaving it null made
 * every transcribed vertex writer that reads *PTR_DAT_0058f904 crash. */
uint8_t DAT_0058d35c;
double DAT_0058d360;
void *PTR_DAT_0058f904 = &DAT_0058d360;
void *PTR_DAT_0058fbe4;   /* 0x0058fbe4: the D3D device            */
void *PTR_DAT_0058fc14;   /* 0x0058fc14: the D3DX texture-create hook */
int32_t FUN_004a3364(int32_t id) { (void)id; return 0; }   /* 0x004a3364 */
int32_t FUN_00403444(void) { return 0; }                    /* 0x00403444 */
int32_t FUN_00403454(void) { return 0; }                    /* 0x00403454 */
int32_t FUN_004069fc(void) { return 0; }                    /* 0x004069fc */
int32_t *FUN_00407610(int32_t *p) { return p; }             /* 0x00407610 */
void FUN_00407684(int32_t *p) { (void)p; }                  /* 0x00407684 */
int32_t FUN_00453080(int32_t *obj) { (void)obj; return 0; } /* 0x00453080 */
/* FUN_00468c8c/FUN_00468cac: the real transcriptions live in w10_tail_b.c. */
void FUN_00469cb4(int32_t obj, int8_t flag) { (void)obj; (void)flag; } /* 0x00469cb4 */
