//! Modal Win32 dialog for editing the include/exclude rules of Code mode (`code_mode_apps` /
//! `code_mode_exclude_apps`) or game mode (`game_mode_apps` / `game_mode_exclude_apps`),
//! picking `.exe`/`.lnk` programs or visible running windows.

use std::cell::RefCell;
use std::path::PathBuf;

use te_core::CodeModeEntry;
use te_core::code_mode::CodeAppRuleAction;
use te_core::settings::Settings;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::HFONT;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BS_DEFPUSHBUTTON, BS_PUSHBUTTON, ES_AUTOHSCROLL, EnumWindows, GetWindowTextLengthW,
    GetWindowTextW, GetWindowThreadProcessId, IDCANCEL, IDOK, IsWindowVisible, LB_ADDSTRING,
    LB_ERR, LB_GETCURSEL, LB_RESETCONTENT, LB_SETCURSEL, LBN_SELCHANGE, LBS_NOINTEGRALHEIGHT,
    LBS_NOTIFY, MB_ICONINFORMATION, MB_ICONWARNING, WM_CLOSE, WM_COMMAND, WS_BORDER, WS_TABSTOP,
    WS_VSCROLL,
};
use windows::core::{BOOL, HSTRING, PCWSTR, PWSTR, w};

use crate::choices::{self, AppList, CodeAppRow};
use crate::controls::{enable, send, set_text, text};
use crate::dialogs::{self, MenuItem};
use crate::focus;
use crate::modal::{
    self, BUTTON_HEIGHT, BUTTON_WIDTH, FIELD_DROP, FIELD_HEIGHT, GAP, MARGIN, Modal,
};

const CLASS: PCWSTR = w!("te.ime.settings.code_apps");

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
        enable(btn, has_sel);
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
                modal::tell(hwnd, kind.title(), "沒有其他開啟的視窗", MB_ICONINFORMATION);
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
            modal::tell(hwnd, kind.title(), &kind.builtin_text(), MB_ICONINFORMATION);
        }
        ID_ADD | ID_ADD_EXCLUDE => add_typed(hwnd, id == ID_ADD_EXCLUDE, cell),
        _ => {
            let Ok(mut state) = cell.try_borrow_mut() else {
                return;
            };
            match id {
                _ if id == IDOK.0 => {
                    // Enter on a name typed but not added yet; the button itself has the focus.
                    if focus::current(hwnd) == Some(state.edit) && !text(state.edit).is_empty() {
                        drop(state);
                        add_typed(hwnd, false, cell);
                        return;
                    }
                    state.accepted = true;
                    state.done = true;
                }
                _ if id == IDCANCEL.0 => {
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
                        // Without a row left its buttons are disabled, the one just pressed too.
                        focus::restore(hwnd);
                    }
                }
                _ => {}
            }
        }
    }
}

