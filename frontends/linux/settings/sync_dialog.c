/* memfd_create() */
#define _GNU_SOURCE

#include "sync_dialog.h"

#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

#include "sync_model.h"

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
    GtkWidget *feedback_label;
    GtkWidget *stack;

    /* The status could not be read */
    GtkWidget *btn_failed_reload;

    /* Disabled view */
    GtkWidget *btn_disabled_reload;

    /* Setup view */
    GtkWidget *radio_folder;
    GtkWidget *radio_hub;
    GtkWidget *target_label;
    GtkWidget *target_entry;
    GtkWidget *btn_browse;
    GtkWidget *secret_box;
    GtkWidget *secret_entry;
    GtkWidget *pw_entry;
    GtkWidget *pw_confirm_entry;
    GtkWidget *btn_setup_submit;

    /* Dashboard view */
    GtkWidget *last_sync_label;
    GtkWidget *btn_sync_now;
    GtkWidget *btn_refresh;
    GtkWidget *btn_forget;
    GtkWidget *chk_settings;
    GtkWidget *chk_keymaps;
    GtkWidget *chk_custom_words;
    GtkWidget *chk_learned;
    GtkWidget *chk_local[TE_SYNC_QUICK_LOCAL_COUNT];
    GtkWidget *local_extra_entry;
    GtkWidget *btn_apply_config;
    GtkWidget *switch_autostart;
    GtkWidget *drop_interval;
    GtkWidget *btn_apply_autostart;

    GtkWidget *btn_close;

    TeSyncStatus status;
    bool has_status;

    /* Reading the status again clears the feedback line, so what a sync or a stop reports waits
     * here until the read is done. */
    char *notice;
    /* The read under way follows a sync: choices that are not applied yet stay as they are. */
    bool keep_choices;

    /* Pending setup state while chaining group-exists -> setup. */
    bool setup_is_hub;
    char *setup_target;
    char *setup_secret;
    char *setup_pw;
    char *setup_confirm_pw;
} SyncDialog;

/* How to run a hub, in the repository: the window only hands the address to the browser. */
#define HUB_GUIDE_URL "https://github.com/Twcat0503/te.ime/blob/main/docs/sync-hub.md"
#define HUB_GUIDE_NAME "hub 架設說明"

static SyncDialog *dlg_ref(SyncDialog *dlg) {
    dlg->refcount++;
    return dlg;
}

static void dlg_unref(SyncDialog *dlg) {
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
    g_free(dlg->notice);
    g_free(dlg->setup_target);
    g_free(dlg->setup_secret);
    g_free(dlg->setup_pw);
    g_free(dlg->setup_confirm_pw);
    g_free(dlg);
}

