//! Modal Win32 dialog for editing the include/exclude rules of Code mode (`code_mode_apps` /
//! `code_mode_exclude_apps`) or game mode (`game_mode_apps` / `game_mode_exclude_apps`),
//! picking `.exe`/`.lnk` programs or visible running windows.

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::Once;

use te_core::CodeModeEntry;
use te_core::code_mode::CodeAppRuleAction;
use te_core::settings::Settings;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{HBRUSH, HFONT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetActiveWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    BS_DEFPUSHBUTTON, BS_PUSHBUTTON, CreateWindowExW, DefWindowProcW, DestroyWindow,
    DispatchMessageW, ES_AUTOHSCROLL, EnumWindows, GWLP_USERDATA, GetMessageW, GetWindowLongPtrW,
    GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, HMENU, IDC_ARROW, IDCANCEL,
    IDOK, IsDialogMessageW, IsWindowVisible, LB_ADDSTRING, LB_ERR, LB_GETCURSEL, LB_RESETCONTENT,
    LB_SETCURSEL, LBN_SELCHANGE, LBS_NOTIFY, LoadCursorW, MB_ICONINFORMATION, MB_OK, MSG,
    MessageBoxW, RegisterClassExW, SW_SHOW, SendMessageW, SetWindowLongPtrW, SetWindowTextW,
    ShowWindow, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_SETFONT,
    WNDCLASSEXW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_EX_DLGMODALFRAME, WS_POPUP, WS_SYSMENU,
    WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};
use windows::core::{BOOL, HSTRING, PCWSTR, PWSTR, w};

use crate::choices::{self, AppList, CodeAppRow};
use crate::dialogs::{self, MenuItem};

const CLASS: PCWSTR = w!("te.ime.settings.code_apps");
static REGISTER: Once = Once::new();

const ID_LIST: i32 = 100;
const ID_FOLLOW: i32 = 101;
const ID_SMART: i32 = 102;
const ID_ENGLISH: i32 = 103;
const ID_EXCLUDE: i32 = 104;
const ID_REMOVE: i32 = 105;
const ID_EDIT: i32 = 106;
const ID_ADD: i32 = 107;
const ID_ADD_EXCLUDE: i32 = 108;
const ID_BROWSE: i32 = 109;
const ID_PICK_WINDOW: i32 = 110;
const ID_VIEW_BUILTIN: i32 = 111;

struct DialogState {
    kind: AppList,
    settings: Settings,
    rows: Vec<CodeAppRow>,
    list: HWND,
    edit: HWND,
    /// The buttons that act on the selected row.
    row_buttons: Vec<HWND>,
    btn_pick: HWND,
    done: bool,
    accepted: bool,
}

fn scale(px: i32, dpi: u32) -> i32 {
    (px * dpi as i32 + 48) / 96
}

fn send(window: HWND, msg: u32, wparam: usize, lparam: isize) -> isize {
    // SAFETY: `window` is a live child control owned by this modal dialog.
    unsafe { SendMessageW(window, msg, Some(WPARAM(wparam)), Some(LPARAM(lparam))) }.0
}

fn control_text(hwnd: HWND) -> String {
    // SAFETY: `hwnd` is a valid EDIT control owned by this thread.
    let len = unsafe { GetWindowTextLengthW(hwnd) };
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; len as usize + 1];
    // SAFETY: buffer is writable for `buf.len()` wide chars.
    let read = unsafe { GetWindowTextW(hwnd, &mut buf) };
    if read <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..read as usize])
}

struct ControlBuilder {
    parent: HWND,
    font: Option<HFONT>,
}

