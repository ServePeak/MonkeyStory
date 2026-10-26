/* world.h — the twin's world/instance model.
 *
 * Transcribed from FUN_004ada00 (instance creation) and FUN_004abc98
 * (the 368-byte CInstance constructor). The runner's instance list is
 * per-room at CRoom+0x6c; the room back-pointer at +0x70.
 */
#ifndef TWIN_WORLD_H
#define TWIN_WORLD_H

#include <stdint.h>
#include <stddef.h>

#include "contracts.h"

/* The CInstance fields the accessors decode (instance-fields.md).
 * The full 368-byte layout is the runner's; the twin carries the fields
 * the game's own code reads, in the runner's offsets. */
struct instance {
    int32_t  id;        /* +0x00: instance id                    */
    int32_t  oid;       /* +0x04: object id                      */
    int32_t  x;         /* +0x08: x position                     */
    int32_t  y;         /* +0x0c: y position                     */
    int32_t  sprite;    /* +0x10: sprite index                   */
    struct instance *next; /* +0x14: next instance in the room   */
};

/* A room's instance list (CRoom+0x6c head). */
struct instance_list {
    struct instance *head;
    uint32_t count;
};

/* FUN_004ada00: create an instance of `oid` at (x, y), append to the
 * list, return its id (the runner's 100000 + n id space). */
int32_t world_instance_create(struct instance_list *list,
                              int32_t oid, int32_t x, int32_t y);

/* FUN_004adXXX (destroy): unlink and free. Returns 1 if found. */
int world_instance_destroy(struct instance_list *list, int32_t id);

/* The event dispatch order (execution-model.md §8): create, begin step,
 * step, end step, draw. world_step() walks the cycle in that order and
 * returns the number of events dispatched. */
int world_step(struct instance_list *list);

#endif
