/* test_world.c — the A4 acceptance test.
 *
 * Asserts that one run of twin_room_run_cycle dispatches the events
 * in the order decompile/notes/execution-model.md §2 documents for
 * FUN_0053e53c, that create/destroy keep the list and the alive flag
 * consistent, and that the field accessors read/write the documented
 * offsets. Every assertion cites the source of the expected value.
 */
#include "world.h"

#include <stdio.h>
#include <string.h>

/* Recorded dispatch: (def, event) pairs, in call order. */
typedef struct {
    int def;
    int event;
} dispatch_rec;

typedef struct {
    dispatch_rec recs[128];
    size_t n;
} dispatch_log;

static void log_dispatch(twin_instance *self, twin_instance *other,
                         int def, int event, void *user)
{
    dispatch_log *log = user;
    (void)self; (void)other;
    if (log->n < sizeof log->recs / sizeof log->recs[0]) {
        log->recs[log->n].def = def;
        log->recs[log->n].event = event;
        log->n++;
    }
}

static int failures;

#define CHECK(cond, msg) do { \
    if (!(cond)) { \
        fprintf(stderr, "FAIL: %s (at %s:%d)\n", msg, __FILE__, __LINE__); \
        failures++; \
    } \
} while (0)

int twin_test_world(void)
{
    twin_room room;
    twin_instance *a, *b, *c;
    dispatch_log log;
    size_t k;

    /* --- create 3 instances (FUN_004aed84's append semantics) --- */
    twin_room_init(&room, 0);
    a = twin_instance_create(&room, 10, 100.0, 50.0);
    b = twin_instance_create(&room, 10, 120.0, 50.0);
    c = twin_instance_create(&room, 11, 140.0, 50.0);
    CHECK(a && b && c, "three instances created");
    CHECK(room.instances.count == 3, "room list count == 3 (004aed84)");
    if (!a || !b || !c) { twin_room_free(&room); return failures; }

    /* constructor defaults from FUN_004ab45c */
    CHECK(twin_instance_x(a) == 100.0, "x at +0x50 (instance-fields.md)");
    CHECK(twin_instance_y(a) == 50.0, "y at +0x58");
    CHECK(twin_instance_xprevious(a) == 100.0, "xprevious at +0x70");
    CHECK(twin_instance_alive(a) == 0, "alive flag 0x108 == 0 (e53c L60)");
    for (k = 0; k < 12; ++k) {
        CHECK(twin_instance_alarm(a, (unsigned)k) == -1,
              "alarm[k] == -1 (004ab45c L37-40)");
    }

    /* --- run one cycle, record the dispatch order --- */
    memset(&log, 0, sizeof log);
    twin_room_run_cycle(&room, log_dispatch, &log);

    /* Expected order, per phase across all 3 instances (the driver's
     * own shape: each phase loops the room's instance list 0..n-1,
     * execution-model.md §2, 0053e53c L43/L49/L61/L70): */
    {
        static const dispatch_rec expected[] = {
            /* Begin Step — FUN_0053a8b4(1), def 3 event 1 */
            {3, 1}, {3, 1}, {3, 1},
            /* Step — FUN_0053a120 via FUN_0053a43c, def 6 */
            {6, 0}, {6, 0}, {6, 0},
            /* End Step — FUN_0053a8b4(0), def 3 event 0 */
            {3, 0}, {3, 0}, {3, 0},
            /* moved/draw sub-event — e53c L61, def 7 event 8 */
            {7, 8}, {7, 8}, {7, 8},
            /* End Of Draw — FUN_0053a8b4(2), def 3 event 2 */
            {3, 2}, {3, 2}, {3, 2},
        };
        size_t n = sizeof expected / sizeof expected[0];
        CHECK(log.n == n, "3 instances x 5 phases = 15 dispatches");
        for (k = 0; k < log.n && k < n; ++k) {
            if (log.recs[k].def != expected[k].def ||
                log.recs[k].event != expected[k].event) {
                fprintf(stderr,
                        "FAIL: dispatch order at %u: got (%d,%d) want (%d,%d)\n",
                        (unsigned)k, log.recs[k].def, log.recs[k].event,
                        expected[k].def, expected[k].event);
                failures++;
            }
        }
    }

    /* --- the pre-step snapshot ran (0053e53c L34-37) --- */
    twin_instance_set_x(a, 111.0);
    twin_instance_set_y(a, 222.0);
    memset(&log, 0, sizeof log);
    twin_room_run_cycle(&room, log_dispatch, &log);
    CHECK(twin_instance_xprevious(a) == 111.0,
          "xprevious snapshotted from x before the phases ran");
    CHECK(twin_instance_y(a) == 222.0, "y unchanged by the cycle");
    /* animation advance (0053e53c L82, per instance-fields.md): */
    twin_instance_set_image_speed(b, 0.5);
    twin_instance_set_image_index(b, 2.0);
    memset(&log, 0, sizeof log);
    twin_room_run_cycle(&room, log_dispatch, &log);
    CHECK(twin_instance_image_index(b) == 2.5,
          "image_index += image_speed in the draw phase");

    /* --- destroy (the §8.6 leftover-instance kill shape) --- */
    CHECK(twin_instance_alive(b) == 0, "alive flag starts 0 before destroy");
    twin_instance_destroy(&room, b);
    CHECK(room.instances.count == 2, "list count drops to 2");
    memset(&log, 0, sizeof log);
    twin_room_run_cycle(&room, log_dispatch, &log);
    CHECK(log.n == 2 * 5, "2 surviving instances x 5 phases = 10 dispatches");
    twin_room_free(&room);

    if (failures == 0) {
        printf("twin world: all checks passed\n");
    }
    return failures;
}
