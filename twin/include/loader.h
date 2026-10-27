/* loader.h — the gamedata container walker's interface.
 *
 * Declares twin_gamedata_open() and its result. Every structure cites
 * its decompiled source: transcription parity is the contract
 * (docs/identical-port-spec.md).
 */
#ifndef TWIN_LOADER_H
#define TWIN_LOADER_H

#include "contracts.h"

#include <stdio.h>

/* One decoded record (FUN_004814fc's payload, FUN_0048132c's name):
 * u32 kind, u32 name_len, the name bytes, then the body. The twin
 * keeps the whole decoded buffer in `data` and the body offset after
 * the name, so consumers get the body without another copy. */
struct twin_record {
    uint32_t slot;      /* the record's index in its section           */
    uint32_t kind;      /* the leading dword (FUN_004813b8's test)     */
    char    *name;      /* FUN_0048132c's length-prefixed name         */
    uint8_t *data;      /* the whole decoded record (owned)            */
    uint32_t data_len;  /* its full length                             */
    uint32_t body_off;  /* 8 + name_len: where the body starts         */
};

/* One resource section (the sounds reader FUN_004870f0's arrays:
 * DAT_0058cde0 = the object pointers, DAT_0058cde4 = the names). */
struct twin_section {
    uint32_t version;     /* 0x320 for every section in this build     */
    uint32_t slot_count;  /* the section's u32 count                   */
    uint32_t real_count;  /* records whose leading dword != 0          */
    struct twin_record *records;  /* real_count entries, in slot order */
};

/* The loaded gamedata container (FUN_00544fa0's preamble values plus
 * the 9 resource sections). */
struct twin_gamedata {
    uint32_t filler_dwords;  /* the stream's first dword (2820 here) */
    uint32_t zero_dword;     /* the 0 the notes show before the word */
    uint32_t word;           /* 0x64573 here                         */
    uint8_t  serial[16];     /* FUN_0041df6c's 0x10-byte read        */
    struct twin_section sections[TWIN_SECTION_COUNT];
    /* The room-order section (magic 700, FUN_004b0e04): the boot
     * sequence walks THIS, not the room table's own order. */
    uint32_t *room_order;    /* [room_order_count] room-slot indices */
    uint32_t  room_order_count;
};

/* Walk the container: header checks (FUN_004a7414's magic,
 * FUN_00545620's version), the plain pre-preamble records, the
 * unshuffle (FUN_00481884, via twin_unshuffle), and FUN_00544fa0's
 * walk through all 9 sections, inflated. Returns TWIN_OK and sets
 * *out on success. */
twin_status twin_gamedata_open(const char *exe_path, struct twin_gamedata **out);

/* Free everything twin_gamedata_open allocated. */
void twin_gamedata_close(struct twin_gamedata *g);

/* FUN_0054413c's report: per-section slot and real-record counts. */
void twin_report_section_counts(const struct twin_gamedata *g, FILE *out);

/* The body bytes after the record's name (r->data + r->body_off). */
const uint8_t *twin_record_body(const struct twin_record *r, uint32_t *len);

#endif
