#include "update_rows.h"

#include <string.h>

#include "catalog_dialog.h"
#include "catalog_model.h"
#include "schedule.h"
#include "window_internal.h"

#define ROWS_KEY "te-update-rows"
/* On the window, which outlives its rows: the question is asked once. */
#define ASKED_KEY "te-update-asked"

/* By TeAutoUpdate. te.ime itself comes from the system's packages, so nothing but plugins is
 * downloaded here (docs/adr/0051-automatic-updates.md). */
static const char *const AUTO_LABELS[] = {"關閉（預設）", "通知", "通知並更新外掛", NULL};

/* Lives as long as the version row; the widgets are all in the same page. */
typedef struct {
    char *ime_dir;
    TeFramework framework;
    GCallback open_catalog;
    GtkWidget *check;
    GtkWidget *status_row;
    GtkWidget *status;
    GtkWidget *open;
    GtkWidget *plugins_row;
    GtkWidget *plugins;
    GtkWidget *catalog;
    TeUpdateCheck found;
    /* The check button had the focus when it turned grey. */
    gboolean refocus;
    /* NULL where nothing could check in the background. */
    GtkWidget *automatic;
    TeAutoUpdate chosen;
    /* The one being stored. */
    TeAutoUpdate choosing;
    /* The list is being set to the stored choice. */
    gboolean showing;
    /* The list had the focus when it turned grey. */
    gboolean refocus_list;
} UpdateRows;

/* The end of a command: `reply` is what it wrote, NULL with the reason in `error` when it
 * failed. */
typedef void (*Finished)(GtkWidget *version_row, const char *reply, const char *error);

static void rows_free(gpointer data) {
    UpdateRows *rows = data;
    g_free(rows->ime_dir);
    g_free(rows);
}

static UpdateRows *rows_of(GtkWidget *version_row) {
    return g_object_get_data(G_OBJECT(version_row), ROWS_KEY);
}

static void announce(GtkWidget *label, const char *text) {
#if GTK_CHECK_VERSION(4, 14, 0)
    gtk_accessible_announce(GTK_ACCESSIBLE(label), text,
                            GTK_ACCESSIBLE_ANNOUNCEMENT_PRIORITY_MEDIUM);
#else
    (void)label;
    (void)text;
#endif
}

static void show_text(GtkWidget *row, GtkWidget *label, const char *text) {
    gtk_label_set_text(GTK_LABEL(label), text);
    gtk_widget_set_visible(row, *text != '\0');
    if (*text != '\0')
        announce(label, text);
}

static void show_plugins(UpdateRows *rows) {
    char text[TE_UPDATE_TEXT_MAX];
    te_update_plugins_text(&rows->found, text, sizeof(text));
    show_text(rows->plugins_row, rows->plugins, text);
    gtk_widget_set_visible(rows->catalog,
                           rows->found.plugins_error[0] == '\0' && rows->found.plugin_count > 0);
}

static void show_found(UpdateRows *rows) {
    char text[TE_UPDATE_TEXT_MAX];
    te_update_release_text(&rows->found, text, sizeof(text));
    show_text(rows->status_row, rows->status, text);
    gtk_widget_set_visible(rows->open, rows->found.page_url[0] != '\0');
    show_plugins(rows);
    gtk_widget_set_sensitive(rows->check, TRUE);
    GtkRoot *root = gtk_widget_get_root(rows->check);
    if (rows->refocus && root != NULL && gtk_root_get_focus(root) == NULL)
        gtk_widget_grab_focus(rows->check);
    rows->refocus = FALSE;
}

static void show_failure(UpdateRows *rows, const char *error) {
    memset(&rows->found, 0, sizeof(rows->found));
    g_strlcpy(rows->found.error, error, sizeof(rows->found.error));
    show_found(rows);
}

typedef struct {
    GtkWidget *version_row;
    const char *name;
    Finished finished;
} Command;

static void command_finish(Command *command, const char *reply, const char *error) {
    command->finished(command->version_row, reply, error);
    g_object_unref(command->version_row);
    g_free(command);
    g_application_release(g_application_get_default());
}

