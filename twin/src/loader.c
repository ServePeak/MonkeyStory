/* loader.c — the gamedata container walker, transcribed.
 *
 * FUN_00544fa0 (decompile/out/decompiled/00544fa0_FUN_00544fa0.c) is
 * the container walk this file mirrors; the header and preamble
 * offsets are the ones tools/unshuffle_inventory.py verifies against
 * MonkeyStoryv400.exe:
 *
 *   file offset 0x1E8480: u32 magic 0x0012D591, u32 version 0x320,
 *                         u32 0, u32 0x320 (FUN_004a7414's
 *                         cmp eax,0x12d591; FUN_00545620's version)
 *   0x1E8490:             three plain records, each u32 length plus
 *                         a zlib stream (or raw bytes): the game
 *                         settings blob, "D3DX8.dll", the bundled DLL
 *   0x22C32B:             FUN_00481884's preamble: skip_a, skip_b,
 *                         the 256-byte key, skip_b dwords again, the
 *                         payload length, the shuffled payload
 *   0x22CE6F..EOF:        the payload (49,650,613 bytes here)
 *
 * The decoded stream then reads (FUN_00544fa0's own order):
 *   u32 filler_dwords, that many dwords of filler
 *   u32 zero, u32 word, 16-byte serial
 *   extension packages (FUN_0051cf78, version 700, count 0 here)
 *   triggers           (FUN_0051a8d8, version 800, count 0 here)
 *   constants          (FUN_0051a72c, version 800, 6 name/value pairs)
 *   the 9 resource sections, each u32 version 0x320 + u32 count +
 *     count records, each FUN_004814fc's u32 stored length + zlib
 *     stream; the decoded record opens with u32 kind, then
 *     FUN_0048132c's length-prefixed name, then the body.
 *   A record whose kind dword is 0 is an empty slot (FUN_004813b8's
 *   `0 < local_4` is the runner's own test) and its decoded record is
 *   exactly four zero bytes — the sparse counts in
 *   decompile/notes/data-inventory.md's table.
 */
#include "loader.h"

#include "unshuffle.h"
#include "inflate.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <zlib.h>

/* Section framing (004870f0_FUN_004870f0.c and its seven siblings:
 * every section reader demands `version == 800`). */
#define TWIN_SECTION_VERSION 800u

/* Extension-package reader's range check (FUN_00515288):
 * `if ((699 < iVar8) && (iVar8 < 0x2bd))` — 700..0x2BC inclusive. */
#define TWIN_EXT_VERSION_MIN 700u
#define TWIN_EXT_VERSION_MAX 0x2BDu

/* A record's stored zlib stream never approaches 256 MB here; the cap
 * keeps a corrupt length from hanging the walker (the runner's own
 * FUN_0041dfdc caps its chunked copy at 0xf000 per chunk, so the
 * intent — never trust the stream past the file — is the same). */
#define TWIN_RECORD_MAX_STORED (256u * 1024 * 1024)

/* FUN_00544fa0's announce strings, in the order the sections load. */
static const char *const g_section_names[TWIN_SECTION_COUNT] = {
    "Loading sounds",       /* TWIN_SEC_SOUNDS      FUN_004870f0 */
    "Loading sprites",      /* TWIN_SEC_SPRITES     FUN_004a6200 */
    "Loading backgrounds",  /* TWIN_SEC_BACKGROUNDS FUN_004a7ad0 */
    "Loading paths",        /* TWIN_SEC_PATHS       FUN_004aa3b4 */
    "Loading scripts",      /* TWIN_SEC_SCRIPTS     FUN_00528dd8 */
    "Loading fonts",        /* TWIN_SEC_FONTS       FUN_0051a090 */
    "Loading time lines",   /* TWIN_SEC_TIMELINES   FUN_004b1488 */
    "Loading objects",      /* TWIN_SEC_OBJECTS     FUN_004afb34 */
    "Loading rooms",        /* TWIN_SEC_ROOMS       FUN_004b0938 */
};

/* --- stream helpers, mirroring the runner's vtable sites ----------- */

/* FUN_004812f0: read_dword. */
static uint32_t rd_dword(struct twin_stream *s) { return s->vt->read_dword(s); }

/* FUN_0041df6c: read n raw bytes. */
static void rd_bytes(struct twin_stream *s, uint8_t *dst, uint32_t n) {
    s->vt->read_bytes(s, dst, n);
}

/* FUN_0048132c: read a length-prefixed name into a heap buffer. */
static char *rd_name(struct twin_stream *s) {
    uint32_t n = rd_dword(s);
    char *name = malloc((size_t)n + 1);
    if (!name) return NULL;
    rd_bytes(s, (uint8_t *)name, n);
    name[n] = '\0';
    return name;
}

