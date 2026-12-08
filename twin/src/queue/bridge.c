/* bridge.c — the DnD wave's engine-side seam.
 *
 * The transcribed DnD core calls into the engine through these; the
 * real implementations are the loader's (FUN_00403498 = the step
 * counter, FUN_004afcbc = the instance count) and the runner-error
 * context accessors. The twin links them here until the engine wave
 * lands; each stub cites the decompiled function whose behavior it
 * will carry.
 */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* The runner-error context accessors: FUN_0053ee54's decompile reads
 * the code object from the context; the twin's context shape carries
 * it at offset 0. */
void *twin_ctx_code(void *ctx) { (void)ctx; return 0; }
const char *twin_code_source(void *code) { (void)code; return 0; }

/* --- the DnD wave's remaining engine seam --------------------------- */
/* Each cites its decompiled source; the bodies are the owning waves'.
 * The signatures are the decompile's (Ghidra's undefined4 → int where
 * the use is arithmetic, void* where pointer-ish). */
void FUN_00406418(int a, int b) { (void)a; (void)b; }                  /* 0x00406418 */
void FUN_00406448(void *a, char *b, int c) { (void)a; (void)b; (void)c; } /* 0x00406448 */
int  FUN_004064e8(int a, int b) { (void)a; (void)b; return 0; }        /* 0x004064e8 */
int  FUN_00406534(int a, char *b, int c) { (void)a; (void)b; (void)c; return 0; } /* 0x00406534 */  /* 0x0040674c */
int  FUN_004aeeb4(int a, int b) { (void)a; (void)b; return 0; }        /* 0x004aeeb4 */
int  FUN_004b1040(int a, int b) { (void)a; (void)b; return 0; }        /* 0x004b1040 */
int  FUN_004b16b4(int a) { (void)a; return 0; }                        /* 0x004b16b4 */
void FUN_0051da48(int a, void *b, void *c, char *d, void *e) { (void)a;(void)b;(void)c;(void)d;(void)e; } /* 0x0051da48 */
int  FUN_00528cbc(void) { return 0; }                                  /* 0x00528cbc */
void FUN_005290fc(int a, void *b, void *c, void *d) { (void)a;(void)b;(void)c;(void)d; } /* 0x005290fc */
void FUN_005295dc(void *a, void *b, int c) { (void)a; (void)b; (void)c; } /* 0x005295dc */
/* FUN_005297ac: the real transcription lives in w8_gml_a.c. */
void FUN_0053f44c(void *a, void *b) { (void)a; (void)b; }              /* 0x0053f44c */

/* --- the Delphi string/list layer's seam (the owning wave completes
 * these; each cites its decompiled function) --- */                                   /* 0x00405934 */                          /* 0x00405bf4 */        /* 0x00405d44 */                                      /* 0x00405de8 */
/* FUN_00405df8 @ 0x00405df8 (11 B): the runner's "non-null string"
 * helper. A NULL name is replaced by its own tail sentinel.
 * (0x00406d64/0x00406f20 are nearby call sites, not this body.) */
static char DAT_00405dfd = 0;
void *FUN_00405df8(void *s) {
    return s != 0 ? s : &DAT_00405dfd;
}
int  FUN_0041b260(void *a, void *b) { (void)a; (void)b; return 0; }        /* 0x0041b260 */                            /* 0x004afcc4 */                            /* 0x004afdb0 */
/* FUN_0040360c: the real transcription lives in w7_collision_a.c. */
int  FUN_00403b50(void *a) { (void)a; return 0; }                          /* 0x00403b50 */
void *PTR_DAT_004ad468;   /* 0x004ad468 */
void *PTR_DAT_004ad48c;   /* 0x004ad48c */
void *PTR_DAT_004ad4b0;   /* 0x004ad4b0 */
void *PTR_PTR_0058fa78;   /* 0x0058fa78 */

int32_t FUN_00403498(void) { return 1; }

/* Restored: strings.c's real implementations replace these only where
 * they exist; these two remain the seam (the decompile's signatures). */
void FUN_00405934(void *a) { (void)a; }
void FUN_00405de8(int a) { (void)a; }

/* Wave5Save's engine seam (each cites its decompiled source). */
/* --- the save stream (M7): the CStream over a growable byte buffer ----
 *
 * The decompile's TStream (PTR_vmt_CStream_0048127c → 0x004812c8) is a
 * Delphi object whose vtable slot +0x10 is WriteBuffer. The twin's
 * host implementation keeps the same shape: the object's first dword
 * is the vtable pointer, the write slot appends. FUN_0041dfa4's
 * decompile (the write-through with the EWriteError raise) becomes a
 * plain append; the twin's buffer cannot fail. */

