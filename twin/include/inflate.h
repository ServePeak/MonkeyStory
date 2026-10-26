/* inflate.h — the twin's zlib record reader (FUN_0041dfdc's framing). */
#ifndef TWIN_INFLATE_H
#define TWIN_INFLATE_H

#include "contracts.h"
#include "stream.h"

/* Read one u32-length-prefixed zlib record from `s`, inflate it into
 * `dst` (the caller provides the buffer, sized from the section's
 * layout), and advance. Returns TWIN_OK or a negative twin_status. */
twin_status twin_inflate_record(struct twin_stream *s,
                                uint8_t *dst, uint32_t dst_len);

#endif
