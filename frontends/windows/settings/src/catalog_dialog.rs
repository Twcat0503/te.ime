//! Modal Win32 dialog for browsing and installing official/verified and third-party
//! plugins via `te-plugin.exe` (ADR-0043 Phase 2–3).

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Once;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{COLOR_WINDOW, GetSysColorBrush, HBRUSH, HFONT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemServices::SS_NOPREFIX;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetActiveWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    BS_DEFPUSHBUTTON, BS_PUSHBUTTON, CreateWindowExW, DefWindowProcW, DestroyWindow,
    DispatchMessageW, ES_AUTOHSCROLL, GWLP_USERDATA, GetMessageW, GetWindowLongPtrW,
    GetWindowTextLengthW, GetWindowTextW, HMENU, IDC_ARROW, IDCANCEL, IDYES, IsDialogMessageW,
    KillTimer, LB_ADDSTRING, LB_ERR, LB_GETCURSEL, LB_RESETCONTENT, LB_SETCURSEL, LBN_SELCHANGE,
    LBS_NOTIFY, LoadCursorW, MB_DEFBUTTON2, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONQUESTION,
    MB_ICONWARNING, MB_OK, MB_YESNO, MSG, MessageBoxW, PostMessageW, RegisterClassExW, SW_SHOW,
    SendMessageW, SetTimer, SetWindowLongPtrW, SetWindowTextW, ShowWindow, TranslateMessage,
    WM_APP, WM_CLOSE, WM_COMMAND, WM_CTLCOLORSTATIC, WM_SETFONT, WM_TIMER, WNDCLASSEXW, WS_BORDER,
    WS_CAPTION, WS_CHILD, WS_EX_DLGMODALFRAME, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
    WS_VSCROLL,
};
use windows::core::{HSTRING, PCWSTR, w};

use crate::catalog_client::{
    self, CatalogPlugin, CatalogResponse, InspectSourceResult, InstallResult, OFFICIAL_CATALOG_URL,
};
use crate::dialogs;

const CLASS: PCWSTR = w!("te.ime.settings.catalog");
const TITLE: &str = "瀏覽官方與已驗證外掛（te-plugin）";
const WM_CATALOG_RESULT: u32 = WM_APP + 2;
const RETRY_TIMER: usize = 1;
const RETRY_MS: u32 = 100;

static REGISTER: Once = Once::new();

thread_local! {
    /// Results that arrived while the dialog state was borrowed, i.e. inside a message box a
    /// handler opened. Dropping one would leave `busy` set (and the dialog refuses to close
    /// while busy); posting it again would starve the message box of input, because posted
    /// messages are retrieved before input. A low-priority timer hands them over instead.
    static PENDING: RefCell<Vec<JobOutput>> = const { RefCell::new(Vec::new()) };
}

const ID_LIST: i32 = 300;
const ID_RELOAD: i32 = 301;
const ID_RESET_URL: i32 = 302;
const ID_INSTALL: i32 = 303;
const ID_THIRD_PARTY: i32 = 304;

enum JobKind {
    LoadCatalog {
        catalog_url: Option<String>,
    },
    Install {
        id: String,
        catalog_url: Option<String>,
        overwrite: bool,
    },
    InspectSource {
        spec: String,
        sha256: Option<String>,
    },
    InstallSource {
        spec: String,
        sha256: String,
        overwrite: bool,
    },
}

enum JobOutput {
    Catalog(Result<CatalogResponse, String>),
    Install(Result<InstallResult, String>),
    InspectSource {
        spec: String,
        result: Result<InspectSourceResult, String>,
    },
}

struct Controls {
    banner: HWND,
    url_edit: HWND,
    btn_reload: HWND,
    btn_reset_url: HWND,
    list: HWND,
    detail: HWND,
    btn_install: HWND,
    source_edit: HWND,
    sha_edit: HWND,
    btn_third_party: HWND,
    feedback: HWND,
    btn_close: HWND,
}