/* FUN_004814fc: read one record — u32 stored length + zlib stream —
 * returning the decoded bytes (the caller owns them; NULL on error).
 * The runner's FUN_0047b204 streams the decode; uncompress() needs an
 * output size, so the twin probes with the stream's own growth: start
 * at the stored length's 4x and grow until Z_OK or Z_BUF_ERROR. */
static uint8_t *rd_record(struct twin_stream *s, uint32_t *out_len) {
    uint32_t stored_len = rd_dword(s);
    if (stored_len == 0 || stored_len > TWIN_RECORD_MAX_STORED) return NULL;
    uint8_t *stored = malloc(stored_len);
    if (!stored) return NULL;
    rd_bytes(s, stored, stored_len);

    uLongf cap = (uLongf)stored_len * 4 + 4096;
    uint8_t *out = malloc(cap);
    if (!out) { free(stored); return NULL; }
    int rc;
    for (;;) {
        uLongf len = cap;
        rc = uncompress(out, &len, stored, stored_len);
        if (rc == Z_OK) { free(stored); if (out_len) *out_len = (uint32_t)len; return out; }
        if (rc != Z_BUF_ERROR) break;
        cap *= 2;
        uint8_t *grown = realloc(out, cap);
        if (!grown) break;
        out = grown;
    }
    free(out);
    free(stored);
    return NULL;
}

/* FUN_004813b8: `return 0 < local_4` — the runner's own empty-slot
 * test: the record's first decoded dword must be nonzero. */
static int record_is_real(const uint8_t *rec, uint32_t len) {
    uint32_t w = 0;
    if (len < 4) return 0;
    memcpy(&w, rec, 4);
    return w != 0;
}

/* Fill one twin_record from a decoded record buffer: the leading kind
 * dword, then FUN_0048132c's length-prefixed name. */
static twin_status fill_record(struct twin_record *r, uint32_t slot,
                               uint8_t *rec, uint32_t len) {
    uint32_t kind = 0;
    if (len < 8) return TWIN_E_BAD_MAGIC;
    memcpy(&kind, rec, 4);
    uint32_t name_len = 0;
    memcpy(&name_len, rec + 4, 4);
    if (name_len > len - 8) return TWIN_E_BAD_MAGIC;
    r->slot = slot;
    r->kind = kind;
    r->name = malloc((size_t)name_len + 1);
    if (!r->name) return TWIN_E_ALLOC;
    memcpy(r->name, rec + 8, name_len);
    r->name[name_len] = '\0';
    r->data = rec;
    r->data_len = len;
    r->body_off = 8 + name_len;
    return TWIN_OK;
}

/* --- the plain pre-preamble records -------------------------------- */

/* The three plain records between the header and FUN_00481884's
 * preamble (verified: 10826-byte settings blob, 9-byte "D3DX8.dll",
 * 267324-byte bundled DLL that decodes to 495616). The twin's open()
 * walks them to prove the framing before the unshuffle; the payloads
 * themselves are the runner's own business, not the loader's. */
static twin_status skip_plain_records(uint8_t *file, size_t *pos, size_t file_len) {
    for (uint32_t i = 0; i < 3; i++) {
        if (*pos + 4 > file_len) return TWIN_E_SHORT_READ;
        uint32_t len;
        memcpy(&len, file + *pos, 4);
        *pos += 4;
        if ((size_t)len > file_len - *pos) return TWIN_E_SHORT_READ;
        *pos += len;
    }
    return TWIN_OK;
}

/* --- the container walker ------------------------------------------ */

