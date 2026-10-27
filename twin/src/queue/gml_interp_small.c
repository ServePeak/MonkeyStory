/* gml_interp_small.c — Wave 1 batch: the three smallest GML-interpreter
 * functions (docs/queue.md group "GML interpreter"), transcribed.
 *
 * FUN_00528a33 (0x00528a33-0x00528a4a): the statement dispatch's
 *   fallback — error "Statement expected." at the node's source
 *   position (param_2+0x30), return -1 (0xffffffff).
 * FUN_00525d88 (0x00525d88-0x00525dc0): a built-in variable's name:
 *   in range [0, DAT_0058f128) → copy the name from the name table
 *   (DAT_006c8dd8, 0x50-byte entries) else "<unknown built-in
 *   variable>".
 * FUN_00526384 (0x00526384-0x005263ba): a variable's name: "<unknown
 *   variable>" first, then, if (param_1 - 100000) is a valid script
 *   index into DAT_0058f134's table, the script's name replaces it.
 */
#include <stdio.h>
#include <stdint.h>
#include <string.h>

/* The runner's error function (FUN_0053ee54): (ctx, position, msg).
 * Twin-side implementations; FUN_0053ee54's full transcription is the
 * VM-error wave's. These record the message — enough for the name
 * functions to be exercised. */
#include <stdlib.h>
void twin_runner_error(void *ctx, int32_t position, const char *msg) {
    (void)ctx; (void)position;
    fprintf(stderr, "runner error: %s\n", msg);
}
void twin_str_set(void *out, const char *text) {
    /* The runner's string is a Delphi AnsiString; the twin stores a
     * char* copy for now. */
    *(char **)out = strdup(text);
}
void twin_str_copy_entry(void *out, const void *entry) {
    /* A 0x50-byte name-table entry: length-prefixed name. */
    const uint8_t *e = entry;
    uint8_t len = e[0];
    char *buf = malloc(len + 1);
    memcpy(buf, e + 1, len);
    buf[len] = '\0';
    *(char **)out = buf;
}

void twin_statement_expected(void *ctx, const int32_t *node) {
    /* FUN_00528a33: the position lives at node+0x30 (index 12 of the
     * 14-int node). */
    twin_runner_error(ctx, node[12], "Statement expected.");
    /* return 0xffffffff; — the caller's signal */
}

void twin_builtin_variable_name(int32_t id, void *out,
                                const void *name_table, int32_t table_len) {
    /* FUN_00525d88: DAT_006c8dd8 + id * 0x50, bounded by DAT_0058f128. */
    if (id >= 0 && id < table_len) {
        twin_str_copy_entry(out, (const char *)name_table + (size_t)id * 0x50);
        return;
    }
    twin_str_set(out, "<unknown built-in variable>");
}

void twin_variable_name(int32_t id, void *out,
                        char **script_names, int32_t script_count) {
    /* FUN_00526384: "<unknown variable>" first; the script table
     * (id - 100000) replaces it when in range. */
    twin_str_set(out, "<unknown variable>");
    id -= 100000;
    if (id >= 0 && id < script_count) {
        twin_str_set(out, script_names[id]);
    }
}
