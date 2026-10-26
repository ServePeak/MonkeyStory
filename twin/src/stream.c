/* stream.c — the twin's stream implementations.
 *
 * twin_file_stream: over the twin's mapped file (the loader's input).
 * twin_mem_stream:  the TMemoryStream the decoder fills.
 * unshuffle.c's calls map 1:1 onto the original's vtable sites, with the
 * decompiled addresses cited in the comments. */
#include "stream.h"
#include "mem.h"

#include <stdlib.h>
#include <string.h>

static const struct twin_stream_vt MS_VT;

static uint32_t fs_read_dword(struct twin_stream *s) {
    /* FUN_004812f0: read 4 bytes little-endian, advance. */
    uint32_t v = 0;
    if (s->pos + 4 <= s->len) {
        memcpy(&v, s->base + s->pos, 4);
        s->pos += 4;
    }
    return v;
}

static void fs_read_bytes(struct twin_stream *s, uint8_t *dst, uint32_t n) {
    /* vtable+0xc: block read. */
    if (s->pos + n <= s->len) {
        memcpy(dst, s->base + s->pos, n);
        s->pos += n;
    }
}

static void fs_skip(struct twin_stream *s, uint32_t n) {
    s->pos += (size_t)n * 4u; /* the caller skips DWORDS (see the notes) */
}

static const struct twin_stream_vt MS_VT;  /* fwd: defined below */

static struct twin_stream *fs_create_memory(struct twin_stream *s, uint32_t cap) {
    (void)s;
    struct twin_stream *m = calloc(1, sizeof(*m));
    m->vt = &MS_VT; /* the created stream is a TMemoryStream (MS_VT) */
    m->base = calloc(cap ? cap : 1, 1);
    m->len = cap;
    return m;
}

static void fs_copy_into(struct twin_stream *s, struct twin_stream *dst, uint32_t n) {
    if (s->pos + n <= s->len && n <= dst->len) {
        memcpy(dst->base, s->base + s->pos, n);
        s->pos += n;
    }
}

static uint8_t *fs_data(struct twin_stream *s) { return s->base; }

static const struct twin_stream_vt FS_VT = {
    fs_read_dword, fs_read_bytes, fs_skip, fs_create_memory, fs_copy_into, fs_data
};

struct twin_stream *twin_file_stream(uint8_t *base, size_t len) {
    struct twin_stream *s = calloc(1, sizeof(*s));
    s->vt = &FS_VT;
    s->base = base;
    s->len = len;
    return s;
}

/* A memory stream's own vtable shares every behavior except that skip
 * moves by bytes (it is the decoded payload, not the control stream). */
static void ms_skip(struct twin_stream *s, uint32_t n) { s->pos += n; }

static const struct twin_stream_vt MS_VT = {
    fs_read_dword, fs_read_bytes, ms_skip, fs_create_memory, fs_copy_into, fs_data
};

struct twin_stream *twin_mem_stream(uint8_t *base, size_t len) {
    struct twin_stream *s = twin_file_stream(base, len);
    s->vt = &MS_VT;
    return s;
}
