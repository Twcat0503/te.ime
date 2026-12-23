//! Modal Win32 dialog for configuring and running `te-sync` from the Windows settings window.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::HFONT;
use windows::Win32::System::SystemServices::{SS_LEFTNOWORDWRAP, SS_NOPREFIX, SS_PATHELLIPSIS};
use windows::Win32::UI::WindowsAndMessaging::{
    BS_AUTOCHECKBOX, BS_AUTORADIOBUTTON, BS_DEFPUSHBUTTON, BS_PUSHBUTTON, CB_ADDSTRING,
    CB_GETCURSEL, CB_SETCURSEL, CBS_DROPDOWNLIST, DefWindowProcW, ES_AUTOHSCROLL, ES_PASSWORD,
    GetDlgCtrlID, IDCANCEL, IDOK, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONWARNING, PostMessageW,
    WM_APP, WM_CLOSE, WM_COMMAND, WM_CTLCOLORSTATIC, WS_BORDER, WS_GROUP, WS_TABSTOP,
};
use windows::core::{HSTRING, PCWSTR, w};

use crate::controls::{checked, enable, send, set_check, set_text, show as show_control, text};
use crate::modal::{
    self, BUTTON_HEIGHT, BUTTON_WIDTH, FIELD_DROP, FIELD_HEIGHT, GAP, MARGIN, Modal,
};
use crate::sync_client::{self, INTERVAL_CHOICES, QUICK_LOCAL_KEYS, SyncOptions, SyncStatus};
use crate::{dialogs, focus};

const CLASS: PCWSTR = w!("te.ime.settings.sync");
const TITLE: &str = "跨裝置同步";
/// How to run a hub, in the repository: te-settings only hands the address to the browser.
const HUB_GUIDE_URL: &str = "https://github.com/Twcat0503/te.ime/blob/main/docs/sync-hub.md";
const HUB_GUIDE_NAME: &str = "hub 架設說明";
const STILL_BUSY: &str = "處理中，請稍候…";
const WM_SYNC_RESULT: u32 = WM_APP + 1;

/// The access keys of [`QUICK_LOCAL_KEYS`].
const LOCAL_ACCESS_KEYS: [char; 6] = ['F', 'Y', 'P', 'C', 'M', 'D'];

const ID_RADIO_FOLDER: i32 = 200;
const ID_RADIO_HUB: i32 = 201;
const ID_BROWSE_FOLDER: i32 = 202;
const ID_SETUP_SUBMIT: i32 = 203;
const ID_DISABLED_RELOAD: i32 = 204;
const ID_SECRET_EDIT: i32 = 205;
const ID_FAILED_RELOAD: i32 = 206;
const ID_HUB_GUIDE: i32 = 207;

const ID_SYNC_NOW: i32 = 210;
const ID_REFRESH: i32 = 211;
const ID_FORGET: i32 = 212;
const ID_APPLY_CONFIG: i32 = 213;
const ID_APPLY_AUTOSTART: i32 = 214;

/// What the setup view collected. The group check hands it back whole, so the setup that
/// follows needs nothing from the controls again.
struct SetupRequest {
    is_hub: bool,
    target: String,
    secret: String,
    passphrase: String,
    confirm_passphrase: String,
}

enum JobKind {
    LoadStatus,
    CheckGroup(SetupRequest),
    Setup(SetupRequest),
    SyncNow,
    SaveConfig {
        settings: bool,
        keymaps: bool,
        custom_words: bool,
        learned: bool,
        local_spec: String,
    },
    ApplyAutostart {
        enable: bool,
        every: u64,
    },
    Forget,
}

enum JobOutput {
    Status(Result<SyncStatus, String>),
    GroupChecked {
        request: SetupRequest,
        exists: Result<bool, String>,
    },
    Setup {
        result: Result<sync_client::SetupResult, String>,
        status: Option<SyncStatus>,
    },
    SyncNow {
        result: Result<sync_client::SyncReport, String>,
        status: Option<SyncStatus>,
    },
    SaveConfig(Result<SyncOptions, String>),
    ApplyAutostart(Result<(String, Option<sync_client::AutostartStatus>), String>),
    Forget {
        result: Result<String, String>,
        status: Option<SyncStatus>,
    },
}

struct Controls {
    status_line: HWND,
    disabled_controls: Vec<HWND>,
    setup_controls: Vec<HWND>,
    hub_only_controls: Vec<HWND>,
    folder_only_controls: Vec<HWND>,
    dash_controls: Vec<HWND>,

    radio_hub: HWND,
    target_label: HWND,
    target_edit: HWND,
    secret_edit: HWND,
    pw_edit: HWND,
    pw_confirm_edit: HWND,
    setup_btn: HWND,
    disabled_reload_btn: HWND,
    failed_reload_btn: HWND,

