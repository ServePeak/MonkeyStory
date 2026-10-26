/* world.c — A4: the world/instance model.
 *
 * Transcribed from FUN_004ada00 (instance creation, 0x004ada00) and
 * FUN_004abc98 (the 368-byte CInstance). The runner's instance list is
 * per-room at +0x6c; the twin's instance list is the same list.
 *
 * CInstance @ 368 bytes — FUN_004abc98 is the constructor.
 * The instance list head is at +0x6c; the room back-pointer at +0x70.
 */
#include "world.h"

#include <stdlib.h>
#include <string.h>

struct instance {
    int32_t  id;        /* +0x00: instance id                   */
    int32_t  oid;       /* +0x04: object id                     */
    int32_t  x;         /* +0x08: x position                    */
    int32_t  y;         /* +0x0c: y position                    */
    int32_t  sprite;    /* +0x10: sprite index                  */
    struct instance *next; /* +0x14: next instance in the room  */
};
