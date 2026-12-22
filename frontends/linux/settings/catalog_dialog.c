#include "catalog_dialog.h"

#include <stdio.h>
#include <string.h>

#include "catalog_model.h"

typedef struct {
    int refcount;
    bool destroyed;
    bool busy;
    GtkWindow *parent;
    void (*on_closed)(GtkWindow *parent);

    char *program_path;
    char *ime_dir;

    GtkWindow *window;
    GCancellable *cancellable;
    GtkWidget *banner_label;
    GtkWidget *url_entry;
    GtkWidget *btn_reload;
    GtkWidget *btn_reset_url;
    GtkWidget *list_box;
    GtkWidget *detail_label;
    GtkWidget *btn_install;
    GtkWidget *source_entry;
    GtkWidget *sha_entry;
    GtkWidget *btn_third_party;
    GtkWidget *feedback_label;
    GtkWidget *btn_close;

    TeCatalogResponse catalog;
    bool has_catalog;
    int selected_index;

    char *pending_source_spec;
    char *pending_source_sha;
    bool pending_source_overwrite;
} CatalogDialog;

static CatalogDialog *dlg_ref(CatalogDialog *dlg) {
    dlg->refcount++;
    return dlg;
}

static void dlg_unref(CatalogDialog *dlg) {
    dlg->refcount--;
    if (dlg->refcount > 0)
        return;
    if (dlg->parent != NULL) {
        g_object_remove_weak_pointer(G_OBJECT(dlg->parent), (gpointer *)&dlg->parent);
        dlg->parent = NULL;
    }
    g_clear_object(&dlg->cancellable);
    g_free(dlg->program_path);
    g_free(dlg->ime_dir);
    g_free(dlg->pending_source_spec);
    g_free(dlg->pending_source_sha);
    g_free(dlg);
}

/* Released (NDEBUG) builds run only the helper installed beside the settings program; the
 * environment override and the PATH search are for development builds. */
static char *find_te_plugin_bin(void) {
#ifndef NDEBUG
    const char *env = g_getenv("TE_PLUGIN_BIN");
    if (env != NULL && *env != '\0' && g_file_test(env, G_FILE_TEST_IS_EXECUTABLE))
        return g_strdup(env);
#endif

    char *self = g_file_read_link("/proc/self/exe", NULL);
    if (self != NULL) {
        char *dir = g_path_get_dirname(self);
        g_free(self);
        if (dir != NULL) {
            const char *names[] = {"ibus-teime-plugin", "te-ime-fcitx5-plugin", "te-plugin", NULL};
            for (size_t i = 0; names[i] != NULL; i++) {
                char *cand = g_build_filename(dir, names[i], NULL);
                if (g_file_test(cand, G_FILE_TEST_IS_EXECUTABLE)) {
                    g_free(dir);
                    return cand;
                }
                g_free(cand);
            }
            g_free(dir);
        }
    }
#ifndef NDEBUG
    return g_find_program_in_path("te-plugin");
#else
    return NULL;
#endif
}

static void show_alert(CatalogDialog *dlg, const char *title, const char *detail) {
    if (dlg->destroyed || dlg->window == NULL)
        return;
    GtkAlertDialog *alert = gtk_alert_dialog_new("%s", title);
    if (detail != NULL && *detail != '\0')
        gtk_alert_dialog_set_detail(alert, detail);
    const char *buttons[] = {"好", NULL};
    gtk_alert_dialog_set_buttons(alert, buttons);
    gtk_alert_dialog_show(alert, dlg->window);
    g_object_unref(alert);
}

static GtkWidget *dim_wrap_label(const char *text) {
    GtkWidget *lbl = gtk_label_new(text);
    gtk_label_set_xalign(GTK_LABEL(lbl), 0.0f);
    gtk_label_set_wrap(GTK_LABEL(lbl), TRUE);
    gtk_widget_add_css_class(lbl, "dim-label");
    return lbl;
}

/* Appends one more part to a line of parts joined with "・"; an empty part is left out. */
static void append_part(GString *line, const char *part) {
    if (part == NULL || *part == '\0')
        return;
    if (line->len > 0)
        g_string_append(line, "・");
    g_string_append(line, part);
}

static const char *install_verb(const TeCatalogPlugin *p) {
    if (p->update_available)
        return "更新";
    return p->installed ? "重新安裝" : "安裝";
}

