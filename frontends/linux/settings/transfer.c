#include "transfer.h"

#include "window_internal.h"

#include <string.h>

#include <te_ime.h>

#define EDITOR_KEY "te-editor"
#define KEYS_ONLY_KEY "te-keys-only"
#define WITH_PLUGINS_KEY "te-with-plugins"

typedef struct {
    GtkWindow *window;
    uint32_t scope;
    gboolean with_plugins;
} Export;

/* A modal window over the settings window, with "取消" and `action` under `content`. */
static GtkWindow *dialog_new(GtkWindow *parent, const char *title, GtkAccessibleRole role,
                             GtkWidget *content, const char *action, GCallback clicked,
                             gboolean action_is_default) {
    GtkWindow *dialog = g_object_new(GTK_TYPE_WINDOW, "accessible-role", role, NULL);
    gtk_window_set_title(dialog, title);
    gtk_window_set_transient_for(dialog, parent);
    gtk_window_set_modal(dialog, TRUE);
    gtk_window_set_destroy_with_parent(dialog, TRUE);
    gtk_window_set_resizable(dialog, FALSE);

    GtkWidget *box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 12);
    gtk_widget_set_margin_start(box, 12);
    gtk_widget_set_margin_end(box, 12);
    gtk_widget_set_margin_top(box, 12);
    gtk_widget_set_margin_bottom(box, 12);
    gtk_box_append(GTK_BOX(box), content);

    GtkWidget *footer = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 8);
    gtk_widget_set_halign(footer, GTK_ALIGN_END);
    GtkWidget *cancel = gtk_button_new_with_label("取消");
    gtk_actionable_set_action_name(GTK_ACTIONABLE(cancel), "window.close");
    GtkWidget *accept = gtk_button_new_with_label(action);
    g_signal_connect(accept, "clicked", clicked, dialog);
    gtk_box_append(GTK_BOX(footer), cancel);
    gtk_box_append(GTK_BOX(footer), accept);
    gtk_box_append(GTK_BOX(box), footer);
    gtk_window_set_child(dialog, box);
    gtk_window_set_default_widget(dialog, action_is_default ? accept : cancel);

    GtkEventController *shortcuts = gtk_shortcut_controller_new();
    gtk_shortcut_controller_add_shortcut(GTK_SHORTCUT_CONTROLLER(shortcuts),
                                         gtk_shortcut_new(gtk_keyval_trigger_new(GDK_KEY_Escape, 0),
                                                          gtk_named_action_new("window.close")));
    gtk_widget_add_controller(GTK_WIDGET(dialog), shortcuts);
    return dialog;
}

static void dialog_present(GtkWindow *dialog) {
    gtk_window_present(dialog);
    /* A focused check button takes Enter for itself, so the focus starts on the default. */
    gtk_widget_grab_focus(gtk_window_get_default_widget(dialog));
}

static GListModel *file_filters(void) {
    GListStore *filters = g_list_store_new(GTK_TYPE_FILE_FILTER);
    GtkFileFilter *settings = gtk_file_filter_new();
    gtk_file_filter_set_name(settings, "te.ime 設定");
    gtk_file_filter_add_suffix(settings, "ini");
    gtk_file_filter_add_suffix(settings, "txt");
    g_list_store_append(filters, settings);
    g_object_unref(settings);
    GtkFileFilter *all = gtk_file_filter_new();
    gtk_file_filter_set_name(all, "所有檔案");
    gtk_file_filter_add_pattern(all, "*");
    g_list_store_append(filters, all);
    g_object_unref(all);
    return G_LIST_MODEL(filters);
}

/* Closing a file dialog is no error to report. */
static void report_dialog_error(GtkWindow *window, const char *title, GError *error) {
    if (open_state(window) != NULL &&
        g_error_matches(error, GTK_DIALOG_ERROR, GTK_DIALOG_ERROR_FAILED))
        show_message(window, title, error->message);
    g_clear_error(&error);
}

static void write_export(const Export *request, GFile *file) {
    State *state = open_state(request->window);
    if (state == NULL)
        return;
    const char *text =
        te_settings_editor_export(state->editor, request->scope, request->with_plugins);
    char *name = g_file_get_parse_name(file);
    GError *error = NULL;
    /* GTK asked about overwriting the name as typed, so no extension is added to it. */
    if (text != NULL && g_file_replace_contents(file, text, strlen(text), NULL, FALSE,
                                                G_FILE_CREATE_NONE, NULL, NULL, &error)) {
        show_message(request->window, "已匯出", name);
    } else {
        char *detail =
            error != NULL ? g_strdup_printf("%s\n%s", name, error->message) : g_strdup(name);
        show_message(request->window, "無法匯出設定", detail);
        g_free(detail);
    }
    g_clear_error(&error);
    g_free(name);
}