static void on_command_ended(GObject *source, GAsyncResult *result, gpointer user_data) {
    Command *command = user_data;
    GSubprocess *process = G_SUBPROCESS(source);
    char *reply = NULL;
    char *problem = NULL;
    GError *error = NULL;
    char *text = NULL;
    gboolean ended =
        g_subprocess_communicate_utf8_finish(process, result, &reply, &problem, &error);
    if (!ended)
        text = g_strdup_printf("無法執行 %s：%s", command->name, error->message);
    else if (problem != NULL && *g_strstrip(problem) != '\0')
        text = g_strdup(problem);
    else
        text = g_strdup_printf("%s 沒有回應", command->name);
    /* te-plugin explains a failure in its reply, whatever its exit status. */
    gboolean answered = ended && ((reply != NULL && *reply != '\0') ||
                                  (g_subprocess_get_if_exited(process) &&
                                   g_subprocess_get_exit_status(process) == 0));
    command_finish(command, !answered ? NULL : reply != NULL ? reply : "", text);
    g_clear_error(&error);
    g_free(text);
    g_free(reply);
    g_free(problem);
}

/* `finished` runs even when the window was closed in the meantime, so that a choice is stored
 * whole: the program stays until then. */
static void run(GtkWidget *version_row, const char *const *argv, Finished finished) {
    Command *command = g_new0(Command, 1);
    char *base = g_path_get_basename(argv[0]);
    command->name = strcmp(base, "systemctl") == 0 ? "systemctl" : "te-plugin";
    g_free(base);
    command->version_row = g_object_ref(version_row);
    command->finished = finished;
    g_application_hold(g_application_get_default());
    GError *error = NULL;
    GSubprocess *process = g_subprocess_newv(
        argv, G_SUBPROCESS_FLAGS_STDOUT_PIPE | G_SUBPROCESS_FLAGS_STDERR_PIPE, &error);
    if (process == NULL) {
        char *text = g_strdup_printf("無法執行 %s：%s", command->name, error->message);
        command_finish(command, NULL, text);
        g_free(text);
        g_error_free(error);
        return;
    }
    g_subprocess_communicate_utf8_async(process, NULL, NULL, on_command_ended, command);
    g_object_unref(process);
}

static void run_te_plugin(GtkWidget *version_row, const char *name, const char *value,
                          Finished finished) {
    UpdateRows *rows = rows_of(version_row);
    if (rows->ime_dir == NULL) {
        finished(version_row, NULL, "找不到設定資料夾");
        return;
    }
    char *program = te_plugin_program();
    if (program == NULL) {
        finished(version_row, NULL, "找不到 te-plugin");
        return;
    }
    const char *argv[] = {program,  "--ime-dir", rows->ime_dir,
                          "--json", name,        value,
                          NULL};
    run(version_row, argv, finished);
    g_free(program);
}

/* The rows are out of the window once it is closed or shown again. */
static gboolean is_shown(GtkWidget *version_row) {
    return gtk_widget_get_root(version_row) != NULL;
}

static void checked(GtkWidget *version_row, const char *reply, const char *error) {
    UpdateRows *rows = rows_of(version_row);
    char text[TE_UPDATE_TEXT_MAX];
    if (!is_shown(version_row))
        return;
    if (reply == NULL)
        show_failure(rows, error);
    else if (te_update_parse_json(reply, &rows->found, text, sizeof(text)))
        show_found(rows);
    else
        show_failure(rows, text);
}

static void start_check(GtkWidget *version_row) {
    UpdateRows *rows = rows_of(version_row);
    if (!gtk_widget_get_sensitive(rows->check))
        return;
    rows->refocus = gtk_widget_has_focus(rows->check);
    gtk_widget_set_sensitive(rows->check, FALSE);
    gtk_widget_set_visible(rows->open, FALSE);
    gtk_widget_set_visible(rows->plugins_row, FALSE);
    show_text(rows->status_row, rows->status, "檢查中…");
    run_te_plugin(version_row, "check-update", NULL, checked);
}

static void on_check_clicked(GtkButton *button, gpointer user_data) {
    (void)button;
    start_check(user_data);
}

static void run_systemctl(GtkWidget *version_row, gboolean on, Finished finished) {
    const char *argv[TE_SCHEDULE_ARGS];
    te_schedule_command(rows_of(version_row)->framework, on, argv);
    run(version_row, argv, finished);
}

static void show_auto(UpdateRows *rows) {
    rows->showing = TRUE;
    gtk_drop_down_set_selected(GTK_DROP_DOWN(rows->automatic),
                               rows->chosen == TE_AUTO_UNSET ? TE_AUTO_OFF : rows->chosen);
    rows->showing = FALSE;
    gtk_widget_set_sensitive(rows->automatic, TRUE);
    GtkRoot *root = gtk_widget_get_root(rows->automatic);
    if (rows->refocus_list && root != NULL && gtk_root_get_focus(root) == NULL)
        gtk_widget_grab_focus(rows->automatic);
    rows->refocus_list = FALSE;
}

