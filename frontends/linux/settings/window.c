#include "window.h"
#include "catalog_dialog.h"
#include "sync_dialog.h"

#include <string.h>

#include <te_ime.h>

#define STATE_KEY "te-state"
#define MAX_PROBLEMS_LISTED 15

/* The editor behind the window; replaced whole when the window is shown again. */
typedef struct {
    TeSettingsEditor *editor;
    TeFramework framework;
    /* The controls are being set to the file's values, which need no saving. */
    gboolean showing;
    GtkWidget *stack;
    GtkWidget *bar;
    GtkWidget *bar_label;
    GtkWidget *marks_grid;
    GtkWidget *code_apps_list;
    GtkWidget *code_app_entry;
    GtkWidget *plugins_list;
} State;

static void state_free(gpointer data) {
    State *state = data;
    te_settings_editor_free(state->editor);
    g_free(state);
}

static GtkWindow *window_of(GtkWidget *widget) {
    return GTK_WINDOW(gtk_widget_get_root(widget));
}

static State *state_of(GtkWindow *window) {
    return g_object_get_data(G_OBJECT(window), STATE_KEY);
}

/* The state whose editor a change of `widget` goes into; NULL while the controls are being set
 * to the file's values. */
static State *edited_state(GtkWidget *widget) {
    State *state = state_of(window_of(widget));
    return state != NULL && !state->showing ? state : NULL;
}

static void show_message(GtkWindow *window, const char *title, const char *detail) {
    GtkAlertDialog *dialog = gtk_alert_dialog_new("%s", title);
    if (detail != NULL)
        gtk_alert_dialog_set_detail(dialog, detail);
    /* GTK's own "Close" follows the system language; the window is in Chinese whatever it is. */
    const char *buttons[] = {"好", NULL};
    gtk_alert_dialog_set_buttons(dialog, buttons);
    gtk_alert_dialog_show(dialog, window);
    g_object_unref(dialog);
}

/* Asks `question` with `cancel` and `action`; `chosen` gets a reference to the window, which
 * may be closed before the dialog ends, and runs `action` on 1. */
static void ask(GtkWindow *window, const char *question, const char *detail, const char *cancel,
                const char *action, GAsyncReadyCallback chosen) {
    GtkAlertDialog *dialog = gtk_alert_dialog_new("%s", question);
    gtk_alert_dialog_set_detail(dialog, detail);
    const char *buttons[] = {cancel, action, NULL};
    gtk_alert_dialog_set_buttons(dialog, buttons);
    gtk_alert_dialog_set_cancel_button(dialog, 0);
    gtk_alert_dialog_set_default_button(dialog, 0);
    gtk_alert_dialog_choose(dialog, window, NULL, chosen, g_object_ref(window));
    g_object_unref(dialog);
}

/* The te.ime folder, which holds the settings file, the learned words and the plugins. */
static char *ime_dir(void) {
    const char *path = te_settings_path();
    return path != NULL ? g_path_get_dirname(path) : NULL;
}

/* Sets the keys of every action, what the checks find about them, and the problem bar to what
 * the editor holds now; settings such as `shift_toggle` change the keys too. */
static void show_derived(GtkWindow *window);

static gboolean save(GtkWindow *window) {
    State *state = state_of(window);
    gboolean saved = te_settings_editor_save(state->editor);
    if (!saved) {
        const char *path = te_settings_path();
        show_message(window, "無法儲存設定檔", path != NULL ? path : "找不到存放設定的資料夾。");
    }
    show_derived(window);
    return saved;
}

/* Saved at once, as the macOS window does (docs/adr/0029-macos-settings-window.md). */
static void set_value(GtkWidget *widget, const char *name, const char *value) {
    State *state = edited_state(widget);
    if (state != NULL && te_settings_editor_set(state->editor, name, value))
        save(window_of(widget));
}

static void on_list_changed(GObject *object, GParamSpec *pspec, gpointer user_data) {
    (void)pspec;
    (void)user_data;
    if (edited_state(GTK_WIDGET(object)) == NULL)
        return;
    const TeEntries *entries = g_object_get_data(object, "te-entries");
    guint selected = gtk_drop_down_get_selected(GTK_DROP_DOWN(object));
    if (entries == NULL || selected >= entries->count)
        return;
    set_value(GTK_WIDGET(object), g_object_get_data(object, "te-name"),
              entries->entries[selected].value);
}

static void on_switch_changed(GObject *object, GParamSpec *pspec, gpointer user_data) {
    (void)pspec;
    (void)user_data;
    set_value(GTK_WIDGET(object), g_object_get_data(object, "te-name"),
              gtk_switch_get_active(GTK_SWITCH(object)) ? "on" : "off");
}

static void on_mark_toggled(GtkCheckButton *button, gpointer user_data) {
    (void)user_data;
    GtkWidget *widget = GTK_WIDGET(button);
    State *state = edited_state(widget);
    uint32_t key = GPOINTER_TO_UINT(g_object_get_data(G_OBJECT(button), "te-mark"));
    if (state != NULL && te_settings_editor_set_punctuation_half_width(
                             state->editor, key, !gtk_check_button_get_active(button)))
        save(window_of(widget));
}

static void on_plugin_changed(GObject *object, GParamSpec *pspec, gpointer user_data) {
    (void)pspec;
    (void)user_data;
    State *state = edited_state(GTK_WIDGET(object));
    const char *id = g_object_get_data(object, "te-plugin");
    gboolean on = gtk_switch_get_active(GTK_SWITCH(object));
    if (state != NULL && te_settings_editor_set_plugin_enabled(state->editor, id, on))
        save(window_of(GTK_WIDGET(object)));
}

static void on_forget_chosen(GObject *source, GAsyncResult *result, gpointer user_data) {
    GtkWindow *window = user_data;
    if (gtk_alert_dialog_choose_finish(GTK_ALERT_DIALOG(source), result, NULL) == 1) {
        gint64 words = te_user_words_forget();
        if (words < 0) {
            char *dir = ime_dir();
            char *learned = dir != NULL ? g_build_filename(dir, "learned", NULL) : NULL;
            show_message(window, "無法清除記住的詞",
                         learned != NULL ? learned : "找不到存放設定的資料夾。");
            g_free(learned);
            g_free(dir);
        } else {
            char *title = g_strdup_printf("已清除 %" G_GINT64_FORMAT " 個記住的詞", words);
            show_message(window, title, "正在使用的程式切換視窗之後生效。");
            g_free(title);
        }
    }
    g_object_unref(window);
}

static void on_forget_clicked(GtkButton *button, gpointer user_data) {
    (void)user_data;
    /* No file name here: GTK 4.14 mis-measures a long unbreakable Latin word wrapped among
     * Chinese in a dialog and logs a critical. */
    ask(window_of(GTK_WIDGET(button)), "要清除 te.ime 記住的所有詞嗎？",
        "自訂詞與設定都不會變。清除後無法復原；有使用同步外掛時，其他裝置下次同步也會清除。",
        "取消", "清除", on_forget_chosen);
}

static void on_launched(GObject *source, GAsyncResult *result, gpointer user_data) {
    GtkWindow *window = user_data;
    GError *error = NULL;
    if (!gtk_file_launcher_launch_finish(GTK_FILE_LAUNCHER(source), result, &error)) {
        if (!g_error_matches(error, GTK_DIALOG_ERROR, GTK_DIALOG_ERROR_DISMISSED)) {
            char *path = g_file_get_path(gtk_file_launcher_get_file(GTK_FILE_LAUNCHER(source)));
            char *detail = g_strdup_printf("%s\n%s", path, error->message);
            show_message(window, "無法開啟", detail);
            g_free(detail);
            g_free(path);
        }
        g_error_free(error);
    }
    g_object_unref(window);
}

/* With the user's default application: a text editor for the file, a file manager for a
 * folder. */
static void launch(GtkWindow *window, const char *path) {
    GFile *file = g_file_new_for_path(path);
    GtkFileLauncher *launcher = gtk_file_launcher_new(file);
    gtk_file_launcher_launch(launcher, window, NULL, on_launched, g_object_ref(window));
    g_object_unref(launcher);
    g_object_unref(file);
}

/* A missing file is written first, with every option listed in comments. */
static void open_file(GtkWindow *window) {
    const char *path = te_settings_path();
    if (path == NULL) {
        show_message(window, "無法開啟設定檔", "找不到存放設定的資料夾。");
        return;
    }
    if (!g_file_test(path, G_FILE_TEST_EXISTS) && !save(window))
        return;
    launch(window, path);
}