/// Adds a rule for the name in the edit box.
fn add_typed(hwnd: HWND, exclude: bool, cell: &RefCell<DialogState>) {
    let Ok(mut state) = cell.try_borrow_mut() else {
        return;
    };
    let action = if exclude {
        CodeAppRuleAction::Exclude
    } else {
        CodeAppRuleAction::Include(None)
    };
    let (kind, edit) = (state.kind, state.edit);
    let name = text(edit);
    if kind.apply(&mut state.settings, &name, action) {
        set_text(edit, "");
        refresh_rows(&mut state);
    } else {
        // The message box sends messages here while it is up.
        drop(state);
        let problem = if name.trim().is_empty() {
            "請輸入執行檔名稱"
        } else {
            "執行檔名稱不正確"
        };
        modal::tell(hwnd, kind.title(), problem, MB_ICONWARNING);
        focus::set(edit);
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
    if msg == WM_CLOSE || msg == WM_COMMAND {
        let (id, notify) = if msg == WM_CLOSE {
            (IDCANCEL.0, 0)
        } else {
            (
                (wparam.0 & 0xffff) as u16 as i32,
                (wparam.0 >> 16 & 0xffff) as u16,
            )
        };
        // SAFETY: `show` runs this dialog with a `RefCell<DialogState>`.
        if let Some(cell) = unsafe { modal::state(hwnd) } {
            handle_command(hwnd, id, notify, cell);
            return LRESULT(0);
        }
    }
    modal::default_proc(hwnd, msg, wparam, lparam)
}

/// Shows a modal dialog to manage the application rules of `kind`. Returns `true` when the user
/// accepts changes; a rule of one mode may have removed one of the other's, so both lists of
/// both modes are copied back.
pub fn show(owner: HWND, font: Option<HFONT>, settings: &mut Settings, kind: AppList) -> bool {
    const WIDTH: i32 = 520;
    const LIST: [i32; 2] = [390, 200];
    const SIDE: i32 = MARGIN + LIST[0] + GAP;
    const SIDE_WIDTH: i32 = WIDTH - LIST[0] - GAP;
    const ADD_TOP: i32 = MARGIN + LIST[1] + 10;
    const TOOLS_TOP: i32 = ADD_TOP + BUTTON_HEIGHT + GAP;
    const FOOTER_TOP: i32 = TOOLS_TOP + BUTTON_HEIGHT + MARGIN;
    const HEIGHT: i32 = FOOTER_TOP + BUTTON_HEIGHT + MARGIN;
    const RIGHT: i32 = MARGIN + WIDTH - BUTTON_WIDTH;

    let Some(mut ui) = Modal::new(
        owner,
        font,
        CLASS,
        Some(dialog_proc),
        kind.title(),
        [WIDTH + 2 * MARGIN, HEIGHT],
    ) else {
        return false;
    };
    let button = |ui: &Modal, label: &str, id: i32, rect: [i32; 4]| {
        let style = if id == IDOK.0 {
            BS_DEFPUSHBUTTON
        } else {
            BS_PUSHBUTTON
        };
        ui.add(w!("BUTTON"), label, WS_TABSTOP.0 | style as u32, id, rect)
    };

    let list = ui.add(
        w!("LISTBOX"),
        "",
        WS_TABSTOP.0 | WS_VSCROLL.0 | WS_BORDER.0 | LBS_NOTIFY as u32 | LBS_NOINTEGRALHEIGHT as u32,
        ID_LIST,
        [MARGIN, MARGIN, LIST[0], LIST[1]],
    );
    ui.name(list, kind.title());
    // Game mode has no starting mode to pick: a row is used or not.
    let (row_actions, exclude_label): (&[(&str, i32)], &str) = match kind {
        AppList::Code => (
            &[
                ("預設(&D)", ID_FOLLOW),
                ("智慧注音(&S)", ID_SMART),
                ("英文(&E)", ID_ENGLISH),
                ("排除(&X)", ID_EXCLUDE),
            ],
            "排除(&N)",
        ),
        AppList::Game => (
            &[("使用(&D)", ID_FOLLOW), ("不使用(&X)", ID_EXCLUDE)],
            "不使用(&N)",
        ),
    };
    let mut row_buttons: Vec<HWND> = row_actions
        .iter()
        .zip(0..)
        .map(|(&(label, id), i)| {
            let top = MARGIN + (BUTTON_HEIGHT + 6) * i;
            button(&ui, label, id, [SIDE, top, SIDE_WIDTH, BUTTON_HEIGHT])
        })
        .collect();
    row_buttons.push(button(
        &ui,
        "移除(&R)",
        ID_REMOVE,
        [
            SIDE,
            MARGIN + LIST[1] - BUTTON_HEIGHT,
            SIDE_WIDTH,
            BUTTON_HEIGHT,
        ],
    ));

    let edit = ui.add(
        w!("EDIT"),
        "",
        WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32,
        ID_EDIT,
        [
            MARGIN,
            ADD_TOP + FIELD_DROP,
            WIDTH - 2 * (BUTTON_WIDTH + GAP),
            FIELD_HEIGHT,
        ],
    );
    dialogs::set_cue(edit, "執行檔名稱，可用 *");
    ui.name(edit, "執行檔名稱");
    for (label, id, left) in [
        ("加入(&A)", ID_ADD, RIGHT - BUTTON_WIDTH - GAP),
        (exclude_label, ID_ADD_EXCLUDE, RIGHT),
    ] {
        button(&ui, label, id, [left, ADD_TOP, BUTTON_WIDTH, BUTTON_HEIGHT]);
    }

    button(
        &ui,
        "瀏覽(&B)…",
        ID_BROWSE,
        [MARGIN, TOOLS_TOP, 100, BUTTON_HEIGHT],
    );
    let btn_pick = button(
        &ui,
        "從視窗選擇(&W)…",
        ID_PICK_WINDOW,
        [MARGIN + 100 + GAP, TOOLS_TOP, 140, BUTTON_HEIGHT],
    );
    button(
        &ui,
        "內建清單(&L)…",
        ID_VIEW_BUILTIN,
        [MARGIN + 240 + 2 * GAP, TOOLS_TOP, 130, BUTTON_HEIGHT],
    );

    for (label, id, left) in [
        (choices::OK, IDOK.0, RIGHT - BUTTON_WIDTH - GAP),
        (choices::CANCEL, IDCANCEL.0, RIGHT),
    ] {
        button(
            &ui,
            label,
            id,
            [left, FOOTER_TOP, BUTTON_WIDTH, BUTTON_HEIGHT],
        );
    }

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
    let first = if state.borrow().rows.is_empty() {
        edit
    } else {
        list
    };
    ui.run(&state, Some(first), || {}, |state| state.done);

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
