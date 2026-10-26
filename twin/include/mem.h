/*
 * mem.h — the twin's memory model.
 *
 * The twin transcribes the runner's behavior against its own address
 * space. The loader maps the PE image and the appended game data at the
 * same addresses the original used (image base 0x00400000), so every
 * transcribed function can use literal addresses from the decompiler.
 */
#ifndef TWIN_MEM_H
#define TWIN_MEM_H

#include <stdint.h>
#include <stddef.h>

#define IMAGE_BASE 0x00400000u
#define IMAGE_SIZE 0x001E1000u /* the PE image, not the appended data */
#define GAMEDATA_OFFSET 0x001E1000u

/* The twin's address space: the PE image bytes at their original
 * addresses, followed by the appended game data. */
uint8_t *twin_mem(void);
size_t twin_mem_size(void);

/* Load the original's bytes into the twin's space. */
int twin_mem_load(const char *path);

/* Read little-endian words at a literal address. */
uint32_t twin_r32(uint32_t addr);
uint16_t twin_r16(uint32_t addr);
uint8_t twin_r8(uint32_t addr);

/* Writes (the runner mutates its globals and heap). */
void twin_w32(uint32_t addr, uint32_t v);
void twin_w8(uint32_t addr, uint8_t v);

#endif