struct twin_stream {
    void     *vmt;      /* the object's first dword: the vtable       */
    uint8_t  *buf;      /* the growable byte buffer                   */
    uint32_t  len;      /* bytes written so far                       */
    uint32_t  cap;      /* the buffer's capacity                      */
};

static void twin_stream_write(void *self, const void *p, uint32_t n) {
    struct twin_stream *s = self;
    if (s->len + n > s->cap) {
        uint32_t cap = s->cap ? s->cap : 256;
        while (cap < s->len + n) cap *= 2;
        s->buf = realloc(s->buf, cap);
        s->cap = cap;
    }
    memcpy(s->buf + s->len, p, n);
    s->len += n;
}

/* FUN_0041dfa4 (0x0041dfa4-0x0041dfda, 55 B): WriteBuffer — the vtable
 * write at +0x10, the EWriteError raise on a short write. The twin's
 * buffer write cannot come up short. */
void FUN_0041dfa4(void *stream, const void *p, int32_t n) {
    if (n != 0) {
        twin_stream_write(stream, p, (uint32_t)n);
    }
}

/* FUN_00404a00 (0x00404a00): construct the CStream. The twin returns a
 * twin_stream whose vmt is the CStream vmt slot table below. */
void *FUN_00404a00(void *vmt, int32_t flag) {
    (void)vmt; (void)flag; /* the twin's vmt carries no code slots */
    struct twin_stream *s = calloc(1, sizeof(*s));
    return s;
}

/* FUN_00404a30 (0x00404a30): destroy the stream. */
void FUN_00404a30(void *stream) {
    free(((struct twin_stream *)stream)->buf);
    free(stream);
}

/* FUN_0041e45c (0x0041e45c): flush the stream to the named file. */
void FUN_0041e45c(void *stream, void *filename) {
    struct twin_stream *s = stream;
    FILE *f = fopen((const char *)filename, "wb");
    if (f) {
        fwrite(s->buf, 1, s->len, f);
        fclose(f);
    }
}

/* --- the typed write/read primitives (each cites its decompile) ------ */

/* FUN_004813d0 (0x004813d0-0x004813e1, 18 B): write one dword. */
void FUN_004813d0(void *stream, uint32_t v) {
    FUN_0041dfa4(stream, &v, 4);
}

/* FUN_004813e4 (0x004813e4-0x00481408, 37 B): write one 8-byte double. */
void FUN_004813e4(void *stream, double v) {
    FUN_0041dfa4(stream, &v, 8);
}

/* FUN_004814a8 (0x004814a8-0x004814bc, 21 B): write one bool as a
 * dword, masked to the low 7 bits. */
void FUN_004814a8(void *stream, uint8_t b) {
    uint32_t v = b & 0x7f;
    FUN_0041dfa4(stream, &v, 4);
}

/* FUN_0048140c: the real transcription lives in w8_data_formats_a.c. */

/* FUN_004812f0 (0x004812f0): read one dword. */
uint32_t FUN_004812f0(void *stream) {
    struct twin_stream *s = stream;
    /* The reader's decompile reads through the same stream; the twin's
     * read cursor rides the buffer. The save.c reader sets the
     * position through this helper's caller; the twin's read position
     * is the stream's len while reading (the harness reopens the
     * buffer). The simplest faithful read: take 4 bytes at the cursor
     * the harness set (s->cap doubles as the read cursor after a
     * reopen). */
    uint32_t v = 0;
    if (s->len + 4 <= s->cap) {
        memcpy(&v, s->buf + s->len, 4);
        s->len += 4;
    }
    return v;
}

/* FUN_00481304 (0x00481304-0x004813b8): read one 8-byte double (ST0). */
double FUN_00481304(void *stream) {
    struct twin_stream *s = stream;
    double v = 0;
    if (s->len + 8 <= s->cap) {
        memcpy(&v, s->buf + s->len, 8);
        s->len += 8;
    }
    return v;
}

/* FUN_004813b8 (0x004813b8-0x004813ec, 39 B): read one dword, keep
 * only the low byte (the reader's bool). */
uint8_t FUN_004813b8(void *stream) {
    return (uint8_t)FUN_004812f0(stream);
}

/* twin_stream_from_file — the loader's open: the file's bytes behind a
 * twin_stream (the read cursor at 0). The harness drives game_load
 * through it. */
