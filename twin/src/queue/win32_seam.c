/* win32_seam.c — the twin's host-side seam for the Win32 surface the
 * transcribed allocator uses. The definitions are host-backed so the
 * twin links on every platform. */
#include <stdint.h>
#include <stdlib.h>

void *VirtualAlloc(void *addr, unsigned long size, unsigned long type, unsigned long protect) {
    (void)addr; (void)type; (void)protect;
    return calloc(1, size);
}
int VirtualFree(void *addr, unsigned long size, unsigned long type) {
    (void)addr; (void)size; (void)type;
    free(addr);
    return 1;
}
void Sleep(unsigned long ms) { (void)ms; }
