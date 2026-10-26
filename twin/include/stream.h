/* stream.h — the twin's stream abstraction mirroring the original's
 * TStream vtable use: read_dword (FUN_004812f0), read_bytes (vtable+0xc),
 * skip, and the memory stream the unshuffle decodes into. */
#ifndef TWIN_STREAM_H
#define TWIN_STREAM_H

#include <stdint.h>
#include <stddef.h>

struct twin_stream;

struct twin_stream_vt {
    uint32_t (*read_dword)(struct twin_stream *s);
    void     (*read_bytes)(struct twin_stream *s, uint8_t *dst, uint32_t n);
    void     (*skip)(struct twin_stream *s, uint32_t n);
    /* The memory stream the decoder returns (TMemoryStream). */
    struct twin_stream *(*create_memory_stream)(struct twin_stream *s, uint32_t cap);
    void     (*copy_into)(struct twin_stream *s, struct twin_stream *dst, uint32_t n);
    uint8_t *(*data)(struct twin_stream *s);
};

struct twin_stream {
    const struct twin_stream_vt *vt;
    /* State for the file-backed stream: the buffer + cursor. */
    uint8_t *base;
    size_t   len;
    size_t   pos;
};

#endif

/* Constructors: a stream over the twin's mapped file, and one over a
 * caller-owned buffer (the decoded payload). */
struct twin_stream *twin_file_stream(uint8_t *base, size_t len);
struct twin_stream *twin_mem_stream(uint8_t *base, size_t len);
