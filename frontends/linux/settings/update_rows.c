#include "update_rows.h"

#include <string.h>

#include "catalog_dialog.h"
#include "catalog_model.h"
#include "window_internal.h"

#define ROWS_KEY "te-update-rows"

/* Lives as long as the version row; the widgets are all in the same page. */
typedef struct {
    char *ime_dir;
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
} UpdateRows;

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

static void on_checked(GObject *source, GAsyncResult *result, gpointer user_data) {
    GtkWidget *version_row = user_data;
    UpdateRows *rows = rows_of(version_row);
    char *reply = NULL;
    char *problem = NULL;
    GError *error = NULL;
    gboolean finished = g_subprocess_communicate_utf8_finish(G_SUBPROCESS(source), result, &reply,
                                                             &problem, &error);
    /* The rows are out of the window once it is closed or shown again. */
    if (gtk_widget_get_root(version_row) != NULL) {
        char text[TE_UPDATE_TEXT_MAX];
        if (!finished) {
            g_snprintf(text, sizeof(text), "無法執行 te-plugin：%s", error->message);
            show_failure(rows, text);
        } else if (reply != NULL && *reply != '\0') {
            if (te_update_parse_json(reply, &rows->found, text, sizeof(text)))
                show_found(rows);
            else
                show_failure(rows, text);
        } else {
            show_failure(rows, problem != NULL && *problem != '\0' ? g_strstrip(problem)
                                                                   : "te-plugin 沒有回應");
        }
    }
    g_clear_error(&error);
    g_free(reply);
    g_free(problem);
    g_object_unref(version_row);
}

static void on_check_clicked(GtkButton *button, gpointer user_data) {
    GtkWidget *version_row = user_data;
    UpdateRows *rows = rows_of(version_row);
    if (rows->ime_dir == NULL) {
        show_failure(rows, "找不到設定資料夾");
        return;
    }
    char *program = te_plugin_program();
    if (program == NULL) {
        show_failure(rows, "找不到 te-plugin");
        return;
    }
    const char *argv[] = {program, "--ime-dir", rows->ime_dir, "check-update", "--json", NULL};
    GError *error = NULL;
    GSubprocess *process = g_subprocess_newv(
        argv, G_SUBPROCESS_FLAGS_STDOUT_PIPE | G_SUBPROCESS_FLAGS_STDERR_PIPE, &error);
    g_free(program);
    if (process == NULL) {
        char *text = g_strdup_printf("無法執行 te-plugin：%s", error->message);
        show_failure(rows, text);
        g_free(text);
        g_error_free(error);
        return;
    }
    rows->refocus = gtk_widget_has_focus(GTK_WIDGET(button));
    gtk_widget_set_sensitive(rows->check, FALSE);
    gtk_widget_set_visible(rows->open, FALSE);
    gtk_widget_set_visible(rows->plugins_row, FALSE);
    show_text(rows->status_row, rows->status, "檢查中…");
    g_subprocess_communicate_utf8_async(process, NULL, NULL, on_checked, g_object_ref(version_row));
    g_object_unref(process);
}

static void on_opened(GObject *source, GAsyncResult *result, gpointer user_data) {
    GtkWindow *window = user_data;
    GError *error = NULL;
    if (!gtk_uri_launcher_launch_finish(GTK_URI_LAUNCHER(source), result, &error)) {
        if (!g_error_matches(error, GTK_DIALOG_ERROR, GTK_DIALOG_ERROR_DISMISSED)) {
            char *detail = g_strdup_printf(
                "%s\n%s", gtk_uri_launcher_get_uri(GTK_URI_LAUNCHER(source)), error->message);
            show_message(window, "無法開啟下載頁", detail);
            g_free(detail);
        }
        g_error_free(error);
    }
    g_object_unref(window);
}

static void on_open_clicked(GtkButton *button, gpointer user_data) {
    UpdateRows *rows = rows_of(user_data);
    GtkWindow *window = GTK_WINDOW(gtk_widget_get_root(GTK_WIDGET(button)));
    GtkUriLauncher *launcher = gtk_uri_launcher_new(rows->found.page_url);
    gtk_uri_launcher_launch(launcher, window, NULL, on_opened, g_object_ref(window));
    g_object_unref(launcher);
}

GtkWidget *te_update_version_row_new(const char *ime_dir, GCallback open_catalog) {
    UpdateRows *rows = g_new0(UpdateRows, 1);
    rows->ime_dir = g_strdup(ime_dir);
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
