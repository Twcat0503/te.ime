//! Modal Win32 dialog for configuring and running `te-sync` from the Windows settings window.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::sync::Once;
use std::time::{SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{COLOR_WINDOW, GetSysColorBrush, HBRUSH, HFONT};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemServices::{SS_LEFTNOWORDWRAP, SS_NOPREFIX, SS_PATHELLIPSIS};
use windows::Win32::UI::Accessibility::{CAccPropServices, IAccPropServices, Name_Property_GUID};
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetFocus, IsWindowEnabled, SetActiveWindow, SetFocus,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_AUTORADIOBUTTON, BS_DEFPUSHBUTTON, BS_PUSHBUTTON,
    CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL, CBS_DROPDOWNLIST, CHILDID_SELF, CreateWindowExW,
    DefWindowProcW, DestroyWindow, DispatchMessageW, ES_AUTOHSCROLL, ES_PASSWORD, GWLP_USERDATA,
    GetDlgCtrlID, GetMessageW, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, HMENU,
    IDC_ARROW, IDCANCEL, IDOK, IDYES, IsChild, IsDialogMessageW, IsWindowVisible, LoadCursorW,
    MB_DEFBUTTON2, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MB_YESNO, MSG,
    MessageBoxW, OBJID_CLIENT, PostMessageW, RegisterClassExW, SW_HIDE, SW_SHOW, SW_SHOWNORMAL,
    SendMessageW, SetWindowLongPtrW, SetWindowTextW, ShowWindow, TranslateMessage, WM_ACTIVATE,
    WM_APP, WM_CLOSE, WM_COMMAND, WM_CTLCOLORSTATIC, WM_SETFOCUS, WM_SETFONT, WNDCLASSEXW,
    WS_BORDER, WS_CAPTION, WS_CHILD, WS_EX_DLGMODALFRAME, WS_GROUP, WS_POPUP, WS_SYSMENU,
    WS_TABSTOP, WS_VISIBLE,
};
use windows::core::{HSTRING, PCWSTR, w};

use crate::dialogs;
use crate::sync_client::{self, INTERVAL_CHOICES, QUICK_LOCAL_KEYS, SyncOptions, SyncStatus};

const CLASS: PCWSTR = w!("te.ime.settings.sync");
const TITLE: &str = "跨裝置同步";
/// How to run a hub, in the repository: te-settings only hands the address to the browser.
const HUB_GUIDE_URL: &str = "https://github.com/Twcat0503/te.ime/blob/main/docs/sync-hub.md";
const HUB_GUIDE_NAME: &str = "hub 架設說明";
const STILL_BUSY: &str = "處理中，請稍候…";
const WM_SYNC_RESULT: u32 = WM_APP + 1;

static REGISTER: Once = Once::new();

thread_local! {
    /// The control the keyboard was on. Windows forgets it when a job disables that control or
    /// a message box takes the focus, and the keyboard would do nothing from then on. Kept
    /// outside `DialogState`, which is borrowed while a message box is up.
    static LAST_FOCUS: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
}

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

    radio_folder: HWND,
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

fn scale(px: i32, dpi: u32) -> i32 {
    (px * dpi as i32 + 48) / 96
}

fn send(window: HWND, msg: u32, wparam: usize, lparam: isize) -> isize {
    // SAFETY: `window` is a live child control owned by this modal dialog.
    unsafe { SendMessageW(window, msg, Some(WPARAM(wparam)), Some(LPARAM(lparam))) }.0
}

fn set_text(hwnd: HWND, text: &str) {
    let text = HSTRING::from(text);
    // SAFETY: `hwnd` is a live window control and `text` lives for the call.
    let _ = unsafe { SetWindowTextW(hwnd, &text) };
}

fn get_text(hwnd: HWND) -> String {
    // SAFETY: `hwnd` is a live EDIT control owned by this thread.
    let len = unsafe { GetWindowTextLengthW(hwnd) };
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; len as usize + 1];
    // SAFETY: `buf` is writable for `buf.len()` UTF-16 code units.
    let read = unsafe { GetWindowTextW(hwnd, &mut buf) };
    if read <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..read as usize])
}

fn get_check(hwnd: HWND) -> bool {
    send(hwnd, BM_GETCHECK, 0, 0) as u32 == BST_CHECKED.0
}

