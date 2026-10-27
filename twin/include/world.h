/* world.h — the world/instance model, transcribed from the decompilation.
 *
 * Evidence (all addresses Ghidra VAs, image base 0x400000):
 *   - decompile/notes/instance-fields.md   — the CInstance field map
 *   - decompile/notes/execution-model.md §2/§5/§7 — the step cycle, the
 *     field-observation table, and the def selector map
 *   - decompile/notes/subsystem-collision.md §1 — the collision phase and
 *     the event-type enum
 *   - decompile/out/decompiled/0053e53c_FUN_0053e53c.c — the per-frame
 *     driver whose phase order the dispatch cycle below transcribes
 */
#ifndef TWIN_WORLD_H
#define TWIN_WORLD_H

#include "contracts.h"

/* --- CInstance (368 bytes, instance-fields.md) ---------------------- */
/* Only the fields this wave touches are named; the remaining offsets
 * are padded so sizeof(twin_instance) == 368, matching the original
 * record size. Offsets are transcribed, not guessed:
 *   +0x08 sprite_index  +0x10 image_index  +0x18 image_speed
 *   +0x44 mask_index    +0x48 depth        +0x50 x       +0x58 y
 *   +0x60 xstart        +0x68 ystart       +0x70 xprevious
 *   +0x78 yprevious     +0x80 direction    +0x88 speed
 *   +0xa8 hspeed        +0xb0 vspeed       +0xc9 solid
 *   +0xca persistent    +0xcc CActionList* +0xd4 alarm[0..11]
 *   +0x108 alive flag (0 = alive)
 */
#define TWIN_INSTANCE_SIZE 368u

typedef struct twin_instance twin_instance;

struct twin_instance {
    uint8_t raw[TWIN_INSTANCE_SIZE]; /* byte-exact record; field
                                      * accessors below index it at
                                      * the documented offsets */
};

/* Field accessors — offsets from instance-fields.md, read/written the
 * way the original accessors do (e.g. 00525154's getter copies the
 * field into a 24-byte GML value; here the C twin just reads the
 * record directly). */
double  twin_instance_x(const twin_instance *i);          /* +0x50 */
void    twin_instance_set_x(twin_instance *i, double v);
double  twin_instance_y(const twin_instance *i);          /* +0x58 */
void    twin_instance_set_y(twin_instance *i, double v);
double  twin_instance_xprevious(const twin_instance *i);  /* +0x70 */
void    twin_instance_set_yprevious(twin_instance *i, double v); /* +0x78 */
int32_t twin_instance_sprite_index(const twin_instance *i); /* +0x08, int */
int32_t twin_instance_mask_index(const twin_instance *i);   /* +0x44, int */
double  twin_instance_image_index(const twin_instance *i); /* +0x10 */
void    twin_instance_set_image_index(twin_instance *i, double v);
double  twin_instance_image_speed(const twin_instance *i); /* +0x18 */
void    twin_instance_set_image_speed(twin_instance *i, double v);
double  twin_instance_direction(const twin_instance *i);   /* +0x80 */
void    twin_instance_set_direction(twin_instance *i, double v);
double  twin_instance_speed(const twin_instance *i);       /* +0x88 */
void    twin_instance_set_speed(twin_instance *i, double v);
double  twin_instance_friction(const twin_instance *i);    /* +0x90 */
void    twin_instance_set_friction(twin_instance *i, double v);
double  twin_instance_gravity(const twin_instance *i);     /* +0xa0 */
void    twin_instance_set_gravity(twin_instance *i, double v);
double  twin_instance_gravity_direction(const twin_instance *i); /* +0x98 */
void    twin_instance_set_gravity_direction(twin_instance *i, double v);
double  twin_instance_hspeed(const twin_instance *i);      /* +0xa8 */
void    twin_instance_set_hspeed(twin_instance *i, double v);
double  twin_instance_vspeed(const twin_instance *i);      /* +0xb0 */
void    twin_instance_set_vspeed(twin_instance *i, double v);
uint8_t twin_instance_solid(const twin_instance *i);       /* +0xc9, byte */
void    twin_instance_set_solid(twin_instance *i, uint8_t v);
uint8_t twin_instance_persistent(const twin_instance *i);  /* +0xca, byte */
void    twin_instance_set_persistent(twin_instance *i, uint8_t v);
double  twin_instance_depth(const twin_instance *i);       /* +0x48 */
void    twin_instance_set_depth(twin_instance *i, double v);
int32_t twin_instance_alarm(const twin_instance *i, unsigned idx); /* +0xd4[0..11] */
void    twin_instance_set_alarm(twin_instance *i, unsigned idx, int32_t v);
uint8_t twin_instance_alive(const twin_instance *i);       /* +0x108, 0 = alive */

