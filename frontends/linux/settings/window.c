#include "window.h"

#include <string.h>

#include <te_ime.h>

#define PAGE_KEY "te-page"

/* The editor behind the window; replaced whole when the window is shown again. */
typedef struct {
    TeSettingsEditor *editor;
    TeFramework framework;
    /* The controls are being set to the file's values, which need no saving. */
    gboolean showing;
} Page;

static void page_free(gpointer data) {
    Page *page = data;
    te_settings_editor_free(page->editor);
    g_free(page);
}

static GtkWindow *window_of(GtkWidget *widget) {
    return GTK_WINDOW(gtk_widget_get_root(widget));
}

static Page *page_of(GtkWidget *widget) {
    return g_object_get_data(G_OBJECT(window_of(widget)), PAGE_KEY);
}

/* The page whose editor a change of `widget` goes into; NULL while the controls are being set
 * to the file's values. */
static Page *edited_page(GtkWidget *widget) {
    Page *page = page_of(widget);
    return page != NULL && !page->showing ? page : NULL;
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

/* The te.ime folder, which holds the settings file, the learned words and the plugins. */
static char *ime_dir(void) {
    const char *path = te_settings_path();
    return path != NULL ? g_path_get_dirname(path) : NULL;
}

static gboolean save(GtkWidget *widget) {
    Page *page = page_of(widget);
    if (te_settings_editor_save(page->editor))
        return TRUE;
    const char *path = te_settings_path();
    show_message(window_of(widget), "無法儲存設定檔",
                 path != NULL ? path : "找不到存放設定的資料夾。");
    return FALSE;
}

/* Saved at once, as the macOS window does (docs/adr/0029-macos-settings-window.md). */
static void set_value(GtkWidget *widget, const char *name, const char *value) {
    Page *page = edited_page(widget);
    if (page != NULL && te_settings_editor_set(page->editor, name, value))
        save(widget);
}

static void on_list_changed(GObject *object, GParamSpec *pspec, gpointer user_data) {
    (void)pspec;
    (void)user_data;
    if (edited_page(GTK_WIDGET(object)) == NULL)
        return;
    const TeEntries *entries = g_object_get_data(object, "te-entries");
    guint selected = gtk_drop_down_get_selected(GTK_DROP_DOWN(object));
    if (selected >= entries->count)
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
    Page *page = edited_page(widget);
    uint32_t key = GPOINTER_TO_UINT(g_object_get_data(G_OBJECT(button), "te-mark"));
    if (page != NULL && te_settings_editor_set_punctuation_half_width(
                            page->editor, key, !gtk_check_button_get_active(button)))
        save(widget);
}

static void on_plugin_changed(GObject *object, GParamSpec *pspec, gpointer user_data) {
    (void)pspec;
    (void)user_data;
    Page *page = edited_page(GTK_WIDGET(object));
    const char *id = g_object_get_data(object, "te-plugin");
    gboolean on = gtk_switch_get_active(GTK_SWITCH(object));
    if (page != NULL && te_settings_editor_set_plugin_enabled(page->editor, id, on))
        save(GTK_WIDGET(object));
}

/* `user_data` holds a reference to the window, which may be closed before the dialog ends. */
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
    GtkWindow *window = window_of(GTK_WIDGET(button));
    GtkAlertDialog *dialog = gtk_alert_dialog_new("要清除 te.ime 記住的所有詞嗎？");
    /* No file name here: GTK 4.14 mis-measures a long unbreakable Latin word wrapped among
     * Chinese in a dialog and logs a critical. */
    gtk_alert_dialog_set_detail(dialog, "自訂詞與設定都不會變。清除後無法復原；"
                                        "有使用同步外掛時，其他裝置下次同步也會清除。");
    const char *buttons[] = {"取消", "清除", NULL};
    gtk_alert_dialog_set_buttons(dialog, buttons);
    gtk_alert_dialog_set_cancel_button(dialog, 0);
    gtk_alert_dialog_set_default_button(dialog, 0);
    gtk_alert_dialog_choose(dialog, window, NULL, on_forget_chosen, g_object_ref(window));
    g_object_unref(dialog);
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
static void launch(GtkWidget *widget, const char *path) {
    GtkWindow *window = window_of(widget);
    GFile *file = g_file_new_for_path(path);
    GtkFileLauncher *launcher = gtk_file_launcher_new(file);
    gtk_file_launcher_launch(launcher, window, NULL, on_launched, g_object_ref(window));
    g_object_unref(launcher);
    g_object_unref(file);
}

/* A missing file is written first, with every option listed in comments. */
static void on_open_file_clicked(GtkButton *button, gpointer user_data) {
    (void)user_data;
    GtkWidget *widget = GTK_WIDGET(button);
    const char *path = te_settings_path();
    if (path == NULL) {
        show_message(window_of(widget), "無法開啟設定檔", "找不到存放設定的資料夾。");
        return;
    }
    if (!g_file_test(path, G_FILE_TEST_EXISTS) && !save(widget))
        return;
    launch(widget, path);
}

static void on_open_plugins_clicked(GtkButton *button, gpointer user_data) {
    (void)user_data;
    GtkWidget *widget = GTK_WIDGET(button);
    char *dir = ime_dir();
    if (dir == NULL) {
        show_message(window_of(widget), "無法開啟外掛資料夾", "找不到存放設定的資料夾。");
        return;
    }
    char *plugins = g_build_filename(dir, "plugins", NULL);
    if (g_mkdir_with_parents(plugins, 0755) != 0)
        show_message(window_of(widget), "無法建立外掛資料夾", plugins);
    else
        launch(widget, plugins);
    g_free(plugins);
    g_free(dir);
}

static GtkWidget *dim_label(const char *text) {
    GtkWidget *label = gtk_label_new(text);
    gtk_label_set_xalign(GTK_LABEL(label), 0);
    gtk_label_set_wrap(GTK_LABEL(label), TRUE);
    gtk_label_set_wrap_mode(GTK_LABEL(label), PANGO_WRAP_WORD_CHAR);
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
        GtkWidget *label = gtk_label_new(text);
        gtk_label_set_xalign(GTK_LABEL(label), 0);
        gtk_label_set_wrap(GTK_LABEL(label), TRUE);
        gtk_label_set_wrap_mode(GTK_LABEL(label), PANGO_WRAP_WORD_CHAR);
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

/* A heading and a framed column of rows, the grouped look of GNOME and KDE settings. */
static GtkWidget *section_new(GtkWidget *page, const char *title) {
    GtkWidget *heading = gtk_label_new(NULL);
    char *markup = g_markup_printf_escaped("<b>%s</b>", title);
    gtk_label_set_markup(GTK_LABEL(heading), markup);
    g_free(markup);
    gtk_label_set_xalign(GTK_LABEL(heading), 0);
    gtk_widget_set_margin_top(heading, 12);
    gtk_box_append(GTK_BOX(page), heading);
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

/* The entries of `row` for `current`, the value in the file, with the current one selected. A
 * key typed into the file may need an entry of its own, so the entries are made again; the
 * list keeps its model while they stay the same, so a click that makes the window active is
 * not lost to a new model. */
static void show_entries(GtkDropDown *dropdown, const TeRow *row, const char *current) {
    TeEntries *entries = g_new(TeEntries, 1);
    te_row_entries(row, current, entries);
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

static GtkWidget *list_new(Page *page, const TeRow *row) {
    GtkWidget *dropdown = gtk_drop_down_new(NULL, NULL);
    show_entries(GTK_DROP_DOWN(dropdown), row, te_settings_editor_get(page->editor, row->name));
    g_object_set_data(G_OBJECT(dropdown), "te-row", (gpointer)row);
    g_object_set_data(G_OBJECT(dropdown), "te-name", (gpointer)row->name);
    g_signal_connect(dropdown, "notify::selected", G_CALLBACK(on_list_changed), NULL);
    return dropdown;
}

static GtkWidget *switch_new(Page *page, const TeRow *row) {
    GtkWidget *toggle = gtk_switch_new();
    gtk_switch_set_active(GTK_SWITCH(toggle),
                          g_strcmp0(te_settings_editor_get(page->editor, row->name), "on") == 0);
    g_object_set_data(G_OBJECT(toggle), "te-name", (gpointer)row->name);
    g_signal_connect(toggle, "notify::active", G_CALLBACK(on_switch_changed), NULL);
    return toggle;
}

/* The marks in rows of seven, the full-width mark on each; the keys show as a tooltip. */
static GtkWidget *marks_new(Page *page, const char *note) {
    GtkWidget *box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 8);
    gtk_widget_set_margin_start(box, 12);
    gtk_widget_set_margin_end(box, 12);
    gtk_widget_set_margin_top(box, 8);
    gtk_widget_set_margin_bottom(box, 8);
    gtk_box_append(GTK_BOX(box), dim_label(note));
    GtkWidget *grid = gtk_grid_new();
    gtk_grid_set_column_homogeneous(GTK_GRID(grid), TRUE);
    gtk_grid_set_row_spacing(GTK_GRID(grid), 4);
    size_t count = te_punctuation_mark_count();
    for (size_t i = 0; i < count; i++) {
        TePunctuationMark mark;
        if (!te_punctuation_mark(i, &mark))
            continue;
        GtkWidget *check = gtk_check_button_new_with_label(mark.full_width);
        gtk_check_button_set_active(
            GTK_CHECK_BUTTON(check),
            !te_settings_editor_punctuation_half_width(page->editor, mark.key));
        gtk_widget_set_tooltip_text(check, mark.typed);
        g_object_set_data(G_OBJECT(check), "te-mark", GUINT_TO_POINTER(mark.key));
        g_signal_connect(check, "toggled", G_CALLBACK(on_mark_toggled), NULL);
        gtk_grid_attach(GTK_GRID(grid), check, (int)(i % 7), (int)(i / 7), 1, 1);
    }
    gtk_box_append(GTK_BOX(box), grid);
    return box;
}

static void add_plugins(Page *page, GtkWidget *content) {
    GtkWidget *section = section_new(content, "外掛");
    size_t count = te_settings_editor_plugin_count(page->editor);
    if (count == 0)
        section_add(section,
                    row_new(NULL, NULL,
                            dim_label("還沒有安裝外掛。把外掛資料夾放進外掛資料夾後，重新打開這個視窗。")));
    for (size_t i = 0; i < count; i++) {
        TePluginInfo info;
        if (!te_settings_editor_plugin(page->editor, i, &info))
            continue;
        char title[256];
        te_plugin_title(info.id, info.name, info.version, info.kind == TE_PLUGIN_PROGRAM, title,
                        sizeof(title));
        GtkWidget *toggle = gtk_switch_new();
        gtk_switch_set_active(GTK_SWITCH(toggle), info.enabled);
        gtk_widget_set_sensitive(toggle, info.problem == NULL);
        g_object_set_data_full(G_OBJECT(toggle), "te-plugin", g_strdup(info.id), g_free);
        g_signal_connect(toggle, "notify::active", G_CALLBACK(on_plugin_changed), NULL);
        section_add(section, row_new(title, info.problem, toggle));
    }
    section_add(section,
                row_new(NULL, NULL, button_new("打開外掛資料夾", G_CALLBACK(on_open_plugins_clicked))));
}

static GtkWidget *page_content(Page *page) {
    GtkWidget *content = gtk_box_new(GTK_ORIENTATION_VERTICAL, 6);
    gtk_widget_set_margin_start(content, 24);
    gtk_widget_set_margin_end(content, 24);
    gtk_widget_set_margin_top(content, 12);
    gtk_widget_set_margin_bottom(content, 24);
    size_t count = 0;
    const TeRow *rows = te_settings_rows(page->framework, &count);
    GtkWidget *section = NULL;
    for (size_t i = 0; i < count; i++) {
        const TeRow *row = &rows[i];
        switch (row->kind) {
        case TE_ROW_HEADING:
            section = section_new(content, row->label);
            break;
        case TE_ROW_LIST:
        case TE_ROW_NUMBERS:
        case TE_ROW_SHORTCUT:
            section_add(section, row_new(row->label, NULL, list_new(page, row)));
            break;
        case TE_ROW_MARKS:
            section_add(section, marks_new(page, row->label));
            break;
        case TE_ROW_SWITCH:
            section_add(section, row_new(row->label, NULL, switch_new(page, row)));
            break;
        case TE_ROW_FORGET:
            section_add(section,
                        row_new(NULL, NULL, button_new(row->label, G_CALLBACK(on_forget_clicked))));
            break;
        }
    }
    add_plugins(page, content);
    GtkWidget *note = dim_label("改了之後，切換到其他視窗再切回來就會生效。");
    gtk_widget_set_margin_top(note, 18);
    gtk_box_append(GTK_BOX(content), note);
    gtk_box_append(GTK_BOX(content),
                   button_new("用文字編輯器打開設定檔", G_CALLBACK(on_open_file_clicked)));
    return content;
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

/* Sets the controls under `widget` to the values of `editor`. */
static void show_values(GtkWidget *widget, TeSettingsEditor *editor) {
    GObject *object = G_OBJECT(widget);
    const TeRow *row = g_object_get_data(object, "te-row");
    const char *name = g_object_get_data(object, "te-name");
    const char *plugin = g_object_get_data(object, "te-plugin");
    gpointer mark = g_object_get_data(object, "te-mark");
    gboolean enabled = FALSE;
    if (GTK_IS_DROP_DOWN(widget) && row != NULL) {
        show_entries(GTK_DROP_DOWN(widget), row, te_settings_editor_get(editor, row->name));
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
    Page *page = g_object_get_data(object, PAGE_KEY);
    GtkWidget *content = gtk_window_get_child(window);
    if (page == NULL || content == NULL || !gtk_window_is_active(window))
        return;
    te_settings_editor_free(page->editor);
    page->editor = te_settings_editor_new();
    page->showing = TRUE;
    show_values(content, page->editor);
    page->showing = FALSE;
}

void te_settings_window_present(GtkApplication *app, TeFramework framework) {
    GtkWindow *window = gtk_application_get_active_window(app);
    if (window == NULL) {
        window = GTK_WINDOW(gtk_application_window_new(app));
        gtk_window_set_title(window, "te.ime 設定");
        gtk_window_set_default_size(window, 560, 680);
        gtk_window_set_icon_name(window,
                                 framework == TE_FRAMEWORK_IBUS ? "ibus-teime" : "fcitx-teime");
        g_signal_connect(window, "notify::is-active", G_CALLBACK(on_active_changed), NULL);
    }
    Page *page = g_new0(Page, 1);
    page->editor = te_settings_editor_new();
    page->framework = framework;
    GtkWidget *scrolled = gtk_scrolled_window_new();
    gtk_scrolled_window_set_policy(GTK_SCROLLED_WINDOW(scrolled), GTK_POLICY_NEVER,
                                   GTK_POLICY_AUTOMATIC);
    gtk_scrolled_window_set_child(GTK_SCROLLED_WINDOW(scrolled), page_content(page));
    /* The old rows go with the old page; nothing runs between the two calls. */
    g_object_set_data_full(G_OBJECT(window), PAGE_KEY, page, page_free);
    gtk_window_set_child(window, scrolled);
    gtk_window_present(window);
}
