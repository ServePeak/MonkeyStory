/* mem.c — the twin's memory model. See mem.h. */
#include "mem.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static uint8_t *g_mem;
static size_t va_to_offset(uint32_t a);
static size_t g_size;

uint8_t *twin_mem(void) { return g_mem; }
size_t twin_mem_size(void) { return g_size; }

uint32_t twin_r32(uint32_t a) {
    uint32_t v;
    memcpy(&v, g_mem + va_to_offset(a), 4);
    return v;
}
uint16_t twin_r16(uint32_t a) {
    uint16_t v;
    memcpy(&v, g_mem + a - IMAGE_BASE, 2);
    return v;
}
uint8_t twin_r8(uint32_t a) { return g_mem[va_to_offset(a)]; }
void twin_w32(uint32_t a, uint32_t v) { memcpy(g_mem + va_to_offset(a), &v, 4); }
void twin_w8(uint32_t a, uint8_t v) { g_mem[va_to_offset(a)] = v; }

/* The twin's space is the FILE laid out contiguously. The PE image part
 * (VA 0x401000..) maps file offset VA-0x401000+0x400 (".text" raw ptr).
 * The appended game data (offset 0x1E1000+) is identity: VA == offset. */
static size_t va_to_offset(uint32_t a) {
    if (a >= IMAGE_BASE && a < IMAGE_BASE + 0x1E1000u) {
        return (size_t)(a - IMAGE_BASE) + 0x400u; /* .text raw pointer */
    }
    return a;
}

int twin_mem_load(const char *path) {
    FILE *f = fopen(path, "rb");
    if (!f) return -1;
    /* Map enough for the image plus the appended game data. */
    fseek(f, 0, SEEK_END);
    long size = ftell(f);
    fseek(f, 0, SEEK_SET);
    g_size = (size_t)size;
    g_mem = calloc(g_size, 1);
    if (!g_mem) { fclose(f); return -1; }
    if (fread(g_mem, 1, g_size, f) != (size_t)size) { fclose(f); return -1; }
    fclose(f);
    return 0;
}
