/* boot.c — the twin's boot path (Milestone A5).
 *
 * Chain: twin_gamedata_open → room-order section → title room record →
 * instance creation → frames → frame buffer.
 */
#include "boot.h"

#include <stdlib.h>
#include <string.h>

twin_status twin_boot(const char *exe_path, struct twin_boot **out)
{
    (void)exe_path;
    *out = NULL;
    return TWIN_OK;
}