/* The address to pass as --catalog: NULL for an empty one or the official catalog, which
 * te-plugin reads by default. */
static const char *catalog_argument(const char *url) {
    if (url == NULL)
        return NULL;
    while (*url == ' ' || *url == '\t')
        url++;
    if (*url == '\0' || strcmp(url, TE_OFFICIAL_CATALOG_URL) == 0)
        return NULL;
    return url;
}

static const char *effective_catalog_url(CatalogDialog *dlg) {
    return catalog_argument(gtk_editable_get_text(GTK_EDITABLE(dlg->url_entry)));
}

/* The catalog the rows came from. The address in the field may have been edited since or have
 * failed to load, and the rows and their trust labels belong only to this one. */
static const char *shown_catalog_url(CatalogDialog *dlg) {
    return dlg->has_catalog ? catalog_argument(dlg->catalog.catalog_url)
                            : effective_catalog_url(dlg);
}

static void update_selection_ui(CatalogDialog *dlg) {
    if (dlg->destroyed)
        return;
    gboolean idle = !dlg->busy;
    gtk_widget_set_sensitive(dlg->btn_reload, idle && dlg->program_path != NULL);
    gtk_widget_set_sensitive(dlg->btn_reset_url, idle && dlg->program_path != NULL);
    gtk_widget_set_sensitive(dlg->btn_third_party, idle && dlg->program_path != NULL);

    if (dlg->has_catalog && dlg->selected_index >= 0 &&
        (size_t)dlg->selected_index < dlg->catalog.count) {
        const TeCatalogPlugin *p = &dlg->catalog.plugins[dlg->selected_index];
        char detail[2048];
        te_catalog_format_detail(p, detail, sizeof(detail));
        gtk_label_set_text(GTK_LABEL(dlg->detail_label), detail);
        gtk_button_set_label(GTK_BUTTON(dlg->btn_install), install_verb(p));
        gtk_widget_set_sensitive(dlg->btn_install, idle && p->supported);
    } else {
        gtk_label_set_text(GTK_LABEL(dlg->detail_label),
                           dlg->has_catalog && dlg->catalog.count == 0 ? "沒有外掛" : "選擇外掛");
        gtk_button_set_label(GTK_BUTTON(dlg->btn_install), "安裝");
        gtk_widget_set_sensitive(dlg->btn_install, FALSE);
    }
}

static void rebuild_list(CatalogDialog *dlg) {
    GtkWidget *child;
    while ((child = gtk_widget_get_first_child(dlg->list_box)) != NULL)
        gtk_list_box_remove(GTK_LIST_BOX(dlg->list_box), child);

    if (!dlg->has_catalog || dlg->catalog.count == 0) {
        dlg->selected_index = -1;
        update_selection_ui(dlg);
        return;
    }
    for (size_t i = 0; i < dlg->catalog.count; i++) {
        char row_text[512];
        te_catalog_format_row(&dlg->catalog.plugins[i], row_text, sizeof(row_text));
        GtkWidget *lbl = gtk_label_new(row_text);
        gtk_label_set_xalign(GTK_LABEL(lbl), 0.0f);
        gtk_label_set_wrap(GTK_LABEL(lbl), TRUE);
        gtk_widget_set_margin_start(lbl, 6);
        gtk_widget_set_margin_end(lbl, 6);
        gtk_widget_set_margin_top(lbl, 4);
        gtk_widget_set_margin_bottom(lbl, 4);
        gtk_list_box_append(GTK_LIST_BOX(dlg->list_box), lbl);
    }
    GtkListBoxRow *first = gtk_list_box_get_row_at_index(GTK_LIST_BOX(dlg->list_box), 0);
    if (first != NULL) {
        gtk_list_box_select_row(GTK_LIST_BOX(dlg->list_box), first);
        dlg->selected_index = 0;
    } else {
        dlg->selected_index = -1;
    }
    update_selection_ui(dlg);
}

typedef void (*PluginCmdCallback)(CatalogDialog *dlg, const char *stdout_str, const char *err_str);

typedef struct {
    CatalogDialog *dlg;
    PluginCmdCallback cb;
} CmdCall;

/* The code a shell would report: the exit code, or 128 plus the signal that ended the process. */
static int exit_code(GSubprocess *proc) {
    if (g_subprocess_get_if_exited(proc))
        return g_subprocess_get_exit_status(proc);
    if (g_subprocess_get_if_signaled(proc))
        return 128 + g_subprocess_get_term_sig(proc);
    return -1;
}