static void on_open_file_clicked(GtkButton *button, gpointer user_data) {
    (void)user_data;
    open_file(window_of(GTK_WIDGET(button)));
}

static void open_subfolder(GtkButton *button, const char *folder, const char *open_err,
                           const char *mkdir_err) {
    GtkWindow *window = window_of(GTK_WIDGET(button));
    char *dir = ime_dir();
    if (dir == NULL) {
        show_message(window, open_err, "找不到存放設定的資料夾。");
        return;
    }
    char *path = g_build_filename(dir, folder, NULL);
    if (g_mkdir_with_parents(path, 0755) != 0)
        show_message(window, mkdir_err, path);
    else
        launch(window, path);
    g_free(path);
    g_free(dir);
}

static void on_open_plugins_clicked(GtkButton *button, gpointer user_data) {
    (void)user_data;
    open_subfolder(button, "plugins", "無法開啟外掛資料夾", "無法建立外掛資料夾");
}

static void on_open_keymaps_clicked(GtkButton *button, gpointer user_data) {
    (void)user_data;
    open_subfolder(button, "keymaps", "無法開啟鍵位資料夾", "無法建立鍵位資料夾");
}

/* Sets the controls under `widget` to the values of `editor`. */
static void show_values(GtkWidget *widget, TeSettingsEditor *editor);

/* Every control shows the editor's values again, without saving them. */
static void show_all(GtkWindow *window) {
    State *state = state_of(window);
    GtkWidget *root = gtk_window_get_child(window);
    if (state == NULL || root == NULL)
        return;
    state->showing = TRUE;
    show_values(root, state->editor);
    state->showing = FALSE;
    show_derived(window);
}

static void on_reset_keys_chosen(GObject *source, GAsyncResult *result, gpointer user_data) {
    GtkWindow *window = user_data;
    State *state = state_of(window);
    if (gtk_alert_dialog_choose_finish(GTK_ALERT_DIALOG(source), result, NULL) == 1 &&
        state != NULL && te_settings_editor_reset_keys(state->editor)) {
        save(window);
        show_all(window);
    }
    g_object_unref(window);
}

static void on_reset_keys_clicked(GtkButton *button, gpointer user_data) {
    (void)user_data;
    ask(window_of(GTK_WIDGET(button)), "要把所有按鍵與選字鍵還原成風格的預設嗎？",
        "設定檔裡 key. 開頭的設定會改成註解，其他設定不變。", "取消", "重設",
        on_reset_keys_chosen);
}

static void on_reset_all_chosen(GObject *source, GAsyncResult *result, gpointer user_data) {
    GtkWindow *window = user_data;
    State *state = state_of(window);
    if (gtk_alert_dialog_choose_finish(GTK_ALERT_DIALOG(source), result, NULL) == 1 &&
        state != NULL) {
        if (te_settings_editor_reset_all(state->editor)) {
            show_all(window);
        } else {
            const char *path = te_settings_path();
            show_message(window, "無法重設設定檔",
                         path != NULL ? path : "找不到存放設定的資料夾。");
        }
    }
    g_object_unref(window);
}

static void on_reset_all_clicked(GtkButton *button, gpointer user_data) {
    (void)user_data;
    /* No file name, as for forgetting words. */
    ask(window_of(GTK_WIDGET(button)), "要把所有設定還原成預設值嗎？",
        "目前的設定檔會先複製一份備份，放在同一個資料夾。自訂詞、記住的詞與外掛都不會變。",
        "取消", "全部重設", on_reset_all_chosen);
}

static void on_problems_chosen(GObject *source, GAsyncResult *result, gpointer user_data) {
    GtkWindow *window = user_data;
    if (gtk_alert_dialog_choose_finish(GTK_ALERT_DIALOG(source), result, NULL) == 1)
        open_file(window);
    g_object_unref(window);
}

static char *problems_summary(size_t count) {
    return g_strdup_printf("設定檔有 %zu 處沒有使用，那些設定照預設值。", count);
}

static void on_problems_clicked(GtkButton *button, gpointer user_data) {
    (void)user_data;
    GtkWindow *window = window_of(GTK_WIDGET(button));
    State *state = state_of(window);
    size_t count = te_settings_editor_problem_count(state->editor);
    GString *detail = g_string_new(NULL);
    for (size_t i = 0; i < count && i < MAX_PROBLEMS_LISTED; i++) {
        TeSettingsProblem problem;
        if (!te_settings_editor_problem(state->editor, i, &problem))
            continue;
        char line[256];
        te_problem_line(&problem, line, sizeof(line));
        g_string_append_printf(detail, "%s%s", detail->len > 0 ? "\n" : "", line);
    }
    if (count > MAX_PROBLEMS_LISTED)
        g_string_append_printf(detail, "\n另外還有 %zu 處。", count - MAX_PROBLEMS_LISTED);
    char *title = problems_summary(count);
    ask(window, title, detail->str, "關閉", "打開設定檔", on_problems_chosen);
    g_free(title);
    g_string_free(detail, TRUE);
}

static GtkWidget *wrapped_label(const char *text) {
    GtkWidget *label = gtk_label_new(text);
    gtk_label_set_xalign(GTK_LABEL(label), 0);
    gtk_label_set_wrap(GTK_LABEL(label), TRUE);
    gtk_label_set_wrap_mode(GTK_LABEL(label), PANGO_WRAP_WORD_CHAR);
    return label;
}

static GtkWidget *dim_label(const char *text) {
    GtkWidget *label = wrapped_label(text);
    gtk_widget_add_css_class(label, "dim-label");
    return label;
}

/* A row of a section: its text on the left, the control on the right. Without text the control
 * (a button) stands alone. */
static GtkWidget *row_new(const char *text, const char *detail, GtkWidget *control) {
    GtkWidget *row = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 12);
    gtk_widget_set_margin_start(row, 12);
    gtk_widget_set_margin_end(row, 12);
    gtk_widget_set_margin_top(row, 8);
    gtk_widget_set_margin_bottom(row, 8);
    if (text != NULL) {
        GtkWidget *texts = gtk_box_new(GTK_ORIENTATION_VERTICAL, 2);
        gtk_widget_set_hexpand(texts, TRUE);
        gtk_widget_set_valign(texts, GTK_ALIGN_CENTER);
        GtkWidget *label = wrapped_label(text);
        gtk_box_append(GTK_BOX(texts), label);
        if (detail != NULL)
            gtk_box_append(GTK_BOX(texts), dim_label(detail));
        gtk_box_append(GTK_BOX(row), texts);
        if (control != NULL)
            gtk_label_set_mnemonic_widget(GTK_LABEL(label), control);
    }
    if (control != NULL) {
        gtk_widget_set_valign(control, GTK_ALIGN_CENTER);
        gtk_box_append(GTK_BOX(row), control);
    }
    return row;
}

/* A heading, when there is a title, and a framed column of rows: the grouped look of GNOME and
 * KDE settings. */
static GtkWidget *section_new(GtkWidget *page, const char *title) {
    if (title != NULL) {
        GtkWidget *heading = gtk_label_new(NULL);
        char *markup = g_markup_printf_escaped("<b>%s</b>", title);
        gtk_label_set_markup(GTK_LABEL(heading), markup);
        g_free(markup);
        gtk_label_set_xalign(GTK_LABEL(heading), 0);
        gtk_label_set_wrap(GTK_LABEL(heading), TRUE);
        gtk_widget_set_margin_top(heading, 12);
        gtk_box_append(GTK_BOX(page), heading);
    }
    GtkWidget *frame = gtk_frame_new(NULL);
    GtkWidget *rows = gtk_box_new(GTK_ORIENTATION_VERTICAL, 0);
    gtk_frame_set_child(GTK_FRAME(frame), rows);
    gtk_box_append(GTK_BOX(page), frame);
    return rows;
}

static void section_add(GtkWidget *rows, GtkWidget *row) {
    if (gtk_widget_get_first_child(rows) != NULL)
        gtk_box_append(GTK_BOX(rows), gtk_separator_new(GTK_ORIENTATION_HORIZONTAL));
    gtk_box_append(GTK_BOX(rows), row);
}

static GtkWidget *button_new(const char *label, GCallback clicked) {
    GtkWidget *button = gtk_button_new_with_label(label);
    gtk_widget_set_halign(button, GTK_ALIGN_START);
    g_signal_connect(button, "clicked", clicked, NULL);
    return button;
}

/* A button on a row of its own. */
static void add_button(GtkWidget *section, const char *label, GCallback clicked) {
    section_add(section, row_new(NULL, NULL, button_new(label, clicked)));
}