void *twin_stream_from_file(const char *path)
{
    FILE *f = fopen(path, "rb");
    if (!f) return 0;
    fseek(f, 0, SEEK_END);
    long n = ftell(f);
    fseek(f, 0, SEEK_SET);
    struct twin_stream *s = calloc(1, sizeof(*s));
    s->buf = malloc(n > 0 ? (size_t)n : 1);
    s->cap = (uint32_t)n;
    if (fread(s->buf, 1, (size_t)n, f) != (size_t)n) {
        fclose(f); free(s->buf); free(s);
        return 0;
    }
    fclose(f);
    return s;
}

/* FUN_00405c44: the strings layer's concat — NUL-terminated host
 * strings (the twin's strings.c convention; no Delphi header). The
 * destination receives a fresh heap block "a ++ b". */
void FUN_00405c44(void *dst, const char *a, const char *b) {
    size_t la = a ? strlen(a) : 0;
    size_t lb = b ? strlen(b) : 0;
    char *s = malloc(la + lb + 1);
    if (a) memcpy(s, a, la);
    if (b) memcpy(s + la, b, lb);
    s[la + lb] = 0;
    *(char **)dst = s;
}

/* FUN_00405f3c: Delphi string compare — 0 when equal. */
int32_t FUN_00405f3c(const char *a, const char *b) {
    return strcmp(a ? a : "", b ? b : "") == 0 ? 0 : 1;
}

/* The save/load wave's world-side seam (each cites its decompile). */
int  FUN_004ada00(int a, char b) { (void)a; (void)b; return 0; }   /* 0x004ada00 */
/* FUN_004ae4dc: the real transcription lives in w7_collision_a.c. */

/* The globals table (DAT_0058f124) and the bool array (DAT_006d2a6c):
 * defined in globals.c; the globals block writer reads them. */
extern void *PTR_DAT_0058f124;
extern void *PTR_DAT_006d2a6c;
void FUN_004aea0c(void *room, void *stream);              /* 0x004aea0c */
void FUN_004bf774(void) { }                                        /* 0x004bf774 */
void FUN_004e5d00(void) { }                                        /* 0x004e5d00 */
/* FUN_00525b44 @ 0x00525b44 (body 0x00525b44-0x00525ba0, 93 B): the
 * globals block — the magic 700, then the globals list
 * (FUN_004a8c44's transcription below), then the bool flags' count
 * (DAT_006d2a6c's length) and that many bool bytes. The twin's globals
 * are the harness's (globals.c); the runner's DAT_0058f124 list and
 * DAT_006d2a6c bool array ride the globals wave's state. */
void FUN_004a8c44(void *globals, void *stream);
extern int32_t FUN_00406d64(void *list);   /* 0x00406d64: list length */

void FUN_00525b44(void *stream)
{
    int32_t n;

    FUN_004813d0(stream, 700);                                /* 0x00525b58 */
    FUN_004a8c44(PTR_DAT_0058f124, stream);                   /* 0x00525b5f */
    n = FUN_00406d64(PTR_DAT_006d2a6c);                       /* 0x00525b69 */
    FUN_004813d0(stream, (uint32_t)n);
    if (n - 1 >= 0) {                                         /* 0x00525b73: signed */
        int32_t i = 0;
        do {
            FUN_004814a8(stream, ((uint8_t *)PTR_DAT_006d2a6c)[i]); /* 0x00525b7e */
            i++;
            n--;
        } while (n != 0);
    }
}
/* FUN_00525ba4: the real transcription lives in w8_gml_a.c. */

/* FUN_004ab990 @ 0x004ab990 (body 0x004ab990-0x004abc95, 774 B): one
 * instance's saved state. The decompile's call sequence, verbatim: the
 * doubles ride ST0 (fields +0x10..+0x3c pair-wise per the assembly). */