static void on_subprocess_done(GObject *source, GAsyncResult *res, gpointer user_data) {
    CmdCall *call = user_data;
    CatalogDialog *dlg = call->dlg;
    PluginCmdCallback cb = call->cb;
    g_free(call);

    char *stdout_buf = NULL;
    char *stderr_buf = NULL;
    GError *gerr = NULL;
    gboolean finished = g_subprocess_communicate_utf8_finish(G_SUBPROCESS(source), res, &stdout_buf,
                                                             &stderr_buf, &gerr);

    if (dlg->destroyed || g_cancellable_is_cancelled(dlg->cancellable)) {
        g_clear_error(&gerr);
        g_free(stdout_buf);
        g_free(stderr_buf);
        dlg_unref(dlg);
        return;
    }

    dlg->busy = false;
    update_selection_ui(dlg);

    if (!finished) {
        char *msg =
            g_strdup_printf("無法執行 te-plugin：%s", gerr != NULL ? gerr->message : "未知錯誤");
        g_clear_error(&gerr);
        cb(dlg, NULL, msg);
        g_free(msg);
    } else if (stdout_buf != NULL && *stdout_buf != '\0') {
        cb(dlg, stdout_buf, NULL);
    } else if (stderr_buf != NULL && *stderr_buf != '\0') {
        cb(dlg, NULL, stderr_buf);
    } else {
        char *msg =
            g_strdup_printf("te-plugin 沒有回應（結束碼 %d）", exit_code(G_SUBPROCESS(source)));
        cb(dlg, NULL, msg);
        g_free(msg);
    }

    g_free(stdout_buf);
    g_free(stderr_buf);
    dlg_unref(dlg);
}

static void run_plugin_cmd(CatalogDialog *dlg, const char *const *sub_args, const char *busy_msg,
                           PluginCmdCallback cb) {
    if (dlg->destroyed || dlg->busy)
        return;
    if (dlg->program_path == NULL) {
        show_alert(dlg, "找不到 te-plugin", NULL);
        return;
    }

    const char *argv[24];
    size_t argc = 0;
    argv[argc++] = dlg->program_path;
    argv[argc++] = "--ime-dir";
    argv[argc++] = dlg->ime_dir;
    for (size_t i = 0; sub_args[i] != NULL && argc + 1 < G_N_ELEMENTS(argv); i++)
        argv[argc++] = sub_args[i];
    argv[argc] = NULL;

    GSubprocessLauncher *launcher =
        g_subprocess_launcher_new(G_SUBPROCESS_FLAGS_STDOUT_PIPE | G_SUBPROCESS_FLAGS_STDERR_PIPE);
    GError *gerr = NULL;
    GSubprocess *proc = g_subprocess_launcher_spawnv(launcher, argv, &gerr);
    g_object_unref(launcher);

    if (proc == NULL) {
        char *msg =
            g_strdup_printf("無法執行 te-plugin：%s", gerr != NULL ? gerr->message : "未知錯誤");
        g_clear_error(&gerr);
        cb(dlg, NULL, msg);
        g_free(msg);
        return;
    }

    dlg->busy = true;
    gtk_label_set_text(GTK_LABEL(dlg->feedback_label), busy_msg);
    update_selection_ui(dlg);

    CmdCall *call = g_new0(CmdCall, 1);
    call->dlg = dlg_ref(dlg);
    call->cb = cb;
    g_subprocess_communicate_utf8_async(proc, NULL, dlg->cancellable, on_subprocess_done, call);
    g_object_unref(proc);
}

static void load_catalog(CatalogDialog *dlg, const char *custom);

