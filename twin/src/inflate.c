/* inflate.c — the runner's zlib record reader (FUN_0041dfdc's path).
 *
 * A record is: u32 packed_length, then that many packed bytes whose
 * zlib-uncompressed size the caller knows from the section layout.
 * The twin keeps the transcribed framing; uncompress() does the work.
 */
#include "contracts.h"
#include "stream.h"

#include <stdlib.h>
#include <string.h>
#include <zlib.h>

twin_status twin_inflate_record(struct twin_stream *s,
                                uint8_t *dst, uint32_t dst_len) {
    uint32_t packed_len = s->vt->read_dword(s);
    if (packed_len == 0 || packed_len > 64u * 1024 * 1024) {
        return TWIN_E_BAD_MAGIC;
    }
    uint8_t *packed = malloc(packed_len);
    if (!packed) return TWIN_E_ALLOC;
    s->vt->read_bytes(s, packed, packed_len);
    uLongf raw = dst_len;
    int rc = uncompress(dst, &raw, packed, packed_len);
    free(packed);
    return rc == Z_OK ? TWIN_OK : TWIN_E_INFLATE;
}