static void auto_failed(GtkWidget *version_row, const char *title, const char *error) {
    if (!is_shown(version_row))
        return;
    UpdateRows *rows = rows_of(version_row);
    char *text = g_strdup_printf("%s：%s", title, error);
    show_text(rows->status_row, rows->status, text);
    g_free(text);
    show_auto(rows);
}

static void timer_failed_quietly(GtkWidget *version_row, const char *reply, const char *error) {
    (void)version_row;
    if (reply == NULL)
        g_warning("the update timer: %s", error);
}

static void auto_stored(GtkWidget *version_row, const char *reply, const char *error) {
    UpdateRows *rows = rows_of(version_row);
    char text[TE_UPDATE_TEXT_MAX];
    TeAutoUpdate stored = TE_AUTO_UNSET;
    if (reply != NULL && te_auto_update_parse_json(reply, &stored, text, sizeof(text)))
        rows->chosen = stored;
    else
        auto_failed(version_row, "無法變更自動更新", reply == NULL ? error : text);
    if (rows->chosen != rows->choosing)
        return;
    /* A timer that stays does nothing: te-plugin reads the choice first. */
    if (rows->chosen == TE_AUTO_OFF)
        run_systemctl(version_row, FALSE, timer_failed_quietly);
    if (is_shown(version_row))
        show_auto(rows);
}

static void store_auto(GtkWidget *version_row) {
    run_te_plugin(version_row, "auto-update", te_auto_update_name(rows_of(version_row)->choosing),
                  auto_stored);
}

static void timer_enabled(GtkWidget *version_row, const char *reply, const char *error) {
    if (reply == NULL)
        auto_failed(version_row, "無法變更自動更新", error);
    else
        store_auto(version_row);
}

/* The timer comes before the choice and goes after it, so whichever step fails, nothing runs
 * that the user did not choose. */
static void set_auto(GtkWidget *version_row, TeAutoUpdate choice) {
    UpdateRows *rows = rows_of(version_row);
    rows->choosing = choice;
    rows->refocus_list = (gtk_widget_get_state_flags(rows->automatic) &
                          GTK_STATE_FLAG_FOCUS_WITHIN) != 0;
    gtk_widget_set_sensitive(rows->automatic, FALSE);
    if (choice == TE_AUTO_OFF)
        store_auto(version_row);
    else
        run_systemctl(version_row, TRUE, timer_enabled);
}

static void on_auto_selected(GObject *list, GParamSpec *pspec, gpointer user_data) {
    (void)pspec;
    UpdateRows *rows = rows_of(user_data);
    guint selected = gtk_drop_down_get_selected(GTK_DROP_DOWN(list));
    if (!rows->showing && selected < TE_AUTO_UNSET && selected != rows->chosen)
        set_auto(user_data, (TeAutoUpdate)selected);
}

static void on_answered(GObject *source, GAsyncResult *result, gpointer user_data) {
    GtkWindow *window = user_data;
    int button = gtk_alert_dialog_choose_finish(GTK_ALERT_DIALOG(source), result, NULL);
    /* Starting the program again put new rows into the window in the meantime. */
    State *state = open_state(window);
    if (state != NULL)
        set_auto(state->version_row, button == 1 ? TE_AUTO_NOTIFY : TE_AUTO_OFF);
    g_object_unref(window);
}

static void auto_read(GtkWidget *version_row, const char *reply, const char *error) {
    UpdateRows *rows = rows_of(version_row);
    char text[TE_UPDATE_TEXT_MAX];
    if (!is_shown(version_row))
        return;
    if (reply == NULL || !te_auto_update_parse_json(reply, &rows->chosen, text, sizeof(text))) {
        auto_failed(version_row, "無法讀取更新設定", reply == NULL ? error : text);
        return;
    }
    show_auto(rows);
    GObject *window = G_OBJECT(gtk_widget_get_root(version_row));
    if (rows->chosen == TE_AUTO_UNSET) {
        if (g_object_get_data(window, ASKED_KEY) != NULL)
            return;
        g_object_set_data(window, ASKED_KEY, GINT_TO_POINTER(TRUE));
        ask_with(GTK_WINDOW(window), "自動檢查更新？", "每天連到 GitHub 檢查一次，有新版時通知。",
                 "關閉", "通知", on_answered, g_object_ref(window));
    } else if (rows->chosen != TE_AUTO_OFF) {
        /* The choice stays when a package is removed, or the other one is installed. */
        run_systemctl(version_row, TRUE, timer_failed_quietly);
        start_check(version_row);
    }
}