static void on_catalog_loaded(CatalogDialog *dlg, const char *stdout_str, const char *err_str) {
    if (err_str != NULL) {
        gtk_label_set_text(GTK_LABEL(dlg->banner_label), "無法載入目錄");
        gtk_label_set_text(GTK_LABEL(dlg->feedback_label), err_str);
        show_alert(dlg, "無法載入目錄", err_str);
        return;
    }
    char err[512] = "";
    TeCatalogResponse resp;
    if (!te_catalog_parse_response_json(stdout_str, &resp, err, sizeof(err))) {
        gtk_label_set_text(GTK_LABEL(dlg->banner_label), "無法載入目錄");
        gtk_label_set_text(GTK_LABEL(dlg->feedback_label), err);
        show_alert(dlg, "無法載入目錄", err);
        return;
    }
    dlg->catalog = resp;
    dlg->has_catalog = true;
    char *banner = g_strdup_printf(resp.official ? "官方目錄・%zu 個外掛"
                                                 : "非官方目錄・%zu 個外掛，未經 te.ime 審核",
                                   resp.count);
    gtk_label_set_text(GTK_LABEL(dlg->banner_label), banner);
    g_free(banner);
    rebuild_list(dlg);
    gtk_label_set_text(GTK_LABEL(dlg->feedback_label), "");
}

/* `custom` is the --catalog address, NULL for the official catalog. */
static void load_catalog(CatalogDialog *dlg, const char *custom) {
    if (custom != NULL) {
        const char *args[] = {"catalog", "--catalog", custom, "--json", NULL};
        run_plugin_cmd(dlg, args, "載入中…", on_catalog_loaded);
    } else {
        const char *args[] = {"catalog", "--json", NULL};
        run_plugin_cmd(dlg, args, "載入中…", on_catalog_loaded);
    }
}

static void on_install_done(CatalogDialog *dlg, const char *stdout_str, const char *err_str) {
    if (err_str != NULL) {
        gtk_label_set_text(GTK_LABEL(dlg->feedback_label), err_str);
        show_alert(dlg, "無法安裝外掛", err_str);
        return;
    }
    char err[512] = "";
    TePluginInstallResult res;
    if (!te_catalog_parse_install_json(stdout_str, &res, err, sizeof(err))) {
        gtk_label_set_text(GTK_LABEL(dlg->feedback_label), err);
        show_alert(dlg, "無法安裝外掛", err);
        return;
    }
    char *msg = g_strdup_printf("已安裝「%s」", res.name);
    gtk_label_set_text(GTK_LABEL(dlg->feedback_label), msg);
    show_alert(dlg, msg, NULL);
    g_free(msg);
    load_catalog(dlg, shown_catalog_url(dlg));
}

static void on_install_confirmed(GObject *source, GAsyncResult *res, gpointer user_data) {
    CatalogDialog *dlg = user_data;
    int choice = gtk_alert_dialog_choose_finish(GTK_ALERT_DIALOG(source), res, NULL);
    if (!dlg->destroyed && choice == 1 && dlg->has_catalog && dlg->selected_index >= 0 &&
        (size_t)dlg->selected_index < dlg->catalog.count) {
        const TeCatalogPlugin *p = &dlg->catalog.plugins[dlg->selected_index];
        const char *custom = shown_catalog_url(dlg);
        const char *args[10];
        size_t argc = 0;
        args[argc++] = "install";
        args[argc++] = p->id;
        if (custom != NULL) {
            args[argc++] = "--catalog";
            args[argc++] = custom;
        }
        if (p->installed)
            args[argc++] = "--overwrite";
        args[argc++] = "--json";
        args[argc] = NULL;
        run_plugin_cmd(dlg, args, "安裝中…", on_install_done);
    }
    dlg_unref(dlg);
}

static void on_install_clicked(GtkButton *btn, gpointer user_data) {
    (void)btn;
    CatalogDialog *dlg = user_data;
    if (dlg->busy || dlg->destroyed || !dlg->has_catalog || dlg->selected_index < 0 ||
        (size_t)dlg->selected_index >= dlg->catalog.count)
        return;

    const TeCatalogPlugin *p = &dlg->catalog.plugins[dlg->selected_index];
    const char *verb = install_verb(p);
    char *q = g_strdup_printf("%s「%s」？", verb, p->name);
    GString *detail = g_string_new(NULL);
    append_part(detail, te_catalog_kind_label(p->kind));
    append_part(detail, te_catalog_trust_label(p->trust));
    append_part(detail, p->license);
    if (strcmp(p->kind, "program") == 0)
        g_string_append(detail, "\n這是程式外掛，會以你的權限執行。");
    if (strcmp(p->trust, "third-party") == 0)
        g_string_append(detail, "\n未經 te.ime 審核，請確認你信任發布者。");

    GtkAlertDialog *alert = gtk_alert_dialog_new("%s", q);
    gtk_alert_dialog_set_detail(alert, detail->str);
    const char *buttons[] = {"取消", verb, NULL};
    gtk_alert_dialog_set_buttons(alert, buttons);
    gtk_alert_dialog_set_cancel_button(alert, 0);
    gtk_alert_dialog_set_default_button(alert, 0);
    gtk_alert_dialog_choose(alert, dlg->window, NULL, on_install_confirmed, dlg_ref(dlg));
    g_object_unref(alert);
    g_free(q);
    g_string_free(detail, TRUE);
}

