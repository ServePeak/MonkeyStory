
/* test_save.c - the M7 save/load round-trip harness.
 *
 * The room buffer is laid out with EXPLICIT offsets matching the
 * 32-bit layout FUN_004aea0c reads (the twin compiles 64-bit, so the
 * pointer slots are uint32_t handles the harness resolves through its
 * own table). Each field cites its decompiled offset. */
#include <stdio.h>
#include <string.h>
#include <stdlib.h>

int32_t  FUN_00406d64(void *list);
void    *FUN_00404a00(void *vmt, int32_t flag);
void     FUN_00404a30(void *stream);
void     FUN_0041dfa4(void *stream, const void *p, int32_t n);
void     FUN_004813d0(void *stream, uint32_t v);
void     FUN_004813e4(void *stream, double v);
void     FUN_004814a8(void *stream, uint8_t b);
void     FUN_0048140c(void *stream, const char *p);
void     FUN_00525b44(void *stream);
void     FUN_004a8c44(void *globals, void *stream);
void     FUN_004a8bc4(void *stream, void *value);
void     FUN_004aea0c(void *room, void *stream);
void     FUN_004ab990(void *instance, void *stream);
void     FUN_004e5b10(void *filename);
void     FUN_004e58c5(void *stream);
void     FUN_00406f20(void **slot, void *filler, int32_t dims, int32_t count);
void    *twin_stream_from_file(const char *path);

/* The engine-state globals the save path reads (globals.c). */
extern void *PTR_DAT_0058f764;  /* game id          */
extern void *PTR_DAT_0058f408;  /* room index       */
extern void *PTR_DAT_0058f43c;  /* transition kind  */
extern void *PTR_DAT_0058f800;  /* score            */
extern void *PTR_DAT_0058f56c;  /* lives            */
extern void *PTR_DAT_0058f5fc;  /* health           */
extern void *PTR_DAT_0058f838;  /* uninterpreted    */
extern void *PTR_DAT_0058f468;  /* frame counter    */
extern void *PTR_DAT_0058f984;  /* draw flag        */
extern void *PTR_DAT_0058f8a4;  /* secure mode      */
extern void *PTR_DAT_0058f5f8;  /* the rooms list   */
extern void *PTR_DAT_0058f948;  /* trailing dword 1 */
extern void *PTR_DAT_0058f4b8;  /* trailing dword 2 */
extern void *PTR_DAT_004af9d8;  /* the list-fill default (RTTI) */
extern void *PTR_DAT_005259e8;  /* byte-list filler RTTI (globals block) */
extern void *PTR_DAT_0058f124;  /* the globals table */
extern void *PTR_DAT_0058fac4;  /* the current-room pointer */
extern void *PTR_DAT_006d2a6c;  /* the bools array (globals writer) */
extern uint8_t *DAT_006d2a6c;   /* the same array (FUN_00525ba4's slot) */

static int failures;

static void check(const char *what, double want, double got)
{
    if (want != got) {
        printf("FAIL %s: want %g got %g\n", what, want, got);
        failures++;
    }
}

/* The background object: bool +4, bool +5, dword +8, double +0x10,
 * double +0x18 (the 32-bit layout; explicit padding). */
struct bg_obj {
    uint8_t  vis;          /* +0x00 */
    uint8_t  fg;           /* +0x01 */
    uint8_t  pad0[2];      /* +0x02 */
    uint32_t idx;          /* +0x04 */
    uint8_t  pad1[4];      /* +0x08: the double's alignment */
    double   x;            /* +0x10 */
    double   y;            /* +0x18 */
};

/* The room buffer, laid out at the decompile's offsets (32-bit). */
static uint8_t *room;   /* malloc'd: the load path frees the old rooms */

/* The offset constants (each cites its decompiled read). */
#define R_VERSION 0x00
#define R_NAME    0x04
#define R_F0C     0x0c
#define R_F10     0x10
#define R_BG      0x20   /* the backgrounds' pointer table, 8 x u32 */
#define R_TVIS    0x40   /* the tiles' visibility byte              */
#define R_TTAB    0x44   /* the tiles' pointer table, 8 x u32       */
#define R_F68     0x68
#define R_F6C     0x6c
#define R_F70     0x70
#define R_F74     0x74
#define R_F88     0x88
#define R_F8C     0x8c