impl ControlBuilder {
    fn add(&self, class: PCWSTR, text: &str, style: u32, id: i32, rect: [i32; 4]) -> HWND {
        let [x, y, w_px, h_px] = rect;
        let text = HSTRING::from(text);
        // SAFETY: valid parent HWND and HMENU control ID cast.
        let ctrl = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                class,
                &text,
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style),
                x,
                y,
                w_px,
                h_px,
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

fn refresh_rows(state: &mut DialogState) {
    let prev = send(state.list, LB_GETCURSEL, 0, 0);
    send(state.list, LB_RESETCONTENT, 0, 0);
    state.rows = state.kind.rows(&state.settings);
    for row in &state.rows {
        let label = HSTRING::from(state.kind.format_row(row));
        send(state.list, LB_ADDSTRING, 0, label.as_ptr() as isize);
    }
    if !state.rows.is_empty() && prev >= 0 {
        let idx = (prev as usize).min(state.rows.len() - 1);
        send(state.list, LB_SETCURSEL, idx, 0);
    }
    update_selection_buttons(state);
}

fn update_selection_buttons(state: &DialogState) {
    let has_sel = send(state.list, LB_GETCURSEL, 0, 0) != LB_ERR as isize;
    for &btn in &state.row_buttons {
        // SAFETY: live child button handles.
        let _ = unsafe { EnableWindow(btn, has_sel) };
    }
}

fn selected_pattern(state: &DialogState) -> Option<String> {
    let index = send(state.list, LB_GETCURSEL, 0, 0);
    usize::try_from(index)
        .ok()
        .and_then(|i| state.rows.get(i))
        .map(|row| row.pattern.clone())
}

fn visible_window_exes() -> Vec<(String, String)> {
    struct Collector {
        own_pid: u32,
        entries: Vec<(String, String)>,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: `lparam` points to `Collector` alive for the duration of `EnumWindows`.
        let collector = unsafe { &mut *(lparam.0 as *mut Collector) };
        // SAFETY: `hwnd` is a window handle enumerated by `EnumWindows`.
        if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
            return BOOL(1);
        }
        // SAFETY: `hwnd` is a live window handle.
        let len = unsafe { GetWindowTextLengthW(hwnd) };
        if len <= 0 {
            return BOOL(1);
        }
        let mut pid = 0u32;
        // SAFETY: `hwnd` is valid and `pid` is writable for one `u32`.
        unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
        if pid == 0 || pid == collector.own_pid {
            return BOOL(1);
        }
        // SAFETY: querying process image name only; handle is closed immediately below.
        let Ok(proc_handle) =
            (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) })
        else {
            return BOOL(1);
        };
        let mut exe_buf = vec![0u16; 1024];
        let mut size = exe_buf.len() as u32;
        // SAFETY: `proc_handle` is valid and `exe_buf` is writable for `size` UTF-16 units.
        let query = unsafe {
            QueryFullProcessImageNameW(
                proc_handle,
                PROCESS_NAME_WIN32,
                PWSTR(exe_buf.as_mut_ptr()),
                &mut size,
            )
        };
        // SAFETY: `proc_handle` was returned by `OpenProcess` above and is closed once.
        let _ = unsafe { CloseHandle(proc_handle) };
        if query.is_err() || size == 0 {
            return BOOL(1);
        }
        let exe_path = PathBuf::from(String::from_utf16_lossy(&exe_buf[..size as usize]));
        let Some(exe) = exe_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
        else {
            return BOOL(1);
        };
        if collector
            .entries
            .iter()
            .any(|(_, existing)| existing.eq_ignore_ascii_case(&exe))
        {
            return BOOL(1);
        }
        let mut title_buf = vec![0u16; (len as usize + 1).min(256)];
        // SAFETY: `title_buf` is writable for its slice length.
        let title_len = unsafe { GetWindowTextW(hwnd, &mut title_buf) };
        let title = if title_len > 0 {
            String::from_utf16_lossy(&title_buf[..title_len as usize])
        } else {
            exe.clone()
        };
        collector.entries.push((title, exe));
        BOOL(if collector.entries.len() < 30 { 1 } else { 0 })
    }

    let mut collector = Collector {
        own_pid: std::process::id(),
        entries: Vec::new(),
    };
    // SAFETY: `collector` lives for the synchronous `EnumWindows` call.
    let _ = unsafe { EnumWindows(Some(enum_proc), LPARAM(&raw mut collector as isize)) };
    collector.entries
}