static void on_third_party_confirmed(GObject *source, GAsyncResult *res, gpointer user_data) {
    CatalogDialog *dlg = user_data;
    int choice = gtk_alert_dialog_choose_finish(GTK_ALERT_DIALOG(source), res, NULL);
    if (!dlg->destroyed && choice == 1 && dlg->pending_source_spec != NULL &&
        dlg->pending_source_sha != NULL) {
        const char *args[10];
        size_t argc = 0;
        args[argc++] = "install-source";
        args[argc++] = dlg->pending_source_spec;
        args[argc++] = "--sha256";
        args[argc++] = dlg->pending_source_sha;
        if (dlg->pending_source_overwrite)
            args[argc++] = "--overwrite";
        args[argc++] = "--json";
        args[argc] = NULL;
        run_plugin_cmd(dlg, args, "安裝中…", on_install_done);
    }
    dlg_unref(dlg);
}

static void on_source_inspected(CatalogDialog *dlg, const char *stdout_str, const char *err_str) {
    if (err_str != NULL) {
        gtk_label_set_text(GTK_LABEL(dlg->feedback_label), err_str);
        show_alert(dlg, "無法檢查來源", err_str);
        return;
    }
    char err[512] = "";
    TePluginInspectResult info;
    if (!te_catalog_parse_inspect_json(stdout_str, &info, err, sizeof(err))) {
        gtk_label_set_text(GTK_LABEL(dlg->feedback_label), err);
        show_alert(dlg, "無法檢查來源", err);
        return;
    }

    g_free(dlg->pending_source_sha);
    dlg->pending_source_sha = g_strdup(info.sha256);
    dlg->pending_source_overwrite = info.installed;

    const char *verb = info.installed ? "覆蓋安裝" : "安裝";
    char *q = g_strdup_printf("%s第三方外掛「%s」？", verb, info.name);
    /* The hash comes from the same source as the archive, so it only shows the download is
     * whole; the text must not call it verified or the publisher trustworthy. */
    GString *detail = g_string_new(NULL);
    append_part(detail, te_catalog_kind_label(info.kind));
    append_part(detail, info.license);
    g_string_append_printf(detail, "\n%s\nSHA-256：%s", info.archive_url, info.sha256);
    if (strcmp(info.kind, "program") == 0)
        g_string_append(detail, "\n這是程式外掛，會以你的權限執行。");
    g_string_append(detail, "\n未經 te.ime 審核，請確認你信任發布者。");

    GtkAlertDialog *alert = gtk_alert_dialog_new("%s", q);
    gtk_alert_dialog_set_detail(alert, detail->str);
    const char *buttons[] = {"取消", verb, NULL};
    gtk_alert_dialog_set_buttons(alert, buttons);
    gtk_alert_dialog_set_cancel_button(alert, 0);
    gtk_alert_dialog_set_default_button(alert, 0);
    gtk_alert_dialog_choose(alert, dlg->window, NULL, on_third_party_confirmed, dlg_ref(dlg));
    g_object_unref(alert);
    g_free(q);
    g_string_free(detail, TRUE);
}

static void on_third_party_clicked(GtkButton *btn, gpointer user_data) {
    (void)btn;
    CatalogDialog *dlg = user_data;
    const char *raw_spec = gtk_editable_get_text(GTK_EDITABLE(dlg->source_entry));
    char *spec = g_strstrip(g_strdup(raw_spec != NULL ? raw_spec : ""));
    if (*spec == '\0') {
        g_free(spec);
        show_alert(dlg, "請輸入網址", NULL);
        return;
    }
    const char *raw_sha = gtk_editable_get_text(GTK_EDITABLE(dlg->sha_entry));
    char *sha = g_strstrip(g_strdup(raw_sha != NULL ? raw_sha : ""));

    g_free(dlg->pending_source_spec);
    dlg->pending_source_spec = spec;

    if (*sha != '\0') {
        const char *args[] = {"inspect-source", spec, "--sha256", sha, "--json", NULL};
        run_plugin_cmd(dlg, args, "檢查中…", on_source_inspected);
    } else {
        const char *args[] = {"inspect-source", spec, "--json", NULL};
        run_plugin_cmd(dlg, args, "檢查中…", on_source_inspected);
    }
    g_free(sha);
}

