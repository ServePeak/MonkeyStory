/* runner_error.c — FUN_0053ee54 (0x0053ee54-0x0053f065), transcribed.
 *
 * The runner's error entry: every GML-level error path calls this with
 * (context, position) — the message is assembled here. The decompiled
 * behavior:
 *   1. re-entrancy guard: DAT_0058f194 — if already set, return.
 *   2. assemble the message from the context's code object:
 *      - FUN_00543cb0 copies the code object's source line into a
 *        scratch string (local_c[0] = its char pointer, with the
 *        Delphi string length at ptr[-4]);
 *      - position clamped to [1, source_length];
 *      - the line number = count of CR/LF breaks before the position
 *        (CR-LF counts once);
 *      - the line's text = the slice between the enclosing breaks.
 *   3. the dialog / log shows: the message, the line number, the
 *      source line, and the position within the line.
 * The twin logs to stderr and sets the context's error flag — the
 * dialog is the platform layer's (the twin's contract for VCL forms).
 */
#include <stdint.h>
#include <stdio.h>
#include <string.h>

void twin_runner_error(void *ctx, int32_t position, const char *msg) {
    static int in_error = 0;             /* DAT_0058f194 */
    if (in_error) return;
    in_error = 1;

    /* The context's code object: ctx[0x0c] = the CCode pointer
     * (subsystem-gml.md §2); its source and position come from there.
     * The twin's context shape matches: (void*)ctx[3] = CCode*. */
    extern void *twin_ctx_code(void *ctx);
    extern const char *twin_code_source(void *code);
    void *code = twin_ctx_code(ctx);
    const char *src = code ? twin_code_source(code) : NULL;

    int32_t src_len = src ? (int32_t)strlen(src) : 0;
    if (position < 1) position = 1;
    if (src_len < position) position = src_len;

    /* The line count: CR or (LF not after CR) before the position. */
    int32_t line = 1, col = 0;
    for (int32_t i = 1; i <= position && src; i++) {
        char c = src[i - 1];
        if (c == '\r' || (c == '\n' && (i == 1 || src[i - 2] != '\r'))) {
            line++; col = 0;
        } else {
            col++;
        }
    }
    fprintf(stderr, "runner error (line %d, col %d): %s\n", line, col, msg);
    if (src && src_len > 0) {
        /* The source line: from the enclosing break to the next. */
        int32_t start = position;
        while (start > 1 && src[start - 2] != '\r' && src[start - 2] != '\n') start--;
        int32_t end = position;
        while (end < src_len && src[end] != '\r' && src[end] != '\n') end++;
        fprintf(stderr, "  %.*s\n", end - start, src + start - 1);
    }
    in_error = 0;
}