fn handle_command(hwnd: HWND, id: i32, notify: u16, cell: &RefCell<DialogState>) {
    if id == ID_LIST && notify as u32 == LBN_SELCHANGE {
        if let Ok(state) = cell.try_borrow() {
            update_selection_buttons(&state);
        }
        return;
    }
    match id {
        ID_BROWSE => {
            let Some(path) = dialogs::open_program_path(hwnd) else {
                return;
            };
            let Some(exe) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
                return;
            };
            if let Ok(mut state) = cell.try_borrow_mut()
                && include(&mut state, &exe)
            {
                refresh_rows(&mut state);
            }
        }
        ID_PICK_WINDOW => {
            let Ok((btn_pick, kind)) = cell.try_borrow().map(|state| (state.btn_pick, state.kind))
            else {
                return;
            };
            let windows = visible_window_exes();
            if windows.is_empty() {
                let text = HSTRING::from("沒有其他開啟的視窗");
                let title = HSTRING::from(kind.title());
                // SAFETY: live modal dialog owner.
                unsafe {
                    MessageBoxW(Some(hwnd), &text, &title, MB_OK | MB_ICONINFORMATION);
                }
                return;
            }
            let items: Vec<Option<MenuItem>> = windows
                .iter()
                .enumerate()
                .map(|(i, (title, exe))| {
                    Some(MenuItem {
                        id: (i + 1) as u32,
                        text: format!("{title}（{exe}）"),
                        enabled: true,
                    })
                })
                .collect();
            if let Some(chosen) = dialogs::menu(hwnd, btn_pick, &items)
                && let Some((_, exe)) = windows.get((chosen - 1) as usize)
                && let Ok(mut state) = cell.try_borrow_mut()
                && include(&mut state, exe)
            {
                refresh_rows(&mut state);
            }
        }
        ID_VIEW_BUILTIN => {
            let Ok(kind) = cell.try_borrow().map(|state| state.kind) else {
                return;
            };
            let text = HSTRING::from(kind.builtin_text());
            let title = HSTRING::from(kind.title());
            // SAFETY: live modal dialog owner.
            unsafe {
                MessageBoxW(Some(hwnd), &text, &title, MB_OK | MB_ICONINFORMATION);
            }
        }
        x => {
            let Ok(mut state) = cell.try_borrow_mut() else {
                return;
            };
            match x {
                _ if x == IDOK.0 => {
                    state.accepted = true;
                    state.done = true;
                }
                _ if x == IDCANCEL.0 => {
                    state.accepted = false;
                    state.done = true;
                }
                ID_FOLLOW | ID_SMART | ID_ENGLISH | ID_EXCLUDE | ID_REMOVE => {
                    let Some(pattern) = selected_pattern(&state) else {
                        return;
                    };
                    let action = match id {
                        ID_FOLLOW => CodeAppRuleAction::Include(None),
                        ID_SMART => CodeAppRuleAction::Include(Some(CodeModeEntry::Smart)),
                        ID_ENGLISH => CodeAppRuleAction::Include(Some(CodeModeEntry::English)),
                        ID_EXCLUDE => CodeAppRuleAction::Exclude,
                        _ => CodeAppRuleAction::Clear,
                    };
                    let kind = state.kind;
                    if kind.apply(&mut state.settings, &pattern, action) {
                        refresh_rows(&mut state);
                    }
                }
                ID_ADD | ID_ADD_EXCLUDE => {
                    let text = control_text(state.edit);
                    let action = if id == ID_ADD_EXCLUDE {
                        CodeAppRuleAction::Exclude
                    } else {
                        CodeAppRuleAction::Include(None)
                    };
                    let kind = state.kind;
                    if kind.apply(&mut state.settings, &text, action) {
                        // SAFETY: live EDIT child control.
                        let _ = unsafe { SetWindowTextW(state.edit, w!("")) };
                        refresh_rows(&mut state);
                    }
                }
                _ => {}
            }
        }
    }
}

fn include(state: &mut DialogState, app: &str) -> bool {
    let kind = state.kind;
    kind.apply(&mut state.settings, app, CodeAppRuleAction::Include(None))
}

