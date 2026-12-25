#include "schedule.h"

#include <string.h>

gboolean te_schedule_available(void) {
    char *self = g_file_read_link("/proc/self/exe", NULL);
    if (self == NULL)
        return FALSE;
    char *dir = g_path_get_dirname(self);
    gboolean installed = strcmp(dir, TEIME_LIBEXECDIR) == 0;
    g_free(dir);
    g_free(self);
    /* As sd_booted() asks. */
    return installed && g_file_test("/run/systemd/system", G_FILE_TEST_IS_DIR);
}

void te_schedule_command(TeFramework framework, gboolean on, const char *argv[TE_SCHEDULE_ARGS]) {
    size_t count = 0;
    argv[count++] = "systemctl";
    argv[count++] = "--user";
    argv[count++] = on ? "enable" : "disable";
    argv[count++] = "--now";
    argv[count++] = framework == TE_FRAMEWORK_IBUS ? "ibus-teime-update.timer"
                                                   : "te-ime-fcitx5-update.timer";
    argv[count] = NULL;
}
