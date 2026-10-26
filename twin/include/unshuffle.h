/* unshuffle.h — the twin's declaration of the runner's asset decoder. */
#ifndef TWIN_UNSHUFFLE_H
#define TWIN_UNSHUFFLE_H

#include <stdint.h>

struct twin_stream;

/* Decode the shuffled asset stream in place: reads the control words and
 * the 256-byte key from `s`, decodes the payload, and returns a stream
 * over the decoded bytes (the caller owns it). */
struct twin_stream *twin_unshuffle(struct twin_stream *s);

#endif