/* --- the room's instance list -------------------------------------- */
/* The original stores the room's instances in a growable array at
 * room+0x6c with the count at room+0x68 (FUN_004aed84 appends; the
 * slot loop in 0053e53c reads them 0..count-1). The twin transcribes
 * the same list shape: a flat pointer array plus a count. */
typedef struct twin_instance_list {
    twin_instance **items;
    size_t count;      /* room+0x68 */
    size_t capacity;
} twin_instance_list;

/* --- the room ------------------------------------------------------- */
typedef struct twin_room {
    int32_t index;          /* room number (state word semantics, §8.3) */
    twin_instance_list instances;
    int32_t state;          /* PTR_DAT_0058f604: -1 = running, >=0 warp pending,
                             * -100 stop, -200 restart, -300 cleanup-reload,
                             * -400 error (execution-model.md §8.3) */
} twin_room;

/* --- event dispatch ------------------------------------------------- */
/* def selector map (execution-model.md §7); the `event` int is the
 * sub-event index within the def. */
typedef enum {
    TWIN_DEF_CREATE    = 0,  /* Create (004e523c L31 fires it) */
    TWIN_DEF_DESTROY   = 1,  /* Destroy */
    TWIN_DEF_ALARM     = 2,  /* Alarm k (0053a7dc L37) */
    TWIN_DEF_STEP      = 3,  /* Step family: event 1=begin, 0=end, 2=end-of-draw
                            * (0053a8b4, called 1/0/2 from 0053e53c) */
    TWIN_DEF_COLLISION = 4,  /* Collision, parent-inherited (00539bb4 L45-46) */
    TWIN_DEF_MOUSE     = 5,  /* Mouse (00539e1c et al) */
    TWIN_DEF_KEYPRESS  = 6,  /* Key/other-input family (0053a120 L28 dispatches
                            * it with the 0x31/0x34/0x37/0x3c/0x3d offsets) */
    TWIN_DEF_DRAW      = 7,  /* Draw family (0053ab34; event 8 = Animation End) */
    TWIN_DEF_TRIGGER   = 8,
    TWIN_DEF_CONDITIONAL = 0xb, /* if-else/DnA actions (0053a8b4 L67) */
} twin_event_def;

/* Event sink: the dispatcher hands each dispatched (instance, def,
 * event) to this callback. The twin test records the order; the port
 * replaces it with the real action-list walker (FUN_004b1ffc →
 * FUN_004b1d8c). */
typedef void (*twin_event_sink)(twin_instance *self, twin_instance *other,
                                int def, int event, void *user);

void twin_room_init(twin_room *room, int32_t index);
void twin_room_free(twin_room *room);

/* instance_create — transcribed from FUN_004aed84 (appends to the
 * room's list) and FUN_004e523c L31 (fires the Create event right
 * after). Returns NULL if the object id is not live (004afcc4) or the
 * list cannot grow. */
twin_instance *twin_instance_create(twin_room *room, int32_t object_id,
                                    double x, double y);

/* instance_destroy — marks +0x108 = 1 (alive flag; the room loader's
 * leftover-instance kill at §8.6 uses the same write) and removes the
 * instance from the list. */
void twin_instance_destroy(twin_room *room, twin_instance *inst);

/* The step cycle — one frame of FUN_0053e53c's phase order:
 *
 *   pre-step snapshot (xprevious/yprevious ← x/y, +0x70/78 ← +0x50/58)
 *   FUN_0053a8b4(1)         Begin Step
 *   FUN_0053b184            Timelines
 *   FUN_0053a7dc            Alarms
 *   FUN_0053a038            Keyboard
 *   FUN_0053a5cc            Joystick
 *   FUN_0053a43c            Mouse (dispatches def 6 = the normal Step)
 *   FUN_0053a8b4(0)         End Step
 *   [draw phase, gated on state == -1]
 *   FUN_0053ab34            Draw Begin + Draw
 *   FUN_00539bb4            Collisions (def 4, both directions)
 *   FUN_0053a8b4(2)         End Of Draw
 *
 * Every phase re-checks the room state word == -1; the first phase
 * that changes it short-circuits the rest (the "instant warp" gate,
 * execution-model.md §2). The draw phase also runs the per-instance
 * motion loop (FUN_004ac034 → FUN_004ac2d4 → FUN_004abf7c) and the
 * animation advance (image_index += image_speed, wrapping at the
 * sprite frame count and firing Animation End, def 7 event 8).
 */
void twin_room_run_cycle(twin_room *room, twin_event_sink sink, void *user);

#endif /* TWIN_WORLD_H */

/* orphan_00523ac8: object_index accessor (+0xcc). */
int32_t twin_instance_object_index(const twin_instance *i);