static gboolean same_entries(const TeEntries *a, const TeEntries *b) {
    if (a->count != b->count)
        return FALSE;
    for (size_t i = 0; i < a->count; i++) {
        if (strcmp(a->entries[i].value, b->entries[i].value) != 0 ||
            strcmp(a->entries[i].label, b->entries[i].label) != 0)
            return FALSE;
    }
    return TRUE;
}

/* The entries of `row` for the value in the file, with the current one selected. A value
 * typed into the file may need an entry of its own, so the entries are made again; the list
 * keeps its model while they stay the same, so a click that makes the window active is not
 * lost to a new model. */
static void show_entries(GtkDropDown *dropdown, const TeRow *row, TeSettingsEditor *editor) {
    TeEntries *entries = g_new(TeEntries, 1);
    te_row_entries(editor, row, te_settings_editor_get(editor, row->name), entries);
    guint selected =
        entries->selected < entries->count ? (guint)entries->selected : GTK_INVALID_LIST_POSITION;
    const TeEntries *shown = g_object_get_data(G_OBJECT(dropdown), "te-entries");
    if (shown != NULL && same_entries(shown, entries)) {
        g_free(entries);
    } else {
        const char *labels[TE_ENTRIES_MAX + 1];
        for (size_t i = 0; i < entries->count; i++)
            labels[i] = entries->entries[i].label;
        labels[entries->count] = NULL;
        GtkStringList *model = gtk_string_list_new(labels);
        gtk_drop_down_set_model(dropdown, G_LIST_MODEL(model));
        g_object_unref(model);
        g_object_set_data_full(G_OBJECT(dropdown), "te-entries", entries, g_free);
    }
    if (gtk_drop_down_get_selected(dropdown) != selected)
        gtk_drop_down_set_selected(dropdown, selected);
}

static GtkWidget *list_new(State *state, const TeRow *row) {
    GtkWidget *dropdown = gtk_drop_down_new(NULL, NULL);
    show_entries(GTK_DROP_DOWN(dropdown), row, state->editor);
    g_object_set_data(G_OBJECT(dropdown), "te-row", (gpointer)row);
    g_object_set_data(G_OBJECT(dropdown), "te-name", (gpointer)row->name);
    g_signal_connect(dropdown, "notify::selected", G_CALLBACK(on_list_changed), NULL);
    return dropdown;
}

static GtkWidget *switch_new(State *state, const TeRow *row) {
    GtkWidget *toggle = gtk_switch_new();
    gtk_switch_set_active(GTK_SWITCH(toggle),
                          g_strcmp0(te_settings_editor_get(state->editor, row->name), "on") == 0);
    g_object_set_data(G_OBJECT(toggle), "te-name", (gpointer)row->name);
    g_signal_connect(toggle, "notify::active", G_CALLBACK(on_switch_changed), NULL);
    return toggle;
}

static char *desktop_exec_basename(GAppInfo *info) {
    const char *exec = g_app_info_get_executable(info);
    if (exec == NULL || *exec == '\0')
        return NULL;
    char *base = g_path_get_basename(exec);
    if (base == NULL || *base == '\0') {
        g_free(base);
        return NULL;
    }
    if (g_strcmp0(base, "env") == 0 || g_strcmp0(base, "sh") == 0 ||
        g_strcmp0(base, "bash") == 0) {
        const char *id = g_app_info_get_id(info);
        if (id != NULL && g_str_has_suffix(id, ".desktop")) {
            g_free(base);
            return g_strndup(id, strlen(id) - strlen(".desktop"));
        }
    }
    return base;
}

static void on_code_rule_action_changed(GObject *object, GParamSpec *pspec, gpointer user_data) {
    (void)pspec;
    (void)user_data;
    State *state = edited_state(GTK_WIDGET(object));
    if (state == NULL)
        return;
    const char *pattern = g_object_get_data(object, "te-app-pattern");
    guint selected = gtk_drop_down_get_selected(GTK_DROP_DOWN(object));
    if (pattern == NULL || selected > 3)
        return;
    static const uint32_t ACTIONS[4] = {
        TE_CODE_APP_PIN_INCLUDE,
        TE_CODE_APP_PIN_INCLUDE_SMART,
        TE_CODE_APP_PIN_INCLUDE_ENGLISH,
        TE_CODE_APP_PIN_EXCLUDE,
    };
    if (te_settings_editor_set_code_app_rule(state->editor, pattern, ACTIONS[selected]))
        save(window_of(GTK_WIDGET(object)));
}

static void on_code_rule_remove_clicked(GtkButton *button, gpointer user_data) {
    (void)user_data;
    State *state = edited_state(GTK_WIDGET(button));
    const char *pattern = g_object_get_data(G_OBJECT(button), "te-app-pattern");
    if (state == NULL || pattern == NULL)
        return;
    if (te_settings_editor_set_code_app_rule(state->editor, pattern, TE_CODE_APP_PIN_CLEAR))
        save(window_of(GTK_WIDGET(button)));
}

static void populate_code_apps(State *state) {
    if (state->code_apps_list == NULL)
        return;
    GtkWidget *child;
    while ((child = gtk_widget_get_first_child(state->code_apps_list)) != NULL)
        gtk_box_remove(GTK_BOX(state->code_apps_list), child);
    size_t count = te_settings_editor_code_app_count(state->editor);
    if (count == 0) {
        gtk_box_append(GTK_BOX(state->code_apps_list),
                       dim_label("尚未設定額外 App 規則；可從上方加入或下方手動輸入。"));
        return;
    }
    GList *desktop_apps = g_app_info_get_all();
    static const char *const RULE_LABELS[] = {"跟隨預設", "Code 智慧", "進場純英文", "排除", NULL};
    for (size_t i = 0; i < count; i++) {
        TeCodeAppEntry entry;
        if (!te_settings_editor_code_app(state->editor, i, &entry))
            continue;
        GtkWidget *row = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 8);
        GtkWidget *text_col = gtk_box_new(GTK_ORIENTATION_VERTICAL, 2);
        gtk_widget_set_hexpand(text_col, TRUE);
        const char *display_name = NULL;
        GIcon *icon = NULL;
        if (strchr(entry.pattern, '*') == NULL) {
            for (GList *l = desktop_apps; l != NULL; l = l->next) {
                GAppInfo *info = G_APP_INFO(l->data);
                char *base = desktop_exec_basename(info);
                gboolean match = base != NULL && g_ascii_strcasecmp(base, entry.pattern) == 0;
                g_free(base);
                if (match) {
                    display_name = g_app_info_get_display_name(info);
                    icon = g_app_info_get_icon(info);
                    break;
                }
            }
        }
        if (icon != NULL) {
            GtkWidget *img = gtk_image_new_from_gicon(icon);
            gtk_image_set_pixel_size(GTK_IMAGE(img), 18);
            gtk_box_append(GTK_BOX(row), img);
        }
        char *title_text = display_name != NULL && g_strcmp0(display_name, entry.pattern) != 0
                               ? g_strdup_printf("%s (%s)", display_name, entry.pattern)
                               : g_strdup(entry.pattern);
        GtkWidget *title = gtk_label_new(title_text);
        gtk_label_set_xalign(GTK_LABEL(title), 0);
        gtk_box_append(GTK_BOX(text_col), title);
        g_free(title_text);
        if (entry.builtin)
            gtk_box_append(GTK_BOX(text_col), dim_label("內建自動偵測"));
        gtk_box_append(GTK_BOX(row), text_col);

        guint selected = 0;
        if (entry.excluded)
            selected = 3;
        else if (g_strcmp0(entry.entry, "smart") == 0)
            selected = 1;
        else if (g_strcmp0(entry.entry, "english") == 0)
            selected = 2;
        GtkWidget *dd = gtk_drop_down_new_from_strings(RULE_LABELS);
        gtk_drop_down_set_selected(GTK_DROP_DOWN(dd), selected);
        g_object_set_data_full(G_OBJECT(dd), "te-app-pattern", g_strdup(entry.pattern), g_free);
        g_signal_connect(dd, "notify::selected", G_CALLBACK(on_code_rule_action_changed), NULL);
        gtk_box_append(GTK_BOX(row), dd);

        GtkWidget *remove_btn = gtk_button_new_with_label("移除");
        g_object_set_data_full(G_OBJECT(remove_btn), "te-app-pattern", g_strdup(entry.pattern),
                               g_free);
        g_signal_connect(remove_btn, "clicked", G_CALLBACK(on_code_rule_remove_clicked), NULL);
        gtk_box_append(GTK_BOX(row), remove_btn);

        gtk_box_append(GTK_BOX(state->code_apps_list), row);
    }
    g_list_free_full(desktop_apps, g_object_unref);
}

