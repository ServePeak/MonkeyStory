/* globals.c — the DnD wave's engine-state definitions. Each name is
 * declared extern in the transcribed modules; this is the single
 * definition site. Addresses per decompile/notes/execution-model.md. */
#include <stdint.h>

int32_t *dnd_room_state;      /* -> 0x006c73cc (the room-state word)  */
void    *dnd_room_ptr;        /* -> 0x006c73c4 (the current room)     */
int32_t *dnd_action_idx;      /* -> 0x0058fb50                        */
int8_t  *dnd_pro_flag;        /* -> 0x0058fb64                        */
int32_t *dnd_expr_ctx;        /* -> 0x0058f588                        */
uint8_t *dnd_builtin_table;   /* -> 0x0058fbe8                        */
int32_t *dnd_step_rate;       /* -> 0x0058fb98                        */

int8_t  *dnd_relative_flag;   /* -> 0x0058f93c                        */
int32_t *dnd_list_ctx;        /* -> 0x0058f85c                        */
void    **PTR_DAT_005436f0;   /* the Delphi empty-string anchor       */