static void show_error(SyncDialog *dlg, const char *title, const char *detail) {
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

static void show_info(SyncDialog *dlg, const char *title, const char *detail) {
    show_error(dlg, title, detail);
}

static GtkWidget *heading_label(const char *text) {
    GtkWidget *lbl = gtk_label_new(text);
    gtk_label_set_xalign(GTK_LABEL(lbl), 0.0f);
    gtk_widget_add_css_class(lbl, "heading");
    gtk_widget_set_margin_top(lbl, 8);
    return lbl;
}

static GtkWidget *dim_wrap_label(const char *text) {
    GtkWidget *lbl = gtk_label_new(text);
    gtk_label_set_xalign(GTK_LABEL(lbl), 0.0f);
    gtk_label_set_wrap(GTK_LABEL(lbl), TRUE);
    gtk_widget_add_css_class(lbl, "dim-label");
    return lbl;
}

static void format_last_sync(uint64_t ts, char *out, size_t cap) {
    if (ts == 0) {
        snprintf(out, cap, "尚未同步");
        return;
    }
    /* A time ahead of this clock (the clocks of two devices differ) also reads as just now. */
    gint64 now_s = g_get_real_time() / G_USEC_PER_SEC;
    uint64_t secs = now_s > (gint64)ts ? (uint64_t)(now_s - (gint64)ts) : 0;
    if (secs < 60)
        snprintf(out, cap, "剛剛");
    else if (secs < 3600)
        snprintf(out, cap, "%llu 分鐘前", (unsigned long long)(secs / 60));
    else if (secs < 86400)
        snprintf(out, cap, "%llu 小時前", (unsigned long long)(secs / 3600));
    else
        snprintf(out, cap, "%llu 天前", (unsigned long long)(secs / 86400));
}

/* What the chosen way does not use is hidden, and the target says what it holds. */
static void update_setup_backend_visibility(SyncDialog *dlg) {
    if (dlg->destroyed)
        return;
    gboolean is_hub = gtk_check_button_get_active(GTK_CHECK_BUTTON(dlg->radio_hub));
    gtk_label_set_text(GTK_LABEL(dlg->target_label), is_hub ? "hub 網址" : "資料夾");
    gtk_widget_set_visible(dlg->btn_browse, !is_hub);
    gtk_widget_set_visible(dlg->secret_box, is_hub);
}

static void update_sensitivity(SyncDialog *dlg) {
    if (dlg->destroyed)
        return;
    gboolean idle = !dlg->busy;
    gtk_widget_set_sensitive(dlg->btn_failed_reload, idle);
    gtk_widget_set_sensitive(dlg->btn_disabled_reload, idle);
    gtk_widget_set_sensitive(dlg->btn_setup_submit, idle);
    gtk_widget_set_sensitive(dlg->btn_browse, idle);
    gtk_widget_set_sensitive(dlg->btn_sync_now, idle);
    gtk_widget_set_sensitive(dlg->btn_refresh, idle);
    gtk_widget_set_sensitive(dlg->btn_forget, idle);
    gtk_widget_set_sensitive(dlg->btn_apply_config, idle);
    gtk_widget_set_sensitive(dlg->btn_apply_autostart, idle);
}

/* What the user can change is filled in only when it was just read or saved, so that another
 * action does not undo choices that are not applied yet. */
static void fill_options(SyncDialog *dlg) {
    gtk_check_button_set_active(GTK_CHECK_BUTTON(dlg->chk_settings), dlg->status.options.settings);
    gtk_check_button_set_active(GTK_CHECK_BUTTON(dlg->chk_keymaps), dlg->status.options.keymaps);
    gtk_check_button_set_active(GTK_CHECK_BUTTON(dlg->chk_custom_words),
                                dlg->status.options.custom_words);
    gtk_check_button_set_active(GTK_CHECK_BUTTON(dlg->chk_learned), dlg->status.options.learned);

    bool quick[TE_SYNC_QUICK_LOCAL_COUNT];
    char extra[1024];
    te_sync_split_local_settings(dlg->status.options.local_settings, quick, extra, sizeof(extra));
    for (size_t i = 0; i < TE_SYNC_QUICK_LOCAL_COUNT; i++)
        gtk_check_button_set_active(GTK_CHECK_BUTTON(dlg->chk_local[i]), quick[i]);
    gtk_editable_set_text(GTK_EDITABLE(dlg->local_extra_entry), extra);
}

static void fill_autostart(SyncDialog *dlg) {
    gtk_switch_set_active(GTK_SWITCH(dlg->switch_autostart), dlg->status.autostart.enabled);
    uint64_t every = dlg->status.autostart.has_every ? dlg->status.autostart.every : 300;
    guint sel = 1;
    for (guint i = 0; i < TE_SYNC_INTERVAL_COUNT; i++) {
        if (te_sync_intervals[i] == every) {
            sel = i;
            break;
        }
    }
    gtk_drop_down_set_selected(GTK_DROP_DOWN(dlg->drop_interval), sel);
}

static void apply_status_to_ui(SyncDialog *dlg) {
    if (dlg->destroyed)
        return;
    update_sensitivity(dlg);

    if (!dlg->has_status) {
        gtk_stack_set_visible_child_name(GTK_STACK(dlg->stack), "loading");
        return;
    }

    if (dlg->status.disabled) {
        gtk_label_set_text(GTK_LABEL(dlg->banner_label), "已停用");
        gtk_stack_set_visible_child_name(GTK_STACK(dlg->stack), "disabled");
        return;
    }

    if (!dlg->status.configured) {
        gtk_label_set_text(GTK_LABEL(dlg->banner_label), "尚未設定");
        gtk_stack_set_visible_child_name(GTK_STACK(dlg->stack), "setup");
        update_setup_backend_visibility(dlg);
        return;
    }

    gtk_stack_set_visible_child_name(GTK_STACK(dlg->stack), "dashboard");
    char *banner = g_strdup_printf(
        "%s：%s", strcmp(dlg->status.backend, "hub") == 0 ? "自架 hub" : "共用資料夾",
        dlg->status.target);
    gtk_label_set_text(GTK_LABEL(dlg->banner_label), banner);
    g_free(banner);

    char when[64];
    format_last_sync(dlg->status.last_sync, when, sizeof(when));
    char *last = g_strdup_printf("上次同步：%s", when);
    gtk_label_set_text(GTK_LABEL(dlg->last_sync_label), last);
    g_free(last);
}

typedef void (*SyncCmdCallback)(SyncDialog *dlg, const char *stdout_str, const char *error_str);

typedef struct {
    SyncDialog *dlg;
    SyncCmdCallback cb;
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
    SyncDialog *dlg = call->dlg;
    SyncCmdCallback cb = call->cb;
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
    update_sensitivity(dlg);

    if (!finished) {
        char *msg =
            g_strdup_printf("無法執行 te-sync：%s", gerr != NULL ? gerr->message : "未知錯誤");
        g_clear_error(&gerr);
        cb(dlg, NULL, msg);
        g_free(msg);
    } else if (stdout_buf != NULL && *stdout_buf != '\0') {
        cb(dlg, stdout_buf, NULL);
    } else if (stderr_buf != NULL && *stderr_buf != '\0') {
        cb(dlg, NULL, stderr_buf);
    } else {
        char *msg =
            g_strdup_printf("te-sync 沒有回應（結束碼 %d）", exit_code(G_SUBPROCESS(source)));
        cb(dlg, NULL, msg);
        g_free(msg);
    }

    g_free(stdout_buf);
    g_free(stderr_buf);
    dlg_unref(dlg);
}

/* The secrets for te-sync's standard input, in memory only. With a pipe, a te-sync that ends before
 * it reads them would leave "Broken pipe" in place of its own message. */
static int secrets_fd(const char *text) {
    int fd = memfd_create("te-sync-stdin", MFD_CLOEXEC);
    if (fd < 0)
        return -1;
    size_t left = strlen(text);
    while (left > 0) {
        ssize_t written = write(fd, text, left);
        if (written <= 0) {
            close(fd);
            return -1;
        }
        text += written;
        left -= (size_t)written;
    }
    if (lseek(fd, 0, SEEK_SET) != 0) {
        close(fd);
        return -1;
    }
    return fd;
}

static void run_sync_cmd(SyncDialog *dlg, const char *const *sub_args, const char *stdin_text,
                         const char *busy_msg, SyncCmdCallback cb) {
    if (dlg->destroyed || dlg->busy)
        return;

    const char *argv[24];
    size_t argc = 0;
    argv[argc++] = dlg->program_path;
    argv[argc++] = "--ime-dir";
    argv[argc++] = dlg->ime_dir;
    for (size_t i = 0; sub_args[i] != NULL && argc + 1 < G_N_ELEMENTS(argv); i++)
        argv[argc++] = sub_args[i];
    argv[argc] = NULL;

    int stdin_fd = -1;
    if (stdin_text != NULL) {
        stdin_fd = secrets_fd(stdin_text);
        if (stdin_fd < 0) {
            cb(dlg, NULL, "無法把密碼交給 te-sync");
            return;
        }
    }
    GSubprocessLauncher *launcher =
        g_subprocess_launcher_new(G_SUBPROCESS_FLAGS_STDOUT_PIPE | G_SUBPROCESS_FLAGS_STDERR_PIPE);
    if (stdin_fd >= 0)
        g_subprocess_launcher_take_stdin_fd(launcher, stdin_fd);
    GError *gerr = NULL;
    GSubprocess *proc = g_subprocess_launcher_spawnv(launcher, argv, &gerr);
    g_object_unref(launcher);

    if (proc == NULL) {
        char *msg =
            g_strdup_printf("無法執行 te-sync：%s", gerr != NULL ? gerr->message : "未知錯誤");
        g_clear_error(&gerr);
        cb(dlg, NULL, msg);
        g_free(msg);
        return;
    }

    dlg->busy = true;
    gtk_label_set_text(GTK_LABEL(dlg->feedback_label), busy_msg);
    update_sensitivity(dlg);

    CmdCall *call = g_new0(CmdCall, 1);
    call->dlg = dlg_ref(dlg);
    call->cb = cb;
    g_subprocess_communicate_utf8_async(proc, NULL, dlg->cancellable, on_subprocess_done, call);
    g_object_unref(proc);
}

/* Without a status to keep showing, the window offers to read it again. */
static void show_status_error(SyncDialog *dlg, const char *detail) {
    gtk_label_set_text(GTK_LABEL(dlg->banner_label), "無法讀取同步狀態");
    gtk_label_set_text(GTK_LABEL(dlg->feedback_label), detail);
    if (!dlg->has_status)
        gtk_stack_set_visible_child_name(GTK_STACK(dlg->stack), "failed");
    show_error(dlg, "無法讀取同步狀態", detail);
}

static void on_status_loaded(SyncDialog *dlg, const char *stdout_str, const char *error_str) {
    char *notice = g_steal_pointer(&dlg->notice);
    bool keep_choices = dlg->keep_choices;
    dlg->keep_choices = false;
    if (error_str != NULL) {
        show_status_error(dlg, error_str);
        g_free(notice);
        return;
    }
    char err[512] = "";
    TeSyncStatus st;
    if (!te_sync_parse_status_json(stdout_str, &st, err, sizeof(err))) {
        show_status_error(dlg, err);
        g_free(notice);
        return;
    }
    dlg->status = st;
    dlg->has_status = true;
    if (st.configured) {
        gtk_editable_set_text(GTK_EDITABLE(dlg->secret_entry), "");
        gtk_editable_set_text(GTK_EDITABLE(dlg->pw_entry), "");
        gtk_editable_set_text(GTK_EDITABLE(dlg->pw_confirm_entry), "");
    }
    if (!keep_choices) {
        fill_options(dlg);
        fill_autostart(dlg);
    }
    apply_status_to_ui(dlg);
    gtk_label_set_text(GTK_LABEL(dlg->feedback_label), notice != NULL ? notice : "");
    g_free(notice);
}

static void load_status(SyncDialog *dlg) {
    if (!dlg->has_status) {
        gtk_label_set_text(GTK_LABEL(dlg->banner_label), "讀取中…");
        gtk_stack_set_visible_child_name(GTK_STACK(dlg->stack), "loading");
    }
    const char *args[] = {"status", "--json", NULL};
    run_sync_cmd(dlg, args, NULL, "讀取中…", on_status_loaded);
}

/* The device has joined when only its first sync failed: the status tells. */
static void setup_failed(SyncDialog *dlg, const char *detail) {
    show_error(dlg, "無法設定同步", detail);
    g_free(dlg->notice);
    dlg->notice = g_strdup(detail);
    load_status(dlg);
}

static void on_setup_finished(SyncDialog *dlg, const char *stdout_str, const char *error_str) {
    if (error_str != NULL) {
        setup_failed(dlg, error_str);
        return;
    }
    char err[512] = "";
    TeSyncSetupResult res;
    if (!te_sync_parse_setup_json(stdout_str, &res, err, sizeof(err))) {
        setup_failed(dlg, err);
        return;
    }
    char report[512];
    te_sync_describe_report(&res.report, report, sizeof(report));
    show_info(dlg, res.made ? "已建立同步群組" : "已加入同步群組", report);
    load_status(dlg);
}

static void on_group_exists_checked(SyncDialog *dlg, const char *stdout_str, const char *error_str) {
    if (error_str != NULL) {
        gtk_label_set_text(GTK_LABEL(dlg->feedback_label), error_str);
        show_error(dlg, "無法檢查同步群組", error_str);
        return;
    }
    char err[512] = "";
    bool exists = false;
    if (!te_sync_parse_group_exists_json(stdout_str, &exists, err, sizeof(err))) {
        gtk_label_set_text(GTK_LABEL(dlg->feedback_label), err);
        show_error(dlg, "無法檢查同步群組", err);
        return;
    }
    if (!exists) {
        if (dlg->setup_confirm_pw == NULL || *dlg->setup_confirm_pw == '\0') {
            const char *msg = "第一台裝置請再輸入一次密碼";
            gtk_label_set_text(GTK_LABEL(dlg->feedback_label), msg);
            gtk_widget_grab_focus(dlg->pw_confirm_entry);
            show_error(dlg, msg, NULL);
            return;
        }
        if (strcmp(dlg->setup_pw, dlg->setup_confirm_pw) != 0) {
            const char *msg = "兩次輸入的密碼不同";
            gtk_label_set_text(GTK_LABEL(dlg->feedback_label), msg);
            gtk_widget_grab_focus(dlg->pw_confirm_entry);
            show_error(dlg, msg, NULL);
            return;
        }
    } else if (dlg->setup_confirm_pw != NULL && *dlg->setup_confirm_pw != '\0' &&
               strcmp(dlg->setup_pw, dlg->setup_confirm_pw) != 0) {
        const char *msg = "兩次輸入的密碼不同";
        gtk_label_set_text(GTK_LABEL(dlg->feedback_label), msg);
        gtk_widget_grab_focus(dlg->pw_confirm_entry);
        show_error(dlg, msg, NULL);
        return;
    }

    char *stdin_str =
        dlg->setup_is_hub
            ? g_strdup_printf("%s\n%s\n", dlg->setup_secret ? dlg->setup_secret : "",
                              dlg->setup_pw ? dlg->setup_pw : "")
            : g_strdup_printf("%s\n", dlg->setup_pw ? dlg->setup_pw : "");
    const char *args[] = {
        "setup", dlg->setup_is_hub ? "hub" : "folder", dlg->setup_target, "--stdin-secrets",
        "--json", NULL,
    };
    run_sync_cmd(dlg, args, stdin_str, "設定中…", on_setup_finished);
    g_free(stdin_str);
}

static void on_setup_submit_clicked(GtkButton *btn, gpointer user_data) {
    (void)btn;
    SyncDialog *dlg = user_data;
    /* Enter in a field gets here also while the button is insensitive. */
    if (dlg->busy)
        return;
    gboolean is_hub = gtk_check_button_get_active(GTK_CHECK_BUTTON(dlg->radio_hub));
    const char *raw_target = gtk_editable_get_text(GTK_EDITABLE(dlg->target_entry));
    char *target = g_strstrip(g_strdup(raw_target != NULL ? raw_target : ""));
    const char *secret = gtk_editable_get_text(GTK_EDITABLE(dlg->secret_entry));
    const char *pw = gtk_editable_get_text(GTK_EDITABLE(dlg->pw_entry));
    const char *confirm_pw = gtk_editable_get_text(GTK_EDITABLE(dlg->pw_confirm_entry));

    if (*target == '\0') {
        g_free(target);
        gtk_widget_grab_focus(dlg->target_entry);
        show_error(dlg, is_hub ? "請輸入 hub 網址" : "請選擇資料夾", NULL);
        return;
    }
    char *trimmed = g_strstrip(g_strdup(secret != NULL ? secret : ""));
    bool no_secret = *trimmed == '\0';
    g_free(trimmed);
    if (is_hub && no_secret) {
        g_free(target);
        gtk_widget_grab_focus(dlg->secret_entry);
        show_error(dlg, "請輸入 hub 密鑰", NULL);
        return;
    }
    if (pw == NULL || *pw == '\0') {
        g_free(target);
        gtk_widget_grab_focus(dlg->pw_entry);
        show_error(dlg, "請輸入同步密碼", NULL);
        return;
    }

    dlg->setup_is_hub = is_hub;
    g_free(dlg->setup_target);
    g_free(dlg->setup_secret);
    g_free(dlg->setup_pw);
    g_free(dlg->setup_confirm_pw);
    dlg->setup_target = target;
    dlg->setup_secret = g_strdup(secret != NULL ? secret : "");
    dlg->setup_pw = g_strdup(pw);
    dlg->setup_confirm_pw = g_strdup(confirm_pw != NULL ? confirm_pw : "");

    if (is_hub) {
        char *stdin_str = g_strdup_printf("%s\n", dlg->setup_secret);
        const char *args[] = {
            "group-exists", "hub", dlg->setup_target, "--stdin-secrets", "--json", NULL,
        };
        run_sync_cmd(dlg, args, stdin_str, "檢查中…", on_group_exists_checked);
        g_free(stdin_str);
    } else {
        const char *args[] = {
            "group-exists", "folder", dlg->setup_target, "--json", NULL,
        };
        run_sync_cmd(dlg, args, NULL, "檢查中…", on_group_exists_checked);
    }
}

static void on_folder_picked(GObject *source, GAsyncResult *res, gpointer user_data) {
    SyncDialog *dlg = user_data;
    GFile *file = gtk_file_dialog_select_folder_finish(GTK_FILE_DIALOG(source), res, NULL);
    if (!dlg->destroyed && file != NULL) {
        char *path = g_file_get_path(file);
        if (path != NULL) {
            gtk_editable_set_text(GTK_EDITABLE(dlg->target_entry), path);
            g_free(path);
        }
    }
    if (file != NULL)
        g_object_unref(file);
    dlg_unref(dlg);
}

static void on_browse_clicked(GtkButton *btn, gpointer user_data) {
    (void)btn;
    SyncDialog *dlg = user_data;
    if (dlg->busy || dlg->destroyed)
        return;
    GtkFileDialog *fd = gtk_file_dialog_new();
    gtk_file_dialog_set_title(fd, "選擇資料夾");
    gtk_file_dialog_select_folder(fd, dlg->window, NULL, on_folder_picked, dlg_ref(dlg));
    g_object_unref(fd);
}

static void on_hub_guide_launched(GObject *source, GAsyncResult *result, gpointer user_data) {
    SyncDialog *dlg = user_data;
    GError *gerr = NULL;
    if (!gtk_uri_launcher_launch_finish(GTK_URI_LAUNCHER(source), result, &gerr) &&
        !g_error_matches(gerr, GTK_DIALOG_ERROR, GTK_DIALOG_ERROR_DISMISSED))
        show_error(dlg, "無法開啟瀏覽器", HUB_GUIDE_URL);
    g_clear_error(&gerr);
    dlg_unref(dlg);
}

static void on_hub_guide_clicked(GtkButton *btn, gpointer user_data) {
    (void)btn;
    SyncDialog *dlg = user_data;
    GtkUriLauncher *launcher = gtk_uri_launcher_new(HUB_GUIDE_URL);
    gtk_uri_launcher_launch(launcher, dlg->window, NULL, on_hub_guide_launched, dlg_ref(dlg));
    g_object_unref(launcher);
}

static void on_radio_toggled(GtkCheckButton *btn, gpointer user_data) {
    (void)btn;
    update_setup_backend_visibility(user_data);
}

static void on_sync_now_done(SyncDialog *dlg, const char *stdout_str, const char *error_str) {
    if (error_str != NULL) {
        gtk_label_set_text(GTK_LABEL(dlg->feedback_label), error_str);
        show_error(dlg, "無法同步", error_str);
        return;
    }
    char err[512] = "";
    TeSyncReport rep;
    if (!te_sync_parse_report_json(stdout_str, &rep, err, sizeof(err))) {
        gtk_label_set_text(GTK_LABEL(dlg->feedback_label), err);
        show_error(dlg, "無法同步", err);
        return;
    }
    char desc[1024];
    te_sync_describe_report(&rep, desc, sizeof(desc));
    g_free(dlg->notice);
    dlg->notice = g_strdup(desc);
    dlg->keep_choices = true;
    load_status(dlg);
}

static void on_sync_now_clicked(GtkButton *btn, gpointer user_data) {
    (void)btn;
    const char *args[] = {"now", "--json", NULL};
    run_sync_cmd(user_data, args, NULL, "同步中…", on_sync_now_done);
}

static void on_refresh_clicked(GtkButton *btn, gpointer user_data) {
    (void)btn;
    load_status(user_data);
}

static void on_config_saved(SyncDialog *dlg, const char *stdout_str, const char *error_str) {
    if (error_str != NULL) {
        gtk_label_set_text(GTK_LABEL(dlg->feedback_label), error_str);
        show_error(dlg, "無法儲存", error_str);
        return;
    }
    char err[512] = "";
    TeSyncOptions opts;
    if (!te_sync_parse_options_json(stdout_str, &opts, err, sizeof(err))) {
        gtk_label_set_text(GTK_LABEL(dlg->feedback_label), err);
        show_error(dlg, "無法儲存", err);
        return;
    }
    dlg->status.options = opts;
    fill_options(dlg);
    gtk_label_set_text(GTK_LABEL(dlg->feedback_label), "已儲存");
}

static void on_apply_config_clicked(GtkButton *btn, gpointer user_data) {
    (void)btn;
    SyncDialog *dlg = user_data;
    bool quick[TE_SYNC_QUICK_LOCAL_COUNT];
    for (size_t i = 0; i < TE_SYNC_QUICK_LOCAL_COUNT; i++)
        quick[i] = gtk_check_button_get_active(GTK_CHECK_BUTTON(dlg->chk_local[i]));

    const char *extra = gtk_editable_get_text(GTK_EDITABLE(dlg->local_extra_entry));
    char spec[1024];
    char err[256] = "";
    if (!te_sync_merge_local_settings(quick, extra, spec, sizeof(spec), err, sizeof(err))) {
        show_error(dlg, "無法儲存", err);
        return;
    }
    const char *args[] = {
        "config",
        "set",
        "--settings",
        gtk_check_button_get_active(GTK_CHECK_BUTTON(dlg->chk_settings)) ? "on" : "off",
        "--keymaps",
        gtk_check_button_get_active(GTK_CHECK_BUTTON(dlg->chk_keymaps)) ? "on" : "off",
        "--custom-words",
        gtk_check_button_get_active(GTK_CHECK_BUTTON(dlg->chk_custom_words)) ? "on" : "off",
        "--learned",
        gtk_check_button_get_active(GTK_CHECK_BUTTON(dlg->chk_learned)) ? "on" : "off",
        "--local-settings",
        spec,
        "--json",
        NULL,
    };
    run_sync_cmd(dlg, args, NULL, "儲存中…", on_config_saved);
}

static void on_autostart_saved(SyncDialog *dlg, const char *stdout_str, const char *error_str) {
    if (error_str != NULL) {
        gtk_label_set_text(GTK_LABEL(dlg->feedback_label), error_str);
        show_error(dlg, "無法設定自動同步", error_str);
        return;
    }
    char err[512] = "";
    TeSyncMessageResult res;
    if (!te_sync_parse_message_json(stdout_str, &res, err, sizeof(err))) {
        gtk_label_set_text(GTK_LABEL(dlg->feedback_label), err);
        show_error(dlg, "無法設定自動同步", err);
        return;
    }
    if (res.has_autostart) {
        dlg->status.autostart = res.autostart;
        fill_autostart(dlg);
    }
    gtk_label_set_text(GTK_LABEL(dlg->feedback_label), res.message);
}

static void on_apply_autostart_clicked(GtkButton *btn, gpointer user_data) {
    (void)btn;
    SyncDialog *dlg = user_data;
    gboolean enable = gtk_switch_get_active(GTK_SWITCH(dlg->switch_autostart));
    if (enable) {
        guint idx = gtk_drop_down_get_selected(GTK_DROP_DOWN(dlg->drop_interval));
        uint64_t every = idx < TE_SYNC_INTERVAL_COUNT ? te_sync_intervals[idx] : 300;
        char every_str[32];
        snprintf(every_str, sizeof(every_str), "%llu", (unsigned long long)every);
        const char *args[] = {"autostart", "enable", "--every", every_str, "--json", NULL};
        run_sync_cmd(dlg, args, NULL, "套用中…", on_autostart_saved);
    } else {
        const char *args[] = {"autostart", "disable", "--json", NULL};
        run_sync_cmd(dlg, args, NULL, "套用中…", on_autostart_saved);
    }
}

static void on_forget_done(SyncDialog *dlg, const char *stdout_str, const char *error_str) {
    if (error_str != NULL) {
        gtk_label_set_text(GTK_LABEL(dlg->feedback_label), error_str);
        show_error(dlg, "無法停止同步", error_str);
        return;
    }
    char err[512] = "";
    TeSyncMessageResult res;
    if (!te_sync_parse_message_json(stdout_str, &res, err, sizeof(err))) {
        gtk_label_set_text(GTK_LABEL(dlg->feedback_label), err);
        show_error(dlg, "無法停止同步", err);
        return;
    }
    gtk_editable_set_text(GTK_EDITABLE(dlg->target_entry), "");
    gtk_editable_set_text(GTK_EDITABLE(dlg->secret_entry), "");
    gtk_editable_set_text(GTK_EDITABLE(dlg->pw_entry), "");
    gtk_editable_set_text(GTK_EDITABLE(dlg->pw_confirm_entry), "");
    g_free(dlg->notice);
    dlg->notice = g_strdup(res.message);
    load_status(dlg);
}

static void on_forget_confirmed(GObject *source, GAsyncResult *result, gpointer user_data) {
    SyncDialog *dlg = user_data;
    int choice = gtk_alert_dialog_choose_finish(GTK_ALERT_DIALOG(source), result, NULL);
    if (!dlg->destroyed && choice == 1) {
        const char *args[] = {"forget", "--json", NULL};
        run_sync_cmd(dlg, args, NULL, "停止中…", on_forget_done);
    }
    dlg_unref(dlg);
}

static void on_forget_clicked(GtkButton *btn, gpointer user_data) {
    (void)btn;
    SyncDialog *dlg = user_data;
    if (dlg->busy || dlg->destroyed)
        return;
    GtkAlertDialog *alert = gtk_alert_dialog_new("停止同步這台裝置？");
    gtk_alert_dialog_set_detail(alert, "已同步的資料與本機的詞都會保留。");
    const char *buttons[] = {"取消", "停止同步", NULL};
    gtk_alert_dialog_set_buttons(alert, buttons);
    gtk_alert_dialog_set_cancel_button(alert, 0);
    gtk_alert_dialog_set_default_button(alert, 0);
    gtk_alert_dialog_choose(alert, dlg->window, NULL, on_forget_confirmed, dlg_ref(dlg));
    g_object_unref(alert);
}

static void on_close_clicked(GtkButton *btn, gpointer user_data) {
    (void)btn;
    SyncDialog *dlg = user_data;
    gtk_window_close(dlg->window);
}

static void on_window_destroy(GtkWidget *widget, gpointer user_data) {
    (void)widget;
    SyncDialog *dlg = user_data;
    dlg->destroyed = true;
    dlg->window = NULL;
    if (dlg->cancellable != NULL)
        g_cancellable_cancel(dlg->cancellable);
    if (dlg->parent != NULL && dlg->on_closed != NULL)
        dlg->on_closed(dlg->parent);
    dlg_unref(dlg);
}

/* Enter in a field. */
static void on_setup_field_activated(GtkWidget *field, gpointer user_data) {
    (void)field;
    on_setup_submit_clicked(NULL, user_data);
}

static void on_extra_activated(GtkWidget *field, gpointer user_data) {
    (void)field;
    on_apply_config_clicked(NULL, user_data);
}

static GtkWidget *build_setup_page(SyncDialog *dlg) {
    GtkWidget *box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 8);

    gtk_box_append(GTK_BOX(box), heading_label("同步方式"));
    GtkWidget *ways = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 16);
    dlg->radio_folder = gtk_check_button_new_with_label("共用資料夾");
    dlg->radio_hub = gtk_check_button_new_with_label("自架 hub");
    gtk_check_button_set_group(GTK_CHECK_BUTTON(dlg->radio_hub),
                               GTK_CHECK_BUTTON(dlg->radio_folder));
    gtk_check_button_set_active(GTK_CHECK_BUTTON(dlg->radio_folder), TRUE);
    g_signal_connect(dlg->radio_folder, "toggled", G_CALLBACK(on_radio_toggled), dlg);
    g_signal_connect(dlg->radio_hub, "toggled", G_CALLBACK(on_radio_toggled), dlg);
    gtk_box_append(GTK_BOX(ways), dlg->radio_folder);
    gtk_box_append(GTK_BOX(ways), dlg->radio_hub);
    /* gtk_button_new_with_label() would name the button after its label, "?". */
    GtkWidget *guide = gtk_button_new();
    gtk_button_set_child(GTK_BUTTON(guide), gtk_label_new("?"));
    gtk_widget_add_css_class(guide, "circular");
    gtk_widget_set_tooltip_text(guide, HUB_GUIDE_NAME);
    gtk_accessible_update_property(GTK_ACCESSIBLE(guide), GTK_ACCESSIBLE_PROPERTY_LABEL,
                                   HUB_GUIDE_NAME, -1);
    g_signal_connect(guide, "clicked", G_CALLBACK(on_hub_guide_clicked), dlg);
    gtk_box_append(GTK_BOX(ways), guide);
    gtk_box_append(GTK_BOX(box), ways);

    dlg->target_label = heading_label("資料夾");
    gtk_box_append(GTK_BOX(box), dlg->target_label);
    GtkWidget *target_row = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 8);
    dlg->target_entry = gtk_entry_new();
    gtk_widget_set_hexpand(dlg->target_entry, TRUE);
    dlg->btn_browse = gtk_button_new_with_label("瀏覽…");
    g_signal_connect(dlg->btn_browse, "clicked", G_CALLBACK(on_browse_clicked), dlg);
    gtk_box_append(GTK_BOX(target_row), dlg->target_entry);
    gtk_box_append(GTK_BOX(target_row), dlg->btn_browse);
    gtk_box_append(GTK_BOX(box), target_row);

    dlg->secret_box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 6);
    gtk_box_append(GTK_BOX(dlg->secret_box), heading_label("hub 密鑰"));
    dlg->secret_entry = gtk_password_entry_new();
    gtk_password_entry_set_show_peek_icon(GTK_PASSWORD_ENTRY(dlg->secret_entry), TRUE);
    gtk_box_append(GTK_BOX(dlg->secret_box), dlg->secret_entry);
    gtk_box_append(GTK_BOX(box), dlg->secret_box);

    gtk_box_append(GTK_BOX(box), heading_label("同步密碼"));
    dlg->pw_entry = gtk_password_entry_new();
    gtk_password_entry_set_show_peek_icon(GTK_PASSWORD_ENTRY(dlg->pw_entry), TRUE);
    gtk_box_append(GTK_BOX(box), dlg->pw_entry);

    gtk_box_append(GTK_BOX(box), heading_label("確認密碼（第一台裝置才要填）"));
    dlg->pw_confirm_entry = gtk_password_entry_new();
    gtk_password_entry_set_show_peek_icon(GTK_PASSWORD_ENTRY(dlg->pw_confirm_entry), TRUE);
    gtk_box_append(GTK_BOX(box), dlg->pw_confirm_entry);

    dlg->btn_setup_submit = gtk_button_new_with_label("開始同步");
    gtk_widget_add_css_class(dlg->btn_setup_submit, "suggested-action");
    gtk_widget_set_halign(dlg->btn_setup_submit, GTK_ALIGN_START);
    gtk_widget_set_margin_top(dlg->btn_setup_submit, 8);
    g_signal_connect(dlg->btn_setup_submit, "clicked", G_CALLBACK(on_setup_submit_clicked), dlg);
    gtk_box_append(GTK_BOX(box), dlg->btn_setup_submit);

    GtkWidget *fields[] = {dlg->target_entry, dlg->secret_entry, dlg->pw_entry,
                           dlg->pw_confirm_entry};
    for (size_t i = 0; i < G_N_ELEMENTS(fields); i++)
        g_signal_connect(fields[i], "activate", G_CALLBACK(on_setup_field_activated), dlg);
    return box;
}