static void add_manual_code_app(GtkWidget *anchor, uint32_t action) {
    State *state = edited_state(anchor);
    if (state == NULL || state->code_app_entry == NULL)
        return;
    const char *text = gtk_editable_get_text(GTK_EDITABLE(state->code_app_entry));
    if (te_settings_editor_set_code_app_rule(state->editor, text, action)) {
        gtk_editable_set_text(GTK_EDITABLE(state->code_app_entry), "");
        save(window_of(anchor));
    }
}

static void on_code_app_add_clicked(GtkButton *button, gpointer user_data) {
    (void)user_data;
    add_manual_code_app(GTK_WIDGET(button), TE_CODE_APP_PIN_INCLUDE);
}

static void on_code_app_exclude_clicked(GtkButton *button, gpointer user_data) {
    (void)user_data;
    add_manual_code_app(GTK_WIDGET(button), TE_CODE_APP_PIN_EXCLUDE);
}

static void on_code_app_entry_activate(GtkEntry *entry, gpointer user_data) {
    (void)user_data;
    add_manual_code_app(GTK_WIDGET(entry), TE_CODE_APP_PIN_INCLUDE);
}

static void on_browse_program_done(GObject *source, GAsyncResult *result, gpointer user_data) {
    GtkWindow *window = user_data;
    GFile *file = gtk_file_dialog_open_finish(GTK_FILE_DIALOG(source), result, NULL);
    if (file != NULL) {
        char *path = g_file_get_path(file);
        State *state = state_of(window);
        if (path != NULL && state != NULL) {
            char *base = g_path_get_basename(path);
            if (base != NULL &&
                te_settings_editor_set_code_app_rule(state->editor, base, TE_CODE_APP_PIN_INCLUDE))
                save(window);
            g_free(base);
        }
        g_free(path);
        g_object_unref(file);
    }
    g_object_unref(window);
}

static void on_browse_program_clicked(GtkButton *button, gpointer user_data) {
    (void)user_data;
    GtkWindow *window = window_of(GTK_WIDGET(button));
    GtkFileDialog *dialog = gtk_file_dialog_new();
    gtk_file_dialog_set_title(dialog, "選擇應用程式執行檔");
    gtk_file_dialog_open(dialog, window, NULL, on_browse_program_done, g_object_ref(window));
    g_object_unref(dialog);
}

static void on_picker_choice_clicked(GtkButton *button, gpointer user_data) {
    (void)user_data;
    GtkWindow *parent = g_object_get_data(G_OBJECT(button), "te-parent-window");
    GtkWindow *dialog = g_object_get_data(G_OBJECT(button), "te-picker-dialog");
    const char *exec_name = g_object_get_data(G_OBJECT(button), "te-app-exec");
    uint32_t action = (uint32_t)GPOINTER_TO_UINT(g_object_get_data(G_OBJECT(button), "te-app-act"));
    State *state = parent != NULL ? state_of(parent) : NULL;
    if (state != NULL && exec_name != NULL &&
        te_settings_editor_set_code_app_rule(state->editor, exec_name, action)) {
        save(parent);
    }
    if (dialog != NULL)
        gtk_window_destroy(dialog);
}

static void on_picker_search_changed(GtkSearchEntry *search, gpointer user_data) {
    GtkWidget *list_box = GTK_WIDGET(user_data);
    const char *raw = gtk_editable_get_text(GTK_EDITABLE(search));
    char *query = g_ascii_strdown(raw != NULL ? raw : "", -1);
    for (GtkWidget *row = gtk_widget_get_first_child(list_box); row != NULL;
         row = gtk_widget_get_next_sibling(row)) {
        const char *haystack = g_object_get_data(G_OBJECT(row), "te-search-key");
        gboolean show_row = *query == '\0' || (haystack != NULL && strstr(haystack, query) != NULL);
        gtk_widget_set_visible(row, show_row);
    }
    g_free(query);
}

static void on_pick_installed_app_clicked(GtkButton *button, gpointer user_data) {
    (void)user_data;
    GtkWindow *parent = window_of(GTK_WIDGET(button));
    GtkWidget *dialog = gtk_window_new();
    gtk_window_set_title(GTK_WINDOW(dialog), "從已安裝的應用程式加入");
    gtk_window_set_transient_for(GTK_WINDOW(dialog), parent);
    gtk_window_set_modal(GTK_WINDOW(dialog), TRUE);
    gtk_window_set_default_size(GTK_WINDOW(dialog), 520, 480);

    GtkWidget *vbox = gtk_box_new(GTK_ORIENTATION_VERTICAL, 8);
    gtk_widget_set_margin_start(vbox, 12);
    gtk_widget_set_margin_end(vbox, 12);
    gtk_widget_set_margin_top(vbox, 12);
    gtk_widget_set_margin_bottom(vbox, 12);

    GtkWidget *search = gtk_search_entry_new();
    gtk_box_append(GTK_BOX(vbox), search);

    GtkWidget *list_box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 6);
    GtkWidget *scrolled = gtk_scrolled_window_new();
    gtk_scrolled_window_set_policy(GTK_SCROLLED_WINDOW(scrolled), GTK_POLICY_NEVER,
                                   GTK_POLICY_AUTOMATIC);
    gtk_widget_set_vexpand(scrolled, TRUE);
    gtk_scrolled_window_set_child(GTK_SCROLLED_WINDOW(scrolled), list_box);
    gtk_box_append(GTK_BOX(vbox), scrolled);

    GList *apps = g_app_info_get_all();
    GHashTable *seen = g_hash_table_new_full(g_str_hash, g_str_equal, g_free, NULL);
    for (GList *l = apps; l != NULL; l = l->next) {
        GAppInfo *info = G_APP_INFO(l->data);
        if (!g_app_info_should_show(info))
            continue;
        char *base = desktop_exec_basename(info);
        if (base == NULL || *base == '\0') {
            g_free(base);
            continue;
        }
        char *lower_base = g_ascii_strdown(base, -1);
        if (g_hash_table_contains(seen, lower_base)) {
            g_free(lower_base);
            g_free(base);
            continue;
        }
        g_hash_table_add(seen, lower_base);

        const char *name = g_app_info_get_display_name(info);
        GtkWidget *row = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 8);
        GIcon *icon = g_app_info_get_icon(info);
        GtkWidget *img = icon != NULL ? gtk_image_new_from_gicon(icon)
                                      : gtk_image_new_from_icon_name("application-x-executable");
        gtk_image_set_pixel_size(GTK_IMAGE(img), 20);
        gtk_box_append(GTK_BOX(row), img);

        GtkWidget *text_col = gtk_box_new(GTK_ORIENTATION_VERTICAL, 2);
        gtk_widget_set_hexpand(text_col, TRUE);
        GtkWidget *title = gtk_label_new(name != NULL ? name : base);
        gtk_label_set_xalign(GTK_LABEL(title), 0);
        gtk_box_append(GTK_BOX(text_col), title);
        char *sub = te_code_app_is_builtin(base) ? g_strdup_printf("%s（內建）", base)
                                                 : g_strdup(base);
        gtk_box_append(GTK_BOX(text_col), dim_label(sub));
        g_free(sub);
        gtk_box_append(GTK_BOX(row), text_col);

        GtkWidget *add_btn = gtk_button_new_with_label("加入");
        g_object_set_data(G_OBJECT(add_btn), "te-parent-window", parent);
        g_object_set_data(G_OBJECT(add_btn), "te-picker-dialog", dialog);
        g_object_set_data_full(G_OBJECT(add_btn), "te-app-exec", g_strdup(base), g_free);
        g_object_set_data(G_OBJECT(add_btn), "te-app-act",
                          GUINT_TO_POINTER(TE_CODE_APP_PIN_INCLUDE));
        g_signal_connect(add_btn, "clicked", G_CALLBACK(on_picker_choice_clicked), NULL);
        gtk_box_append(GTK_BOX(row), add_btn);

        GtkWidget *exc_btn = gtk_button_new_with_label("排除");
        g_object_set_data(G_OBJECT(exc_btn), "te-parent-window", parent);
        g_object_set_data(G_OBJECT(exc_btn), "te-picker-dialog", dialog);
        g_object_set_data_full(G_OBJECT(exc_btn), "te-app-exec", g_strdup(base), g_free);
        g_object_set_data(G_OBJECT(exc_btn), "te-app-act",
                          GUINT_TO_POINTER(TE_CODE_APP_PIN_EXCLUDE));
        g_signal_connect(exc_btn, "clicked", G_CALLBACK(on_picker_choice_clicked), NULL);
        gtk_box_append(GTK_BOX(row), exc_btn);

        char *search_raw = g_strdup_printf("%s %s", name != NULL ? name : "", base);
        char *search_key = g_ascii_strdown(search_raw, -1);
        g_object_set_data_full(G_OBJECT(row), "te-search-key", search_key, g_free);
        g_free(search_raw);
        g_free(base);

        gtk_box_append(GTK_BOX(list_box), row);
    }
    g_hash_table_destroy(seen);
    g_list_free_full(apps, g_object_unref);

    g_signal_connect(search, "search-changed", G_CALLBACK(on_picker_search_changed), list_box);
    gtk_window_set_child(GTK_WINDOW(dialog), vbox);
    gtk_window_present(GTK_WINDOW(dialog));
}