/* The handle table: the harness resolves a uint32_t handle to the
 * object behind it (the twin is 64-bit; the buffer's handles are the
 * table's indexes). */
static struct bg_obj  bgs[8];
static struct { uint8_t vis; uint32_t idx; double x; } tiles[8];
static void *handles[16];

static void *resolve(uint32_t h)
{
    return (h < 16) ? handles[h] : 0;
}

static void put32(uint8_t *p, uint32_t off, uint32_t v)
{
    memcpy(p + off, &v, 4);
}

static uint32_t get32(const uint8_t *p, uint32_t off)
{
    uint32_t v;
    memcpy(&v, p + off, 4);
    return v;
}

static void putstr(uint8_t *p, uint32_t off, const char *s)
{
    /* Delphi strings: the length in the dword before the data. */
    uint32_t n = (uint32_t)strlen(s);
    char *slot = (char *)(p + off);
    *(uint32_t *)slot = n;
    memcpy(slot + 4, s, n);
    /* The pointer slot at +4 holds the string's offset (the harness
     * reads through the buffer). */
}

int main(void)
{
    fprintf(stderr, "first line: rooms_type will be probed\n");

    room = calloc(1, 0x100);
    for (int i = 0; i < 8; i++) {
        bgs[i].vis = (uint8_t)(i < 2);
        bgs[i].fg = 0;
        bgs[i].idx = 100 + (uint32_t)i;
        bgs[i].x = 1.0 * i;
        bgs[i].y = 2.0 * i;
        handles[i] = &bgs[i];
        tiles[i].vis = (uint8_t)(i < 3);
        tiles[i].idx = 200 + (uint32_t)i;
        tiles[i].x = 3.0 * i;
        handles[8 + i] = &tiles[i];
    }

    /* The room's name as a Delphi string: the length header at -4. */
    static char name_buf[16] = { 5, 0, 0, 0, 'i', 'n', 't', 'r', 'o', 0 };
    put32(room, R_NAME, (uint32_t)(uintptr_t)(name_buf + 4));

    /* The room's fields, each at its decompiled offset. */
    put32(room, R_VERSION, 0x21c);
    put32(room, R_F0C, 640);
    put32(room, R_F10, 480);
    for (int i = 0; i < 8; i++)
        put32(room, R_BG + i * 4, (uint32_t)i);        /* handles 0-7 */
    *(uint8_t *)(room + R_TVIS) = 1;
    for (int i = 0; i < 8; i++)
        put32(room, R_TTAB + i * 4, (uint32_t)(8 + i)); /* handles 8-15 */
    put32(room, R_F68, 0);
    put32(room, R_F88, 0);

    /* Wire the engine-state pointers. */
    static uint32_t game_id = 0x539, room_index = 7, transition = 1;
    static uint32_t score = 12345, lives = 3, unknown = 0, frame = 1048576;
    static uint8_t draw_flag = 1, secure = 0;
    static double health = 87.5;
    static uint32_t trailing1 = 777, trailing2 = 888;

    PTR_DAT_0058f764 = &game_id;
    PTR_DAT_0058f408 = &room_index;
    PTR_DAT_0058f43c = &transition;
    /* The rooms list's element-type RTTI (Delphi DynArrayTypeInfo):
     * +0 kind, +1 nameLen, +2 elSize, +6 elType (nil = simple). The
     * resize walks this block; PTR_DAT_004af9d8 points at it. */
    /* The rooms list's element-type RTTI (Delphi DynArrayTypeInfo):
     * +0 kind, +1 nameLen, +2 elSize (4: the pointer), +6 elType
     * (nil = simple). The resize walks this block. */
    static uint8_t rooms_type[16] = { 0, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0 };
    PTR_DAT_004af9d8 = rooms_type;
    /* FUN_00525ba4 grows the bools array through FUN_00406f20 with the
     * runner's byte-list typeinfo. A NULL filler made the resize recurse
     * with a zero elType and fault on the first byte of the walk. */
    static uint8_t byte_type[16] = { 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0 };
    PTR_DAT_005259e8 = byte_type;
    PTR_DAT_0058f948 = &trailing1;
    PTR_DAT_0058f4b8 = &trailing2;
    PTR_DAT_0058f800 = &score;
    PTR_DAT_0058f56c = &lives;
    PTR_DAT_0058f5fc = &health;
    PTR_DAT_0058f838 = &unknown;
    PTR_DAT_0058f468 = &frame;
    PTR_DAT_0058f984 = &draw_flag;
    PTR_DAT_0058f8a4 = &secure;

    /* The globals table: FUN_004a8c44 reads the count at +8 before
     * the head at +4, so an empty table ({pad, pad, 0}) is safe. */
    static struct { void *pad; void *pad2; uint32_t count; } globals_table;
    PTR_DAT_0058f124 = &globals_table;
    /* FUN_004e59cf writes the current-room pointer here after the load. */
    static void *current_room_slot;
    PTR_DAT_0058fac4 = &current_room_slot;
    /* The rooms list rides the runner's TList convention: the element
     * pointer is at +0, the count in the dword at -4. */
    /* The rooms list, built through the twin's own list API — the
     * resize the runner's boot uses (FUN_00406f20: slot, filler RTTI,
     * dims, count). The save path's PTR_DAT_0058f5f8 points at the
     * slot that holds the array; the resize on load grows it for
     * real. */
    /* The runner keeps the dynarray count in the dword before the slot
     * array. The harness loads room index 7, so the saved list must carry
     * at least eight slots — with a NULL/empty list the save wrote count 0
     * and the load indexed past the end of the resized array. */
    /* The count dword sits immediately before an 8-byte-aligned slot array,
     * so it is the high half of the first uint64, not the whole word. */
    static uint64_t rooms_block[10] = { 0, 0, 0, 0, 0, 0, 0, 0, 0, 0 };
    static void *rooms_slot = (void *)((uint8_t *)rooms_block + 8);
    ((uint32_t *)rooms_block)[1] = 8;
    PTR_DAT_0058f5f8 = &rooms_slot;
    /* The bools' array and the rooms list ride the runner's list
     * convention: the count is the dword BEFORE the element pointer
     * (FUN_00406d64 reads list[-1]). One block per list so the header
     * is adjacent by construction. */
    static uint32_t bools_block[2] = { 0, 0 };   /* [0]=count, [1]=data */
    /* FUN_00525ba4 resizes DAT_006d2a6c; the globals writer reads
     * PTR_DAT_006d2a6c. They are separate twin globals, so the harness
     * must initialise both or the resize starts from a NULL list. */
    DAT_006d2a6c = (uint8_t *)&bools_block[1];
    PTR_DAT_006d2a6c = &bools_block[1];

    fprintf(stderr, "rtti=%p room=%p slotslot=%p\n", (void*)PTR_DAT_004af9d8, (void*)room, (void*)PTR_DAT_0058f5f8);

    /* --- save ------------------------------------------------------- */
    FUN_004e5b10("twin.msav");

    /* --- mutate, then load ------------------------------------------ */
    score = 0; lives = 0; health = 0.0; frame = 0; room_index = 99;
    FUN_004e58c5(twin_stream_from_file("twin.msav"));

    check("room index", 7.0, (double)*(uint32_t *)PTR_DAT_0058f408);
    check("score", 12345.0, (double)*(uint32_t *)PTR_DAT_0058f800);
    check("lives", 3.0, (double)*(uint32_t *)PTR_DAT_0058f56c);
    check("health", 87.5, *(double *)PTR_DAT_0058f5fc);
    check("frame", 1048576.0, (double)*(uint32_t *)PTR_DAT_0058f468);
    check("game id", 1337.0, (double)*(uint32_t *)PTR_DAT_0058f764);

    if (failures == 0) {
        printf("all save/load round-trip checks passed\n");
        return 0;
    }
    printf("%d check(s) failed\n", failures);
    return 1;
}