void te_update_window_opened(GtkWidget *version_row) {
    UpdateRows *rows = rows_of(version_row);
    if (rows->automatic == NULL)
        return;
    gtk_widget_set_sensitive(rows->automatic, FALSE);
    run_te_plugin(version_row, "auto-update", NULL, auto_read);
}

static void on_open_clicked(GtkButton *button, gpointer user_data) {
    UpdateRows *rows = rows_of(user_data);
    GtkWindow *window = GTK_WINDOW(gtk_widget_get_root(GTK_WIDGET(button)));
    open_page(window, rows->found.page_url, "無法開啟下載頁");
}

GtkWidget *te_update_version_row_new(const char *ime_dir, TeFramework framework,
                                     GCallback open_catalog) {
    UpdateRows *rows = g_new0(UpdateRows, 1);
    rows->ime_dir = g_strdup(ime_dir);
    rows->framework = framework;
    rows->chosen = TE_AUTO_UNSET;
    rows->open_catalog = open_catalog;
    rows->check = gtk_button_new_with_label("檢查更新");
    GtkWidget *version_row = row_new("版本", te_version(), rows->check);
    g_object_set_data_full(G_OBJECT(version_row), ROWS_KEY, rows, rows_free);
    g_signal_connect(rows->check, "clicked", G_CALLBACK(on_check_clicked), version_row);
    return version_row;
}

/* A row with its own line above, so that both come and go together. */
static GtkWidget *result_row_new(GtkWidget *results, GtkWidget *button, GtkWidget **label) {
    GtkWidget *box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 0);
    gtk_box_append(GTK_BOX(box), gtk_separator_new(GTK_ORIENTATION_HORIZONTAL));
    GtkWidget *row = row_new(NULL, NULL, NULL);
    *label = wrapped_label(NULL);
    gtk_widget_set_hexpand(*label, TRUE);
    gtk_box_append(GTK_BOX(row), *label);
    gtk_widget_set_valign(button, GTK_ALIGN_CENTER);
    gtk_widget_set_visible(button, FALSE);
    gtk_box_append(GTK_BOX(row), button);
    gtk_box_append(GTK_BOX(box), row);
    gtk_widget_set_visible(box, FALSE);
    gtk_box_append(GTK_BOX(results), box);
    return box;
}

GtkWidget *te_update_results_new(GtkWidget *version_row) {
    UpdateRows *rows = rows_of(version_row);
    GtkWidget *results = gtk_box_new(GTK_ORIENTATION_VERTICAL, 0);
    rows->open = gtk_button_new_with_label("開啟下載頁");
    g_signal_connect(rows->open, "clicked", G_CALLBACK(on_open_clicked), version_row);
    rows->status_row = result_row_new(results, rows->open, &rows->status);
    rows->catalog = gtk_button_new_with_label("外掛目錄…");
    g_signal_connect(rows->catalog, "clicked", rows->open_catalog, NULL);
    rows->plugins_row = result_row_new(results, rows->catalog, &rows->plugins);
    return results;
}

GtkWidget *te_update_auto_row_new(GtkWidget *version_row) {
    if (!te_schedule_available())
        return NULL;
    UpdateRows *rows = rows_of(version_row);
    rows->automatic = gtk_drop_down_new_from_strings(AUTO_LABELS);
    g_signal_connect(rows->automatic, "notify::selected", G_CALLBACK(on_auto_selected),
                     version_row);
    return row_new("自動更新", NULL, rows->automatic);
}

void te_update_plugins_changed(GtkWidget *version_row, TeSettingsEditor *editor) {
    UpdateRows *rows = rows_of(version_row);
    if (rows->found.plugin_count == 0)
        return;
    size_t count = te_settings_editor_plugin_count(editor);
    TePluginInfo info;
    for (size_t i = 0; i < count && te_settings_editor_plugin(editor, i, &info); i++)
        te_update_forget_plugin(&rows->found, info.id, info.version);
    show_plugins(rows);
}