static GtkWidget *code_apps_new(State *state) {
    GtkWidget *box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 8);
    gtk_widget_set_margin_start(box, 12);
    gtk_widget_set_margin_end(box, 12);
    gtk_widget_set_margin_top(box, 8);
    gtk_widget_set_margin_bottom(box, 8);

    GtkWidget *toolbar = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 8);
    gtk_box_append(GTK_BOX(toolbar),
                   button_new("從已安裝的應用程式加入…",
                              G_CALLBACK(on_pick_installed_app_clicked)));
    gtk_box_append(GTK_BOX(toolbar),
                   button_new("瀏覽程式…", G_CALLBACK(on_browse_program_clicked)));
    gtk_box_append(GTK_BOX(box), toolbar);

    GtkWidget *manual = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 8);
    state->code_app_entry = gtk_entry_new();
    gtk_entry_set_placeholder_text(GTK_ENTRY(state->code_app_entry),
                                   "手動輸入程式名或 * 萬用字元（例如 jetbrains-*）");
    gtk_widget_set_hexpand(state->code_app_entry, TRUE);
    g_signal_connect(state->code_app_entry, "activate",
                     G_CALLBACK(on_code_app_entry_activate), NULL);
    gtk_box_append(GTK_BOX(manual), state->code_app_entry);
    gtk_box_append(GTK_BOX(manual), button_new("加入", G_CALLBACK(on_code_app_add_clicked)));
    gtk_box_append(GTK_BOX(manual),
                   button_new("排除", G_CALLBACK(on_code_app_exclude_clicked)));
    gtk_box_append(GTK_BOX(box), manual);

    state->code_apps_list = gtk_box_new(GTK_ORIENTATION_VERTICAL, 6);
    populate_code_apps(state);
    gtk_box_append(GTK_BOX(box), state->code_apps_list);

    GString *builtin_text = g_string_new(NULL);
    size_t bcount = te_builtin_ide_app_count();
    for (size_t i = 0; i < bcount; i++) {
        const char *pat = te_builtin_ide_app(i);
        if (pat != NULL)
            g_string_append_printf(builtin_text, "%s%s", i > 0 ? ", " : "", pat);
    }
    GtkWidget *expander = gtk_expander_new("檢視內建自動偵測的 IDE 與終端機");
    GtkWidget *exp_box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 4);
    gtk_box_append(GTK_BOX(exp_box), dim_label(builtin_text->str));
    gtk_box_append(GTK_BOX(exp_box),
                   dim_label("提示：Flatpak／Wayland 程式若名稱不同，可於該視窗直接從 IBus／Fcitx5 選單點選「一律開啟」。"));
    gtk_expander_set_child(GTK_EXPANDER(expander), exp_box);
    gtk_box_append(GTK_BOX(box), expander);
    g_string_free(builtin_text, TRUE);
    return box;
}

static void populate_marks(State *state) {
    if (state->marks_grid == NULL)
        return;
    GtkWidget *child;
    while ((child = gtk_widget_get_first_child(state->marks_grid)) != NULL)
        gtk_grid_remove(GTK_GRID(state->marks_grid), child);
    size_t count = te_settings_editor_punctuation_mark_count(state->editor);
    for (size_t i = 0; i < count; i++) {
        TePunctuationMark mark;
        if (!te_settings_editor_punctuation_mark(state->editor, i, &mark))
            continue;
        GtkWidget *check = gtk_check_button_new_with_label(mark.full_width);
        gtk_check_button_set_active(
            GTK_CHECK_BUTTON(check),
            !te_settings_editor_punctuation_half_width(state->editor, mark.key));
        gtk_widget_set_tooltip_text(check, mark.typed);
        g_object_set_data(G_OBJECT(check), "te-mark", GUINT_TO_POINTER(mark.key));
        g_signal_connect(check, "toggled", G_CALLBACK(on_mark_toggled), NULL);
        gtk_grid_attach(GTK_GRID(state->marks_grid), check, (int)(i % 7), (int)(i / 7), 1, 1);
    }
}

/* The marks in rows of seven, the full-width mark on each; the keys show as a tooltip. */
static GtkWidget *marks_new(State *state, const char *note) {
    GtkWidget *box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 8);
    gtk_widget_set_margin_start(box, 12);
    gtk_widget_set_margin_end(box, 12);
    gtk_widget_set_margin_top(box, 8);
    gtk_widget_set_margin_bottom(box, 8);
    gtk_box_append(GTK_BOX(box), dim_label(note));
    state->marks_grid = gtk_grid_new();
    gtk_grid_set_column_homogeneous(GTK_GRID(state->marks_grid), TRUE);
    gtk_grid_set_row_spacing(GTK_GRID(state->marks_grid), 4);
    populate_marks(state);
    gtk_box_append(GTK_BOX(box), state->marks_grid);
    return box;
}

/* An action's row: its name, what the checks find under it, and its keys as the core labels
 * them. Recording comes in phase 3 (docs/adr/0036-settings-tabs-and-shortcut-recording.md
 * decision 8); until then the keys are changed in the file. */
static GtkWidget *keys_row_new(const TeAction *action) {
    GtkWidget *keys = gtk_label_new(NULL);
    gtk_label_set_xalign(GTK_LABEL(keys), 1);
    gtk_label_set_selectable(GTK_LABEL(keys), TRUE);
    g_object_set_data_full(G_OBJECT(keys), "te-keys", g_strdup(action->name), g_free);
    GtkWidget *row = row_new(action->label, NULL, keys);
    GtkWidget *findings = wrapped_label(NULL);
    gtk_widget_set_visible(findings, FALSE);
    g_object_set_data_full(G_OBJECT(findings), "te-findings", g_strdup(action->name), g_free);
    gtk_box_append(GTK_BOX(gtk_widget_get_first_child(row)), findings);
    return row;
}

/* The findings of the last check about `action`; notes dimmed, as the Windows window shows
 * them. */
static void show_findings(GtkWidget *label, TeSettingsEditor *editor, const char *action) {
    GString *text = g_string_new(NULL);
    gboolean serious = FALSE;
    TeKeyFinding finding;
    for (size_t i = 0; te_settings_editor_finding(editor, i, &finding); i++) {
        if (g_strcmp0(finding.action, action) != 0)
            continue;
        char line[512];
        te_finding_text(&finding, line, sizeof(line));
        g_string_append_printf(text, "%s%s", text->len > 0 ? "\n" : "", line);
        serious = serious || finding.level <= TE_FINDING_CONFLICT;
    }
    gtk_label_set_text(GTK_LABEL(label), text->str);
    gtk_widget_set_visible(label, text->len > 0);
    if (serious)
        gtk_widget_remove_css_class(label, "dim-label");
    else
        gtk_widget_add_css_class(label, "dim-label");
    g_string_free(text, TRUE);
}

/* Sets the key rows under `widget`; the editor has just checked every key. */
static void show_keys(GtkWidget *widget, TeSettingsEditor *editor) {
    GObject *object = G_OBJECT(widget);
    const char *keys_of = g_object_get_data(object, "te-keys");
    const char *findings_of = g_object_get_data(object, "te-findings");
    if (keys_of != NULL) {
        /* A copy: labelling the keys replaces the editor's string. */
        char *keys = g_strdup(te_settings_editor_get(editor, keys_of));
        const char *label = keys != NULL ? te_settings_editor_key_label(editor, keys) : NULL;
        gtk_label_set_text(GTK_LABEL(widget), label != NULL ? label : "");
        g_free(keys);
    } else if (findings_of != NULL) {
        show_findings(widget, editor, findings_of);
    } else {
        for (GtkWidget *child = gtk_widget_get_first_child(widget); child != NULL;
             child = gtk_widget_get_next_sibling(child))
            show_keys(child, editor);
    }
}