struct DialogState {
    exe: PathBuf,
    ime_dir: PathBuf,
    controls: Controls,
    plugins: Vec<CatalogPlugin>,
    official_catalog: bool,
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
    // SAFETY: `hwnd` is a live control and `text` lives for the call.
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

fn ask_yes_no(owner: HWND, text: &str, warning: bool) -> bool {
    let text = HSTRING::from(text);
    let title = HSTRING::from(TITLE);
    let icon = if warning {
        MB_ICONWARNING
    } else {
        MB_ICONQUESTION
    };
    // SAFETY: `owner` is a live modal window and both strings outlive the call.
    let ans = unsafe { MessageBoxW(Some(owner), &text, &title, MB_YESNO | icon | MB_DEFBUTTON2) };
    ans == IDYES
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

fn effective_catalog_url(controls: &Controls) -> Option<String> {
    let text = get_text(controls.url_edit).trim().to_owned();
    if text.is_empty() || text == OFFICIAL_CATALOG_URL {
        None
    } else {
        Some(text)
    }
}

fn selected_plugin(state: &DialogState) -> Option<&CatalogPlugin> {
    let idx = send(state.controls.list, LB_GETCURSEL, 0, 0);
    if idx == LB_ERR as isize {
        return None;
    }
    usize::try_from(idx).ok().and_then(|i| state.plugins.get(i))
}

fn refresh_selection(state: &DialogState) {
    let c = &state.controls;
    enable_ctrl(c.btn_reload, !state.busy);
    enable_ctrl(c.btn_reset_url, !state.busy);
    enable_ctrl(c.btn_third_party, !state.busy);
    enable_ctrl(c.btn_close, !state.busy);

    if let Some(plugin) = selected_plugin(state) {
        set_text(c.detail, &catalog_client::format_plugin_detail(plugin));
        enable_ctrl(c.btn_install, !state.busy && plugin.supported);
    } else {
        set_text(c.detail, "請從上方清單選擇要檢視或安裝的外掛。");
        enable_ctrl(c.btn_install, false);
    }
}

fn populate_list(state: &mut DialogState) {
    let prev = send(state.controls.list, LB_GETCURSEL, 0, 0);
    send(state.controls.list, LB_RESETCONTENT, 0, 0);
    for plugin in &state.plugins {
        let label = HSTRING::from(catalog_client::format_catalog_row(plugin));
        send(
            state.controls.list,
            LB_ADDSTRING,
            0,
            label.as_ptr() as isize,
        );
    }
    if !state.plugins.is_empty() {
        let idx = usize::try_from(prev)
            .ok()
            .map_or(0, |i| i.min(state.plugins.len() - 1));
        send(state.controls.list, LB_SETCURSEL, idx, 0);
    }
    refresh_selection(state);
}

fn spawn_job(hwnd: HWND, state: &mut DialogState, kind: JobKind, busy_msg: &str) {
    if state.busy {
        return;
    }
    state.busy = true;
    set_text(state.controls.feedback, busy_msg);
    refresh_selection(state);

    let hwnd_raw = hwnd.0 as usize;
    let exe = state.exe.clone();
    let ime_dir = state.ime_dir.clone();

    std::thread::spawn(move || {
        let out = execute_job(&exe, &ime_dir, kind);
        let boxed = Box::into_raw(Box::new(out));
        // SAFETY: `hwnd_raw` is live until `!busy`; `WM_CATALOG_RESULT` reclaims `boxed`.
        let posted = unsafe {
            PostMessageW(
                Some(HWND(hwnd_raw as *mut _)),
                WM_CATALOG_RESULT,
                WPARAM(0),
                LPARAM(boxed as isize),
            )
        };
        if posted.is_err() {
            // SAFETY: receiver unavailable; reclaim `boxed` here.
            unsafe {
                drop(Box::from_raw(boxed));
            }
        }
    });
}

fn execute_job(exe: &Path, ime_dir: &Path, kind: JobKind) -> JobOutput {
    match kind {
        JobKind::LoadCatalog { catalog_url } => {
            let mut args = vec!["catalog", "--json"];
            if let Some(ref url) = catalog_url {
                args.extend(["--catalog", url.as_str()]);
            }
            let res = catalog_client::run_te_plugin(exe, ime_dir, &args)
                .and_then(|raw| catalog_client::parse_catalog_json(&raw));
            JobOutput::Catalog(res)
        }
        JobKind::Install {
            id,
            catalog_url,
            overwrite,
        } => {
            let mut args = vec!["install", id.as_str(), "--json"];
            if let Some(ref url) = catalog_url {
                args.extend(["--catalog", url.as_str()]);
            }
            if overwrite {
                args.push("--overwrite");
            }
            let res = catalog_client::run_te_plugin(exe, ime_dir, &args)
                .and_then(|raw| catalog_client::parse_install_json(&raw));
            JobOutput::Install(res)
        }
        JobKind::InspectSource { spec, sha256 } => {
            let mut args = vec!["inspect-source", spec.as_str(), "--json"];
            if let Some(ref hex) = sha256 {
                args.extend(["--sha256", hex.as_str()]);
            }
            let res = catalog_client::run_te_plugin(exe, ime_dir, &args)
                .and_then(|raw| catalog_client::parse_inspect_source_json(&raw));
            JobOutput::InspectSource { spec, result: res }
        }
        JobKind::InstallSource {
            spec,
            sha256,
            overwrite,
        } => {
            let mut args = vec![
                "install-source",
                spec.as_str(),
                "--sha256",
                sha256.as_str(),
                "--json",
            ];
            if overwrite {
                args.push("--overwrite");
            }
            let res = catalog_client::run_te_plugin(exe, ime_dir, &args)
                .and_then(|raw| catalog_client::parse_install_json(&raw));
            JobOutput::Install(res)
        }
    }
}

fn handle_worker_output(hwnd: HWND, state: &mut DialogState, output: JobOutput) {
    state.busy = false;
    match output {
        JobOutput::Catalog(Ok(cat)) => {
            state.official_catalog = cat.official;
            state.plugins = cat.plugins;
            let source_kind = if cat.official {
                "官方目錄"
            } else {
                "自訂目錄（第三方）"
            };
            let updated = cat.updated.as_deref().unwrap_or("—");
            set_text(
                state.controls.banner,
                &format!(
                    "來源：{source_kind}　｜　平台：{}　｜　更新：{updated}　｜　共 {} 個外掛",
                    cat.target,
                    state.plugins.len()
                ),
            );
            populate_list(state);
            set_text(state.controls.feedback, "目錄載入完成。");
        }
        JobOutput::Catalog(Err(err)) => {
            set_text(state.controls.banner, "載入外掛目錄失敗");
            set_text(state.controls.feedback, &err);
            refresh_selection(state);
            show_box(
                hwnd,
                &format!("無法載入外掛目錄：\n\n{err}"),
                MB_ICONERROR.0,
            );
        }
        JobOutput::Install(Ok(res)) => {
            refresh_selection(state);
            let msg = format!(
                "已安裝外掛「{}」（{}，{}）。\n切換輸入視窗或按外掛頁的「重新整理」後即可使用。",
                res.name, res.id, res.version
            );
            set_text(state.controls.feedback, &msg);
            show_box(hwnd, &msg, MB_ICONINFORMATION.0);
            let catalog_url = effective_catalog_url(&state.controls);
            spawn_job(
                hwnd,
                state,
                JobKind::LoadCatalog { catalog_url },
                "正在重新讀取目錄狀態…",
            );
        }
        JobOutput::Install(Err(err)) => {
            refresh_selection(state);
            set_text(state.controls.feedback, &err);
            show_box(hwnd, &format!("安裝外掛失敗：\n\n{err}"), MB_ICONERROR.0);
        }
        JobOutput::InspectSource {
            spec,
            result: Ok(info),
        } => {
            refresh_selection(state);
            if ask_yes_no(hwnd, &catalog_client::confirm_source_message(&info), true) {
                let sha = info.sha256;
                let overwrite = info.installed;
                spawn_job(
                    hwnd,
                    state,
                    JobKind::InstallSource {
                        spec,
                        sha256: sha,
                        overwrite,
                    },
                    "正在驗證並安裝第三方外掛…",
                );
            } else {
                set_text(state.controls.feedback, "已取消安裝第三方外掛。");
            }
        }
        JobOutput::InspectSource {
            spec: _,
            result: Err(err),
        } => {
            refresh_selection(state);
            set_text(state.controls.feedback, &err);
            show_box(
                hwnd,
                &format!("無法檢視第三方來源：\n\n{err}"),
                MB_ICONERROR.0,
            );
        }
    }
}

fn handle_command(hwnd: HWND, id: i32, notify: u16, cell: &RefCell<DialogState>) {
    if id == ID_LIST && notify as u32 == LBN_SELCHANGE {
        if let Ok(state) = cell.try_borrow() {
            refresh_selection(&state);
        }
        return;
    }

    if id == IDCANCEL.0 {
        if let Ok(mut state) = cell.try_borrow_mut() {
            if !state.busy {
                state.done = true;
            } else {
                set_text(state.controls.feedback, "正在下載或驗證中，請稍候完成…");
            }
        }
        return;
    }

    if id == ID_INSTALL {
        let prompt_data = cell.try_borrow().ok().and_then(|state| {
            if state.busy {
                return None;
            }
            selected_plugin(&state).map(|p| {
                (
                    p.id.clone(),
                    p.installed,
                    p.kind == "program" || p.trust == "third-party",
                    catalog_client::confirm_install_message(p),
                    effective_catalog_url(&state.controls),
                )
            })
        });
        let Some((plugin_id, overwrite, warn, msg, catalog_url)) = prompt_data else {
            return;
        };
        if !ask_yes_no(hwnd, &msg, warn) {
            return;
        }
        if let Ok(mut state) = cell.try_borrow_mut() {
            spawn_job(
                hwnd,
                &mut state,
                JobKind::Install {
                    id: plugin_id,
                    catalog_url,
                    overwrite,
                },
                "正在下載並驗證 SHA-256…",
            );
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
        ID_RESET_URL => {
            set_text(state.controls.url_edit, OFFICIAL_CATALOG_URL);
            spawn_job(
                hwnd,
                &mut state,
                JobKind::LoadCatalog { catalog_url: None },
                "正在載入官方外掛目錄…",
            );
        }
        ID_RELOAD => {
            let catalog_url = effective_catalog_url(&state.controls);
            spawn_job(
                hwnd,
                &mut state,
                JobKind::LoadCatalog { catalog_url },
                "正在連線取得外掛目錄…",
            );
        }
        ID_THIRD_PARTY => {
            let spec = get_text(state.controls.source_edit).trim().to_owned();
            let sha_text = get_text(state.controls.sha_edit).trim().to_owned();
            if spec.is_empty() {
                drop(state);
                show_box(
                    hwnd,
                    "請輸入 github:<owner>/<repo>[@tag] 或 https://...zip 網址。",
                    MB_ICONWARNING.0,
                );
                return;
            }
            let sha = (!sha_text.is_empty()).then_some(sha_text);
            spawn_job(
                hwnd,
                &mut state,
                JobKind::InspectSource { spec, sha256: sha },
                "正在下載並檢視第三方來源外掛…",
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
        // SAFETY: system-owned window background brush handle.
        return LRESULT(unsafe { GetSysColorBrush(COLOR_WINDOW) }.0 as isize);
    }
    if msg == WM_CATALOG_RESULT {
        // SAFETY: allocated by `spawn_job` via `Box::into_raw`.
        let out = unsafe { Box::from_raw(lparam.0 as *mut JobOutput) };
        // SAFETY: `GWLP_USERDATA` holds `&RefCell<DialogState>` while `show` is active.
        let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<DialogState>;
        // SAFETY: `ptr` points to live stack state in `show`.
        let Some(cell) = (unsafe { ptr.as_ref() }) else {
            return LRESULT(0);
        };
        match cell.try_borrow_mut() {
            Ok(mut state) => handle_worker_output(hwnd, &mut state, *out),
            Err(_) => {
                PENDING.with_borrow_mut(|pending| pending.push(*out));
                // SAFETY: a timer on this live window; killed once the results are handled.
                unsafe { SetTimer(Some(hwnd), RETRY_TIMER, RETRY_MS, None) };
            }
        }
        return LRESULT(0);
    }
    if msg == WM_TIMER && wparam.0 == RETRY_TIMER {
        // SAFETY: `GWLP_USERDATA` holds `&RefCell<DialogState>` while `show` is active.
        let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<DialogState>;
        // SAFETY: `ptr` points to live stack state in `show`.
        if let Some(cell) = unsafe { ptr.as_ref() }
            && let Ok(mut state) = cell.try_borrow_mut()
        {
            // SAFETY: the timer set on this window above.
            let _ = unsafe { KillTimer(Some(hwnd), RETRY_TIMER) };
            while let Some(out) =
                PENDING.with_borrow_mut(|pending| (!pending.is_empty()).then(|| pending.remove(0)))
            {
                handle_worker_output(hwnd, &mut state, out);
            }
        }
        return LRESULT(0);
    }
    if msg == WM_CLOSE {
        // SAFETY: `GWLP_USERDATA` holds `&RefCell<DialogState>` while `show` is active.
        let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<DialogState>;
        // SAFETY: `ptr` points to live stack state in `show`.
        if let Some(cell) = unsafe { ptr.as_ref() }
            && let Ok(mut state) = cell.try_borrow_mut()
        {
            if !state.busy {
                state.done = true;
            } else {
                set_text(state.controls.feedback, "正在下載或驗證中，請稍候完成…");
            }
        }
        return LRESULT(0);
    }
    if msg == WM_COMMAND {
        let id = (wparam.0 & 0xffff) as u16 as i32;
        let notify = ((wparam.0 >> 16) & 0xffff) as u16;
        // SAFETY: `GWLP_USERDATA` holds `&RefCell<DialogState>` while `show` is active.
        let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<DialogState>;
        // SAFETY: `ptr` points to live stack state in `show`.
        if let Some(cell) = unsafe { ptr.as_ref() } {
            handle_command(hwnd, id, notify, cell);
            return LRESULT(0);
        }
    }
    // SAFETY: standard fallback for unhandled window messages.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// Shows the modal plugin catalog browser & installer (`te-plugin.exe`).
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
    let width = scale(650, dpi);
    let height = scale(610, dpi);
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
    let cw = 606;

    let banner = ui.add(
        w!("STATIC"),
        "準備連線載入官方外掛目錄…",
        SS_NOPREFIX.0,
        2000,
        [m, 14, cw, 22],
    );

    ui.add(
        w!("STATIC"),
        "目錄網址（預設官方目錄；改為其他 HTTPS 網址時會標為第三方並顯示警語）：",
        SS_NOPREFIX.0,
        2001,
        [m, 40, cw, 18],
    );
    let url_edit = ui.add(
        w!("EDIT"),
        OFFICIAL_CATALOG_URL,
        WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32,
        2002,
        [m, 60, 410, 24],
    );
    let btn_reload = ui.add(
        w!("BUTTON"),
        "載入目錄",
        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
        ID_RELOAD,
        [m + 418, 59, 90, 26],
    );
    let btn_reset_url = ui.add(
        w!("BUTTON"),
        "官方目錄",
        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
        ID_RESET_URL,
        [m + 514, 59, 92, 26],
    );

    let list = ui.add(
        w!("LISTBOX"),
        "",
        WS_TABSTOP.0 | WS_VSCROLL.0 | WS_BORDER.0 | LBS_NOTIFY as u32,
        ID_LIST,
        [m, 94, cw, 156],
    );
    let detail = ui.add(
        w!("STATIC"),
        "請從上方清單選擇要檢視或安裝的外掛。",
        SS_NOPREFIX.0,
        2003,
        [m, 258, cw, 112],
    );
    let btn_install = ui.add(
        w!("BUTTON"),
        "安裝／更新選取外掛",
        WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32,
        ID_INSTALL,
        [m, 376, 168, 28],
    );

    ui.add(
        w!("STATIC"),
        "進階：從 GitHub 或自訂 HTTPS 網址安裝第三方外掛（支援 github:owner/repo[@tag]）：",
        SS_NOPREFIX.0,
        2004,
        [m, 414, cw, 18],
    );
    let source_edit = ui.add(
        w!("EDIT"),
        "",
        WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32,
        2005,
        [m, 434, 344, 24],
    );
    let sha_edit = ui.add(
        w!("EDIT"),
        "",
        WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32,
        2006,
        [m + 352, 434, 254, 24],
    );
    ui.add(
        w!("STATIC"),
        "右欄可填入 64 碼 SHA-256（若 GitHub Release 未附 SHA256SUMS／digest 時必填）",
        SS_NOPREFIX.0,
        2007,
        [m, 462, cw, 18],
    );
    let btn_third_party = ui.add(
        w!("BUTTON"),
        "檢視並安裝第三方外掛…",
        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
        ID_THIRD_PARTY,
        [m, 484, 196, 26],
    );

    let feedback = ui.add(w!("STATIC"), "", SS_NOPREFIX.0, 2008, [m, 518, 504, 34]);
    let btn_close = ui.add(
        w!("BUTTON"),
        "關閉",
        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
        IDCANCEL.0,
        [m + cw - 92, 522, 92, 28],
    );

    let controls = Controls {
        banner,
        url_edit,
        btn_reload,
        btn_reset_url,
        list,
        detail,
        btn_install,
        source_edit,
        sha_edit,
        btn_third_party,
        feedback,
        btn_close,
    };

    let state = RefCell::new(DialogState {
        exe: exe.to_path_buf(),
        ime_dir: ime_dir.to_path_buf(),
        controls,
        plugins: Vec::new(),
        official_catalog: true,
        busy: false,
        done: false,
    });
    refresh_selection(&state.borrow());

    // SAFETY: `state` outlives the modal loop below and is cleared before returning.
    unsafe {
        SetWindowLongPtrW(dialog, GWLP_USERDATA, &raw const state as isize);
        let _ = EnableWindow(owner, false);
        let _ = ShowWindow(dialog, SW_SHOW);
        let _ = SetActiveWindow(dialog);
        spawn_job(
            dialog,
            &mut state.borrow_mut(),
            JobKind::LoadCatalog { catalog_url: None },
            "正在連線取得外掛目錄…",
        );
        let mut msg = MSG::default();
        while !state.borrow().done && GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            if !IsDialogMessageW(dialog, &msg).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        SetWindowLongPtrW(dialog, GWLP_USERDATA, 0);
        let _ = KillTimer(Some(dialog), RETRY_TIMER);
        PENDING.with_borrow_mut(Vec::clear);
        let _ = EnableWindow(owner, true);
        let _ = SetActiveWindow(owner);
        let _ = DestroyWindow(dialog);
    }
}