static void on_save_chosen(GObject *source, GAsyncResult *result, gpointer user_data) {
    Export *request = user_data;
    GError *error = NULL;
    GFile *file = gtk_file_dialog_save_finish(GTK_FILE_DIALOG(source), result, &error);
    if (file != NULL) {
        write_export(request, file);
        g_object_unref(file);
    } else {
        report_dialog_error(request->window, "無法匯出設定", error);
    }
    g_object_unref(request->window);
    g_free(request);
}

static void on_export_accepted(GtkButton *button, gpointer user_data) {
    (void)button;
    GtkWindow *options = user_data;
    Export *request = g_new0(Export, 1);
    request->window = g_object_ref(gtk_window_get_transient_for(options));
    GtkCheckButton *keys_only = g_object_get_data(G_OBJECT(options), KEYS_ONLY_KEY);
    GtkCheckButton *with_plugins = g_object_get_data(G_OBJECT(options), WITH_PLUGINS_KEY);
    request->scope = gtk_check_button_get_active(keys_only) ? TE_EXPORT_KEYS : TE_EXPORT_ALL;
    request->with_plugins = gtk_check_button_get_active(with_plugins);
    gtk_window_destroy(options);

    GtkFileDialog *dialog = gtk_file_dialog_new();
    gtk_file_dialog_set_title(dialog, "匯出設定");
    gtk_file_dialog_set_initial_name(dialog, "te.ime 設定.ini");
    gtk_file_dialog_set_accept_label(dialog, "匯出");
    GListModel *filters = file_filters();
    gtk_file_dialog_set_filters(dialog, filters);
    g_object_unref(filters);
    gtk_file_dialog_save(dialog, request->window, NULL, on_save_chosen, request);
    g_object_unref(dialog);
}

/* GTK 4.14 calls a grouped check button a check box to screen readers. */
static GtkWidget *radio_new(const char *label) {
    return g_object_new(GTK_TYPE_CHECK_BUTTON, "accessible-role", GTK_ACCESSIBLE_ROLE_RADIO,
                        "label", label, NULL);
}

void te_export_settings(GtkWindow *window) {
    GtkWidget *content = gtk_box_new(GTK_ORIENTATION_VERTICAL, 4);
    GtkWidget *all = radio_new("全部設定");
    GtkWidget *keys_only = radio_new("按鍵與標點");
    gtk_check_button_set_group(GTK_CHECK_BUTTON(keys_only), GTK_CHECK_BUTTON(all));
    gtk_check_button_set_active(GTK_CHECK_BUTTON(all), TRUE);
    GtkWidget *with_plugins = gtk_check_button_new_with_label("含外掛開關");
    gtk_widget_set_margin_top(with_plugins, 12);
    gtk_box_append(GTK_BOX(content), all);
    gtk_box_append(GTK_BOX(content), keys_only);
    gtk_box_append(GTK_BOX(content), with_plugins);

    GtkWindow *options = dialog_new(window, "匯出設定", GTK_ACCESSIBLE_ROLE_DIALOG, content,
                                    "匯出…", G_CALLBACK(on_export_accepted), TRUE);
    gtk_widget_set_size_request(content, 240, -1);
    g_object_set_data(G_OBJECT(options), KEYS_ONLY_KEY, keys_only);
    g_object_set_data(G_OBJECT(options), WITH_PLUGINS_KEY, with_plugins);
    dialog_present(options);
}

static void editor_free(gpointer data) {
    te_settings_editor_free(data);
}

static void on_import_accepted(GtkButton *button, gpointer user_data) {
    (void)button;
    GtkWindow *question = user_data;
    GtkWindow *window = g_object_ref(gtk_window_get_transient_for(question));
    gboolean imported =
        te_settings_editor_import(g_object_get_data(G_OBJECT(question), EDITOR_KEY));
    /* Frees the editor, so nothing of it is used from here on. */
    gtk_window_destroy(question);
    if (open_state(window) != NULL) {
        if (imported) {
            reload(window);
        } else {
            const char *path = te_settings_path();
            show_message(window, "無法匯入設定", path != NULL ? path : "找不到設定資料夾");
        }
    }
    g_object_unref(window);
}