static void on_row_selected(GtkListBox *box, GtkListBoxRow *row, gpointer user_data) {
    (void)box;
    CatalogDialog *dlg = user_data;
    dlg->selected_index = row != NULL ? gtk_list_box_row_get_index(row) : -1;
    update_selection_ui(dlg);
}

static void on_reload_clicked(GtkButton *btn, gpointer user_data) {
    (void)btn;
    CatalogDialog *dlg = user_data;
    load_catalog(dlg, effective_catalog_url(dlg));
}

static void on_reset_url_clicked(GtkButton *btn, gpointer user_data) {
    (void)btn;
    CatalogDialog *dlg = user_data;
    gtk_editable_set_text(GTK_EDITABLE(dlg->url_entry), TE_OFFICIAL_CATALOG_URL);
    load_catalog(dlg, NULL);
}

static void on_close_clicked(GtkButton *btn, gpointer user_data) {
    (void)btn;
    CatalogDialog *dlg = user_data;
    gtk_window_close(dlg->window);
}

static void on_window_destroy(GtkWidget *widget, gpointer user_data) {
    (void)widget;
    CatalogDialog *dlg = user_data;
    dlg->destroyed = true;
    dlg->window = NULL;
    if (dlg->cancellable != NULL)
        g_cancellable_cancel(dlg->cancellable);
    if (dlg->parent != NULL && dlg->on_closed != NULL)
        dlg->on_closed(dlg->parent);
    dlg_unref(dlg);
}