static GtkWidget *build_dashboard_page(SyncDialog *dlg) {
    GtkWidget *box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 8);

    dlg->last_sync_label = gtk_label_new("");
    gtk_label_set_xalign(GTK_LABEL(dlg->last_sync_label), 0.0f);
    gtk_box_append(GTK_BOX(box), dlg->last_sync_label);

    GtkWidget *actions = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 8);
    dlg->btn_sync_now = gtk_button_new_with_label("立即同步");
    gtk_widget_add_css_class(dlg->btn_sync_now, "suggested-action");
    g_signal_connect(dlg->btn_sync_now, "clicked", G_CALLBACK(on_sync_now_clicked), dlg);
    dlg->btn_refresh = gtk_button_new_with_label("重新整理");
    g_signal_connect(dlg->btn_refresh, "clicked", G_CALLBACK(on_refresh_clicked), dlg);
    dlg->btn_forget = gtk_button_new_with_label("停止同步…");
    gtk_widget_add_css_class(dlg->btn_forget, "destructive-action");
    g_signal_connect(dlg->btn_forget, "clicked", G_CALLBACK(on_forget_clicked), dlg);
    gtk_box_append(GTK_BOX(actions), dlg->btn_sync_now);
    gtk_box_append(GTK_BOX(actions), dlg->btn_refresh);
    gtk_box_append(GTK_BOX(actions), dlg->btn_forget);
    gtk_box_append(GTK_BOX(box), actions);

    gtk_box_append(GTK_BOX(box), heading_label("同步內容"));
    GtkWidget *contents = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 16);
    dlg->chk_settings = gtk_check_button_new_with_label("設定");
    dlg->chk_keymaps = gtk_check_button_new_with_label("自訂鍵位");
    dlg->chk_custom_words = gtk_check_button_new_with_label("自訂詞");
    dlg->chk_learned = gtk_check_button_new_with_label("記住的詞");
    gtk_box_append(GTK_BOX(contents), dlg->chk_settings);
    gtk_box_append(GTK_BOX(contents), dlg->chk_keymaps);
    gtk_box_append(GTK_BOX(contents), dlg->chk_custom_words);
    gtk_box_append(GTK_BOX(contents), dlg->chk_learned);
    gtk_box_append(GTK_BOX(box), contents);

    gtk_box_append(GTK_BOX(box), heading_label("不同步"));
    GtkWidget *locals = gtk_grid_new();
    gtk_grid_set_column_spacing(GTK_GRID(locals), 16);
    gtk_grid_set_row_spacing(GTK_GRID(locals), 4);
    for (size_t i = 0; i < TE_SYNC_QUICK_LOCAL_COUNT; i++) {
        dlg->chk_local[i] = gtk_check_button_new_with_label(te_sync_quick_local_labels[i]);
        gtk_grid_attach(GTK_GRID(locals), dlg->chk_local[i], (int)(i % 3), (int)(i / 3), 1, 1);
    }
    gtk_box_append(GTK_BOX(box), locals);
    GtkWidget *local_row = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 8);
    GtkWidget *local_lbl = gtk_label_new("其他");
    dlg->local_extra_entry = gtk_entry_new();
    gtk_widget_set_hexpand(dlg->local_extra_entry, TRUE);
    dlg->btn_apply_config = gtk_button_new_with_label("套用");
    g_signal_connect(dlg->btn_apply_config, "clicked", G_CALLBACK(on_apply_config_clicked), dlg);
    g_signal_connect(dlg->local_extra_entry, "activate", G_CALLBACK(on_extra_activated), dlg);
    gtk_box_append(GTK_BOX(local_row), local_lbl);
    gtk_box_append(GTK_BOX(local_row), dlg->local_extra_entry);
    gtk_box_append(GTK_BOX(local_row), dlg->btn_apply_config);
    gtk_box_append(GTK_BOX(box), local_row);

    gtk_box_append(GTK_BOX(box), heading_label("自動同步"));
    GtkWidget *auto_row = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 8);
    GtkWidget *auto_lbl = gtk_label_new("啟用");
    dlg->switch_autostart = gtk_switch_new();
    gtk_widget_set_valign(dlg->switch_autostart, GTK_ALIGN_CENTER);
    const char *interval_strs[TE_SYNC_INTERVAL_COUNT + 1];
    for (size_t i = 0; i < TE_SYNC_INTERVAL_COUNT; i++)
        interval_strs[i] = te_sync_interval_labels[i];
    interval_strs[TE_SYNC_INTERVAL_COUNT] = NULL;
    dlg->drop_interval = gtk_drop_down_new_from_strings(interval_strs);
    gtk_widget_set_hexpand(dlg->drop_interval, TRUE);
    dlg->btn_apply_autostart = gtk_button_new_with_label("套用");
    g_signal_connect(dlg->btn_apply_autostart, "clicked", G_CALLBACK(on_apply_autostart_clicked),
                     dlg);
    gtk_box_append(GTK_BOX(auto_row), dlg->switch_autostart);
    gtk_box_append(GTK_BOX(auto_row), auto_lbl);
    gtk_box_append(GTK_BOX(auto_row), dlg->drop_interval);
    gtk_box_append(GTK_BOX(auto_row), dlg->btn_apply_autostart);
    gtk_box_append(GTK_BOX(box), auto_row);
    return box;
}

