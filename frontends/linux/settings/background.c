#include "background.h"

#include <unistd.h>

#include <gio/gio.h>

#include "catalog_dialog.h"
#include "catalog_model.h"

#define NAME "org.freedesktop.Notifications"
#define PATH "/org/freedesktop/Notifications"
/* The interval of the timer: a notification kept in the desktop's list can be clicked until
 * the next run. */
#define LONGEST_SECONDS (4 * 60 * 60)
/* NotificationClosed: the time of the bubble is over, but it may still be in the list. */
#define REASON_EXPIRED 1

typedef struct {
    GMainLoop *loop;
    guint32 id;
    char *token;
    gboolean clicked;
} Notice;

static void on_signal(GDBusConnection *bus, const char *sender, const char *path,
                      const char *interface, const char *signal, GVariant *parameters,
                      gpointer user_data) {
    (void)bus;
    (void)sender;
    (void)path;
    (void)interface;
    Notice *notice = user_data;
    guint32 id = 0;
    if (g_variant_is_of_type(parameters, G_VARIANT_TYPE("(us)"))) {
        const char *text = NULL;
        g_variant_get(parameters, "(u&s)", &id, &text);
        if (id != notice->id)
            return;
        if (g_str_equal(signal, "ActivationToken")) {
            g_free(notice->token);
            notice->token = g_strdup(text);
        } else if (g_str_equal(signal, "ActionInvoked")) {
            notice->clicked = TRUE;
            g_main_loop_quit(notice->loop);
        }
    } else if (g_str_equal(signal, "NotificationClosed") &&
               g_variant_is_of_type(parameters, G_VARIANT_TYPE("(uu)"))) {
        guint32 reason = 0;
        g_variant_get(parameters, "(uu)", &id, &reason);
        if (id == notice->id && reason != REASON_EXPIRED)
            g_main_loop_quit(notice->loop);
    }
}

static void on_vanished(GDBusConnection *bus, const char *name, gpointer user_data) {
    (void)bus;
    (void)name;
    g_main_loop_quit(((Notice *)user_data)->loop);
}

static gboolean on_too_long(gpointer user_data) {
    g_main_loop_quit(((Notice *)user_data)->loop);
    return G_SOURCE_REMOVE;
}

/* What the desktop's notifications can do; NULL when nothing shows any. */
static char **capabilities(GDBusConnection *bus) {
    GVariant *reply =
        g_dbus_connection_call_sync(bus, NAME, PATH, NAME, "GetCapabilities", NULL,
                                    G_VARIANT_TYPE("(as)"), G_DBUS_CALL_FLAGS_NONE, -1, NULL, NULL);
    if (reply == NULL)
        return NULL;
    char **found = NULL;
    g_variant_get(reply, "(^as)", &found);
    g_variant_unref(reply);
    return found;
}

/* Whether there is something to tell. Nobody is there to read a failure; the next run tries
 * again. */
static gboolean check(TeUpdateCheck *found) {
    const char *settings = te_settings_path();
    char *plugin = te_plugin_program();
    if (settings == NULL || plugin == NULL) {
        g_free(plugin);
        return FALSE;
    }
    char *dir = g_path_get_dirname(settings);
    gboolean metered = g_network_monitor_get_network_metered(g_network_monitor_get_default());
    const char *argv[] = {plugin,   "--ime-dir",
                          dir,      "background-update",
                          "--json", metered ? "--metered" : NULL,
                          NULL};
    GSubprocess *process = g_subprocess_newv(
        argv, G_SUBPROCESS_FLAGS_STDOUT_PIPE | G_SUBPROCESS_FLAGS_STDERR_SILENCE, NULL);
    char *reply = NULL;
    bool announce = false;
    if (process != NULL) {
        if (g_subprocess_communicate_utf8(process, NULL, NULL, &reply, NULL, NULL) && reply != NULL)
            te_background_parse_json(reply, &announce, found, NULL, 0);
        g_object_unref(process);
    }
    g_free(reply);
    g_free(dir);
    g_free(plugin);
    return announce;
}

/* Whether the user clicked the notification. */
static gboolean show(GDBusConnection *bus, char **can, const char *icon, const char *title,
                     const char *text, Notice *notice) {
    const char *const *features = (const char *const *)can;
    gboolean clickable = g_strv_contains(features, "actions");
    if (*text == '\0' && clickable)
        text = "按這裡開啟設定";
    char *body = g_strv_contains(features, "body-markup") ? g_markup_escape_text(text, -1)
                                                          : g_strdup(text);
    GVariantBuilder actions;
    g_variant_builder_init(&actions, G_VARIANT_TYPE("as"));
    if (clickable) {
        g_variant_builder_add(&actions, "s", "default");
        g_variant_builder_add(&actions, "s", "開啟設定");
    }
    guint signals = g_dbus_connection_signal_subscribe(bus, NAME, NAME, NULL, PATH, NULL,
                                                       G_DBUS_SIGNAL_FLAGS_NONE, on_signal, notice,
                                                       NULL);
    GVariant *reply = g_dbus_connection_call_sync(
        bus, NAME, PATH, NAME, "Notify",
        g_variant_new("(susssasa{sv}i)", "te.ime", 0u, icon, title, body, &actions, NULL, -1),
        G_VARIANT_TYPE("(u)"), G_DBUS_CALL_FLAGS_NONE, -1, NULL, NULL);
    g_free(body);
    if (reply != NULL) {
        g_variant_get(reply, "(u)", &notice->id);
        g_variant_unref(reply);
        if (clickable) {
            guint watch = g_bus_watch_name_on_connection(bus, NAME, G_BUS_NAME_WATCHER_FLAGS_NONE,
                                                         NULL, on_vanished, notice, NULL);
            guint longest = g_timeout_add_seconds(LONGEST_SECONDS, on_too_long, notice);
            g_main_loop_run(notice->loop);
            if (g_main_context_find_source_by_id(NULL, longest) != NULL)
                g_source_remove(longest);
            g_bus_unwatch_name(watch);
        }
    }
    g_dbus_connection_signal_unsubscribe(bus, signals);
    return notice->clicked;
}

int te_background_run(TeFramework framework, char *program) {
    /* Asked first: te-plugin tells of a version once, which would be lost without a desktop
     * that shows it, as in a login over SSH. */
    GDBusConnection *bus = g_bus_get_sync(G_BUS_TYPE_SESSION, NULL, NULL);
    char **can = bus != NULL ? capabilities(bus) : NULL;
    static TeUpdateCheck found;
    char title[TE_UPDATE_TEXT_MAX];
    char text[TE_UPDATE_TEXT_MAX];
    Notice notice = {g_main_loop_new(NULL, FALSE), 0, NULL, FALSE};
    gboolean clicked = can != NULL && check(&found) &&
                       te_update_notice(&found, title, text, sizeof(title)) &&
                       show(bus, can, framework == TE_FRAMEWORK_IBUS ? "ibus-teime" : "fcitx-teime",
                            title, text, &notice);
    if (clicked) {
        /* The window takes the place of this process: systemd ends whatever else a service
         * started once its main process is gone. */
        if (notice.token != NULL) {
            g_setenv("XDG_ACTIVATION_TOKEN", notice.token, TRUE);
            g_setenv("DESKTOP_STARTUP_ID", notice.token, TRUE);
        }
        char *argv[] = {program, NULL};
        execvp(program, argv);
    }
    g_free(notice.token);
    g_main_loop_unref(notice.loop);
    g_strfreev(can);
    g_clear_object(&bus);
    return clicked ? 1 : 0;
}