void FUN_004ab990(void *instance, void *stream)
{
    int i1;
    int i2;

    FUN_004814a8(stream, *(uint8_t *)((char *)instance + 4));
    FUN_004813d0(stream, *(uint32_t *)((char *)instance + 8));
    FUN_004813e4(stream, *(double *)((char *)instance + 0x10));
    FUN_004813e4(stream, *(double *)((char *)instance + 0x18));
    FUN_004813e4(stream, *(double *)((char *)instance + 0x20));
    FUN_004813e4(stream, *(double *)((char *)instance + 0x28));
    FUN_004813e4(stream, *(double *)((char *)instance + 0x30));
    FUN_004813e4(stream, *(double *)((char *)instance + 0x38));
    FUN_004813d0(stream, *(uint32_t *)((char *)instance + 0x40));
    FUN_004813d0(stream, *(uint32_t *)((char *)instance + 0x44));
    FUN_004813d0(stream, *(uint32_t *)((char *)instance + 0xb8));
    FUN_004813d0(stream, *(uint32_t *)((char *)instance + 0xc0));
    FUN_004813d0(stream, *(uint32_t *)((char *)instance + 0xc4));
    FUN_004814a8(stream, *(uint8_t *)((char *)instance + 200));
    FUN_004814a8(stream, *(uint8_t *)((char *)instance + 0xc9));
    FUN_004814a8(stream, *(uint8_t *)((char *)instance + 0xca));
    i1 = 0;
    do {
        FUN_004813d0(stream, *(uint32_t *)((char *)instance + 0xd4 + i1 * 4));
        FUN_004813e4(stream, *(double *)((char *)instance + 0xd8 + i1 * 4));
        i1++;
    } while (i1 != 0xc);
    FUN_004814a8(stream, *(uint8_t *)((char *)instance + 0x108));
    FUN_004814a8(stream, *(uint8_t *)((char *)instance + 0x109));
    i2 = 0;
    do {
        FUN_004813d0(stream, *(uint32_t *)((char *)instance + 0x10c + i2 * 4));
        FUN_004813e4(stream, *(double *)((char *)instance + 0x110 + i2 * 4));
        i2++;
    } while (i2 != 0xc);
}

/* FUN_004a8c44 @ 0x004a8c44 (body 0x004a8c44-0x004a8d39, 246 B): the
 * globals list — magic 0x1b8, then per record (0x28-byte stride): the
 * record's id dword, its value (FUN_004a8bc4), and the element count
 * plus that many values. */
void FUN_004a8bc4(void *stream, void *value);
void FUN_0048140c(void *stream, const char *p);

void FUN_004a8c44(void *globals, void *stream)
{
    int32_t n;

    FUN_004813d0(stream, 0x1b8);                              /* 0x004a8c58 */
    n = (int32_t)*(uint32_t *)((char *)globals + 8);
    FUN_004813d0(stream, (uint32_t)n);                        /* 0x004a8c5e */
    if (n - 1 >= 0) {                                         /* signed */
        int32_t k = 0;
        do {
            uint8_t *rec = *(uint8_t **)((char *)globals + 4) + k * 0x28;
            FUN_004813d0(stream, *(uint32_t *)rec);           /* 0x004a8c74 */
            FUN_004a8bc4(stream, rec + 8);                    /* 0x004a8c7c */
            int32_t m = FUN_00406d64(*(void **)(rec + 32));
            FUN_004813d0(stream, (uint32_t)m);
            if (m - 1 >= 0) {                                 /* signed */
                int32_t j = 0;
                do {
                    FUN_004a8bc4(stream, *(void **)(rec + 32 + j * 4) + j * 0x18);
                    j++;
                    m--;
                } while (m != 0);
            }
            k++;
            n--;
        } while (n != 0);
    }
}

/* FUN_004a8bc4 @ 0x004a8bc4 (body 0x004a8bc4-0x004a8c33, 112 B): write
 * one tagged Value — the dword tag, the 8-byte double, the
 * length-prefixed string. */
void FUN_004a8bc4(void *stream, void *value)
{
    uint32_t tag = *(uint32_t *)((char *)value + 0);
    double  num  = *(double *)((char *)value + 8);
    char   *str  = *(char **)((char *)value + 0x14);
    uint32_t n   = str ? *(const uint32_t *)(str - 4) : 0;

    FUN_004813d0(stream, tag);
    FUN_004813e4(stream, num);
    FUN_0048140c(stream, str);
    (void)n;
}

/* The globals-table pointers the M7 writer reads (globals.c owns the
 * state; the harness fills them before a save). */
void *PTR_DAT_0058f124;
void *PTR_DAT_006d2a6c;

/* FUN_004aea0c @ 0x004aea0c (body 0x004aea0c-0x004aed82, 887 B): one
 * room's saved state. The ST0 double sites are the assembly's. */
void FUN_004ab990(void *instance, void *stream);