unsafe extern "system" fn dialog_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_CLOSE {
        // SAFETY: `GWLP_USERDATA` holds `&RefCell<DialogState>` while `show` is active.
        let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<DialogState>;
        // SAFETY: `ptr` is null or points to the live `RefCell<DialogState>` on `show`'s stack.
        if let Some(cell) = unsafe { ptr.as_ref() }
            && let Ok(mut st) = cell.try_borrow_mut()
        {
            st.accepted = false;
            st.done = true;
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

/// Shows a modal dialog to manage the application rules of `kind`. Returns `true` when the user
/// accepts changes; a rule of one mode may have removed one of the other's, so both lists of
/// both modes are copied back.
pub fn show(owner: HWND, font: Option<HFONT>, settings: &mut Settings, kind: AppList) -> bool {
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
    let s = |px| scale(px, dpi);
    let width = s(520);
    let height = s(400);
    let (x, y) = dialogs::place_over(owner, width, height);
    let title = HSTRING::from(kind.title());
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
        return false;
    };

    let ui = ControlBuilder {
        parent: dialog,
        font,
    };
    let m = s(12);
    let list_w = s(370);
    let list_h = s(200);
    let list = ui.add(
        w!("LISTBOX"),
        "",
        WS_TABSTOP.0 | WS_VSCROLL.0 | WS_BORDER.0 | LBS_NOTIFY as u32,
        ID_LIST,
        [m, m, list_w, list_h],
    );
    let rx = m + list_w + s(8);
    let rw = s(108);
    let rh = s(26);
    // Game mode has no starting mode to pick: a row is used or not.
    let (row_actions, exclude_label): (&[(&str, i32)], &str) = match kind {
        AppList::Code => (
            &[
                ("預設", ID_FOLLOW),
                ("智慧注音", ID_SMART),
                ("英文", ID_ENGLISH),
                ("排除", ID_EXCLUDE),
            ],
            "排除",
        ),
        AppList::Game => (&[("使用", ID_FOLLOW), ("不使用", ID_EXCLUDE)], "不使用"),
    };
    let mut row_buttons: Vec<HWND> = row_actions
        .iter()
        .zip(0..)
        .map(|(&(label, id), i)| {
            ui.add(
                w!("BUTTON"),
                label,
                WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
                id,
                [rx, m + s(32 * i), rw, rh],
            )
        })
        .collect();
    let remove_y = m + s(32 * row_actions.len() as i32 + 6);
    row_buttons.push(ui.add(
        w!("BUTTON"),
        "移除",
        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
        ID_REMOVE,
        [rx, remove_y, rw, rh],
    ));

    let y_edit = m + list_h + s(10);
    let edit_w = s(310);
    let edit = ui.add(
        w!("EDIT"),
        "",
        WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32,
        ID_EDIT,
        [m, y_edit, edit_w, s(24)],
    );
    dialogs::set_cue(edit, "執行檔名稱，可用 *");
    ui.add(
        w!("BUTTON"),
        "加入",
        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
        ID_ADD,
        [m + edit_w + s(8), y_edit, s(80), s(24)],
    );
    ui.add(
        w!("BUTTON"),
        exclude_label,
        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
        ID_ADD_EXCLUDE,
        [m + edit_w + s(96), y_edit, s(80), s(24)],
    );

    let y_tools = y_edit + s(34);
    ui.add(
        w!("BUTTON"),
        "瀏覽…",
        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
        ID_BROWSE,
        [m, y_tools, s(110), rh],
    );
    let btn_pick = ui.add(
        w!("BUTTON"),
        "從視窗選擇…",
        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
        ID_PICK_WINDOW,
        [m + s(118), y_tools, s(155), rh],
    );
    ui.add(
        w!("BUTTON"),
        "內建清單…",
        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
        ID_VIEW_BUILTIN,
        [m + s(281), y_tools, s(130), rh],
    );

    let y_footer = y_tools + s(46);
    ui.add(
        w!("BUTTON"),
        choices::OK,
        WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32,
        IDOK.0,
        [width - m - s(180), y_footer, s(84), rh],
    );
    ui.add(
        w!("BUTTON"),
        choices::CANCEL,
        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
        IDCANCEL.0,
        [width - m - s(88), y_footer, s(84), rh],
    );

    let state = RefCell::new(DialogState {
        kind,
        settings: settings.clone(),
        rows: Vec::new(),
        list,
        edit,
        row_buttons,
        btn_pick,
        done: false,
        accepted: false,
    });
    refresh_rows(&mut state.borrow_mut());

    // SAFETY: `state` outlives the modal loop below and is cleared before returning.
    unsafe {
        SetWindowLongPtrW(dialog, GWLP_USERDATA, &raw const state as isize);
        let _ = EnableWindow(owner, false);
        let _ = ShowWindow(dialog, SW_SHOW);
        let _ = SetActiveWindow(dialog);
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

    let final_state = state.into_inner();
    if final_state.accepted {
        settings.code_mode_apps = final_state.settings.code_mode_apps;
        settings.code_mode_exclude_apps = final_state.settings.code_mode_exclude_apps;
        settings.game_mode_apps = final_state.settings.game_mode_apps;
        settings.game_mode_exclude_apps = final_state.settings.game_mode_exclude_apps;
        return true;
    }
    false
}