fn set_check(hwnd: HWND, checked: bool) {
    let state = if checked {
        BST_CHECKED.0
    } else {
        BST_UNCHECKED.0
    };
    send(hwnd, BM_SETCHECK, state as usize, 0);
}

fn show_ctrl(hwnd: HWND, visible: bool) {
    // SAFETY: `hwnd` is a live child control owned by this modal dialog.
    let _ = unsafe { ShowWindow(hwnd, if visible { SW_SHOW } else { SW_HIDE }) };
}

fn enable_ctrl(hwnd: HWND, enabled: bool) {
    // SAFETY: `hwnd` is a live child control owned by this modal dialog.
    let _ = unsafe { EnableWindow(hwnd, enabled) };
}

fn show_box(owner: HWND, text: &str, icon: u32) {
    let text = HSTRING::from(text);
    let title = HSTRING::from(TITLE);
    // SAFETY: `owner` is a live modal window and both strings outlive the call.
    unsafe {
        MessageBoxW(
            Some(owner),
            &text,
            &title,
            windows::Win32::UI::WindowsAndMessaging::MESSAGEBOX_STYLE(MB_OK.0 | icon),
        );
    }
}

fn ask_forget(owner: HWND) -> bool {
    let text = HSTRING::from("停止同步這台裝置？\n\n已同步的資料與本機的詞都會保留。");
    let title = HSTRING::from(TITLE);
    // SAFETY: `owner` is a live modal window and both strings outlive the call.
    let answer = unsafe {
        MessageBoxW(
            Some(owner),
            &text,
            &title,
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
        )
    };
    answer == IDYES
}

fn remember_focus(dialog: HWND) {
    // SAFETY: reads this thread's focus and compares it with a live window.
    let focus = unsafe { GetFocus() };
    // SAFETY: `dialog` is live; `IsChild` accepts any handle.
    if !focus.is_invalid() && unsafe { IsChild(dialog, focus) }.as_bool() {
        LAST_FOCUS.set(focus);
    }
}

fn focus_on(ctrl: HWND) {
    LAST_FOCUS.set(ctrl);
    // SAFETY: `ctrl` is a live child control of this thread's dialog.
    let _ = unsafe { SetFocus(Some(ctrl)) };
}

fn can_focus(ctrl: HWND) -> bool {
    // SAFETY: both only query a handle, and answer false for one that is gone.
    !ctrl.is_invalid()
        && unsafe { IsWindowVisible(ctrl).as_bool() && IsWindowEnabled(ctrl).as_bool() }
}

/// Puts the keyboard back where it was, or on the first control of what is shown now.
fn restore_focus(c: &Controls) {
    let last = LAST_FOCUS.get();
    if can_focus(last) {
        focus_on(last);
        return;
    }
    let checked_radio = if get_check(c.radio_hub) {
        c.radio_hub
    } else {
        c.radio_folder
    };
    let first = [
        c.failed_reload_btn,
        c.disabled_reload_btn,
        checked_radio,
        c.btn_sync_now,
    ];
    if let Some(ctrl) = first.into_iter().find(|&ctrl| can_focus(ctrl)) {
        focus_on(ctrl);
    }
}