void FUN_004aea0c(void *room, void *stream)
{
    uint32_t i;

    FUN_004813d0(stream, 0x21c);                          /* room version */
    FUN_0048140c(stream, *(char **)(room + 4));           /* name string */
    FUN_004813d0(stream, *(uint32_t *)(room + 0xc));      /* dword +0xc */
    FUN_004813d0(stream, *(uint32_t *)(room + 0x10));     /* dword +0x10 */
    FUN_004813d0(stream, *(uint32_t *)(room + 8));        /* dword +8 */
    FUN_004814a8(stream, *(uint8_t *)(room + 0x14));      /* bool +0x14 */
    FUN_004813d0(stream, *(uint32_t *)(room + 0x18));     /* dword +0x18 */
    FUN_004814a8(stream, *(uint8_t *)(room + 0x1c));      /* bool +0x1c */
    FUN_0048140c(stream, *(char **)(room + 0x64));        /* string +0x64 */
    FUN_004813d0(stream, 8);                              /* background count */
    for (i = 0; i < 8; i++) {                             /* 0x004aea81 */
        uint8_t *bg = *(uint8_t **)(room + 0x20 + i * 4);
        FUN_004814a8(stream, bg[4]);                      /* 0x004aea85 */
        FUN_004814a8(stream, bg[5]);                      /* 0x004aea90 */
        FUN_004813d0(stream, *(uint32_t *)(bg + 8));      /* 0x004aea9b */
        FUN_004813e4(stream, *(double *)(bg + 0x10));     /* 0x004aeaad */
        FUN_004813e4(stream, *(double *)(bg + 0x18));     /* 0x004aeaba */
        FUN_004814a8(stream, bg[0x20]);                   /* 0x004aeabf */
        FUN_004814a8(stream, bg[0x21]);                   /* 0x004aeaca */
        FUN_004813e4(stream, *(double *)(bg + 0x38));     /* 0x004aeadd */
        FUN_004813e4(stream, *(double *)(bg + 0x40));     /* 0x004aeaea */
        FUN_004813d0(stream, *(uint32_t *)(bg + 0x48));   /* 0x004aeb09 */
    }
    FUN_004814a8(stream, *(uint8_t *)(room + 0x40));      /* 0x004aeb2a */
    FUN_004813d0(stream, 8);                              /* tile count */
    for (i = 0; i < 8; i++) {                             /* 0x004aeb43 */
        uint8_t *tile = *(uint8_t **)(room + 0x44 + i * 4);
        FUN_004814a8(stream, tile[4]);                    /* 0x004aeb47 */
        FUN_004813d0(stream, *(uint32_t *)(tile + 8));    /* 0x004aeb52 */
        FUN_004813d0(stream, *(uint32_t *)(tile + 0xc));  /* 0x004aeb5c */
        FUN_004813d0(stream, *(uint32_t *)(tile + 0x10)); /* 0x004aeb66 */
        FUN_004813d0(stream, *(uint32_t *)(tile + 0x14)); /* 0x004aeb70 */
        FUN_004813d0(stream, *(uint32_t *)(tile + 0x18)); /* 0x004aeb7a */
        FUN_004813d0(stream, *(uint32_t *)(tile + 0x1c)); /* 0x004aeb84 */
        FUN_004813d0(stream, *(uint32_t *)(tile + 0x20)); /* 0x004aeb8e */
        FUN_004813e4(stream, *(double *)(tile + 0x24));   /* 0x004aebaa */
        FUN_004813d0(stream, *(uint32_t *)(tile + 0x30)); /* 0x004aebaf */
        FUN_004813d0(stream, *(uint32_t *)(tile + 0x34)); /* 0x004aebb9 */
        FUN_004813d0(stream, *(uint32_t *)(tile + 0x38)); /* 0x004aebc3 */
        FUN_004813d0(stream, *(uint32_t *)(tile + 0x3c)); /* 0x004aebcd */
        FUN_004813d0(stream, *(uint32_t *)(tile + 0x40)); /* 0x004aebd7 */
        FUN_004813d0(stream, *(uint32_t *)(tile + 0x44)); /* 0x004aebdc */
        FUN_004813d0(stream, *(uint32_t *)(tile + 0x48)); /* 0x004aebe1 */
        FUN_004813d0(stream, *(uint32_t *)(tile + 0x4c)); /* 0x004aebe6 */
    }
    FUN_004813d0(stream, *(uint32_t *)(room + 0x68));     /* instance count */
    {
        uint32_t n = *(uint32_t *)(room + 0x68);
        void **tab = *(void ***)(room + 0x6c);
        for (i = 0; i < n; i++) {
            FUN_004ab990(tab[i], stream);                 /* 0x004aec0e */
        }
    }
    FUN_004813d0(stream, *(uint32_t *)(room + 0x70));     /* tile count */
    {
        uint32_t n = *(uint32_t *)(room + 0x70);
        void **tab = *(void ***)(room + 0x74);
        for (i = 0; i < n; i++) {
            FUN_004ab990(tab[i], stream);                 /* 0x004aec4f */
        }
    }
    FUN_004813d0(stream, *(uint32_t *)(room + 0x88));     /* the +0x88 count */
    {
        uint32_t n = *(uint32_t *)(room + 0x88);
        void **tab = *(void ***)(room + 0x8c);
        for (i = 0; i < n; i++) {
            FUN_004ab990(tab[i], stream);                 /* 0x004aec75 */
        }
    }
}