/* A long file or setting name breaks anywhere rather than widen the window. */
static GtkWidget *question_label(const char *text) {
    GtkWidget *label = wrapped_label(text);
    gtk_label_set_max_width_chars(GTK_LABEL(label), 40);
    return label;
}

/* Takes `editor`, which holds the text `preview` is about. Not a GtkAlertDialog: the detail can
 * be some 40 lines, which made one 921 px high, its buttons off a small screen. */
static void ask_import(GtkWindow *window, TeSettingsEditor *editor,
                       const TeImportPreview *preview) {
    GtkWidget *content = gtk_box_new(GTK_ORIENTATION_VERTICAL, 12);
    gtk_widget_set_size_request(content, 416, -1);
    GtkWidget *message = question_label(preview->message);
    gtk_widget_add_css_class(message, "heading");
    gtk_box_append(GTK_BOX(content), message);

    GtkWidget *detail = question_label(preview->detail != NULL ? preview->detail : "");
    GtkWidget *scrolled = gtk_scrolled_window_new();
    gtk_scrolled_window_set_policy(GTK_SCROLLED_WINDOW(scrolled), GTK_POLICY_NEVER,
                                   GTK_POLICY_AUTOMATIC);
    /* An overlay scrollbar hides itself, and with it that there is more to read. */
    gtk_scrolled_window_set_overlay_scrolling(GTK_SCROLLED_WINDOW(scrolled), FALSE);
    gtk_scrolled_window_set_propagate_natural_height(GTK_SCROLLED_WINDOW(scrolled), TRUE);
    gtk_scrolled_window_set_max_content_height(GTK_SCROLLED_WINDOW(scrolled), 360);
    gtk_scrolled_window_set_child(GTK_SCROLLED_WINDOW(scrolled), detail);
    /* The label takes no focus, and the keys that scroll need it inside the scrolled window. */
    gtk_widget_set_focusable(scrolled, TRUE);
    gtk_box_append(GTK_BOX(content), scrolled);

    GtkWindow *question = dialog_new(window, "匯入設定", GTK_ACCESSIBLE_ROLE_ALERT_DIALOG, content,
                                     "匯入", G_CALLBACK(on_import_accepted), FALSE);
    g_object_set_data_full(G_OBJECT(question), EDITOR_KEY, editor, editor_free);
    gtk_accessible_update_relation(GTK_ACCESSIBLE(question), GTK_ACCESSIBLE_RELATION_DESCRIBED_BY,
                                   detail, NULL, -1);
    dialog_present(question);
}

static void preview_import(GtkWindow *window, GFile *file) {
    /* An editor of its own: the window replaces its editor whenever it becomes active again,
     * and the one that previewed the file holds the text that was checked. */
    TeSettingsEditor *editor = te_settings_editor_new();
    char *path = g_file_get_path(file);
    TeImportPreview preview;
    if (path == NULL || !te_settings_editor_preview_import(editor, path, &preview)) {
        char *name = g_file_get_parse_name(file);
        show_message(window, "無法匯入設定", name);
        g_free(name);
    } else if (preview.result == TE_IMPORT_ASK) {
        ask_import(window, g_steal_pointer(&editor), &preview);
    } else if (preview.result == TE_IMPORT_NOTHING) {
        show_message(window, preview.message, NULL);
    } else {
        show_message(window, "無法匯入設定", preview.message);
    }
    te_settings_editor_free(editor);
    g_free(path);
}

static void on_open_chosen(GObject *source, GAsyncResult *result, gpointer user_data) {
    GtkWindow *window = user_data;
    GError *error = NULL;
    GFile *file = gtk_file_dialog_open_finish(GTK_FILE_DIALOG(source), result, &error);
    if (file != NULL) {
        if (open_state(window) != NULL)
            preview_import(window, file);
        g_object_unref(file);
    } else {
        report_dialog_error(window, "無法匯入設定", error);
    }
    g_object_unref(window);
}

void te_import_settings(GtkWindow *window) {
    GtkFileDialog *dialog = gtk_file_dialog_new();
    gtk_file_dialog_set_title(dialog, "匯入設定");
    gtk_file_dialog_set_accept_label(dialog, "開啟");
    GListModel *filters = file_filters();
    gtk_file_dialog_set_filters(dialog, filters);
    g_object_unref(filters);
    gtk_file_dialog_open(dialog, window, NULL, on_open_chosen, g_object_ref(window));
    g_object_unref(dialog);
}