fn open_hub_guide(owner: HWND) {
    let url = HSTRING::from(HUB_GUIDE_URL);
    // SAFETY: a live owner and strings that outlive the call; the address is a constant.
    let result = unsafe {
        ShellExecuteW(
            Some(owner),
            w!("open"),
            &url,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    // Up to 32 is an error code.
    if result.0 as isize <= 32 {
        show_box(
            owner,
            &format!("無法開啟瀏覽器\n\n{HUB_GUIDE_URL}"),
            MB_ICONWARNING.0,
        );
    }
}

/// Screen readers would read the button as a question mark. The name stays with the window
/// until [`clear_accessible_name`].
fn set_accessible_name(ctrl: HWND, name: &str) {
    let name = HSTRING::from(name);
    // SAFETY: COM is initialized on this thread; the control is live and the name outlives the
    // call. Without the service the button still works.
    unsafe {
        if let Ok(service) =
            CoCreateInstance::<_, IAccPropServices>(&CAccPropServices, None, CLSCTX_INPROC_SERVER)
        {
            let _ = service.SetHwndPropStr(
                ctrl,
                OBJID_CLIENT.0 as u32,
                CHILDID_SELF,
                Name_Property_GUID,
                &name,
            );
        }
    }
}

fn clear_accessible_name(ctrl: HWND) {
    // SAFETY: as in `set_accessible_name`; the array lives for the call.
    unsafe {
        if let Ok(service) =
            CoCreateInstance::<_, IAccPropServices>(&CAccPropServices, None, CLSCTX_INPROC_SERVER)
        {
            let _ = service.ClearHwndProps(
                ctrl,
                OBJID_CLIENT.0 as u32,
                CHILDID_SELF,
                &[Name_Property_GUID],
            );
        }
    }
}

struct UiBuilder {
    parent: HWND,
    font: Option<HFONT>,
    dpi: u32,
}

impl UiBuilder {
    fn s(&self, px: i32) -> i32 {
        scale(px, self.dpi)
    }

    fn add(&self, class: PCWSTR, text: &str, style: u32, id: i32, rect: [i32; 4]) -> HWND {
        let [x, y, w_px, h_px] = rect;
        let text = HSTRING::from(text);
        // SAFETY: valid parent HWND and dialog-local control ID cast to `HMENU`.
        let ctrl = unsafe {
            CreateWindowExW(
                Default::default(),
                class,
                &text,
                windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                    WS_CHILD.0 | WS_VISIBLE.0 | style,
                ),
                self.s(x),
                self.s(y),
                self.s(w_px),
                self.s(h_px),
                Some(self.parent),
                Some(HMENU(id as isize as *mut _)),
                None,
                None,
            )
        }
        .unwrap_or_default();
        if let Some(font) = self.font {
            send(ctrl, WM_SETFONT, font.0 as usize, 1);
        }
        ctrl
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
    let is_hub = get_check(c.radio_hub);
    set_text(c.target_label, if is_hub { "hub 網址" } else { "資料夾" });
    for &ctrl in &c.folder_only_controls {
        enable_ctrl(ctrl, !is_hub);
    }
    for &ctrl in &c.hub_only_controls {
        enable_ctrl(ctrl, is_hub);
    }
}

fn apply_view_state(state: &DialogState) {
    let c = &state.controls;
    let busy = state.busy;

    enable_ctrl(c.disabled_reload_btn, !busy);
    enable_ctrl(c.setup_btn, !busy);
    enable_ctrl(c.btn_sync_now, !busy);
    enable_ctrl(c.btn_refresh, !busy);
    enable_ctrl(c.btn_forget, !busy);
    enable_ctrl(c.btn_apply_config, !busy);
    enable_ctrl(c.btn_apply_autostart, !busy);
    enable_ctrl(c.btn_close, !busy);
    show_ctrl(c.failed_reload_btn, state.status.is_none() && !busy);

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
            show_ctrl(h, false);
        }
        for &h in &c.setup_controls {
            show_ctrl(h, false);
        }
        for &h in &c.dash_controls {
            show_ctrl(h, false);
        }
        update_backend_fields(c);
        return;
    };

    if status.disabled {
        set_text(c.status_line, "已停用");
        for &h in &c.disabled_controls {
            show_ctrl(h, true);
        }
        for &h in &c.setup_controls {
            show_ctrl(h, false);
        }
        for &h in &c.dash_controls {
            show_ctrl(h, false);
        }
        update_backend_fields(c);
        return;
    }

    for &h in &c.disabled_controls {
        show_ctrl(h, false);
    }

    if !status.configured {
        set_text(c.status_line, "尚未設定");
        for &h in &c.setup_controls {
            show_ctrl(h, true);
        }
        for &h in &c.dash_controls {
            show_ctrl(h, false);
        }
        update_backend_fields(c);
        return;
    }

    for &h in &c.setup_controls {
        show_ctrl(h, false);
    }
    for &h in &c.dash_controls {
        show_ctrl(h, true);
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
    remember_focus(hwnd);
    state.busy = true;
    // Until a status is loaded the status line says that it is loading.
    set_text(
        state.controls.feedback_label,
        if state.status.is_some() { busy_msg } else { "" },
    );
    apply_view_state(state);
    // SAFETY: this thread's focus and its live dialog. The button just pressed is disabled now,
    // and without any focus not even Esc would arrive.
    unsafe {
        if GetFocus().is_invalid() {
            let _ = SetFocus(Some(hwnd));
        }
    }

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
        restore_focus(&state.controls);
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
            show_box(
                hwnd,
                &format!("無法讀取同步狀態：\n\n{err}"),
                MB_ICONERROR.0,
            );
        }
        JobOutput::GroupChecked {
            exists: Err(err), ..
        } => {
            apply_view_state(state);
            set_text(state.controls.feedback_label, &err);
            show_box(
                hwnd,
                &format!("無法檢查同步群組：\n\n{err}"),
                MB_ICONERROR.0,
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
                show_box(hwnd, problem, MB_ICONWARNING.0);
                LAST_FOCUS.set(state.controls.pw_confirm_edit);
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
            show_box(hwnd, &msg, MB_ICONINFORMATION.0);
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
            show_box(hwnd, &format!("無法設定同步：\n\n{err}"), MB_ICONERROR.0);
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
            show_box(hwnd, &format!("無法同步：\n\n{err}"), MB_ICONERROR.0);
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
            show_box(hwnd, &format!("無法儲存：\n\n{err}"), MB_ICONERROR.0);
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
            show_box(
                hwnd,
                &format!("無法設定自動同步：\n\n{err}"),
                MB_ICONERROR.0,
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
            show_box(hwnd, &message, MB_ICONINFORMATION.0);
        }
        JobOutput::Forget {
            result: Err(err),
            status: _,
        } => {
            apply_view_state(state);
            set_text(state.controls.feedback_label, &err);
            show_box(hwnd, &format!("無法停止同步：\n\n{err}"), MB_ICONERROR.0);
        }
    }
}

/// What Enter does where the keyboard is, when that is not a button.
fn enter_command(state: &DialogState) -> Option<i32> {
    let c = &state.controls;
    let status = state.status.as_ref()?;
    if status.disabled {
        return None;
    }
    if !status.configured {
        return Some(ID_SETUP_SUBMIT);
    }
    // SAFETY: reads this thread's focus.
    let focus = unsafe { GetFocus() };
    if focus == c.chk_autostart || focus == c.combo_interval {
        Some(ID_APPLY_AUTOSTART)
    } else if focus == c.local_extra_edit
        || c.chk_local.contains(&focus)
        || [
            c.chk_settings,
            c.chk_keymaps,
            c.chk_custom_words,
            c.chk_learned,
        ]
        .contains(&focus)
    {
        Some(ID_APPLY_CONFIG)
    } else {
        None
    }
}

fn handle_command(hwnd: HWND, id: i32, cell: &RefCell<DialogState>) {
    if id == IDOK.0 {
        let command = cell.try_borrow().ok().and_then(|s| enter_command(&s));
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
            let is_hub = get_check(state.controls.radio_hub);
            let target = get_text(state.controls.target_edit).trim().to_owned();
            let secret = get_text(state.controls.secret_edit);
            let passphrase = get_text(state.controls.pw_edit);
            let confirm_passphrase = get_text(state.controls.pw_confirm_edit);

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
                show_box(hwnd, text, MB_ICONWARNING.0);
                focus_on(field);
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
            let settings = get_check(c.chk_settings);
            let keymaps = get_check(c.chk_keymaps);
            let custom_words = get_check(c.chk_custom_words);
            let learned = get_check(c.chk_learned);
            let mut quick = [false; 6];
            for (i, slot) in quick.iter_mut().enumerate() {
                *slot = get_check(c.chk_local[i]);
            }
            let extra_edit = c.local_extra_edit;
            let extra = get_text(extra_edit);
            let local_spec = match sync_client::merge_local_settings(quick, &extra) {
                Ok(spec) => spec,
                Err(err) => {
                    drop(state);
                    show_box(hwnd, &err, MB_ICONWARNING.0);
                    focus_on(extra_edit);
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
            let enable = get_check(state.controls.chk_autostart);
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
        // SAFETY: `lparam` is the child control that sent the message.
        let id = unsafe { GetDlgCtrlID(HWND(lparam.0 as *mut _)) };
        // A disabled edit box asks for its colors with this message too, and keeps the gray ones.
        if id == ID_SECRET_EDIT {
            // SAFETY: standard handling of a message this procedure was given.
            return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
        }
        // SAFETY: `GetSysColorBrush` returns a process-shared system brush handle.
        return LRESULT(unsafe { GetSysColorBrush(COLOR_WINDOW) }.0 as isize);
    }
    if msg == WM_SYNC_RESULT {
        // SAFETY: `lparam` was created via `Box::into_raw` in `spawn_job`.
        let output = unsafe { Box::from_raw(lparam.0 as *mut JobOutput) };
        // SAFETY: `GWLP_USERDATA` holds `&RefCell<DialogState>` while `show` is active.
        let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<DialogState>;
        // SAFETY: `ptr` is null or points to the live `RefCell<DialogState>` on `show`'s stack.
        if let Some(cell) = unsafe { ptr.as_ref() }
            && let Ok(mut state) = cell.try_borrow_mut()
        {
            handle_worker_output(hwnd, &mut state, *output);
        }
        return LRESULT(0);
    }
    if msg == WM_CLOSE {
        // SAFETY: `GWLP_USERDATA` holds `&RefCell<DialogState>` while `show` is active.
        let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<DialogState>;
        // SAFETY: `ptr` is null or points to the live `RefCell<DialogState>` on `show`'s stack.
        if let Some(cell) = unsafe { ptr.as_ref() }
            && let Ok(mut st) = cell.try_borrow_mut()
        {
            if !st.busy {
                st.done = true;
            } else {
                set_text(st.controls.feedback_label, STILL_BUSY);
            }
        }
        return LRESULT(0);
    }
    if msg == WM_ACTIVATE && wparam.0 & 0xffff == 0 {
        remember_focus(hwnd);
    }
    // The dialog itself gets the focus when it opens, and again after a message box or another
    // window: it belongs on a control.
    if msg == WM_SETFOCUS {
        // SAFETY: `GWLP_USERDATA` holds `&RefCell<DialogState>` while `show` is active.
        let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<DialogState>;
        // SAFETY: `ptr` is null or points to the live `RefCell<DialogState>` on `show`'s stack.
        if let Some(cell) = unsafe { ptr.as_ref() } {
            if let Ok(state) = cell.try_borrow()
                && !state.busy
            {
                restore_focus(&state.controls);
            }
            return LRESULT(0);
        }
    }
    if msg == WM_COMMAND {
        let id = (wparam.0 & 0xffff) as u16 as i32;
        // SAFETY: `GWLP_USERDATA` holds `&RefCell<DialogState>` while `show` is active.
        let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<DialogState>;
        // SAFETY: `ptr` is null or points to the live `RefCell<DialogState>` on `show`'s stack.
        if let Some(cell) = unsafe { ptr.as_ref() } {
            handle_command(hwnd, id, cell);
            return LRESULT(0);
        }
    }
    // SAFETY: standard fallback for unhandled window messages.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// Shows the modal sync settings dialog (`te-sync`).
pub fn show(owner: HWND, font: Option<HFONT>, exe: &Path, ime_dir: &Path) {
    REGISTER.call_once(|| {
        // SAFETY: current process instance and shared system arrow cursor.
        let (instance, cursor) = unsafe {
            (
                GetModuleHandleW(None).unwrap_or_default(),
                LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            )
        };
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(dialog_proc),
            hInstance: instance.into(),
            hCursor: cursor,
            hbrBackground: HBRUSH(std::ptr::without_provenance_mut(6)),
            lpszClassName: CLASS,
            ..Default::default()
        };
        // SAFETY: complete `WNDCLASSEXW`; procedure lives for process lifetime.
        unsafe { RegisterClassExW(&wc) };
    });

    // SAFETY: `owner` is a live top-level window on this thread.
    let dpi = unsafe { GetDpiForWindow(owner) }.max(96);
    let width = scale(590, dpi);
    let height = scale(460, dpi);
    let (x, y) = dialogs::place_over(owner, width, height);
    let title = HSTRING::from(TITLE);
    // SAFETY: registered window class and valid owner HWND.
    let Ok(dialog) = (unsafe {
        CreateWindowExW(
            WS_EX_DLGMODALFRAME,
            CLASS,
            &title,
            WS_POPUP | WS_CAPTION | WS_SYSMENU,
            x,
            y,
            width,
            height,
            Some(owner),
            None,
            None,
            None,
        )
    }) else {
        return;
    };

    let ui = UiBuilder {
        parent: dialog,
        font,
        dpi,
    };
    let m = 14;
    let cw = 548;

    let status_line = ui.add(
        w!("STATIC"),
        "讀取中…",
        SS_NOPREFIX.0 | SS_LEFTNOWORDWRAP.0 | SS_PATHELLIPSIS.0,
        1000,
        [m, 14, cw, 20],
    );

    // --- The status could not be read ---
    let failed_reload_btn = ui.add(
        w!("BUTTON"),
        "重新整理",
        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
        ID_FAILED_RELOAD,
        [m, 44, 96, 26],
    );

    // --- View 1: the plugin is off ---
    let disabled_note = ui.add(
        w!("STATIC"),
        "請先在「外掛」啟用",
        SS_NOPREFIX.0,
        1001,
        [m, 44, cw, 20],
    );
    let disabled_reload_btn = ui.add(
        w!("BUTTON"),
        "重新整理",
        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
        ID_DISABLED_RELOAD,
        [m, 72, 96, 26],
    );

    // --- View 2: not set up yet ---
    let setup_mode_lbl = ui.add(
        w!("STATIC"),
        "同步方式",
        SS_NOPREFIX.0,
        1010,
        [m, 44, cw, 18],
    );
    let radio_folder = ui.add(
        w!("BUTTON"),
        "共用資料夾",
        WS_TABSTOP.0 | WS_GROUP.0 | BS_AUTORADIOBUTTON as u32,
        ID_RADIO_FOLDER,
        [m, 64, 150, 22],
    );
    set_check(radio_folder, true);
    let radio_hub = ui.add(
        w!("BUTTON"),
        "自架 hub",
        WS_TABSTOP.0 | BS_AUTORADIOBUTTON as u32,
        ID_RADIO_HUB,
        [m + 160, 64, 88, 22],
    );
    let hub_guide_btn = ui.add(
        w!("BUTTON"),
        "?",
        WS_TABSTOP.0 | WS_GROUP.0 | BS_PUSHBUTTON as u32,
        ID_HUB_GUIDE,
        [m + 250, 63, 26, 24],
    );
    set_accessible_name(hub_guide_btn, HUB_GUIDE_NAME);
    let target_lbl = ui.add(w!("STATIC"), "資料夾", SS_NOPREFIX.0, 1011, [m, 94, cw, 18]);
    let target_edit = ui.add(
        w!("EDIT"),
        "",
        WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32,
        1012,
        [m, 112, 448, 24],
    );
    let browse_btn = ui.add(
        w!("BUTTON"),
        "瀏覽…",
        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
        ID_BROWSE_FOLDER,
        [m + 456, 111, 92, 26],
    );
    let secret_lbl = ui.add(
        w!("STATIC"),
        "hub 密鑰",
        SS_NOPREFIX.0,
        1013,
        [m, 144, cw, 18],
    );
    let secret_edit = ui.add(
        w!("EDIT"),
        "",
        WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32 | ES_PASSWORD as u32,
        ID_SECRET_EDIT,
        [m, 162, 448, 24],
    );
    let pw_lbl = ui.add(
        w!("STATIC"),
        "同步密碼",
        SS_NOPREFIX.0,
        1015,
        [m, 194, cw, 18],
    );
    let pw_edit = ui.add(
        w!("EDIT"),
        "",
        WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32 | ES_PASSWORD as u32,
        1016,
        [m, 212, 448, 24],
    );
    let pw_confirm_lbl = ui.add(
        w!("STATIC"),
        "確認密碼（第一台裝置才要填）",
        SS_NOPREFIX.0,
        1017,
        [m, 244, cw, 18],
    );
    let pw_confirm_edit = ui.add(
        w!("EDIT"),
        "",
        WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32 | ES_PASSWORD as u32,
        1018,
        [m, 262, 448, 24],
    );
    let setup_btn = ui.add(
        w!("BUTTON"),
        "開始同步",
        WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32,
        ID_SETUP_SUBMIT,
        [m, 298, 110, 28],
    );

    // --- View 3: set up ---
    let last_sync_label = ui.add(w!("STATIC"), "", SS_NOPREFIX.0, 1020, [m, 38, cw, 18]);
    let btn_sync_now = ui.add(
        w!("BUTTON"),
        "立即同步",
        WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32,
        ID_SYNC_NOW,
        [m, 64, 96, 26],
    );
    let btn_refresh = ui.add(
        w!("BUTTON"),
        "重新整理",
        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
        ID_REFRESH,
        [m + 104, 64, 96, 26],
    );
    let btn_forget = ui.add(
        w!("BUTTON"),
        "停止同步…",
        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
        ID_FORGET,
        [m + 208, 64, 110, 26],
    );

    let sync_items_lbl = ui.add(
        w!("STATIC"),
        "同步內容",
        SS_NOPREFIX.0,
        1021,
        [m, 104, cw, 18],
    );
    let chk_settings = ui.add(
        w!("BUTTON"),
        "設定",
        WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32,
        1022,
        [m, 124, 130, 22],
    );
    let chk_keymaps = ui.add(
        w!("BUTTON"),
        "自訂鍵位",
        WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32,
        1023,
        [m + 136, 124, 130, 22],
    );
    let chk_custom_words = ui.add(
        w!("BUTTON"),
        "自訂詞",
        WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32,
        1024,
        [m + 272, 124, 130, 22],
    );
    let chk_learned = ui.add(
        w!("BUTTON"),
        "記住的詞",
        WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32,
        1025,
        [m + 408, 124, 130, 22],
    );

    let local_lbl = ui.add(
        w!("STATIC"),
        "不同步",
        SS_NOPREFIX.0,
        1026,
        [m, 156, cw, 18],
    );
    let chk_local: [HWND; 6] = std::array::from_fn(|i| {
        let col = (i % 3) as i32;
        let row = (i / 3) as i32;
        ui.add(
            w!("BUTTON"),
            QUICK_LOCAL_KEYS[i].1,
            WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32,
            1030 + i as i32,
            [m + col * 182, 176 + row * 24, 176, 22],
        )
    });
    let extra_lbl = ui.add(w!("STATIC"), "其他", SS_NOPREFIX.0, 1040, [m, 232, 40, 18]);
    let local_extra_edit = ui.add(
        w!("EDIT"),
        "",
        WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32,
        1041,
        [m + 44, 229, 404, 24],
    );
    let btn_apply_config = ui.add(
        w!("BUTTON"),
        "套用",
        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
        ID_APPLY_CONFIG,
        [m + 456, 228, 92, 26],
    );

    let autostart_lbl = ui.add(
        w!("STATIC"),
        "自動同步",
        SS_NOPREFIX.0,
        1042,
        [m, 268, cw, 18],
    );
    let chk_autostart = ui.add(
        w!("BUTTON"),
        "啟用",
        WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32,
        1043,
        [m, 290, 70, 24],
    );
    let combo_interval = ui.add(
        w!("COMBOBOX"),
        "",
        WS_TABSTOP.0 | CBS_DROPDOWNLIST as u32,
        1044,
        [m + 78, 290, 150, 140],
    );
    for (_, label) in INTERVAL_CHOICES {
        let text = HSTRING::from(label);
        send(combo_interval, CB_ADDSTRING, 0, text.as_ptr() as isize);
    }
    send(combo_interval, CB_SETCURSEL, 1, 0);
    let btn_apply_autostart = ui.add(
        w!("BUTTON"),
        "套用",
        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
        ID_APPLY_AUTOSTART,
        [m + 236, 289, 92, 26],
    );
    let feedback_label = ui.add(w!("STATIC"), "", SS_NOPREFIX.0, 1046, [m, 334, cw, 34]);

    let btn_close = ui.add(
        w!("BUTTON"),
        "關閉",
        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
        IDCANCEL.0,
        [m + cw - 92, 374, 92, 28],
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
        radio_folder,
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

    LAST_FOCUS.set(HWND::default());
    // SAFETY: `state` outlives the modal loop below and is cleared before returning.
    unsafe {
        SetWindowLongPtrW(dialog, GWLP_USERDATA, &raw const state as isize);
        let _ = EnableWindow(owner, false);
        let _ = ShowWindow(dialog, SW_SHOW);
        let _ = SetActiveWindow(dialog);
        spawn_job(
            dialog,
            &mut state.borrow_mut(),
            JobKind::LoadStatus,
            "讀取中…",
        );
        let mut msg = MSG::default();
        while !state.borrow().done && GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            if !IsDialogMessageW(dialog, &msg).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        SetWindowLongPtrW(dialog, GWLP_USERDATA, 0);
        clear_accessible_name(hub_guide_btn);
        let _ = EnableWindow(owner, true);
        let _ = SetActiveWindow(owner);
        let _ = DestroyWindow(dialog);
    }
}
