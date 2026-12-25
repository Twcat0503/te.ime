#include <stdio.h>
#include <string.h>

#include <gtk/gtk.h>
#include <te_ime.h>

#include "background.h"
#include "window.h"

/* One window for both copies of the program: a second start brings it to the front. */
#define APP_ID "io.github.twcat0503.teime.Settings"

/* Save failures carry their reason only in the core's log. */
static void log_sink(uint32_t level, const char *target, const char *message, void *user_data) {
    (void)user_data;
    GLogLevelFlags flags = level == TE_LOG_ERROR ? G_LOG_LEVEL_CRITICAL : G_LOG_LEVEL_WARNING;
    g_log_structured(G_LOG_DOMAIN, flags, "TEIME_CATEGORY", target, "MESSAGE", "[%s] %s", target,
                     message);
}

/* Each package installs the program under its own name (docs/adr/0030-linux-settings-window.md),
 * which tells the framework apart. */
static TeFramework framework_of(const char *program) {
    const char *base = strrchr(program, '/');
    base = base != NULL ? base + 1 : program;
    return strncmp(base, "ibus-", 5) == 0 ? TE_FRAMEWORK_IBUS : TE_FRAMEWORK_FCITX5;
}

static void on_activate(GApplication *app, gpointer user_data) {
    te_settings_window_present(GTK_APPLICATION(app), (TeFramework)GPOINTER_TO_INT(user_data));
}

int main(int argc, char **argv) {
    /* Answered before GTK starts, so the smoke test needs no display. */
    if (argc > 1 && strcmp(argv[1], "--version") == 0) {
        printf("te.ime settings %s\n", te_version());
        return 0;
    }
    if (argc > 1 && strcmp(argv[1], "--background-update") == 0)
        return te_background_run(framework_of(argv[0]), argv[0]);
    te_log_set_callback(log_sink, NULL, TE_LOG_WARN);
    GtkApplication *app = gtk_application_new(APP_ID, G_APPLICATION_DEFAULT_FLAGS);
    g_signal_connect(app, "activate", G_CALLBACK(on_activate),
                     GINT_TO_POINTER(framework_of(argv[0])));
    int status = g_application_run(G_APPLICATION(app), 0, NULL);
    g_object_unref(app);
    return status;
}