twin_status twin_gamedata_open(const char *exe_path, struct twin_gamedata **out) {
    *out = NULL;
    if (!exe_path || !out) { fprintf(stderr, "open fail at line-marker 1\n"); return TWIN_E_BAD_MAGIC; }

    struct twin_gamedata *g = calloc(1, sizeof(*g));
    if (!g) { fprintf(stderr, "open fail at line-marker 2\n"); return TWIN_E_ALLOC; }

    /* Load the file into the twin's space; the appended gamedata is
     * identity-mapped (mem.c), so file offsets work as addresses. */
    if (twin_mem_load(exe_path) != 0) { free(g); { fprintf(stderr, "open fail at line-marker 3\n"); return TWIN_E_BAD_MAGIC; } }
    uint8_t *file = twin_mem();
    size_t file_len = twin_mem_size();

    /* FUN_004a7414 / FUN_00545620: the header checks. */
    uint32_t magic = twin_r32(TWIN_HEADER_OFFSET);
    uint32_t version = twin_r32(TWIN_HEADER_OFFSET + 4);
    if (magic != TWIN_GAMEDATA_MAGIC) { twin_gamedata_close(g); { fprintf(stderr, "open fail at line-marker 4\n"); return TWIN_E_BAD_MAGIC; } }
    if (version != TWIN_FORMAT_VERSION) { twin_gamedata_close(g); { fprintf(stderr, "open fail at line-marker 5\n"); return TWIN_E_BAD_MAGIC; } }

    /* The three plain records, then FUN_00481884's preamble. */
    size_t pos = TWIN_HEADER_OFFSET + 16;  /* magic, version, 0, version */
    twin_status st = skip_plain_records(file, &pos, file_len);
#ifdef TWIN_LOADER_DEBUG
    fprintf(stderr, "loader: after plain records pos=0x%zx\n", pos);
#endif
    if (st != TWIN_OK) { twin_gamedata_close(g); return st; }

    /* FUN_00481884: twin_unshuffle() over everything from the preamble
     * to EOF; the decoded stream is the walker's input. */
    struct twin_stream *fs = twin_file_stream(file + pos, file_len - pos);
    struct twin_stream *dec = twin_unshuffle(fs);
    free(fs);
    if (!dec) { twin_gamedata_close(g); { fprintf(stderr, "open fail at line-marker 6\n"); return TWIN_E_BAD_MAGIC; } }

    /* FUN_00544fa0's preamble:
     *   u32 filler_dwords; skip that many dwords
     *   u32 zero_flag; u32 word; 16-byte serial          */
    g->filler_dwords = rd_dword(dec);
    fprintf(stderr, "filler_dwords=%u\n", g->filler_dwords);
    if (g->filler_dwords > (file_len / 4)) { twin_gamedata_close(g); { fprintf(stderr, "open fail at line-marker 7\n"); return TWIN_E_BAD_MAGIC; } }
    /* FUN_00544fa0 reads filler_dwords dwords; fs_skip's unit is the
     * dword (it multiplies by 4), so pass the count, not bytes. */
    dec->vt->skip(dec, g->filler_dwords * 4u); /* ms_skip advances BYTES */
    g->zero_dword = rd_dword(dec);
    g->word = rd_dword(dec);
    rd_bytes(dec, g->serial, 16);

    /* FUN_0051cf78: extension packages, version in [700, 0x2BD). */
    { uint32_t peek[6]; size_t save = dec->pos;
  for (int pi = 0; pi < 6; pi++) peek[pi] = rd_dword(dec);
  dec->pos = save;
  fprintf(stderr, "preamble tail dwords: %08x %08x %08x %08x %08x %08x\n",
          peek[0], peek[1], peek[2], peek[3], peek[4], peek[5]); }
    uint32_t ext_ver = rd_dword(dec);
    fprintf(stderr, "ext_ver=%u (0x%x)\n", ext_ver, ext_ver);
    if (ext_ver < TWIN_EXT_VERSION_MIN || ext_ver >= TWIN_EXT_VERSION_MAX) {
        twin_gamedata_close(g); { fprintf(stderr, "open fail at line-marker 8\n"); return TWIN_E_BAD_MAGIC; }
    }
    uint32_t ext_count = rd_dword(dec);
    for (uint32_t i = 0; i < ext_count; i++) {
        /* FUN_00515288's per-extension records; none in this build. */
        uint32_t rlen = 0;
        uint8_t *rec = rd_record(dec, &rlen);
        if (!rec) { twin_gamedata_close(g); { fprintf(stderr, "open fail at line-marker 9\n"); return TWIN_E_BAD_MAGIC; } }
        free(rec);
    }

    /* FUN_0051a8d8: triggers, version 800, each FUN_004814fc + parse
     * (FUN_0051c5d0). None in this build. */
    uint32_t trig_ver = rd_dword(dec);
    if (trig_ver != TWIN_SECTION_VERSION) { twin_gamedata_close(g); { fprintf(stderr, "open fail at line-marker 10\n"); return TWIN_E_BAD_MAGIC; } }
    uint32_t trig_count = rd_dword(dec);
    for (uint32_t i = 0; i < trig_count; i++) {
        uint32_t rlen = 0;
        uint8_t *rec = rd_record(dec, &rlen);
        if (!rec) { twin_gamedata_close(g); { fprintf(stderr, "open fail at line-marker 11\n"); return TWIN_E_BAD_MAGIC; } }
        free(rec);
    }

    /* FUN_0051a72c: constants, version 800, name/value pairs. */
    uint32_t const_ver = rd_dword(dec);
    if (const_ver != TWIN_SECTION_VERSION) { twin_gamedata_close(g); { fprintf(stderr, "open fail at line-marker 12\n"); return TWIN_E_BAD_MAGIC; } }
    uint32_t const_count = rd_dword(dec);
    for (uint32_t i = 0; i < const_count; i++) {
        char *k = rd_name(dec);
        char *v = rd_name(dec);
        if (!k || !v) { free(k); free(v); twin_gamedata_close(g); { fprintf(stderr, "open fail at line-marker 13\n"); return TWIN_E_BAD_MAGIC; } }
        free(k); free(v);
    }

    /* The 9 resource sections, in FUN_00544fa0's announce order. */
    for (uint32_t si = 0; si < TWIN_SECTION_COUNT; si++) {
        struct twin_section *sec = &g->sections[si];
        uint32_t ver = rd_dword(dec);
        if (ver != TWIN_SECTION_VERSION) { twin_gamedata_close(g); { fprintf(stderr, "open fail at line-marker 14\n"); return TWIN_E_BAD_MAGIC; } }
        sec->version = ver;
        sec->slot_count = rd_dword(dec);
        sec->real_count = 0;
        sec->records = calloc(sec->slot_count ? sec->slot_count : 1,
                              sizeof(*sec->records));
        if (!sec->records) { twin_gamedata_close(g); { fprintf(stderr, "open fail at line-marker 15\n"); return TWIN_E_ALLOC; } }
        for (uint32_t i = 0; i < sec->slot_count; i++) {
            uint32_t rlen = 0;
            uint8_t *rec = rd_record(dec, &rlen);
            if (!rec) { twin_gamedata_close(g); { fprintf(stderr, "open fail at line-marker 16\n"); return TWIN_E_BAD_MAGIC; } }
            if (!record_is_real(rec, rlen)) { free(rec); continue; }
            st = fill_record(&sec->records[sec->real_count], i, rec, rlen);
            if (st != TWIN_OK) { free(rec); twin_gamedata_close(g); return st; }
            sec->real_count++;
        }
        printf("Loading %s\n", g_section_names[si]);  /* FUN_0054413c */
    }

    /* The room-order section (FUN_004b0e04, magic 700): after the
     * rooms, the stream has included-files, help and library-init
     * (all empty here), then this. The Rust reader finds it by
     * shape — magic 700, a count equal to the room slot count, and
     * indices in range (crates/gmdata/src/stream.rs) — and so does
     * the twin: the section's position is not fixed, its framing
     * is. */
    {
        size_t scan = dec->pos;
        uint32_t room_slots = g->sections[TWIN_SEC_ROOMS].slot_count;
        while (scan + 8 <= (size_t)(dec->base + dec->len - dec->base)) {
            uint32_t magic, count;
            memcpy(&magic, dec->base + scan, 4);
            memcpy(&count, dec->base + scan + 4, 4);
            if (magic == 700 && count > 0 && count <= room_slots) {
                int fits = 1;
                for (uint32_t k = 0; k < count && fits; k++) {
                    uint32_t idx;
                    if (scan + 8 + (size_t)k * 4 + 4 >
                        (size_t)(dec->len)) { fits = 0; break; }
                    memcpy(&idx, dec->base + scan + 8 + (size_t)k * 4, 4);
                    if (idx >= room_slots) fits = 0;
                }
                if (fits) {
                    g->room_order = malloc((size_t)count * 4);
                    if (g->room_order) {
                        memcpy(g->room_order, dec->base + scan + 8,
                               (size_t)count * 4);
                        g->room_order_count = count;
                    }
                    break;
                }
            }
            scan += 4;
        }
    }

    free(dec->base);
    free(dec);
    *out = g;
    return TWIN_OK;
}

void twin_gamedata_close(struct twin_gamedata *g) {
    if (!g) return;
    for (uint32_t si = 0; si < TWIN_SECTION_COUNT; si++) {
        struct twin_section *sec = &g->sections[si];
        for (uint32_t i = 0; i < sec->real_count; i++) {
            free(sec->records[i].name);
            free(sec->records[i].data);
        }
        free(sec->records);
    }
    free(g->room_order);
    free(g);
}

/* FUN_0054413c's report: per-section slot and real-record counts. */
void twin_report_section_counts(const struct twin_gamedata *g, FILE *out) {
    static const char *const names[TWIN_SECTION_COUNT] = {
        "sounds", "sprites", "backgrounds", "paths", "scripts",
        "fonts", "timelines", "objects", "rooms"
    };
    for (uint32_t i = 0; i < TWIN_SECTION_COUNT; i++) {
        fprintf(out, "%-12s slots=%u real=%u\n",
                names[i], g->sections[i].slot_count, g->sections[i].real_count);
    }
}

/* The body bytes after the record's name (r->data + r->body_off). */
const uint8_t *twin_record_body(const struct twin_record *r, uint32_t *len) {
    if (len) *len = r->data_len - r->body_off;
    return r->data + r->body_off;
}
