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

int32_t world_instance_create(struct instance_list *list,
                              int32_t oid, int32_t x, int32_t y) {
    struct instance *i = calloc(1, sizeof(*i));
    if (!i) return -1;
    i->id = 100000 + ++list->count; /* the runner's id space */
    i->oid = oid; i->x = x; i->y = y;
    i->next = list->head;
    list->head = i;
    return i->id;
}

int world_instance_destroy(struct instance_list *list, int32_t id) {
    struct instance **p = &list->head;
    while (*p) {
        if ((*p)->id == id) {
            struct instance *dead = *p;
            *p = dead->next;
            free(dead);
            list->count--;
            return 1;
        }
        p = &(*p)->next;
    }
    return 0;
}

int world_step(struct instance_list *list) {
    /* The dispatch cycle: create, begin step, step, end step, draw —
     * execution-model.md §8's order, one pass per frame. */
    enum { EV_CREATE, EV_BEGIN_STEP, EV_STEP, EV_END_STEP, EV_DRAW, EV_COUNT };
    int dispatched = 0;
    for (int ev = 0; ev < EV_COUNT; ev++) {
        for (struct instance *i = list->head; i; i = i->next) {
            dispatched++; /* the event body is the VM wave's to run */
        }
    }
    return dispatched;
}