    last_sync_label: HWND,
    btn_sync_now: HWND,
    btn_refresh: HWND,
    btn_forget: HWND,
    chk_settings: HWND,
    chk_keymaps: HWND,
    chk_custom_words: HWND,
    chk_learned: HWND,
    chk_local: [HWND; 6],
    local_extra_edit: HWND,
    btn_apply_config: HWND,
    chk_autostart: HWND,
    combo_interval: HWND,
    btn_apply_autostart: HWND,
    feedback_label: HWND,
    btn_close: HWND,
}

struct DialogState {
    exe: PathBuf,
    ime_dir: PathBuf,
    controls: Controls,
    status: Option<SyncStatus>,
    busy: bool,
    done: bool,
}

fn ask_forget(dialog: HWND) -> bool {
    modal::ask(
        dialog,
        TITLE,
        "停止同步這台裝置？\n\n已同步的資料與本機的詞都會保留。",
        true,
    )
}

fn open_hub_guide(owner: HWND) {
    if !dialogs::shell_open(owner, HUB_GUIDE_URL, None) {
        modal::tell(
            owner,
            TITLE,
            &format!("無法開啟瀏覽器\n\n{HUB_GUIDE_URL}"),
            MB_ICONWARNING,
        );
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// The way to sync decides what the target field is called and which fields are usable; the
/// fields stay where they are, so the dialog does not jump when the way changes.
fn update_backend_fields(c: &Controls) {
    let is_hub = checked(c.radio_hub);
    set_text(
        c.target_label,
        if is_hub {
            "hub 網址(&T)"
        } else {
            "資料夾(&T)"
        },
    );
    for &ctrl in &c.folder_only_controls {
        enable(ctrl, !is_hub);
    }
    for &ctrl in &c.hub_only_controls {
        enable(ctrl, is_hub);
    }
}

fn apply_view_state(state: &DialogState) {
    let c = &state.controls;
    let busy = state.busy;

    enable(c.disabled_reload_btn, !busy);
    enable(c.setup_btn, !busy);
    enable(c.btn_sync_now, !busy);
    enable(c.btn_refresh, !busy);
    enable(c.btn_forget, !busy);
    enable(c.btn_apply_config, !busy);
    enable(c.btn_apply_autostart, !busy);
    enable(c.btn_close, !busy);
    show_control(c.failed_reload_btn, state.status.is_none() && !busy);

    let Some(status) = &state.status else {
        set_text(
            c.status_line,
            if busy {
                "讀取中…"
            } else {
                "無法讀取同步狀態"
            },
        );
        for &h in &c.disabled_controls {
            show_control(h, false);
        }
        for &h in &c.setup_controls {
            show_control(h, false);
        }
        for &h in &c.dash_controls {
            show_control(h, false);
        }
        update_backend_fields(c);
        return;
    };

    if status.disabled {
        set_text(c.status_line, "已停用");
        for &h in &c.disabled_controls {
            show_control(h, true);
        }
        for &h in &c.setup_controls {
            show_control(h, false);
        }
        for &h in &c.dash_controls {
            show_control(h, false);
        }
        update_backend_fields(c);
        return;
    }

    for &h in &c.disabled_controls {
        show_control(h, false);
    }

    if !status.configured {
        set_text(c.status_line, "尚未設定");
        for &h in &c.setup_controls {
            show_control(h, true);
        }
        for &h in &c.dash_controls {
            show_control(h, false);
        }
        update_backend_fields(c);
        return;
    }

    for &h in &c.setup_controls {
        show_control(h, false);
    }
    for &h in &c.dash_controls {
        show_control(h, true);
    }
    update_backend_fields(c);

    let backend_label = if status.backend == "hub" {
        "自架 hub"
    } else {
        "共用資料夾"
    };
    set_text(
        c.status_line,
        &format!("{backend_label}：{}", status.target),
    );
    set_text(
        c.last_sync_label,
        &format!(
            "上次同步：{}",
            sync_client::last_sync_text(status.last_sync, now_secs())
        ),
    );
}

/// Fills in what the user can change from what te-sync keeps. Only when that was just read or
/// saved: another action must not undo choices that are not applied yet.
fn fill_options(c: &Controls, options: &SyncOptions) {
    set_check(c.chk_settings, options.settings);
    set_check(c.chk_keymaps, options.keymaps);
    set_check(c.chk_custom_words, options.custom_words);
    set_check(c.chk_learned, options.learned);

    let (quick_checks, extra) = sync_client::split_local_settings(&options.local_settings);
    for (i, &checked) in quick_checks.iter().enumerate() {
        set_check(c.chk_local[i], checked);
    }
    set_text(c.local_extra_edit, &extra);
}

fn fill_autostart(c: &Controls, autostart: &sync_client::AutostartStatus) {
    set_check(c.chk_autostart, autostart.enabled);
    let target_every = autostart.every.unwrap_or(300);
    let idx = INTERVAL_CHOICES
        .iter()
        .position(|(secs, _)| *secs == target_every)
        .unwrap_or(1);
    send(c.combo_interval, CB_SETCURSEL, idx, 0);
}

fn load_status(state: &mut DialogState, status: SyncStatus) {
    fill_options(&state.controls, &status.options);
    fill_autostart(&state.controls, &status.autostart);
    state.status = Some(status);
}

fn spawn_job(hwnd: HWND, state: &mut DialogState, kind: JobKind, busy_msg: &str) {
    if state.busy {
        return;
    }
    focus::remember(hwnd);
    state.busy = true;
    // Until a status is loaded the status line says that it is loading.
    set_text(
        state.controls.feedback_label,
        if state.status.is_some() { busy_msg } else { "" },
    );
    apply_view_state(state);
    focus::keep_keys(hwnd);

    let hwnd_raw = hwnd.0 as usize;
    let exe = state.exe.clone();
    let ime_dir = state.ime_dir.clone();

    std::thread::spawn(move || {
        let output = execute_job(&exe, &ime_dir, kind);
        let boxed = Box::into_raw(Box::new(output));
        // SAFETY: `hwnd_raw` is the live modal dialog handle; `dialog_proc` cannot exit
        // while `busy` is true and reclaims `boxed` in `WM_SYNC_RESULT`.
        let posted = unsafe {
            PostMessageW(
                Some(HWND(hwnd_raw as *mut _)),
                WM_SYNC_RESULT,
                WPARAM(0),
                LPARAM(boxed as isize),
            )
        };
        if posted.is_err() {
            // SAFETY: posting failed so no receiver will reclaim `boxed`.
            unsafe {
                drop(Box::from_raw(boxed));
            }
        }
    });
}

fn fetch_status(exe: &Path, ime_dir: &Path) -> Result<SyncStatus, String> {
    let raw = sync_client::run_te_sync(exe, ime_dir, &["status", "--json"], None)?;
    sync_client::parse_status_json(&raw)
}

fn execute_job(exe: &Path, ime_dir: &Path, kind: JobKind) -> JobOutput {
    match kind {
        JobKind::LoadStatus => JobOutput::Status(fetch_status(exe, ime_dir)),
        JobKind::CheckGroup(request) => {
            let exists = if request.is_hub {
                let stdin = format!("{}\n", request.secret);
                sync_client::run_te_sync(
                    exe,
                    ime_dir,
                    &[
                        "group-exists",
                        "hub",
                        &request.target,
                        "--stdin-secrets",
                        "--json",
                    ],
                    Some(&stdin),
                )
            } else {
                sync_client::run_te_sync(
                    exe,
                    ime_dir,
                    &["group-exists", "folder", &request.target, "--json"],
                    None,
                )
            }
            .and_then(|raw| sync_client::parse_group_exists_json(&raw));
            JobOutput::GroupChecked { request, exists }
        }
        JobKind::Setup(request) => {
            let setup_res = if request.is_hub {
                let stdin = format!("{}\n{}\n", request.secret, request.passphrase);
                sync_client::run_te_sync(
                    exe,
                    ime_dir,
                    &["setup", "hub", &request.target, "--stdin-secrets", "--json"],
                    Some(&stdin),
                )
            } else {
                let stdin = format!("{}\n", request.passphrase);
                sync_client::run_te_sync(
                    exe,
                    ime_dir,
                    &[
                        "setup",
                        "folder",
                        &request.target,
                        "--stdin-secrets",
                        "--json",
                    ],
                    Some(&stdin),
                )
            }
            .and_then(|raw| sync_client::parse_setup_json(&raw));

            // Also after a failure: the device has joined when only its first sync failed.
            JobOutput::Setup {
                result: setup_res,
                status: fetch_status(exe, ime_dir).ok(),
            }
        }
        JobKind::SyncNow => {
            let result = sync_client::run_te_sync(exe, ime_dir, &["now", "--json"], None)
                .and_then(|raw| sync_client::parse_report_json(&raw));
            let status = if result.is_ok() {
                fetch_status(exe, ime_dir).ok()
            } else {
                None
            };
            JobOutput::SyncNow { result, status }
        }
        JobKind::SaveConfig {
            settings,
            keymaps,
            custom_words,
            learned,
            local_spec,
        } => {
            let on_off = |b: bool| if b { "on" } else { "off" };
            let args = [
                "config",
                "set",
                "--settings",
                on_off(settings),
                "--keymaps",
                on_off(keymaps),
                "--custom-words",
                on_off(custom_words),
                "--learned",
                on_off(learned),
                "--local-settings",
                &local_spec,
                "--json",
            ];
            let result = sync_client::run_te_sync(exe, ime_dir, &args, None)
                .and_then(|raw| sync_client::parse_options_json(&raw));
            JobOutput::SaveConfig(result)
        }
        JobKind::ApplyAutostart { enable, every } => {
            let every_str = every.to_string();
            let result = if enable {
                sync_client::run_te_sync(
                    exe,
                    ime_dir,
                    &["autostart", "enable", "--every", &every_str, "--json"],
                    None,
                )
            } else {
                sync_client::run_te_sync(exe, ime_dir, &["autostart", "disable", "--json"], None)
            }
            .and_then(|raw| sync_client::parse_message_json(&raw));
            JobOutput::ApplyAutostart(result)
        }
        JobKind::Forget => {
            let result = sync_client::run_te_sync(exe, ime_dir, &["forget", "--json"], None)
                .and_then(|raw| sync_client::parse_message_json(&raw).map(|(m, _)| m));
            let status = if result.is_ok() {
                fetch_status(exe, ime_dir).ok()
            } else {
                None
            };
            JobOutput::Forget { result, status }
        }
    }
}

fn handle_worker_output(hwnd: HWND, state: &mut DialogState, output: JobOutput) {
    show_output(hwnd, state, output);
    if !state.busy {
        focus::restore(hwnd);
    }
}

fn show_output(hwnd: HWND, state: &mut DialogState, output: JobOutput) {
    state.busy = false;
    match output {
        JobOutput::Status(Ok(status)) => {
            load_status(state, status);
            apply_view_state(state);
            set_text(state.controls.feedback_label, "");
        }
        JobOutput::Status(Err(err)) => {
            apply_view_state(state);
            set_text(state.controls.status_line, "無法讀取同步狀態");
            set_text(state.controls.feedback_label, &err);
            modal::tell(
                hwnd,
                TITLE,
                &format!("無法讀取同步狀態：\n\n{err}"),
                MB_ICONERROR,
            );
        }
        JobOutput::GroupChecked {
            exists: Err(err), ..
        } => {
            apply_view_state(state);
            set_text(state.controls.feedback_label, &err);
            modal::tell(
                hwnd,
                TITLE,
                &format!("無法檢查同步群組：\n\n{err}"),
                MB_ICONERROR,
            );
        }
        JobOutput::GroupChecked {
            request,
            exists: Ok(exists),
        } => {
            if let Some(problem) = sync_client::confirm_problem(
                &request.passphrase,
                &request.confirm_passphrase,
                exists,
            ) {
                apply_view_state(state);
                set_text(state.controls.feedback_label, problem);
                modal::tell(hwnd, TITLE, problem, MB_ICONWARNING);
                focus::set(state.controls.pw_confirm_edit);
            } else {
                spawn_job(hwnd, state, JobKind::Setup(request), "設定中…");
            }
        }
        JobOutput::Setup {
            result: Ok(res),
            status,
        } => {
            set_text(state.controls.secret_edit, "");
            set_text(state.controls.pw_edit, "");
            set_text(state.controls.pw_confirm_edit, "");
            if let Some(status) = status {
                load_status(state, status);
            }
            apply_view_state(state);
            let group_msg = if res.made {
                "已建立同步群組"
            } else {
                "已加入同步群組"
            };
            let msg = format!("{group_msg}\n{}", sync_client::describe_report(&res.report));
            set_text(state.controls.feedback_label, &msg);
            modal::tell(hwnd, TITLE, &msg, MB_ICONINFORMATION);
        }
        JobOutput::Setup {
            result: Err(err),
            status,
        } => {
            if let Some(status) = status.filter(|status| status.configured) {
                load_status(state, status);
            }
            apply_view_state(state);
            set_text(state.controls.feedback_label, &err);
            modal::tell(
                hwnd,
                TITLE,
                &format!("無法設定同步：\n\n{err}"),
                MB_ICONERROR,
            );
        }
        JobOutput::SyncNow {
            result: Ok(report),
            status,
        } => {
            if let Some(st) = status {
                state.status = Some(st);
            }
            apply_view_state(state);
            let msg = sync_client::describe_report(&report);
            set_text(state.controls.feedback_label, &msg);
        }
        JobOutput::SyncNow {
            result: Err(err),
            status: _,
        } => {
            apply_view_state(state);
            set_text(state.controls.feedback_label, &err);
            modal::tell(hwnd, TITLE, &format!("無法同步：\n\n{err}"), MB_ICONERROR);
        }
        JobOutput::SaveConfig(Ok(options)) => {
            fill_options(&state.controls, &options);
            if let Some(st) = &mut state.status {
                st.options = options;
            }
            apply_view_state(state);
            set_text(state.controls.feedback_label, "已儲存");
        }
        JobOutput::SaveConfig(Err(err)) => {
            apply_view_state(state);
            set_text(state.controls.feedback_label, &err);
            modal::tell(hwnd, TITLE, &format!("無法儲存：\n\n{err}"), MB_ICONERROR);
        }
        JobOutput::ApplyAutostart(Ok((message, autostart))) => {
            if let Some(auto) = autostart {
                fill_autostart(&state.controls, &auto);
                if let Some(st) = &mut state.status {
                    st.autostart = auto;
                }
            }
            apply_view_state(state);
            set_text(state.controls.feedback_label, &message);
        }
        JobOutput::ApplyAutostart(Err(err)) => {
            apply_view_state(state);
            set_text(state.controls.feedback_label, &err);
            modal::tell(
                hwnd,
                TITLE,
                &format!("無法設定自動同步：\n\n{err}"),
                MB_ICONERROR,
            );
        }
        JobOutput::Forget {
            result: Ok(message),
            status,
        } => {
            state.status = status;
            set_text(state.controls.target_edit, "");
            set_text(state.controls.secret_edit, "");
            set_text(state.controls.pw_edit, "");
            set_text(state.controls.pw_confirm_edit, "");
            apply_view_state(state);
            set_text(state.controls.feedback_label, &message);
            modal::tell(hwnd, TITLE, &message, MB_ICONINFORMATION);
        }
        JobOutput::Forget {
            result: Err(err),
            status: _,
        } => {
            apply_view_state(state);
            set_text(state.controls.feedback_label, &err);
            modal::tell(
                hwnd,
                TITLE,
                &format!("無法停止同步：\n\n{err}"),
                MB_ICONERROR,
            );
        }
    }
}

/// What Enter does where the keyboard is, when that is not a button.
fn enter_command(hwnd: HWND, state: &DialogState) -> Option<i32> {
    let c = &state.controls;
    let status = state.status.as_ref()?;
    if status.disabled {
        return None;
    }
    if !status.configured {
        return Some(ID_SETUP_SUBMIT);
    }
    let control = focus::current(hwnd)?;
    if control == c.chk_autostart || control == c.combo_interval {
        Some(ID_APPLY_AUTOSTART)
    } else if control == c.local_extra_edit
        || c.chk_local.contains(&control)
        || [
            c.chk_settings,
            c.chk_keymaps,
            c.chk_custom_words,
            c.chk_learned,
        ]
        .contains(&control)
    {
        Some(ID_APPLY_CONFIG)
    } else {
        None
    }
}

fn handle_command(hwnd: HWND, id: i32, cell: &RefCell<DialogState>) {
    if id == IDOK.0 {
        let command = cell.try_borrow().ok().and_then(|s| enter_command(hwnd, &s));
        if let Some(id) = command {
            handle_command(hwnd, id, cell);
        }
        return;
    }

    if id == ID_HUB_GUIDE {
        open_hub_guide(hwnd);
        return;
    }

    if id == IDCANCEL.0 {
        if let Ok(mut state) = cell.try_borrow_mut() {
            if !state.busy {
                state.done = true;
            } else {
                set_text(state.controls.feedback_label, STILL_BUSY);
            }
        }
        return;
    }

    if id == ID_BROWSE_FOLDER {
        if let Ok(state) = cell.try_borrow()
            && state.busy
        {
            return;
        }
        if let Some(folder) = dialogs::open_folder(hwnd, "選擇資料夾")
            && let Ok(state) = cell.try_borrow()
        {
            set_text(state.controls.target_edit, &folder.to_string_lossy());
        }
        return;
    }

    if id == ID_RADIO_FOLDER || id == ID_RADIO_HUB {
        if let Ok(state) = cell.try_borrow() {
            update_backend_fields(&state.controls);
        }
        return;
    }

    if id == ID_FORGET {
        if let Ok(state) = cell.try_borrow()
            && state.busy
        {
            return;
        }
        if !ask_forget(hwnd) {
            return;
        }
        if let Ok(mut state) = cell.try_borrow_mut() {
            spawn_job(hwnd, &mut state, JobKind::Forget, "停止中…");
        }
        return;
    }

    let Ok(mut state) = cell.try_borrow_mut() else {
        return;
    };
    if state.busy {
        return;
    }

    match id {
        ID_DISABLED_RELOAD | ID_FAILED_RELOAD | ID_REFRESH => {
            spawn_job(hwnd, &mut state, JobKind::LoadStatus, "讀取中…");
        }
        ID_SETUP_SUBMIT => {
            let is_hub = checked(state.controls.radio_hub);
            let target = text(state.controls.target_edit).trim().to_owned();
            let secret = text(state.controls.secret_edit);
            let passphrase = text(state.controls.pw_edit);
            let confirm_passphrase = text(state.controls.pw_confirm_edit);

            let c = &state.controls;
            let missing = if target.is_empty() {
                Some(if is_hub {
                    ("請輸入 hub 網址", c.target_edit)
                } else {
                    ("請選擇資料夾", c.target_edit)
                })
            } else if is_hub && secret.trim().is_empty() {
                Some(("請輸入 hub 密鑰", c.secret_edit))
            } else if passphrase.is_empty() {
                Some(("請輸入同步密碼", c.pw_edit))
            } else {
                None
            };
            if let Some((text, field)) = missing {
                drop(state);
                modal::tell(hwnd, TITLE, text, MB_ICONWARNING);
                focus::set(field);
                return;
            }
            spawn_job(
                hwnd,
                &mut state,
                JobKind::CheckGroup(SetupRequest {
                    is_hub,
                    target,
                    secret,
                    passphrase,
                    confirm_passphrase,
                }),
                "檢查中…",
            );
        }
        ID_SYNC_NOW => {
            spawn_job(hwnd, &mut state, JobKind::SyncNow, "同步中…");
        }
        ID_APPLY_CONFIG => {
            let c = &state.controls;
            let settings = checked(c.chk_settings);
            let keymaps = checked(c.chk_keymaps);
            let custom_words = checked(c.chk_custom_words);
            let learned = checked(c.chk_learned);
            let mut quick = [false; 6];
            for (i, slot) in quick.iter_mut().enumerate() {
                *slot = checked(c.chk_local[i]);
            }
            let extra_edit = c.local_extra_edit;
            let extra = text(extra_edit);
            let local_spec = match sync_client::merge_local_settings(quick, &extra) {
                Ok(spec) => spec,
                Err(err) => {
                    drop(state);
                    modal::tell(hwnd, TITLE, &err, MB_ICONWARNING);
                    focus::set(extra_edit);
                    return;
                }
            };
            spawn_job(
                hwnd,
                &mut state,
                JobKind::SaveConfig {
                    settings,
                    keymaps,
                    custom_words,
                    learned,
                    local_spec,
                },
                "儲存中…",
            );
        }
        ID_APPLY_AUTOSTART => {
            let enable = checked(state.controls.chk_autostart);
            let sel = send(state.controls.combo_interval, CB_GETCURSEL, 0, 0);
            let every = usize::try_from(sel)
                .ok()
                .and_then(|i| INTERVAL_CHOICES.get(i))
                .map_or(300, |(secs, _)| *secs);
            spawn_job(
                hwnd,
                &mut state,
                JobKind::ApplyAutostart { enable, every },
                "套用中…",
            );
        }
        _ => {}
    }
}

unsafe extern "system" fn dialog_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_CTLCOLORSTATIC {
        // SAFETY: the child control that sent the message; its ID is only read.
        let id = unsafe { GetDlgCtrlID(HWND(lparam.0 as *mut _)) };
        // A disabled edit box asks for its colors with this message too, and keeps the gray ones.
        if id == ID_SECRET_EDIT {
            // SAFETY: standard handling of a message this procedure was given.
            return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
        }
    }
    if msg == WM_SYNC_RESULT {
        // SAFETY: `lparam` was created via `Box::into_raw` in `spawn_job`.
        let output = unsafe { Box::from_raw(lparam.0 as *mut JobOutput) };
        // SAFETY: `show` runs this dialog with a `RefCell<DialogState>`.
        if let Some(cell) = unsafe { modal::state::<DialogState>(hwnd) }
            && let Ok(mut state) = cell.try_borrow_mut()
        {
            handle_worker_output(hwnd, &mut state, *output);
        }
        return LRESULT(0);
    }
    if msg == WM_CLOSE || msg == WM_COMMAND {
        let id = if msg == WM_CLOSE {
            IDCANCEL.0
        } else {
            (wparam.0 & 0xffff) as u16 as i32
        };
        // SAFETY: as above.
        if let Some(cell) = unsafe { modal::state(hwnd) } {
            handle_command(hwnd, id, cell);
            return LRESULT(0);
        }
    }
    modal::default_proc(hwnd, msg, wparam, lparam)
}

/// Shows the modal sync settings dialog (`te-sync`).
pub fn show(owner: HWND, font: Option<HFONT>, exe: &Path, ime_dir: &Path) {
    const WIDTH: i32 = 548;
    const RIGHT: i32 = MARGIN + WIDTH;
    /// A field with a button at the end of its row.
    const FIELD_WIDTH: i32 = WIDTH - 92 - GAP;
    const EDIT: u32 = WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32;
    const PASSWORD: u32 = EDIT | ES_PASSWORD as u32;

    let Some(mut ui) = Modal::new(
        owner,
        font,
        CLASS,
        Some(dialog_proc),
        TITLE,
        [WIDTH + 2 * MARGIN, 408],
    ) else {
        return;
    };
    let label = |ui: &Modal, text: &str, id: i32, top: i32| {
        ui.add(w!("STATIC"), text, 0, id, [MARGIN, top, WIDTH, 18])
    };
    let button = |ui: &Modal, text: &str, id: i32, [left, top, width]: [i32; 3]| {
        let style = if id == ID_SETUP_SUBMIT || id == ID_SYNC_NOW {
            BS_DEFPUSHBUTTON
        } else {
            BS_PUSHBUTTON
        };
        ui.add(
            w!("BUTTON"),
            text,
            WS_TABSTOP.0 | style as u32,
            id,
            [left, top, width, BUTTON_HEIGHT],
        )
    };
    let check = |ui: &Modal, text: &str, id: i32, [left, top, width]: [i32; 3]| {
        ui.add(
            w!("BUTTON"),
            text,
            WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32,
            id,
            [left, top, width, 22],
        )
    };

    let status_line = ui.add(
        w!("STATIC"),
        "讀取中…",
        SS_NOPREFIX.0 | SS_LEFTNOWORDWRAP.0 | SS_PATHELLIPSIS.0,
        1000,
        [MARGIN, 16, WIDTH, 18],
    );

    // --- The status could not be read ---
    let failed_reload_btn = button(&ui, "重新整理(&R)", ID_FAILED_RELOAD, [MARGIN, 44, 104]);

    // --- View 1: the plugin is off ---
    let disabled_note = label(&ui, "請先在「外掛」啟用", 1001, 40);
    let disabled_reload_btn = button(&ui, "重新整理(&R)", ID_DISABLED_RELOAD, [MARGIN, 68, 104]);

    // --- View 2: not set up yet ---
    let setup_mode_lbl = label(&ui, "同步方式", 1010, 46);
    let radio_folder = ui.add(
        w!("BUTTON"),
        "共用資料夾(&F)",
        WS_TABSTOP.0 | WS_GROUP.0 | BS_AUTORADIOBUTTON as u32,
        ID_RADIO_FOLDER,
        [MARGIN, 66, 130, 22],
    );
    set_check(radio_folder, true);
    let radio_hub = ui.add(
        w!("BUTTON"),
        "自架 hub(&H)",
        WS_TABSTOP.0 | BS_AUTORADIOBUTTON as u32,
        ID_RADIO_HUB,
        [MARGIN + 142, 66, 108, 22],
    );
    let hub_guide_btn = ui.add(
        w!("BUTTON"),
        "?",
        WS_TABSTOP.0 | WS_GROUP.0 | BS_PUSHBUTTON as u32,
        ID_HUB_GUIDE,
        [MARGIN + 254, 65, 26, 24],
    );
    // Screen readers would read the button as a question mark.
    ui.name(hub_guide_btn, HUB_GUIDE_NAME);
    let target_lbl = label(&ui, "資料夾(&T)", 1011, 100);
    let target_edit = ui.add(
        w!("EDIT"),
        "",
        EDIT,
        1012,
        [MARGIN, 120, FIELD_WIDTH, FIELD_HEIGHT],
    );
    let browse_btn = button(
        &ui,
        "瀏覽(&B)…",
        ID_BROWSE_FOLDER,
        [RIGHT - 92, 120 - FIELD_DROP, 92],
    );
    let secret_lbl = label(&ui, "hub 密鑰(&K)", 1013, 150);
    let secret_edit = ui.add(
        w!("EDIT"),
        "",
        PASSWORD,
        ID_SECRET_EDIT,
        [MARGIN, 170, FIELD_WIDTH, FIELD_HEIGHT],
    );
    let pw_lbl = label(&ui, "同步密碼(&P)", 1015, 200);
    let pw_edit = ui.add(
        w!("EDIT"),
        "",
        PASSWORD,
        1016,
        [MARGIN, 220, FIELD_WIDTH, FIELD_HEIGHT],
    );
    let pw_confirm_lbl = label(&ui, "確認密碼（第一台裝置才要填）(&C)", 1017, 250);
    let pw_confirm_edit = ui.add(
        w!("EDIT"),
        "",
        PASSWORD,
        1018,
        [MARGIN, 270, FIELD_WIDTH, FIELD_HEIGHT],
    );
    let setup_btn = button(&ui, "開始同步(&S)", ID_SETUP_SUBMIT, [MARGIN, 306, 110]);

    // --- View 3: set up ---
    let last_sync_label = label(&ui, "", 1020, 38);
    let btn_sync_now = button(&ui, "立即同步(&N)", ID_SYNC_NOW, [MARGIN, 64, 104]);
    let btn_refresh = button(&ui, "重新整理(&R)", ID_REFRESH, [MARGIN + 112, 64, 104]);
    let btn_forget = button(&ui, "停止同步(&X)…", ID_FORGET, [MARGIN + 224, 64, 116]);

    let sync_items_lbl = label(&ui, "同步內容", 1021, 110);
    let [chk_settings, chk_keymaps, chk_custom_words, chk_learned] = [
        ("設定(&S)", 1022),
        ("自訂鍵位(&K)", 1023),
        ("自訂詞(&W)", 1024),
        ("記住的詞(&L)", 1025),
    ]
    .map(|(text, id)| check(&ui, text, id, [MARGIN + (id - 1022) * 137, 130, 132]));

    let local_lbl = label(&ui, "不同步", 1026, 164);
    let chk_local: [HWND; 6] = std::array::from_fn(|i| {
        let (column, row) = ((i % 3) as i32, (i / 3) as i32);
        let text = format!("{}(&{})", QUICK_LOCAL_KEYS[i].1, LOCAL_ACCESS_KEYS[i]);
        check(
            &ui,
            &text,
            1030 + i as i32,
            [MARGIN + column * 183, 184 + row * 24, 178],
        )
    });
    let extra_lbl = ui.add(w!("STATIC"), "其他(&O)", 0, 1040, [MARGIN, 241, 56, 18]);
    let local_extra_edit = ui.add(
        w!("EDIT"),
        "",
        EDIT,
        1041,
        [
            MARGIN + 60,
            236 + FIELD_DROP,
            FIELD_WIDTH - 60,
            FIELD_HEIGHT,
        ],
    );
    let btn_apply_config = button(&ui, "套用(&A)", ID_APPLY_CONFIG, [RIGHT - 92, 236, 92]);

    let autostart_lbl = label(&ui, "自動同步", 1042, 284);
    let chk_autostart = check(&ui, "啟用(&E)", 1043, [MARGIN, 307, 80]);
    let combo_interval = ui.add(
        w!("COMBOBOX"),
        "",
        WS_TABSTOP.0 | CBS_DROPDOWNLIST as u32,
        1044,
        [MARGIN + 88, 308, 150, 140],
    );
    ui.name(combo_interval, "自動同步");
    for (_, label) in INTERVAL_CHOICES {
        let text = HSTRING::from(label);
        send(combo_interval, CB_ADDSTRING, 0, text.as_ptr() as isize);
    }
    send(combo_interval, CB_SETCURSEL, 1, 0);
    let btn_apply_autostart = button(&ui, "套用(&T)", ID_APPLY_AUTOSTART, [MARGIN + 246, 304, 92]);

    let feedback_label = ui.add(
        w!("STATIC"),
        "",
        SS_NOPREFIX.0,
        1046,
        [MARGIN, 358, WIDTH - BUTTON_WIDTH - MARGIN, 34],
    );
    let btn_close = button(
        &ui,
        "關閉",
        IDCANCEL.0,
        [RIGHT - BUTTON_WIDTH, 360, BUTTON_WIDTH],
    );

    let controls = Controls {
        status_line,
        disabled_controls: vec![disabled_note, disabled_reload_btn],
        setup_controls: vec![
            setup_mode_lbl,
            radio_folder,
            radio_hub,
            hub_guide_btn,
            target_lbl,
            target_edit,
            browse_btn,
            secret_lbl,
            secret_edit,
            pw_lbl,
            pw_edit,
            pw_confirm_lbl,
            pw_confirm_edit,
            setup_btn,
        ],
        hub_only_controls: vec![secret_lbl, secret_edit],
        folder_only_controls: vec![browse_btn],
        dash_controls: vec![
            last_sync_label,
            btn_sync_now,
            btn_refresh,
            btn_forget,
            sync_items_lbl,
            chk_settings,
            chk_keymaps,
            chk_custom_words,
            chk_learned,
            local_lbl,
            chk_local[0],
            chk_local[1],
            chk_local[2],
            chk_local[3],
            chk_local[4],
            chk_local[5],
            extra_lbl,
            local_extra_edit,
            btn_apply_config,
            autostart_lbl,
            chk_autostart,
            combo_interval,
            btn_apply_autostart,
        ],
        radio_hub,
        target_label: target_lbl,
        target_edit,
        secret_edit,
        pw_edit,
        pw_confirm_edit,
        setup_btn,
        disabled_reload_btn,
        failed_reload_btn,
        last_sync_label,
        btn_sync_now,
        btn_refresh,
        btn_forget,
        chk_settings,
        chk_keymaps,
        chk_custom_words,
        chk_learned,
        chk_local,
        local_extra_edit,
        btn_apply_config,
        chk_autostart,
        combo_interval,
        btn_apply_autostart,
        feedback_label,
        btn_close,
    };

    let state = RefCell::new(DialogState {
        exe: exe.to_path_buf(),
        ime_dir: ime_dir.to_path_buf(),
        controls,
        status: None,
        busy: false,
        done: false,
    });
    apply_view_state(&state.borrow());

    let dialog = ui.window;
    ui.run(
        &state,
        None,
        || {
            spawn_job(
                dialog,
                &mut state.borrow_mut(),
                JobKind::LoadStatus,
                "讀取中…",
            );
        },
        |state| state.done,
    );
}