static void populate_plugins(State *state);

static void show_derived(GtkWindow *window) {
    State *state = state_of(window);
    GtkWidget *root = gtk_window_get_child(window);
    if (state == NULL)
        return;
    if (root != NULL) {
        if (state->marks_grid != NULL || state->code_apps_list != NULL ||
            state->plugins_list != NULL) {
            gboolean was = state->showing;
            state->showing = TRUE;
            populate_marks(state);
            populate_code_apps(state);
            populate_plugins(state);
            state->showing = was;
        }
        te_settings_editor_check_all(state->editor);
        show_keys(root, state->editor);
    }
    size_t count = te_settings_editor_problem_count(state->editor);
    if (count > 0) {
        char *summary = problems_summary(count);
        gtk_label_set_text(GTK_LABEL(state->bar_label), summary);
        g_free(summary);
    }
    gtk_widget_set_visible(state->bar, count > 0);
}

typedef struct {
    GtkWindow *window;
    char *path;
    char *name;
    gboolean overwrite;
} PluginInstallCtx;

typedef struct {
    GtkWindow *window;
    char *id;
} PluginRemoveCtx;

static void on_plugin_install_confirmed(GObject *source, GAsyncResult *result, gpointer user_data) {
    PluginInstallCtx *ctx = user_data;
    if (gtk_alert_dialog_choose_finish(GTK_ALERT_DIALOG(source), result, NULL) == 1) {
        State *state = state_of(ctx->window);
        if (state != NULL) {
            uint32_t res = te_settings_editor_install_plugin_folder(state->editor, ctx->path,
                                                                    ctx->overwrite);
            gboolean was = state->showing;
            state->showing = TRUE;
            populate_plugins(state);
            state->showing = was;
            if (res == TE_PLUGIN_INSTALL_OK) {
                char *title = g_strdup_printf("已安裝「%s」", ctx->name);
                show_message(ctx->window, title, "正在使用的程式切換視窗之後生效。");
                g_free(title);
            } else {
                const char *err = te_settings_editor_plugin_error(state->editor);
                show_message(ctx->window, "無法安裝外掛",
                             (err != NULL && *err != '\0') ? err : "無法複製外掛檔案。");
            }
        }
    }
    g_object_unref(ctx->window);
    g_free(ctx->path);
    g_free(ctx->name);
    g_free(ctx);
}

static void on_plugin_folder_selected(GObject *source, GAsyncResult *result, gpointer user_data) {
    GtkWindow *window = user_data;
    GFile *folder = gtk_file_dialog_select_folder_finish(GTK_FILE_DIALOG(source), result, NULL);
    if (folder != NULL) {
        char *path = g_file_get_path(folder);
        State *state = state_of(window);
        if (path != NULL && state != NULL) {
            TePluginInfo info;
            bool exists = false;
            if (!te_settings_editor_inspect_plugin_folder(state->editor, path, &info, &exists)) {
                const char *err = te_settings_editor_plugin_error(state->editor);
                show_message(window, "無法安裝外掛",
                             (err != NULL && *err != '\0') ? err : "資料夾不是有效的外掛。");
            } else {
                bool is_program = info.kind == TE_PLUGIN_PROGRAM;
                char *question = g_strdup_printf(
                    exists ? "要覆蓋安裝外掛「%s」嗎？" : "要安裝外掛「%s」嗎？", info.name);
                GString *detail = g_string_new(NULL);
                g_string_append_printf(detail, "%s（%s，%s）\nID：%s", info.name,
                                       is_program ? "獨立程式" : "資料包", info.version, info.id);
                if (info.license != NULL && *info.license != '\0')
                    g_string_append_printf(detail, "\n授權：%s", info.license);
                if (info.author != NULL && *info.author != '\0')
                    g_string_append_printf(detail, "・作者：%s", info.author);
                if (info.description != NULL && *info.description != '\0')
                    g_string_append_printf(detail, "\n%s", info.description);
                if (exists)
                    g_string_append(detail, "\n已安裝相同 ID 的外掛，繼續將會覆蓋現有版本。");
                if (is_program)
                    g_string_append(detail,
                                    "\n注意：這是獨立程式外掛，包含可執行檔案。請只安裝你信任的來源。");
                PluginInstallCtx *ctx = g_new0(PluginInstallCtx, 1);
                ctx->window = g_object_ref(window);
                ctx->path = g_strdup(path);
                ctx->name = g_strdup(info.name);
                ctx->overwrite = exists;
                GtkAlertDialog *dialog = gtk_alert_dialog_new("%s", question);
                gtk_alert_dialog_set_detail(dialog, detail->str);
                const char *buttons[] = {"取消", exists ? "覆蓋安裝" : "安裝", NULL};
                gtk_alert_dialog_set_buttons(dialog, buttons);
                gtk_alert_dialog_set_cancel_button(dialog, 0);
                gtk_alert_dialog_set_default_button(dialog, 0);
                gtk_alert_dialog_choose(dialog, window, NULL, on_plugin_install_confirmed, ctx);
                g_object_unref(dialog);
                g_string_free(detail, TRUE);
                g_free(question);
            }
        }
        g_free(path);
        g_object_unref(folder);
    }
    g_object_unref(window);
}

static void on_install_plugin_clicked(GtkButton *button, gpointer user_data) {
    (void)user_data;
    GtkWindow *window = window_of(GTK_WIDGET(button));
    GtkFileDialog *dialog = gtk_file_dialog_new();
    gtk_file_dialog_set_title(dialog, "選擇外掛資料夾");
    gtk_file_dialog_select_folder(dialog, window, NULL, on_plugin_folder_selected,
                                  g_object_ref(window));
    g_object_unref(dialog);
}

static void on_reload_plugins_clicked(GtkButton *button, gpointer user_data) {
    (void)user_data;
    GtkWindow *window = window_of(GTK_WIDGET(button));
    State *state = state_of(window);
    if (state == NULL)
        return;
    te_settings_editor_reload_plugins(state->editor);
    gboolean was = state->showing;
    state->showing = TRUE;
    populate_plugins(state);
    state->showing = was;
}

static void on_plugin_remove_confirmed(GObject *source, GAsyncResult *result, gpointer user_data) {
    PluginRemoveCtx *ctx = user_data;
    if (gtk_alert_dialog_choose_finish(GTK_ALERT_DIALOG(source), result, NULL) == 1) {
        State *state = state_of(ctx->window);
        if (state != NULL) {
            if (te_settings_editor_remove_plugin(state->editor, ctx->id)) {
                save(ctx->window);
            } else {
                const char *err = te_settings_editor_plugin_error(state->editor);
                gboolean was = state->showing;
                state->showing = TRUE;
                populate_plugins(state);
                state->showing = was;
                show_message(ctx->window, "無法移除外掛",
                             (err != NULL && *err != '\0') ? err : ctx->id);
            }
        }
    }
    g_object_unref(ctx->window);
    g_free(ctx->id);
    g_free(ctx);
}

static void on_plugin_remove_clicked(GtkButton *button, gpointer user_data) {
    (void)user_data;
    GtkWindow *window = window_of(GTK_WIDGET(button));
    const char *id = g_object_get_data(G_OBJECT(button), "te-plugin-id");
    const char *name = g_object_get_data(G_OBJECT(button), "te-plugin-name");
    gboolean is_program = GPOINTER_TO_INT(g_object_get_data(G_OBJECT(button), "te-plugin-prog"));
    if (id == NULL)
        return;
    const char *display = (name != NULL && *name != '\0') ? name : id;
    char *question = g_strdup_printf("要移除外掛「%s」嗎？", display);
    char *detail =
        is_program
            ? g_strdup_printf("會刪除外掛資料夾裡的「%s」。此程式在輸入法資料夾外儲存的獨立設定不會被刪除。",
                              id)
            : g_strdup_printf("會刪除外掛資料夾裡的「%s」，自訂詞與設定都不會變。", id);
    PluginRemoveCtx *ctx = g_new0(PluginRemoveCtx, 1);
    ctx->window = g_object_ref(window);
    ctx->id = g_strdup(id);
    GtkAlertDialog *dialog = gtk_alert_dialog_new("%s", question);
    gtk_alert_dialog_set_detail(dialog, detail);
    const char *buttons[] = {"取消", "移除", NULL};
    gtk_alert_dialog_set_buttons(dialog, buttons);
    gtk_alert_dialog_set_cancel_button(dialog, 0);
    gtk_alert_dialog_set_default_button(dialog, 0);
    gtk_alert_dialog_choose(dialog, window, NULL, on_plugin_remove_confirmed, ctx);
    g_object_unref(dialog);
    g_free(question);
    g_free(detail);
}