void te_catalog_dialog_show(GtkWindow *parent, const char *ime_dir,
                            void (*on_closed)(GtkWindow *parent)) {
    CatalogDialog *dlg = g_new0(CatalogDialog, 1);
    dlg->refcount = 1;
    dlg->selected_index = -1;
    dlg->parent = parent;
    dlg->on_closed = on_closed;
    if (parent != NULL)
        g_object_add_weak_pointer(G_OBJECT(parent), (gpointer *)&dlg->parent);
    dlg->program_path = find_te_plugin_bin();
    dlg->ime_dir = g_strdup(ime_dir);
    dlg->cancellable = g_cancellable_new();

    GtkWidget *win = gtk_window_new();
    dlg->window = GTK_WINDOW(win);
    gtk_window_set_title(dlg->window, "外掛目錄");
    if (parent != NULL)
        gtk_window_set_transient_for(dlg->window, parent);
    gtk_window_set_modal(dlg->window, TRUE);
    gtk_window_set_destroy_with_parent(dlg->window, TRUE);
    gtk_window_set_default_size(dlg->window, 640, 560);

    GtkWidget *outer = gtk_box_new(GTK_ORIENTATION_VERTICAL, 8);
    gtk_widget_set_margin_start(outer, 16);
    gtk_widget_set_margin_end(outer, 16);
    gtk_widget_set_margin_top(outer, 16);
    gtk_widget_set_margin_bottom(outer, 16);

    dlg->banner_label = gtk_label_new(dlg->program_path != NULL ? "載入中…" : "無法載入目錄");
    gtk_label_set_xalign(GTK_LABEL(dlg->banner_label), 0.0f);
    gtk_label_set_wrap(GTK_LABEL(dlg->banner_label), TRUE);
    gtk_widget_add_css_class(dlg->banner_label, "heading");
    gtk_box_append(GTK_BOX(outer), dlg->banner_label);

    GtkWidget *url_label = gtk_label_new("目錄網址");
    gtk_label_set_xalign(GTK_LABEL(url_label), 0.0f);
    gtk_box_append(GTK_BOX(outer), url_label);
    GtkWidget *url_row = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 8);
    dlg->url_entry = gtk_entry_new();
    gtk_widget_set_hexpand(dlg->url_entry, TRUE);
    gtk_editable_set_text(GTK_EDITABLE(dlg->url_entry), TE_OFFICIAL_CATALOG_URL);
    dlg->btn_reload = gtk_button_new_with_label("載入");
    g_signal_connect(dlg->btn_reload, "clicked", G_CALLBACK(on_reload_clicked), dlg);
    dlg->btn_reset_url = gtk_button_new_with_label("官方目錄");
    g_signal_connect(dlg->btn_reset_url, "clicked", G_CALLBACK(on_reset_url_clicked), dlg);
    gtk_box_append(GTK_BOX(url_row), dlg->url_entry);
    gtk_box_append(GTK_BOX(url_row), dlg->btn_reload);
    gtk_box_append(GTK_BOX(url_row), dlg->btn_reset_url);
    gtk_box_append(GTK_BOX(outer), url_row);

    GtkWidget *list_scroll = gtk_scrolled_window_new();
    gtk_widget_set_size_request(list_scroll, -1, 180);
    gtk_scrolled_window_set_policy(GTK_SCROLLED_WINDOW(list_scroll), GTK_POLICY_NEVER,
                                   GTK_POLICY_AUTOMATIC);
    dlg->list_box = gtk_list_box_new();
    gtk_list_box_set_selection_mode(GTK_LIST_BOX(dlg->list_box), GTK_SELECTION_SINGLE);
    g_signal_connect(dlg->list_box, "row-selected", G_CALLBACK(on_row_selected), dlg);
    gtk_scrolled_window_set_child(GTK_SCROLLED_WINDOW(list_scroll), dlg->list_box);
    gtk_box_append(GTK_BOX(outer), list_scroll);

    dlg->detail_label = gtk_label_new("選擇外掛");
    gtk_label_set_xalign(GTK_LABEL(dlg->detail_label), 0.0f);
    gtk_label_set_wrap(GTK_LABEL(dlg->detail_label), TRUE);
    gtk_label_set_selectable(GTK_LABEL(dlg->detail_label), TRUE);
    gtk_box_append(GTK_BOX(outer), dlg->detail_label);

    dlg->btn_install = gtk_button_new_with_label("安裝");
    gtk_widget_add_css_class(dlg->btn_install, "suggested-action");
    gtk_widget_set_halign(dlg->btn_install, GTK_ALIGN_START);
    g_signal_connect(dlg->btn_install, "clicked", G_CALLBACK(on_install_clicked), dlg);
    gtk_box_append(GTK_BOX(outer), dlg->btn_install);

    GtkWidget *expander = gtk_expander_new("從網址安裝");
    GtkWidget *exp_box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 6);
    dlg->source_entry = gtk_entry_new();
    gtk_entry_set_placeholder_text(GTK_ENTRY(dlg->source_entry),
                                   "github:owner/repo 或 https://…/plugin.zip");
    dlg->sha_entry = gtk_entry_new();
    gtk_entry_set_placeholder_text(GTK_ENTRY(dlg->sha_entry), "SHA-256（.zip 網址必填）");
    dlg->btn_third_party = gtk_button_new_with_label("檢查並安裝…");
    gtk_widget_set_halign(dlg->btn_third_party, GTK_ALIGN_START);
    g_signal_connect(dlg->btn_third_party, "clicked", G_CALLBACK(on_third_party_clicked), dlg);
    gtk_box_append(GTK_BOX(exp_box), dlg->source_entry);
    gtk_box_append(GTK_BOX(exp_box), dlg->sha_entry);
    gtk_box_append(GTK_BOX(exp_box), dlg->btn_third_party);
    gtk_expander_set_child(GTK_EXPANDER(expander), exp_box);
    gtk_box_append(GTK_BOX(outer), expander);

    dlg->feedback_label = dim_wrap_label("");
    gtk_widget_set_vexpand(dlg->feedback_label, TRUE);
    gtk_box_append(GTK_BOX(outer), dlg->feedback_label);

    GtkWidget *footer = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 8);
    gtk_widget_set_halign(footer, GTK_ALIGN_END);
    dlg->btn_close = gtk_button_new_with_label("關閉");
    g_signal_connect(dlg->btn_close, "clicked", G_CALLBACK(on_close_clicked), dlg);
    gtk_box_append(GTK_BOX(footer), dlg->btn_close);
    gtk_box_append(GTK_BOX(outer), footer);

    g_signal_connect(win, "destroy", G_CALLBACK(on_window_destroy), dlg);

    gtk_window_set_child(dlg->window, outer);
    update_selection_ui(dlg);
    gtk_window_present(dlg->window);
    load_catalog(dlg, NULL);
}
