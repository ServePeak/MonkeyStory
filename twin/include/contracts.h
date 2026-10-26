/* contracts.h — the twin's shared interface contracts.
 *
 * Every parallel transcription wave writes against THIS header and only
 * this header. It pins the vtable layouts, the error domain, and the
 * section constants, so waves cannot drift into incompatible conventions.
 *
 * Every declaration cites its decompiled source: transcription parity,
 * not re-implementation, is the contract (docs/identical-port-spec.md).
 */
#ifndef TWIN_CONTRACTS_H
#define TWIN_CONTRACTS_H

#include <stdint.h>
#include <stddef.h>

/* --- error domain ------------------------------------------------- */
/* The runner's own failure paths return codes/booleans, not exceptions;
 * the twin mirrors that: 0 = ok, negative = the transcribed failure. */
typedef enum {
    TWIN_OK = 0,
    TWIN_E_SHORT_READ = -1,   /* a stream read past the end */
    TWIN_E_BAD_MAGIC  = -2,   /* a record/container magic mismatch */
    TWIN_E_ALLOC      = -3,   /* the twin's allocator refused */
    TWIN_E_INFLATE    = -4,   /* zlib uncompress failed */
    TWIN_E_VM         = -5,   /* GML VM runtime error (FUN_0053ee54) */
} twin_status;

/* --- shared constants (from data-inventory.md, cited) -------------- */
#define TWIN_GAMEDATA_MAGIC   0x0012D591u  /* FUN_004a7414 */
#define TWIN_FORMAT_VERSION   0x00000320u  /* GM 8.1, FUN_00545620 */
#define TWIN_HEADER_OFFSET    0x001E8480u  /* file offset of the header */
#define TWIN_SECTION_COUNT    9u           /* sounds..rooms, in load order */

/* The loader's section order — FUN_00544fa0's own announce strings. */
typedef enum {
    TWIN_SEC_SOUNDS = 0,
    TWIN_SEC_SPRITES,
    TWIN_SEC_BACKGROUNDS,
    TWIN_SEC_PATHS,      /* empty in this build */
    TWIN_SEC_SCRIPTS,
    TWIN_SEC_FONTS,
    TWIN_SEC_TIMELINES,  /* empty in this build */
    TWIN_SEC_OBJECTS,
    TWIN_SEC_ROOMS,
} twin_section;

/* --- stream ------------------------------------------------------- */
/* Declared in stream.h; included here so waves see one header. */
#include "stream.h"

/* --- memory ------------------------------------------------------- */
#include "mem.h"

/* --- the frame surface contract (wave: render) --------------------- */
/* The runner's backbuffer is 800x600 16-bit (565) unless a room's view
 * says otherwise; the render wave owns the format decision and records
 * it here. DirectDraw's EXCLUSIVE mode is the original's behavior. */
#define TWIN_BACKBUFFER_W 800u
#define TWIN_BACKBUFFER_H 600u

/* --- the audio contract (wave: sound) ------------------------------ */
/* DirectSound secondary buffers: the runner loops BGM via the
 * sound_loop keepalive (74 `sound_isplaying` sites). The twin's mixer
 * reproduces loop points, not device timing. */

#endif