static void on_catalog_dialog_closed(GtkWindow *window) {
    State *state = state_of(window);
    if (state == NULL)
        return;
    te_settings_editor_reload_plugins(state->editor);
    gboolean was = state->showing;
    state->showing = TRUE;
    populate_plugins(state);
    state->showing = was;
}

static void on_browse_catalog_clicked(GtkButton *button, gpointer user_data) {
    (void)user_data;
    GtkWindow *window = window_of(GTK_WIDGET(button));
    char *dir = ime_dir();
    if (dir == NULL) {
        show_message(window, "無法瀏覽外掛目錄", "找不到存放設定的資料夾。");
        return;
    }
    te_catalog_dialog_show(window, dir, on_catalog_dialog_closed);
    g_free(dir);
}

static void on_sync_dialog_closed(GtkWindow *window) {
    State *state = state_of(window);
    if (state == NULL)
        return;
    te_settings_editor_free(state->editor);
    state->editor = te_settings_editor_new();
    show_all(window);
    gboolean was = state->showing;
    state->showing = TRUE;
    populate_plugins(state);
    state->showing = was;
}

static void on_plugin_configure_sync_clicked(GtkButton *button, gpointer user_data) {
    (void)user_data;
    GtkWindow *window = window_of(GTK_WIDGET(button));
    const char *prog = g_object_get_data(G_OBJECT(button), "te-plugin-prog-path");
    if (prog == NULL || *prog == '\0')
        return;
    char *dir = ime_dir();
    if (dir == NULL) {
        show_message(window, "無法開啟同步設定", "找不到存放設定的資料夾。");
        return;
    }
    te_sync_dialog_show(window, prog, dir, on_sync_dialog_closed);
    g_free(dir);
}

static void populate_plugins(State *state) {
    if (state->plugins_list == NULL)
        return;
    GtkWidget *child;
    while ((child = gtk_widget_get_first_child(state->plugins_list)) != NULL)
        gtk_box_remove(GTK_BOX(state->plugins_list), child);
    size_t count = te_settings_editor_plugin_count(state->editor);
    if (count == 0) {
        section_add(state->plugins_list,
                    row_new(NULL, NULL,
                            dim_label("還沒有安裝外掛。可點上方「從資料夾安裝外掛…」，或將外掛資料夾放入外掛資料夾後按「重新整理」。")));
        return;
    }
    for (size_t i = 0; i < count; i++) {
        TePluginInfo info;
        if (!te_settings_editor_plugin(state->editor, i, &info))
            continue;
        char title[256];
        te_plugin_title(info.id, info.name, info.version, info.kind == TE_PLUGIN_PROGRAM, title,
                        sizeof(title));
        char subtitle[1024];
        te_plugin_subtitle(&info, subtitle, sizeof(subtitle));
        GtkWidget *controls = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 8);
        gtk_widget_set_valign(controls, GTK_ALIGN_CENTER);
        GtkWidget *toggle = gtk_switch_new();
        gtk_widget_set_valign(toggle, GTK_ALIGN_CENTER);
        gtk_switch_set_active(GTK_SWITCH(toggle), info.enabled);
        gtk_widget_set_sensitive(toggle, info.problem == NULL);
        g_object_set_data_full(G_OBJECT(toggle), "te-plugin", g_strdup(info.id), g_free);
        g_signal_connect(toggle, "notify::active", G_CALLBACK(on_plugin_changed), NULL);
        gtk_box_append(GTK_BOX(controls), toggle);
        if (strcmp(info.id, "sync") == 0 && info.problem == NULL) {
            const char *prog = te_settings_editor_plugin_program_path(state->editor, info.id);
            if (prog != NULL && *prog != '\0') {
                GtkWidget *sync_btn =
                    button_new("設定同步…", G_CALLBACK(on_plugin_configure_sync_clicked));
                g_object_set_data_full(G_OBJECT(sync_btn), "te-plugin-prog-path", g_strdup(prog),
                                       g_free);
                gtk_box_append(GTK_BOX(controls), sync_btn);
            }
        }
        GtkWidget *remove_btn = button_new("移除…", G_CALLBACK(on_plugin_remove_clicked));
        g_object_set_data_full(G_OBJECT(remove_btn), "te-plugin-id", g_strdup(info.id), g_free);
        g_object_set_data_full(G_OBJECT(remove_btn), "te-plugin-name",
                               g_strdup(info.name != NULL ? info.name : ""), g_free);
        g_object_set_data(G_OBJECT(remove_btn), "te-plugin-prog",
                          GINT_TO_POINTER(info.kind == TE_PLUGIN_PROGRAM));
        gtk_box_append(GTK_BOX(controls), remove_btn);
        section_add(state->plugins_list,
                    row_new(title, subtitle[0] != '\0' ? subtitle : NULL, controls));
    }
}

static void add_plugins(State *state, GtkWidget *content, const char *open_label) {
    GtkWidget *toolbar = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 8);
    gtk_widget_set_margin_top(toolbar, 6);
    gtk_widget_set_margin_bottom(toolbar, 6);
    gtk_box_append(GTK_BOX(toolbar),
                   button_new("瀏覽官方與已驗證外掛…", G_CALLBACK(on_browse_catalog_clicked)));
    gtk_box_append(GTK_BOX(toolbar),
                   button_new("從資料夾安裝外掛…", G_CALLBACK(on_install_plugin_clicked)));
    gtk_box_append(GTK_BOX(toolbar), button_new("重新整理", G_CALLBACK(on_reload_plugins_clicked)));
    gtk_box_append(GTK_BOX(toolbar), button_new(open_label, G_CALLBACK(on_open_plugins_clicked)));
    gtk_box_append(GTK_BOX(content), toolbar);

    state->plugins_list = section_new(content, NULL);
    populate_plugins(state);

    GtkWidget *note =
        dim_label("外掛資料包由 te.ime 離線讀取；獨立程式外掛由你自行執行，te.ime 本體不連網也不會自動啟動。");
    gtk_widget_set_margin_top(note, 6);
    gtk_box_append(GTK_BOX(content), note);
}

static GtkWidget *page_new(GtkWidget *stack, const TeRow *row) {
    GtkWidget *content = gtk_box_new(GTK_ORIENTATION_VERTICAL, 6);
    gtk_widget_set_margin_start(content, 24);
    gtk_widget_set_margin_end(content, 24);
    gtk_widget_set_margin_top(content, 12);
    gtk_widget_set_margin_bottom(content, 24);
    GtkWidget *scrolled = gtk_scrolled_window_new();
    gtk_scrolled_window_set_policy(GTK_SCROLLED_WINDOW(scrolled), GTK_POLICY_NEVER,
                                   GTK_POLICY_AUTOMATIC);
    gtk_scrolled_window_set_child(GTK_SCROLLED_WINDOW(scrolled), content);
    gtk_stack_add_titled(GTK_STACK(stack), scrolled, row->name, row->label);
    return content;
}

