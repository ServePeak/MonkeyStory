/* vtable_check.c — compile-time proof of the two vtable slots d3d8_hook.c
 * relies on, derived from the real d3d8.h declarations.
 *
 * Compile: i686-w64-mingw32-gcc -c vtable_check.c
 */
#include <windows.h>
#include <d3d8.h>
#include <stddef.h>

/* Offsets in bytes of the two hooked members inside IDirect3DDevice8's
 * vtable, taken from the struct layout the header itself declares. */
#define OFF_Present       offsetof(IDirect3DDevice8Vtbl, Present)
#define OFF_CreateDevice  offsetof(IDirect3D8Vtbl, CreateDevice)

/* Slot = byte offset / pointer size.  These must equal the hardcoded
 * VTBL_SLOT_PRESENT (15) and VTBL_SLOT_CREATEDEVICE (15) in d3d8_hook.c. */
_Static_assert(OFF_Present / sizeof(void *) == 15,
               "IDirect3DDevice8::Present is not vtable slot 15");
_Static_assert(OFF_CreateDevice / sizeof(void *) == 15,
               "IDirect3D8::CreateDevice is not vtable slot 15");

/* Silence -Wunused in case this file is compiled without -O. */
int vtable_check(void) { return OFF_Present + OFF_CreateDevice; }
