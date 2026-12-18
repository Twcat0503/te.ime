//! Modal Win32 dialog for configuring and running `te-sync` from the Windows settings window.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Once;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{COLOR_WINDOW, GetSysColorBrush, HBRUSH, HFONT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemServices::SS_NOPREFIX;
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetActiveWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_AUTORADIOBUTTON, BS_DEFPUSHBUTTON, BS_PUSHBUTTON,
    CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL, CBS_DROPDOWNLIST, CreateWindowExW, DefWindowProcW,
    DestroyWindow, DispatchMessageW, ES_AUTOHSCROLL, ES_PASSWORD, GWLP_USERDATA, GetDlgCtrlID,
    GetMessageW, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, HMENU, IDC_ARROW,
    IDCANCEL, IDYES, IsDialogMessageW, LoadCursorW, MB_DEFBUTTON2, MB_ICONERROR,
    MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MB_YESNO, MSG, MessageBoxW, PostMessageW,
    RegisterClassExW, SW_HIDE, SW_SHOW, SendMessageW, SetWindowLongPtrW, SetWindowTextW,
    ShowWindow, TranslateMessage, WM_APP, WM_CLOSE, WM_COMMAND, WM_CTLCOLORSTATIC, WM_SETFONT,
    WNDCLASSEXW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_EX_DLGMODALFRAME, WS_GROUP, WS_POPUP,
    WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};
use windows::core::{HSTRING, PCWSTR, w};

use crate::dialogs;
use crate::sync_client::{self, INTERVAL_CHOICES, QUICK_LOCAL_KEYS, SyncOptions, SyncStatus};

const CLASS: PCWSTR = w!("te.ime.settings.sync");
const TITLE: &str = "跨裝置同步設定（te-sync）";
const WM_SYNC_RESULT: u32 = WM_APP + 1;

static REGISTER: Once = Once::new();

const ID_RADIO_FOLDER: i32 = 200;
const ID_RADIO_HUB: i32 = 201;
const ID_BROWSE_FOLDER: i32 = 202;
const ID_SETUP_SUBMIT: i32 = 203;
const ID_DISABLED_RELOAD: i32 = 204;
const ID_SECRET_EDIT: i32 = 205;

const ID_SYNC_NOW: i32 = 210;
const ID_REFRESH: i32 = 211;
const ID_FORGET: i32 = 212;
const ID_APPLY_CONFIG: i32 = 213;
const ID_APPLY_AUTOSTART: i32 = 214;

enum JobKind {
    LoadStatus,
    Setup {
        is_hub: bool,
        target: String,
        secret: String,
        passphrase: String,
        confirm_passphrase: String,
    },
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
    banner: HWND,
    disabled_controls: Vec<HWND>,
    setup_controls: Vec<HWND>,
    hub_only_controls: Vec<HWND>,
    folder_only_controls: Vec<HWND>,
    dash_controls: Vec<HWND>,

    radio_hub: HWND,
    target_edit: HWND,
    secret_edit: HWND,
    pw_edit: HWND,
    pw_confirm_edit: HWND,
    setup_btn: HWND,
    disabled_reload_btn: HWND,