static void add_pages(State *state) {
    size_t count = 0;
    const TeRow *rows = te_settings_rows(state->framework, &count);
    GtkWidget *content = NULL;
    GtkWidget *section = NULL;
    for (size_t i = 0; i < count; i++) {
        const TeRow *row = &rows[i];
        if (row->kind == TE_ROW_PAGE) {
            content = page_new(state->stack, row);
            section = NULL;
            continue;
        }
        if (content == NULL)
            continue;
        if (section == NULL && row->kind != TE_ROW_HEADING && row->kind != TE_ROW_NOTE &&
            row->kind != TE_ROW_PLUGINS)
            section = section_new(content, NULL);
        switch (row->kind) {
        case TE_ROW_PAGE:
            break;
        case TE_ROW_HEADING:
            section = section_new(content, row->label);
            break;
        case TE_ROW_NOTE: {
            GtkWidget *note = dim_label(row->label);
            gtk_widget_set_margin_top(note, 6);
            gtk_box_append(GTK_BOX(content), note);
            section = NULL;
            break;
        }
        case TE_ROW_LIST:
        case TE_ROW_NUMBERS:
        case TE_ROW_SHORTCUT:
        case TE_ROW_PRESET:
        case TE_ROW_ZHUYIN_LAYOUT:
        case TE_ROW_PUNCTUATION_PRESET:
        case TE_ROW_SELECT_KEYS:
            section_add(section, row_new(row->label, NULL, list_new(state, row)));
            break;
        case TE_ROW_OPEN_KEYMAPS:
            add_button(section, row->label, G_CALLBACK(on_open_keymaps_clicked));
            break;
        case TE_ROW_MARKS:
            section_add(section, marks_new(state, row->label));
            break;
        case TE_ROW_SWITCH:
            section_add(section, row_new(row->label, NULL, switch_new(state, row)));
            break;
        case TE_ROW_CODE_APPS:
            section_add(section, code_apps_new(state));
            break;
        case TE_ROW_FORGET:
            add_button(section, row->label, G_CALLBACK(on_forget_clicked));
            break;
        case TE_ROW_RESET_KEYS:
            add_button(section, row->label, G_CALLBACK(on_reset_keys_clicked));
            break;
        case TE_ROW_RESET_ALL:
            add_button(section, row->label, G_CALLBACK(on_reset_all_clicked));
            break;
        case TE_ROW_KEYS:
            for (size_t a = 0; a < te_action_count(); a++) {
                TeAction action;
                if (te_action(a, &action) && action.context == row->context)
                    section_add(section, keys_row_new(&action));
            }
            break;
        case TE_ROW_PLUGINS:
            add_plugins(state, content, row->label);
            break;
        }
    }
}

/* Shown while the settings file has lines the last read did not use
 * (docs/adr/0036-settings-tabs-and-shortcut-recording.md decision 5). */
static GtkWidget *problem_bar_new(State *state) {
    GtkWidget *bar = gtk_box_new(GTK_ORIENTATION_VERTICAL, 0);
    GtkWidget *line = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 12);
    gtk_widget_set_margin_start(line, 12);
    gtk_widget_set_margin_end(line, 12);
    gtk_widget_set_margin_top(line, 6);
    gtk_widget_set_margin_bottom(line, 6);
    gtk_box_append(GTK_BOX(line), gtk_image_new_from_icon_name("dialog-warning-symbolic"));
    state->bar_label = wrapped_label(NULL);
    gtk_widget_set_hexpand(state->bar_label, TRUE);
    gtk_widget_set_valign(state->bar_label, GTK_ALIGN_CENTER);
    gtk_box_append(GTK_BOX(line), state->bar_label);
    gtk_box_append(GTK_BOX(line), button_new("查看…", G_CALLBACK(on_problems_clicked)));
    gtk_box_append(GTK_BOX(bar), line);
    gtk_box_append(GTK_BOX(bar), gtk_separator_new(GTK_ORIENTATION_HORIZONTAL));
    gtk_widget_set_visible(bar, FALSE);
    return bar;
}

static GtkWidget *footer_new(void) {
    GtkWidget *footer = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 12);
    gtk_widget_set_margin_start(footer, 12);
    gtk_widget_set_margin_end(footer, 12);
    gtk_widget_set_margin_top(footer, 8);
    gtk_widget_set_margin_bottom(footer, 8);
    GtkWidget *note = dim_label("改了之後，切換到其他視窗再切回來就會生效。");
    gtk_widget_set_hexpand(note, TRUE);
    gtk_widget_set_valign(note, GTK_ALIGN_CENTER);
    gtk_box_append(GTK_BOX(footer), note);
    gtk_box_append(GTK_BOX(footer),
                   button_new("用文字編輯器打開設定檔", G_CALLBACK(on_open_file_clicked)));
    return footer;
}

static GtkWidget *contents_new(State *state) {
    GtkWidget *root = gtk_box_new(GTK_ORIENTATION_VERTICAL, 0);
    state->bar = problem_bar_new(state);
    gtk_box_append(GTK_BOX(root), state->bar);
    GtkWidget *body = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 0);
    gtk_widget_set_vexpand(body, TRUE);
    state->stack = gtk_stack_new();
    gtk_widget_set_hexpand(state->stack, TRUE);
    GtkWidget *sidebar = gtk_stack_sidebar_new();
    gtk_stack_sidebar_set_stack(GTK_STACK_SIDEBAR(sidebar), GTK_STACK(state->stack));
    gtk_box_append(GTK_BOX(body), sidebar);
    gtk_box_append(GTK_BOX(body), gtk_separator_new(GTK_ORIENTATION_VERTICAL));
    gtk_box_append(GTK_BOX(body), state->stack);
    gtk_box_append(GTK_BOX(root), body);
    gtk_box_append(GTK_BOX(root), gtk_separator_new(GTK_ORIENTATION_HORIZONTAL));
    gtk_box_append(GTK_BOX(root), footer_new());
    add_pages(state);
    return root;
}

static gboolean plugin_enabled(TeSettingsEditor *editor, const char *id, gboolean *enabled) {
    size_t count = te_settings_editor_plugin_count(editor);
    for (size_t i = 0; i < count; i++) {
        TePluginInfo info;
        if (te_settings_editor_plugin(editor, i, &info) && g_strcmp0(info.id, id) == 0) {
            *enabled = info.enabled;
            return TRUE;
        }
    }
    return FALSE;
}

static void show_values(GtkWidget *widget, TeSettingsEditor *editor) {
    GObject *object = G_OBJECT(widget);
    const TeRow *row = g_object_get_data(object, "te-row");
    const char *name = g_object_get_data(object, "te-name");
    const char *plugin = g_object_get_data(object, "te-plugin");
    gpointer mark = g_object_get_data(object, "te-mark");
    gboolean enabled = FALSE;
    if (GTK_IS_DROP_DOWN(widget) && row != NULL) {
        show_entries(GTK_DROP_DOWN(widget), row, editor);
    } else if (GTK_IS_SWITCH(widget) && name != NULL) {
        gtk_switch_set_active(GTK_SWITCH(widget),
                              g_strcmp0(te_settings_editor_get(editor, name), "on") == 0);
    } else if (GTK_IS_SWITCH(widget) && plugin != NULL) {
        if (plugin_enabled(editor, plugin, &enabled))
            gtk_switch_set_active(GTK_SWITCH(widget), enabled);
    } else if (GTK_IS_CHECK_BUTTON(widget) && mark != NULL) {
        gtk_check_button_set_active(
            GTK_CHECK_BUTTON(widget),
            !te_settings_editor_punctuation_half_width(editor, GPOINTER_TO_UINT(mark)));
    } else {
        for (GtkWidget *child = gtk_widget_get_first_child(widget); child != NULL;
             child = gtk_widget_get_next_sibling(child))
            show_values(child, editor);
    }
}

/* Every change is saved at once, so reading the file again loses nothing: the input method's
 * toggle key or menu may have saved the width of punctuation, or the file been edited by hand,
 * while another window had the focus (docs/adr/0034-punctuation-width.md). */
static void on_active_changed(GObject *object, GParamSpec *pspec, gpointer user_data) {
    (void)pspec;
    (void)user_data;
    GtkWindow *window = GTK_WINDOW(object);
    State *state = state_of(window);
    if (state == NULL || gtk_window_get_child(window) == NULL || !gtk_window_is_active(window))
        return;
    te_settings_editor_free(state->editor);
    state->editor = te_settings_editor_new();
    show_all(window);
}

void te_settings_window_present(GtkApplication *app, TeFramework framework) {
    GtkWindow *window = gtk_application_get_active_window(app);
    char *page = NULL;
    if (window == NULL) {
        window = GTK_WINDOW(gtk_application_window_new(app));
        gtk_window_set_title(window, "te.ime 設定");
        gtk_window_set_default_size(window, 760, 640);
        gtk_window_set_icon_name(window,
                                 framework == TE_FRAMEWORK_IBUS ? "ibus-teime" : "fcitx-teime");
        g_signal_connect(window, "notify::is-active", G_CALLBACK(on_active_changed), NULL);
    } else if (state_of(window) != NULL) {
        page = g_strdup(gtk_stack_get_visible_child_name(GTK_STACK(state_of(window)->stack)));
    }
    State *state = g_new0(State, 1);
    state->editor = te_settings_editor_new();
    state->framework = framework;
    GtkWidget *root = contents_new(state);
    /* The old rows go with the old state; nothing runs between the two calls. */
    g_object_set_data_full(G_OBJECT(window), STATE_KEY, state, state_free);
    gtk_window_set_child(window, root);
    if (page != NULL)
        gtk_stack_set_visible_child_name(GTK_STACK(state->stack), page);
    g_free(page);
    show_derived(window);
    gtk_window_present(window);
}