void te_sync_dialog_show(GtkWindow *parent, const char *program_path, const char *ime_dir,
                         void (*on_closed)(GtkWindow *parent)) {
    SyncDialog *dlg = g_new0(SyncDialog, 1);
    dlg->refcount = 1;
    dlg->parent = parent;
    dlg->on_closed = on_closed;
    if (parent != NULL)
        g_object_add_weak_pointer(G_OBJECT(parent), (gpointer *)&dlg->parent);
    dlg->program_path = g_strdup(program_path);
    dlg->ime_dir = g_strdup(ime_dir);
    dlg->cancellable = g_cancellable_new();

    GtkWidget *win = gtk_window_new();
    dlg->window = GTK_WINDOW(win);
    gtk_window_set_title(dlg->window, "跨裝置同步");
    if (parent != NULL)
        gtk_window_set_transient_for(dlg->window, parent);
    gtk_window_set_modal(dlg->window, TRUE);
    gtk_window_set_destroy_with_parent(dlg->window, TRUE);
    gtk_window_set_default_size(dlg->window, 560, 620);

    GtkWidget *outer = gtk_box_new(GTK_ORIENTATION_VERTICAL, 8);
    gtk_widget_set_margin_start(outer, 16);
    gtk_widget_set_margin_end(outer, 16);
    gtk_widget_set_margin_top(outer, 16);
    gtk_widget_set_margin_bottom(outer, 16);

    dlg->banner_label = gtk_label_new("讀取中…");
    gtk_label_set_xalign(GTK_LABEL(dlg->banner_label), 0.0f);
    gtk_label_set_wrap(GTK_LABEL(dlg->banner_label), TRUE);
    gtk_widget_add_css_class(dlg->banner_label, "heading");
    gtk_box_append(GTK_BOX(outer), dlg->banner_label);

    GtkWidget *scrolled = gtk_scrolled_window_new();
    gtk_widget_set_vexpand(scrolled, TRUE);
    gtk_scrolled_window_set_policy(GTK_SCROLLED_WINDOW(scrolled), GTK_POLICY_NEVER,
                                   GTK_POLICY_AUTOMATIC);

    dlg->stack = gtk_stack_new();
    gtk_scrolled_window_set_child(GTK_SCROLLED_WINDOW(scrolled), dlg->stack);
    gtk_box_append(GTK_BOX(outer), scrolled);

    /* Loading view: the status line says it all. */
    gtk_stack_add_named(GTK_STACK(dlg->stack), gtk_box_new(GTK_ORIENTATION_VERTICAL, 0), "loading");

    /* The status could not be read */
    GtkWidget *failed_box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 0);
    dlg->btn_failed_reload = gtk_button_new_with_label("重新整理");
    gtk_widget_set_halign(dlg->btn_failed_reload, GTK_ALIGN_START);
    g_signal_connect(dlg->btn_failed_reload, "clicked", G_CALLBACK(on_refresh_clicked), dlg);
    gtk_box_append(GTK_BOX(failed_box), dlg->btn_failed_reload);
    gtk_stack_add_named(GTK_STACK(dlg->stack), failed_box, "failed");

    /* Disabled view */
    GtkWidget *disabled_box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 10);
    gtk_box_append(GTK_BOX(disabled_box), dim_wrap_label("請先在「外掛」啟用"));
    dlg->btn_disabled_reload = gtk_button_new_with_label("重新整理");
    gtk_widget_set_halign(dlg->btn_disabled_reload, GTK_ALIGN_START);
    g_signal_connect(dlg->btn_disabled_reload, "clicked", G_CALLBACK(on_refresh_clicked), dlg);
    gtk_box_append(GTK_BOX(disabled_box), dlg->btn_disabled_reload);
    gtk_stack_add_named(GTK_STACK(dlg->stack), disabled_box, "disabled");

    /* Setup & Dashboard views */
    gtk_stack_add_named(GTK_STACK(dlg->stack), build_setup_page(dlg), "setup");
    gtk_stack_add_named(GTK_STACK(dlg->stack), build_dashboard_page(dlg), "dashboard");

    dlg->feedback_label = dim_wrap_label("");
    gtk_box_append(GTK_BOX(outer), dlg->feedback_label);

    GtkWidget *footer = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 8);
    gtk_widget_set_halign(footer, GTK_ALIGN_END);
    dlg->btn_close = gtk_button_new_with_label("關閉");
    g_signal_connect(dlg->btn_close, "clicked", G_CALLBACK(on_close_clicked), dlg);
    gtk_box_append(GTK_BOX(footer), dlg->btn_close);
    gtk_box_append(GTK_BOX(outer), footer);

    g_signal_connect(win, "destroy", G_CALLBACK(on_window_destroy), dlg);

    gtk_window_set_child(dlg->window, outer);
    apply_status_to_ui(dlg);
    gtk_window_present(dlg->window);
    load_status(dlg);
}