    summary_label: HWND,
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
    autostart_detail: HWND,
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
    let text = HSTRING::from(
        "確定要清除本機同步設定並移除本機同步金鑰嗎？\n\n共用資料夾或 hub 上的同步資料與您本機的輸入法詞庫不會被刪除，之後可再次加入。",
    );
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

fn format_last_sync(ts: u64) -> String {
    if ts == 0 {
        return "尚未同步".to_owned();
    }
    let st = std::time::UNIX_EPOCH + std::time::Duration::from_secs(ts);
    let now = std::time::SystemTime::now();
    if let Ok(elapsed) = now.duration_since(st) {
        let secs = elapsed.as_secs();
        if secs < 60 {
            return format!("{secs} 秒前（epoch {ts}）");
        }
        if secs < 3600 {
            return format!("{} 分鐘前（epoch {ts}）", secs / 60);
        }
        if secs < 86_400 {
            return format!("{} 小時前（epoch {ts}）", secs / 3600);
        }
        return format!("{} 天前（epoch {ts}）", secs / 86_400);
    }
    format!("Unix {ts}")
}

fn update_backend_fields(c: &Controls) {
    let is_hub = get_check(c.radio_hub);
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

    let Some(status) = &state.status else {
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
        set_text(c.banner, "「跨裝置同步」外掛目前在設定檔中已停用。");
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
        set_text(
            c.banner,
            "尚未設定跨裝置同步。請選擇「共用資料夾」或「自架 hub」，輸入目標位置與密碼建立或加入同步群組。",
        );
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
        c.banner,
        &format!("跨裝置同步已設定（{}：{}）", backend_label, status.target),
    );
    let summary = format!(
        "裝置名稱：{}\n目標位置：[{}] {}\n上次同步：{}　｜　金鑰保存：{}\n同步設定目錄：{}",
        status.device,
        backend_label,
        status.target,
        format_last_sync(status.last_sync),
        sync_client::secret_storage_label(&status.secret_storage),
        status.ime_dir,
    );
    set_text(c.summary_label, &summary);

    set_check(c.chk_settings, status.options.settings);
    set_check(c.chk_keymaps, status.options.keymaps);
    set_check(c.chk_custom_words, status.options.custom_words);
    set_check(c.chk_learned, status.options.learned);

    let (quick_checks, extra) = sync_client::split_local_settings(&status.options.local_settings);
    for (i, &checked) in quick_checks.iter().enumerate() {
        set_check(c.chk_local[i], checked);
    }
    set_text(c.local_extra_edit, &extra);

    set_check(c.chk_autostart, status.autostart.enabled);
    let target_every = status.autostart.every.unwrap_or(300);
    let idx = INTERVAL_CHOICES
        .iter()
        .position(|(secs, _)| *secs == target_every)
        .unwrap_or(1);
    send(c.combo_interval, CB_SETCURSEL, idx, 0);
    let autostart_text = if status.autostart.enabled {
        format!(
            "目前排程：已啟用（{}）— {}",
            status.autostart.mechanism, status.autostart.detail
        )
    } else {
        format!("目前排程：未啟用（{}）", status.autostart.detail)
    };
    set_text(c.autostart_detail, &autostart_text);
}

fn spawn_job(hwnd: HWND, state: &mut DialogState, kind: JobKind, busy_msg: &str) {
    if state.busy {
        return;
    }
    state.busy = true;
    set_text(state.controls.feedback_label, busy_msg);
    set_text(state.controls.banner, busy_msg);
    apply_view_state(state);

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
        JobKind::Setup {
            is_hub,
            target,
            secret,
            passphrase,
            confirm_passphrase,
        } => {
            let exists_res = if is_hub {
                let stdin = format!("{secret}\n");
                sync_client::run_te_sync(
                    exe,
                    ime_dir,
                    &["group-exists", "hub", &target, "--stdin-secrets", "--json"],
                    Some(&stdin),
                )
            } else {
                sync_client::run_te_sync(
                    exe,
                    ime_dir,
                    &["group-exists", "folder", &target, "--json"],
                    None,
                )
            }
            .and_then(|raw| sync_client::parse_group_exists_json(&raw));

            let exists = match exists_res {
                Ok(v) => v,
                Err(err) => {
                    return JobOutput::Setup {
                        result: Err(err),
                        status: None,
                    };
                }
            };

            if !exists {
                if confirm_passphrase.is_empty() {
                    return JobOutput::Setup {
                        result: Err(
                            "目標位置尚無同步群組。首次建立新群組時，請在「確認密碼」再次輸入相同的端對端加密密碼。"
                                .to_owned(),
                        ),
                        status: None,
                    };
                }
                if passphrase != confirm_passphrase {
                    return JobOutput::Setup {
                        result: Err("兩次輸入的端對端加密密碼不一致。".to_owned()),
                        status: None,
                    };
                }
            } else if !confirm_passphrase.is_empty() && passphrase != confirm_passphrase {
                return JobOutput::Setup {
                    result: Err("兩次輸入的端對端加密密碼不一致。".to_owned()),
                    status: None,
                };
            }

            let setup_res = if is_hub {
                let stdin = format!("{secret}\n{passphrase}\n");
                sync_client::run_te_sync(
                    exe,
                    ime_dir,
                    &["setup", "hub", &target, "--stdin-secrets", "--json"],
                    Some(&stdin),
                )
            } else {
                let stdin = format!("{passphrase}\n");
                sync_client::run_te_sync(
                    exe,
                    ime_dir,
                    &["setup", "folder", &target, "--stdin-secrets", "--json"],
                    Some(&stdin),
                )
            }
            .and_then(|raw| sync_client::parse_setup_json(&raw));

            let status = if setup_res.is_ok() {
                fetch_status(exe, ime_dir).ok()
            } else {
                None
            };
            JobOutput::Setup {
                result: setup_res,
                status,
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
    state.busy = false;
    match output {
        JobOutput::Status(Ok(status)) => {
            state.status = Some(status);
            apply_view_state(state);
            set_text(state.controls.feedback_label, "已更新同步狀態。");
        }
        JobOutput::Status(Err(err)) => {
            apply_view_state(state);
            set_text(state.controls.banner, "讀取同步狀態失敗");
            set_text(state.controls.feedback_label, &err);
            show_box(
                hwnd,
                &format!("無法讀取同步狀態：\n\n{err}"),
                MB_ICONERROR.0,
            );
        }
        JobOutput::Setup {
            result: Ok(res),
            status,
        } => {
            set_text(state.controls.secret_edit, "");
            set_text(state.controls.pw_edit, "");
            set_text(state.controls.pw_confirm_edit, "");
            if let Some(st) = status {
                state.status = Some(st);
            }
            apply_view_state(state);
            let group_msg = if res.made {
                "已建立新的同步群組。"
            } else {
                "已加入現有同步群組。"
            };
            let msg = format!(
                "{group_msg}\n金鑰保存：{}\n{}",
                sync_client::secret_storage_label(&res.secret_storage),
                sync_client::describe_report(&res.report)
            );
            set_text(state.controls.feedback_label, &msg);
            show_box(hwnd, &msg, MB_ICONINFORMATION.0);
        }
        JobOutput::Setup {
            result: Err(err),
            status: _,
        } => {
            apply_view_state(state);
            set_text(state.controls.feedback_label, &err);
            show_box(hwnd, &format!("同步設定失敗：\n\n{err}"), MB_ICONERROR.0);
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
            show_box(hwnd, &format!("立即同步失敗：\n\n{err}"), MB_ICONERROR.0);
        }
        JobOutput::SaveConfig(Ok(options)) => {
            if let Some(st) = &mut state.status {
                st.options = options;
            }
            apply_view_state(state);
            set_text(
                state.controls.feedback_label,
                "已儲存同步項目與本機專屬欄位設定。",
            );
        }
        JobOutput::SaveConfig(Err(err)) => {
            apply_view_state(state);
            set_text(state.controls.feedback_label, &err);
            show_box(hwnd, &format!("儲存設定失敗：\n\n{err}"), MB_ICONERROR.0);
        }
        JobOutput::ApplyAutostart(Ok((message, autostart))) => {
            if let Some(st) = &mut state.status
                && let Some(auto) = autostart
            {
                st.autostart = auto;
            }
            apply_view_state(state);
            set_text(state.controls.feedback_label, &message);
        }
        JobOutput::ApplyAutostart(Err(err)) => {
            apply_view_state(state);
            set_text(state.controls.feedback_label, &err);
            show_box(
                hwnd,
                &format!("設定背景排程失敗：\n\n{err}"),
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
            show_box(
                hwnd,
                &format!("清除同步設定失敗：\n\n{err}"),
                MB_ICONERROR.0,
            );
        }
    }
}

fn handle_command(hwnd: HWND, id: i32, _notify: u16, cell: &RefCell<DialogState>) {
    if id == IDCANCEL.0 {
        if let Ok(mut state) = cell.try_borrow_mut() {
            if !state.busy {
                state.done = true;
            } else {
                set_text(
                    state.controls.feedback_label,
                    "同步命令仍在執行中，請稍候完成…",
                );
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
        if let Some(folder) = dialogs::open_folder(hwnd, "選擇跨裝置同步共用資料夾")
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
            spawn_job(hwnd, &mut state, JobKind::Forget, "正在清除本機同步設定…");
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
        ID_DISABLED_RELOAD | ID_REFRESH => {
            spawn_job(hwnd, &mut state, JobKind::LoadStatus, "正在讀取同步狀態…");
        }
        ID_SETUP_SUBMIT => {
            let is_hub = get_check(state.controls.radio_hub);
            let target = get_text(state.controls.target_edit).trim().to_owned();
            let secret = get_text(state.controls.secret_edit);
            let passphrase = get_text(state.controls.pw_edit);
            let confirm_passphrase = get_text(state.controls.pw_confirm_edit);

            if target.is_empty() {
                drop(state);
                show_box(
                    hwnd,
                    if is_hub {
                        "請輸入 hub 網址。"
                    } else {
                        "請選擇或輸入共用資料夾路徑。"
                    },
                    MB_ICONWARNING.0,
                );
                return;
            }
            if is_hub && secret.is_empty() {
                drop(state);
                show_box(hwnd, "請輸入 hub 密鑰。", MB_ICONWARNING.0);
                return;
            }
            if passphrase.is_empty() {
                drop(state);
                show_box(hwnd, "請輸入端對端加密密碼。", MB_ICONWARNING.0);
                return;
            }
            spawn_job(
                hwnd,
                &mut state,
                JobKind::Setup {
                    is_hub,
                    target,
                    secret,
                    passphrase,
                    confirm_passphrase,
                },
                "正在檢查同步群組並初始化設定…",
            );
        }
        ID_SYNC_NOW => {
            spawn_job(hwnd, &mut state, JobKind::SyncNow, "正在與遠端同步中…");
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
            let extra = get_text(c.local_extra_edit);
            let local_spec = match sync_client::merge_local_settings(quick, &extra) {
                Ok(spec) => spec,
                Err(err) => {
                    drop(state);
                    show_box(hwnd, &err, MB_ICONWARNING.0);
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
                "正在儲存同步設定…",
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
                "正在更新背景自動同步排程…",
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
                set_text(
                    st.controls.feedback_label,
                    "同步命令仍在執行中，請稍候完成…",
                );
            }
        }
        return LRESULT(0);
    }
    if msg == WM_COMMAND {
        let id = (wparam.0 & 0xffff) as u16 as i32;
        let notify = ((wparam.0 >> 16) & 0xffff) as u16;
        // SAFETY: `GWLP_USERDATA` holds `&RefCell<DialogState>` while `show` is active.
        let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<DialogState>;
        // SAFETY: `ptr` is null or points to the live `RefCell<DialogState>` on `show`'s stack.
        if let Some(cell) = unsafe { ptr.as_ref() } {
            handle_command(hwnd, id, notify, cell);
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
    let height = scale(570, dpi);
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

    let banner = ui.add(
        w!("STATIC"),
        "讀取同步狀態中…",
        SS_NOPREFIX.0,
        1000,
        [m, 14, cw, 38],
    );

    // --- View 1: Disabled ---
    let disabled_note = ui.add(
        w!("STATIC"),
        "請回到「外掛」分頁勾選啟用「跨裝置同步 (sync)」並儲存設定，再重新整理。",
        SS_NOPREFIX.0,
        1001,
        [m, 64, cw, 44],
    );
    let disabled_reload_btn = ui.add(
        w!("BUTTON"),
        "重新檢查",
        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
        ID_DISABLED_RELOAD,
        [m, 118, 120, 26],
    );

    // --- View 2: Setup Wizard ---
    let setup_mode_lbl = ui.add(
        w!("STATIC"),
        "同步方式：",
        SS_NOPREFIX.0,
        1010,
        [m, 62, cw, 18],
    );
    let radio_folder = ui.add(
        w!("BUTTON"),
        "共用資料夾（OneDrive / iCloud / Dropbox / SMB）",
        WS_TABSTOP.0 | WS_GROUP.0 | BS_AUTORADIOBUTTON as u32,
        ID_RADIO_FOLDER,
        [m, 84, cw, 22],
    );
    set_check(radio_folder, true);
    let radio_hub = ui.add(
        w!("BUTTON"),
        "自架 hub（HTTP / HTTPS）",
        WS_TABSTOP.0 | BS_AUTORADIOBUTTON as u32,
        ID_RADIO_HUB,
        [m, 108, cw, 22],
    );
    let target_lbl = ui.add(
        w!("STATIC"),
        "目標位置（共用資料夾路徑或 hub 網址）：",
        SS_NOPREFIX.0,
        1011,
        [m, 138, cw, 18],
    );
    let target_edit = ui.add(
        w!("EDIT"),
        "",
        WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32,
        1012,
        [m, 158, 418, 24],
    );
    let browse_btn = ui.add(
        w!("BUTTON"),
        "瀏覽資料夾…",
        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
        ID_BROWSE_FOLDER,
        [m + 426, 157, 122, 26],
    );
    let secret_lbl = ui.add(
        w!("STATIC"),
        "hub 密鑰（只有自架 hub 需要）：",
        SS_NOPREFIX.0,
        1013,
        [m, 192, cw, 18],
    );
    let secret_edit = ui.add(
        w!("EDIT"),
        "",
        WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32 | ES_PASSWORD as u32,
        ID_SECRET_EDIT,
        [m, 212, cw, 24],
    );
    let pw_lbl = ui.add(
        w!("STATIC"),
        "端對端加密密碼：",
        SS_NOPREFIX.0,
        1015,
        [m, 246, cw, 18],
    );
    let pw_edit = ui.add(
        w!("EDIT"),
        "",
        WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32 | ES_PASSWORD as u32,
        1016,
        [m, 266, cw, 24],
    );
    let pw_confirm_lbl = ui.add(
        w!("STATIC"),
        "確認密碼（首次建立新群組時必填；加入現有群組可留空或再輸入一次）：",
        SS_NOPREFIX.0,
        1017,
        [m, 300, cw, 18],
    );
    let pw_confirm_edit = ui.add(
        w!("EDIT"),
        "",
        WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32 | ES_PASSWORD as u32,
        1018,
        [m, 320, cw, 24],
    );
    let setup_note = ui.add(
        w!("STATIC"),
        "金鑰會以 Windows DPAPI（綁定本機使用者加密保護）保存；密碼透過標準輸入傳給 te-sync，不會出現在處理程序命令列。",
        SS_NOPREFIX.0,
        1019,
        [m, 354, cw, 34],
    );
    let setup_btn = ui.add(
        w!("BUTTON"),
        "連線並設定同步",
        WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32,
        ID_SETUP_SUBMIT,
        [m, 396, 156, 28],
    );

    // --- View 3: Configured Dashboard ---
    let summary_label = ui.add(w!("STATIC"), "", SS_NOPREFIX.0, 1020, [m, 58, cw, 68]);
    let btn_sync_now = ui.add(
        w!("BUTTON"),
        "立即同步",
        WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32,
        ID_SYNC_NOW,
        [m, 130, 108, 26],
    );
    let btn_refresh = ui.add(
        w!("BUTTON"),
        "重新整理",
        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
        ID_REFRESH,
        [m + 116, 130, 96, 26],
    );
    let btn_forget = ui.add(
        w!("BUTTON"),
        "清除設定並忘記金鑰…",
        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
        ID_FORGET,
        [m + 220, 130, 180, 26],
    );

    let sync_items_lbl = ui.add(
        w!("STATIC"),
        "同步內容開關：",
        SS_NOPREFIX.0,
        1021,
        [m, 166, cw, 18],
    );
    let chk_settings = ui.add(
        w!("BUTTON"),
        "使用者設定 (settings.ini)",
        WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32,
        1022,
        [m, 188, 268, 22],
    );
    let chk_keymaps = ui.add(
        w!("BUTTON"),
        "自訂鍵位 (keymaps)",
        WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32,
        1023,
        [m + 276, 188, 268, 22],
    );
    let chk_custom_words = ui.add(
        w!("BUTTON"),
        "自訂詞庫 (custom_words)",
        WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32,
        1024,
        [m, 212, 268, 22],
    );
    let chk_learned = ui.add(
        w!("BUTTON"),
        "記住的詞與個人詞頻 (learned)",
        WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32,
        1025,
        [m + 276, 212, 268, 22],
    );

    let local_lbl = ui.add(
        w!("STATIC"),
        "保留本機、不同步的設定欄位（修改這些欄位不會觸發上傳）：",
        SS_NOPREFIX.0,
        1026,
        [m, 242, cw, 18],
    );
    let chk_local: [HWND; 6] = std::array::from_fn(|i| {
        let col = (i % 2) as i32;
        let row = (i / 2) as i32;
        ui.add(
            w!("BUTTON"),
            QUICK_LOCAL_KEYS[i].1,
            WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32,
            1030 + i as i32,
            [m + col * 276, 264 + row * 22, 268, 22],
        )
    });
    let extra_lbl = ui.add(
        w!("STATIC"),
        "其他本機欄位（逗號分隔；disabled_plugins 永遠只保留本機）：",
        SS_NOPREFIX.0,
        1040,
        [m, 336, cw, 18],
    );
    let local_extra_edit = ui.add(
        w!("EDIT"),
        "",
        WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32,
        1041,
        [m, 356, 376, 24],
    );
    let btn_apply_config = ui.add(
        w!("BUTTON"),
        "套用同步與本機設定",
        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
        ID_APPLY_CONFIG,
        [m + 384, 355, 164, 26],
    );

    let autostart_lbl = ui.add(
        w!("STATIC"),
        "背景自動同步排程：",
        SS_NOPREFIX.0,
        1042,
        [m, 392, cw, 18],
    );
    let chk_autostart = ui.add(
        w!("BUTTON"),
        "啟用背景自動同步",
        WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32,
        1043,
        [m, 414, 174, 24],
    );
    let combo_interval = ui.add(
        w!("COMBOBOX"),
        "",
        WS_TABSTOP.0 | CBS_DROPDOWNLIST as u32,
        1044,
        [m + 182, 414, 180, 140],
    );
    for (_, label) in INTERVAL_CHOICES {
        let text = HSTRING::from(label);
        send(combo_interval, CB_ADDSTRING, 0, text.as_ptr() as isize);
    }
    send(combo_interval, CB_SETCURSEL, 1, 0);
    let btn_apply_autostart = ui.add(
        w!("BUTTON"),
        "套用排程",
        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
        ID_APPLY_AUTOSTART,
        [m + 370, 413, 112, 26],
    );
    let autostart_detail = ui.add(w!("STATIC"), "", SS_NOPREFIX.0, 1045, [m, 444, cw, 20]);
    let feedback_label = ui.add(w!("STATIC"), "", SS_NOPREFIX.0, 1046, [m, 468, cw, 34]);

    let btn_close = ui.add(
        w!("BUTTON"),
        "關閉",
        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
        IDCANCEL.0,
        [m + cw - 92, 502, 92, 28],
    );

    let controls = Controls {
        banner,
        disabled_controls: vec![disabled_note, disabled_reload_btn],
        setup_controls: vec![
            setup_mode_lbl,
            radio_folder,
            radio_hub,
            target_lbl,
            target_edit,
            browse_btn,
            secret_lbl,
            secret_edit,
            pw_lbl,
            pw_edit,
            pw_confirm_lbl,
            pw_confirm_edit,
            setup_note,
            setup_btn,
        ],
        hub_only_controls: vec![secret_lbl, secret_edit],
        folder_only_controls: vec![browse_btn],
        dash_controls: vec![
            summary_label,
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
            autostart_detail,
        ],
        radio_hub,
        target_edit,
        secret_edit,
        pw_edit,
        pw_confirm_edit,
        setup_btn,
        disabled_reload_btn,
        summary_label,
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
        autostart_detail,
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
            "正在讀取同步狀態…",
        );
        let mut msg = MSG::default();
        while !state.borrow().done && GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            if !IsDialogMessageW(dialog, &msg).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        SetWindowLongPtrW(dialog, GWLP_USERDATA, 0);
        let _ = EnableWindow(owner, true);
        let _ = SetActiveWindow(owner);
        let _ = DestroyWindow(dialog);
    }
}
