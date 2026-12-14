//! The window: standard Win32 controls placed in code instead of a dialog resource, scaled to
//! the DPI of the monitor it is on, with dialog keyboard handling from `IsDialogMessageW`
//! (Tab, Alt+mnemonic, Enter for 確定, Esc for 取消). The settings sit in a panel that scrolls
//! when the window would be taller than the screen's work area; the footer buttons stay below it.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::path::{Path, PathBuf};

use te_core::plugins::{self, PLUGINS_DIR};
use te_core::punctuation::MARKS;
use te_core::user_dict::{self, LEARNED_DIR};
use te_core::{Platform, Settings, SettingsFile};
use windows::Win32::Foundation::{
    COLORREF, ERROR_ALREADY_EXISTS, GetLastError, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT,
    WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, COLOR_3DFACE, COLOR_GRAYTEXT, COLOR_WINDOW, COLOR_WINDOWTEXT, CreateFontIndirectW,
    DeleteObject, EndPaint, FW_BOLD, FillRect, GetMonitorInfoW, GetSysColor, GetSysColorBrush,
    HBRUSH, HDC, HFONT, HGDIOBJ, HMONITOR, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MapWindowPoints, MonitorFromRect, MonitorFromWindow, PAINTSTRUCT, SetBkColor, SetTextColor,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemServices::{SS_CENTERIMAGE, SS_NOPREFIX};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Controls::{
    BST_CHECKED, BST_UNCHECKED, ICC_STANDARD_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx,
    SetScrollInfo,
};
use windows::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, GetDpiForWindow, GetSystemMetricsForDpi, SystemParametersInfoForDpi,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, GetFocus, SetFocus};
use windows::Win32::UI::Shell::{
    DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, BM_SETCHECK, BN_CLICKED, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON, BS_PUSHBUTTON,
    CB_ADDSTRING, CB_GETCURSEL, CB_GETDROPPEDSTATE, CB_RESETCONTENT, CB_SETCURSEL, CBN_SELCHANGE,
    CBS_DROPDOWNLIST, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow,
    DispatchMessageW, FindWindowW, GetClientRect, GetDlgCtrlID, GetMessageW, GetParent,
    GetScrollInfo, GetSystemMetrics, GetWindowRect, HICON, HMENU, IDC_ARROW, IDYES, IMAGE_ICON,
    IsChild, IsDialogMessageW, LR_DEFAULTCOLOR, LoadCursorW, LoadIconW, LoadImageW, MB_DEFBUTTON2,
    MB_ICONERROR, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MB_YESNO, MESSAGEBOX_STYLE, MSG,
    MessageBoxW, MoveWindow, NONCLIENTMETRICSW, PostQuitMessage, RegisterClassExW, SB_BOTTOM,
    SB_LINEDOWN, SB_LINEUP, SB_PAGEDOWN, SB_PAGEUP, SB_THUMBPOSITION, SB_THUMBTRACK, SB_TOP,
    SB_VERT, SCROLLINFO, SIF_ALL, SIF_PAGE, SIF_POS, SIF_RANGE, SM_CXSMICON, SM_CXVSCROLL,
    SM_CYSMICON, SPI_GETNONCLIENTMETRICS, SPI_GETWHEELSCROLLLINES, SW_ERASE, SW_INVALIDATE,
    SW_RESTORE, SW_SCROLLCHILDREN, SW_SHOWNORMAL, SWP_NOACTIVATE, SWP_NOZORDER, ScrollWindowEx,
    SendMessageW, SetForegroundWindow, SetWindowPos, ShowWindow, SystemParametersInfoW,
    TranslateMessage, WA_INACTIVE, WINDOW_EX_STYLE, WINDOW_STYLE, WM_ACTIVATE, WM_COMMAND,
    WM_CTLCOLORBTN, WM_CTLCOLORSTATIC, WM_DESTROY, WM_DPICHANGED, WM_KEYFIRST, WM_KEYLAST,
    WM_MOUSEWHEEL, WM_NCDESTROY, WM_PAINT, WM_SETFONT, WM_VSCROLL, WNDCLASSEXW, WS_CAPTION,
    WS_CHILD, WS_CLIPCHILDREN, WS_DISABLED, WS_EX_CONTROLPARENT, WS_MINIMIZEBOX, WS_OVERLAPPED,
    WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};
use windows::core::{HSTRING, PCWSTR, w};

use crate::choices::{self, Action, PluginCheck, ROWS, Row, Value};
use crate::file;

const CLASS: PCWSTR = w!("te.ime.settings");
const PANEL_CLASS: PCWSTR = w!("te.ime.settings.panel");
const MUTEX: PCWSTR = w!("Local\\te.ime.settings");
/// MAKEINTRESOURCE(1): the icon group build.rs links in.
const ICON: PCWSTR = PCWSTR(std::ptr::without_provenance(1));

/// `IsDialogMessageW` sends IDOK for Enter and IDCANCEL for Esc.
const ID_OK: u16 = 1;
const ID_CANCEL: u16 = 2;
const ID_APPLY: u16 = 100;
const ID_OPEN_FILE: u16 = 101;
const ID_NOTE: u16 = 102;
const ID_OPEN_PLUGINS: u16 = 103;
const ID_PLUGINS_NOTE: u16 = 104;
const ID_MARKS_NOTE: u16 = 105;
/// Row `i` of `ROWS` has the control ID `ID_ROW + i`.
const ID_ROW: u16 = 200;
/// The check box of plugin `i` has the control ID `ID_PLUGIN + i`.
const ID_PLUGIN: u16 = 400;
/// The check box of punctuation mark `i` has the control ID `ID_MARK + i`.
const ID_MARK: u16 = 600;
/// Further plugins are turned on and off in the settings file, keeping the page short.
const MAX_PLUGINS_SHOWN: usize = 12;

const STYLE: WINDOW_STYLE =
    WINDOW_STYLE(WS_OVERLAPPED.0 | WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0);
const EX_STYLE: WINDOW_EX_STYLE = WS_EX_CONTROLPARENT;

// Layout in pixels at 96 DPI.
const MARGIN: i32 = 20;
const LABEL_WIDTH: i32 = 196;
const GAP: i32 = 12;
const FIELD_WIDTH: i32 = 244;
const CONTENT_WIDTH: i32 = LABEL_WIDTH + GAP + FIELD_WIDTH;
const HEADING_HEIGHT: i32 = 30;
const SECTION_GAP: i32 = 12;
const ROW_HEIGHT: i32 = 32;
/// Height of a drop-down list when open.
const LIST_HEIGHT: i32 = 240;
const NOTE_GAP: i32 = 10;
const NOTE_HEIGHT: i32 = 36;
/// The marks' check boxes fill rows of this many, each a mark wide.
const MARK_COLUMNS: usize = 7;
const MARK_HEIGHT: i32 = 26;
const FOOTER_HEIGHT: i32 = 52;
/// The settings panel never shrinks below this many rows, however short the work area.
const MIN_ROWS_SHOWN: i32 = 4;
const BUTTON_HEIGHT: i32 = 28;
const BUTTON_WIDTH: i32 = 84;
const WIDE_BUTTON_WIDTH: i32 = 120;
/// Buttons among the settings, which have longer labels than those of the footer.
const ROW_BUTTON_WIDTH: i32 = 160;
const BUTTON_GAP: i32 = 8;

fn scale(value: i32, dpi: u32) -> i32 {
    value * i32::try_from(dpi).unwrap_or(96) / 96
}

/// The client height for `content` above the footer, within `available` (the work area less
/// the window frame) but never below `minimum`; content taller than what is left scrolls.
fn client_height(content: i32, footer: i32, available: Option<i32>, minimum: i32) -> i32 {
    let wanted = content + footer;
    available.map_or(wanted, |available| wanted.min(available.max(minimum)))
}

/// `top` moved up as far as needed for a window `height` tall to end within `area`, but not
/// above it.
fn kept_within(top: i32, height: i32, area: Option<RECT>) -> i32 {
    area.map_or(top, |area| top.min(area.bottom - height).max(area.top))
}

/// The work area of `monitor`.
fn work_area(monitor: HMONITOR) -> Option<RECT> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: a writable structure with its size set; a monitor the system just returned.
    let found = unsafe { GetMonitorInfoW(monitor, &mut info) };
    found.as_bool().then_some(info.rcWork)
}

/// The pixels to scroll for `delta` more wheel rotation at `step` pixels per notch (120), and
/// the rotation left over in 1/120 px: high-resolution wheels and touchpads report a fraction
/// of a notch at a time. Turning the other way drops what was left.
fn wheel_pixels(rest: i32, delta: i32, step: i32) -> (i32, i32) {
    let rest = if rest.signum() * delta.signum() < 0 {
        0
    } else {
        rest
    };
    let total = rest.saturating_add(delta.saturating_mul(step));
    (total / 120, total % 120)
}

struct Field {
    row: Row,
    /// The text before a drop-down list.
    label: Option<HWND>,
    control: HWND,
    /// What each entry of a drop-down list sets, in list order.
    values: Vec<Value>,
}

struct Fonts {
    text: HFONT,
    heading: HFONT,
}

impl Fonts {
    /// The system's message font at `dpi`, and a larger bold one for section headings.
    fn new(dpi: u32) -> Self {
        let mut metrics = NONCLIENTMETRICSW {
            cbSize: size_of::<NONCLIENTMETRICSW>() as u32,
            ..Default::default()
        };
        // SAFETY: the structure is writable and its size is set. On failure the zeroed font
        // description gives the default font.
        let _ = unsafe {
            SystemParametersInfoForDpi(
                SPI_GETNONCLIENTMETRICS.0,
                metrics.cbSize,
                Some((&raw mut metrics).cast()),
                0,
                dpi,
            )
        };
        let mut heading = metrics.lfMessageFont;
        heading.lfWeight = FW_BOLD.0 as i32;
        heading.lfHeight = heading.lfHeight * 6 / 5;
        // SAFETY: complete font descriptions; the fonts are deleted in `drop`.
        unsafe {
            Self {
                text: CreateFontIndirectW(&metrics.lfMessageFont),
                heading: CreateFontIndirectW(&heading),
            }
        }
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        // SAFETY: fonts created in `new`, no longer selected into any control by now.
        unsafe {
            let _ = DeleteObject(HGDIOBJ(self.text.0));
            let _ = DeleteObject(HGDIOBJ(self.heading.0));
        }
    }
}

struct App {
    window: HWND,
    /// Holds every control above the footer and scrolls them.
    panel: HWND,
    file: SettingsFile,
    fields: Vec<Field>,
    /// Each punctuation mark's key and check box.
    marks: Vec<(char, HWND)>,
    plugins_heading: HWND,
    plugins: Vec<(PluginCheck, HWND)>,
    /// Shown when no plugin is installed, or more than the window lists.
    plugins_note: Option<HWND>,
    open_plugins: HWND,
    note: HWND,
    open_file: HWND,
    ok: HWND,
    cancel: HWND,
    apply: HWND,
    fonts: Option<Fonts>,
    /// The controls differ from the file.
    dirty: bool,
}

enum Outcome {
    Stay,
    Close,
    Failed(String),
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    /// Wheel rotation not scrolled yet, in 1/120 px (`wheel_pixels`).
    static WHEEL_REST: Cell<i32> = const { Cell::new(0) };
}

/// Runs `body` on the app unless it is already in use further up the stack: a message sent
/// meanwhile (a size change during layout, painting under a message box) gets the default
/// handling instead.
fn with_app<T>(body: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|app| {
        let mut app = app.try_borrow_mut().ok()?;
        app.as_mut().map(body)
    })
}

fn send(window: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    // SAFETY: messages to this thread's own controls with by-value arguments, or pointers that
    // outlive the call.
    unsafe { SendMessageW(window, message, Some(WPARAM(wparam)), Some(LPARAM(lparam))) }.0
}

fn child(parent: HWND, class: PCWSTR, text: &str, style: u32, id: u16) -> HWND {
    let text = HSTRING::from(text);
    // SAFETY: a child of our own window; the system class and the text outlive the call.
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class,
            &text,
            WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | style),
            0,
            0,
            0,
            0,
            Some(parent),
            Some(HMENU(usize::from(id) as *mut c_void)),
            None,
            None,
        )
    }
    .unwrap_or_default()
}

/// The scrolling panel; `IsDialogMessageW` still moves through its controls, as it is a
/// control parent.
fn create_panel(parent: HWND) -> HWND {
    // SAFETY: a child of our own window, of the class `run` registers.
    unsafe {
        CreateWindowExW(
            WS_EX_CONTROLPARENT,
            PANEL_CLASS,
            PCWSTR::null(),
            WS_CHILD | WS_VISIBLE | WS_VSCROLL | WS_CLIPCHILDREN,
            0,
            0,
            0,
            0,
            Some(parent),
            None,
            None,
            None,
        )
    }
    .unwrap_or_default()
}

fn message(owner: HWND, text: &str, style: MESSAGEBOX_STYLE) -> bool {
    let text = HSTRING::from(text);
    let title = HSTRING::from(choices::TITLE);
    // SAFETY: the strings outlive the modal call.
    unsafe { MessageBoxW(Some(owner), &text, &title, style) == IDYES }
}

fn show_error(owner: HWND, text: &str) {
    message(owner, text, MB_OK | MB_ICONERROR);
}

/// Lets text services in app containers read the te.ime folder and everything in it
/// (docs/adr/0026-forgetting-and-the-shared-folder.md); folders made by earlier versions only
/// shared the learned words. Applications outside app containers read it either way.
fn share_folder(dir: &Path) {
    if dir.is_dir() {
        let _ = crate::acl::allow_app_containers(dir, true);
    }
}

impl App {
    fn create(window: HWND) -> Self {
        let panel = create_panel(window);
        let mut fields = Vec::new();
        let mut marks = Vec::new();
        for (index, row) in ROWS.iter().enumerate() {
            let id = ID_ROW + index as u16;
            let field = match *row {
                Row::Heading(text) => Field {
                    row: *row,
                    label: None,
                    control: child(
                        panel,
                        w!("STATIC"),
                        text,
                        SS_NOPREFIX.0 | SS_CENTERIMAGE.0,
                        0,
                    ),
                    values: Vec::new(),
                },
                Row::List(text, _) => Field {
                    row: *row,
                    label: Some(child(panel, w!("STATIC"), text, SS_CENTERIMAGE.0, 0)),
                    control: child(
                        panel,
                        w!("COMBOBOX"),
                        "",
                        WS_TABSTOP.0 | WS_VSCROLL.0 | CBS_DROPDOWNLIST as u32,
                        id,
                    ),
                    values: Vec::new(),
                },
                Row::Check(text, _) => Field {
                    row: *row,
                    label: None,
                    control: child(
                        panel,
                        w!("BUTTON"),
                        text,
                        WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32,
                        id,
                    ),
                    values: Vec::new(),
                },
                Row::Button(text, _) => Field {
                    row: *row,
                    label: None,
                    control: child(
                        panel,
                        w!("BUTTON"),
                        text,
                        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
                        id,
                    ),
                    values: Vec::new(),
                },
                Row::Marks(text) => {
                    let note = child(panel, w!("STATIC"), text, SS_NOPREFIX.0, ID_MARKS_NOTE);
                    for (i, mark) in MARKS.iter().enumerate() {
                        let control = child(
                            panel,
                            w!("BUTTON"),
                            &choices::mark_label(i),
                            WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32,
                            ID_MARK + i as u16,
                        );
                        marks.push((mark.key, control));
                    }
                    Field {
                        row: *row,
                        label: None,
                        control: note,
                        values: Vec::new(),
                    }
                }
            };
            fields.push(field);
        }
        for field in &fields {
            if let Row::List(..) = field.row {
                // SAFETY: our own control; the procedure lives as long as the program.
                let _ = unsafe { SetWindowSubclass(field.control, Some(list_proc), 0, 0) };
            }
        }
        let mut file = SettingsFile::new(file::path(), Platform::Windows);
        file.refresh();
        let dir = file.path().and_then(Path::parent).map(Path::to_path_buf);
        if let Some(dir) = &dir {
            share_folder(dir);
        }
        let listed = dir.as_deref().map(plugins::list).unwrap_or_default();
        let plugins_heading = child(
            panel,
            w!("STATIC"),
            choices::PLUGINS,
            SS_NOPREFIX.0 | SS_CENTERIMAGE.0,
            0,
        );
        let plugins: Vec<(PluginCheck, HWND)> = listed
            .iter()
            .take(MAX_PLUGINS_SHOWN)
            .enumerate()
            .map(|(index, listed)| {
                let check = PluginCheck::new(listed);
                let disabled = if check.usable { 0 } else { WS_DISABLED.0 };
                let control = child(
                    panel,
                    w!("BUTTON"),
                    &check.label,
                    WS_TABSTOP.0 | disabled | BS_AUTOCHECKBOX as u32,
                    ID_PLUGIN + index as u16,
                );
                (check, control)
            })
            .collect();
        let plugins_note = match listed.len() {
            0 => Some(choices::NO_PLUGINS.to_owned()),
            n if n > MAX_PLUGINS_SHOWN => Some(choices::more_plugins(n - MAX_PLUGINS_SHOWN)),
            _ => None,
        }
        .map(|text| child(panel, w!("STATIC"), &text, SS_NOPREFIX.0, ID_PLUGINS_NOTE));
        let note = child(panel, w!("STATIC"), choices::NOTE, SS_NOPREFIX.0, ID_NOTE);
        let button = |parent, text, style: i32, id| {
            child(parent, w!("BUTTON"), text, WS_TABSTOP.0 | style as u32, id)
        };
        let open_plugins = button(panel, choices::OPEN_PLUGINS, BS_PUSHBUTTON, ID_OPEN_PLUGINS);
        let open_file = button(window, choices::OPEN_FILE, BS_PUSHBUTTON, ID_OPEN_FILE);
        let ok = button(window, choices::OK, BS_DEFPUSHBUTTON, ID_OK);
        let cancel = button(window, choices::CANCEL, BS_PUSHBUTTON, ID_CANCEL);
        let apply = child(
            window,
            w!("BUTTON"),
            choices::APPLY,
            WS_TABSTOP.0 | WS_DISABLED.0 | BS_PUSHBUTTON as u32,
            ID_APPLY,
        );
        let mut app = Self {
            window,
            panel,
            file,
            fields,
            marks,
            plugins_heading,
            plugins,
            plugins_note,
            open_plugins,
            note,
            open_file,
            ok,
            cancel,
            apply,
            fonts: None,
            dirty: false,
        };
        app.show(&app.file.settings().clone());
        app
    }

    fn show(&mut self, settings: &Settings) {
        for field in &mut self.fields {
            match field.row {
                Row::Heading(_) => {}
                Row::List(_, list) => {
                    let entries = list.entries(settings);
                    send(field.control, CB_RESETCONTENT, 0, 0);
                    for label in &entries.labels {
                        let label = HSTRING::from(label.as_str());
                        send(field.control, CB_ADDSTRING, 0, label.as_ptr() as isize);
                    }
                    send(field.control, CB_SETCURSEL, entries.selected, 0);
                    field.values = entries.values;
                }
                Row::Check(_, check) => {
                    let state = if check.get(settings) {
                        BST_CHECKED
                    } else {
                        BST_UNCHECKED
                    };
                    send(field.control, BM_SETCHECK, state.0 as usize, 0);
                }
                Row::Button(..) | Row::Marks(_) => {}
            }
        }
        for (key, control) in &self.marks {
            let state = if choices::mark_full_width(settings, *key) {
                BST_CHECKED
            } else {
                BST_UNCHECKED
            };
            send(*control, BM_SETCHECK, state.0 as usize, 0);
        }
        for (check, control) in &self.plugins {
            let state = if check.get(settings) {
                BST_CHECKED
            } else {
                BST_UNCHECKED
            };
            send(*control, BM_SETCHECK, state.0 as usize, 0);
        }
        self.set_dirty(false);
    }

    /// The settings as the controls show them.
    fn read(&self) -> Settings {
        let mut settings = self.file.settings().clone();
        for field in &self.fields {
            match field.row {
                Row::Heading(_) => {}
                Row::List(..) => {
                    let index = send(field.control, CB_GETCURSEL, 0, 0);
                    if let Some(value) = usize::try_from(index)
                        .ok()
                        .and_then(|index| field.values.get(index))
                    {
                        value.apply(&mut settings);
                    }
                }
                Row::Check(_, check) => {
                    let state = send(field.control, BM_GETCHECK, 0, 0);
                    check.set(&mut settings, state == BST_CHECKED.0 as isize);
                }
                Row::Button(..) | Row::Marks(_) => {}
            }
        }
        for (key, control) in &self.marks {
            let state = send(*control, BM_GETCHECK, 0, 0);
            choices::set_mark_full_width(&mut settings, *key, state == BST_CHECKED.0 as isize);
        }
        for (check, control) in &self.plugins {
            let state = send(*control, BM_GETCHECK, 0, 0);
            check.set(&mut settings, state == BST_CHECKED.0 as isize);
        }
        settings
    }

    fn set_dirty(&mut self, dirty: bool) {
        self.dirty = dirty;
        // SAFETY: our own controls.
        unsafe {
            // A disabled button cannot keep the focus; 確定 takes it.
            if !dirty && GetFocus() == self.apply {
                let _ = SetFocus(Some(self.ok));
            }
            let _ = EnableWindow(self.apply, dirty);
        }
    }

    /// Places every control for `dpi` and sizes the window to fit, moving it to `suggested` (the
    /// system's rectangle after a DPI change, on the monitor it is moving to) or centering it on
    /// its monitor.
    fn layout(&mut self, dpi: u32, suggested: Option<RECT>) {
        let fonts = Fonts::new(dpi);
        let px = |value| scale(value, dpi);
        let set_font = |window: HWND, font: HFONT| {
            send(window, WM_SETFONT, font.0 as usize, 1);
        };
        let place = |window: HWND, x, y, width, height| {
            // SAFETY: our own control.
            let _ = unsafe { MoveWindow(window, x, y, width, height, true) };
        };
        let left = px(MARGIN);
        let field_left = left + px(LABEL_WIDTH + GAP);
        let mut y = px(MARGIN);
        for (index, field) in self.fields.iter().enumerate() {
            match field.row {
                Row::Heading(_) => {
                    if index > 0 {
                        y += px(SECTION_GAP);
                    }
                    set_font(field.control, fonts.heading);
                    place(
                        field.control,
                        left,
                        y,
                        px(CONTENT_WIDTH),
                        px(HEADING_HEIGHT),
                    );
                    y += px(HEADING_HEIGHT);
                }
                Row::List(..) => {
                    if let Some(label) = field.label {
                        set_font(label, fonts.text);
                        place(label, left, y, px(LABEL_WIDTH), px(ROW_HEIGHT));
                    }
                    set_font(field.control, fonts.text);
                    // The closed list's height follows its font; it is centered in the row.
                    place(
                        field.control,
                        field_left,
                        y,
                        px(FIELD_WIDTH),
                        px(LIST_HEIGHT),
                    );
                    let mut shown = RECT::default();
                    // SAFETY: our own control and a writable rectangle.
                    let _ = unsafe { GetWindowRect(field.control, &mut shown) };
                    let offset = ((px(ROW_HEIGHT) - (shown.bottom - shown.top)) / 2).max(0);
                    place(
                        field.control,
                        field_left,
                        y + offset,
                        px(FIELD_WIDTH),
                        px(LIST_HEIGHT),
                    );
                    y += px(ROW_HEIGHT);
                }
                Row::Check(..) => {
                    set_font(field.control, fonts.text);
                    place(field.control, left, y, px(CONTENT_WIDTH), px(ROW_HEIGHT));
                    y += px(ROW_HEIGHT);
                }
                Row::Button(..) => {
                    set_font(field.control, fonts.text);
                    let top = y + (px(ROW_HEIGHT) - px(BUTTON_HEIGHT)) / 2;
                    place(
                        field.control,
                        left,
                        top,
                        px(ROW_BUTTON_WIDTH),
                        px(BUTTON_HEIGHT),
                    );
                    y += px(ROW_HEIGHT);
                }
                Row::Marks(_) => {
                    set_font(field.control, fonts.text);
                    place(field.control, left, y, px(CONTENT_WIDTH), px(NOTE_HEIGHT));
                    y += px(NOTE_HEIGHT);
                    let width = px(CONTENT_WIDTH) / MARK_COLUMNS as i32;
                    for (i, (_, control)) in self.marks.iter().enumerate() {
                        let column = (i % MARK_COLUMNS) as i32;
                        let row = (i / MARK_COLUMNS) as i32;
                        set_font(*control, fonts.text);
                        place(
                            *control,
                            left + column * width,
                            y + row * px(MARK_HEIGHT),
                            width,
                            px(MARK_HEIGHT),
                        );
                    }
                    y += self.marks.len().div_ceil(MARK_COLUMNS) as i32 * px(MARK_HEIGHT);
                }
            }
        }
        y += px(SECTION_GAP);
        set_font(self.plugins_heading, fonts.heading);
        place(
            self.plugins_heading,
            left,
            y,
            px(CONTENT_WIDTH),
            px(HEADING_HEIGHT),
        );
        y += px(HEADING_HEIGHT);
        for (_, control) in &self.plugins {
            set_font(*control, fonts.text);
            place(*control, left, y, px(CONTENT_WIDTH), px(ROW_HEIGHT));
            y += px(ROW_HEIGHT);
        }
        if let Some(note) = self.plugins_note {
            set_font(note, fonts.text);
            place(note, left, y, px(CONTENT_WIDTH), px(NOTE_HEIGHT));
            y += px(NOTE_HEIGHT);
        }
        set_font(self.open_plugins, fonts.text);
        let top = y + (px(ROW_HEIGHT) - px(BUTTON_HEIGHT)) / 2;
        place(
            self.open_plugins,
            left,
            top,
            px(ROW_BUTTON_WIDTH),
            px(BUTTON_HEIGHT),
        );
        y += px(ROW_HEIGHT);
        y += px(NOTE_GAP);
        set_font(self.note, fonts.text);
        place(self.note, left, y, px(CONTENT_WIDTH), px(NOTE_HEIGHT));
        y += px(NOTE_HEIGHT);
        let content = y;

        let footer = px(FOOTER_HEIGHT);
        let mut frame = RECT::default();
        // SAFETY: a writable rectangle.
        let _ = unsafe { AdjustWindowRectExForDpi(&mut frame, STYLE, false, EX_STYLE, dpi) };
        let (frame_width, frame_height) = (frame.right - frame.left, frame.bottom - frame.top);
        // SAFETY: a rectangle passed by reference, or our own window; the monitor handle is only
        // used to ask for its work area.
        let monitor = unsafe {
            match suggested {
                Some(rect) => MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST),
                None => MonitorFromWindow(self.window, MONITOR_DEFAULTTONEAREST),
            }
        };
        let area = work_area(monitor);
        let height = client_height(
            content,
            footer,
            area.map(|area| area.bottom - area.top - frame_height),
            footer + px(ROW_HEIGHT) * MIN_ROWS_SHOWN,
        );
        let view = height - footer;
        let scrollbar = if view < content {
            // SAFETY: no preconditions.
            unsafe { GetSystemMetricsForDpi(SM_CXVSCROLL, dpi) }
        } else {
            0
        };
        let width = px(MARGIN) * 2 + px(CONTENT_WIDTH) + scrollbar;
        // The controls are back at their unscrolled places.
        place(self.panel, 0, 0, width, view);
        let range = SCROLLINFO {
            cbSize: size_of::<SCROLLINFO>() as u32,
            fMask: SIF_RANGE | SIF_PAGE | SIF_POS,
            nMin: 0,
            nMax: content - 1,
            nPage: u32::try_from(view).unwrap_or(0),
            nPos: 0,
            nTrackPos: 0,
        };
        // SAFETY: our own panel and a complete structure.
        unsafe { SetScrollInfo(self.panel, SB_VERT, &range, true) };

        let button_top = view + (footer - px(BUTTON_HEIGHT)) / 2;
        let mut x = width - px(MARGIN);
        for button in [self.apply, self.cancel, self.ok] {
            x -= px(BUTTON_WIDTH);
            set_font(button, fonts.text);
            place(button, x, button_top, px(BUTTON_WIDTH), px(BUTTON_HEIGHT));
            x -= px(BUTTON_GAP);
        }
        set_font(self.open_file, fonts.text);
        place(
            self.open_file,
            left,
            button_top,
            px(WIDE_BUTTON_WIDTH),
            px(BUTTON_HEIGHT),
        );
        // The old fonts go only now that no control uses them.
        self.fonts = Some(fonts);

        let (width, height) = (width + frame_width, height + frame_height);
        let (x, y) = match suggested {
            Some(rect) => (rect.left, kept_within(rect.top, height, area)),
            None => self.centered(area, width, height),
        };
        // SAFETY: our own window. Without CS_VREDRAW a new height would leave the footer's old
        // background where the panel now ends, so the whole window is painted again.
        unsafe {
            let _ = SetWindowPos(
                self.window,
                None,
                x,
                y,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            let _ = InvalidateRect(Some(self.window), None, true);
        }
    }

    fn centered(&self, area: Option<RECT>, width: i32, height: i32) -> (i32, i32) {
        let Some(area) = area else {
            return (CW_USEDEFAULT, CW_USEDEFAULT);
        };
        (
            area.left + ((area.right - area.left - width) / 2).max(0),
            area.top + ((area.bottom - area.top - height) / 2).max(0),
        )
    }

    /// Scrolls a control that Tab or a mnemonic moved the focus to into view.
    fn reveal(&self, focus: HWND) {
        // SAFETY: our own panel; `focus` is only queried.
        if !unsafe { IsChild(self.panel, focus) }.as_bool() {
            return;
        }
        let mut shown = RECT::default();
        let mut view = RECT::default();
        // SAFETY: windows of this thread and writable rectangles.
        unsafe {
            let _ = GetWindowRect(focus, &mut shown);
            let _ = GetClientRect(self.panel, &mut view);
        }
        let mut corners = [
            POINT {
                x: shown.left,
                y: shown.top,
            },
            POINT {
                x: shown.right,
                y: shown.bottom,
            },
        ];
        // SAFETY: screen points into our own panel's client coordinates.
        unsafe { MapWindowPoints(None, Some(self.panel), &mut corners) };
        // SAFETY: our own panel.
        let margin = scale(SECTION_GAP, unsafe { GetDpiForWindow(self.panel) });
        let position = scroll_position(self.panel).nPos;
        if corners[0].y < 0 {
            scroll_panel(self.panel, position + corners[0].y - margin);
        } else if corners[1].y > view.bottom {
            scroll_panel(self.panel, position + corners[1].y - view.bottom + margin);
        }
    }

    fn command(&mut self, id: u16, code: u32) -> Outcome {
        let row = id
            .checked_sub(ID_ROW)
            .and_then(|i| ROWS.get(usize::from(i)));
        let result = match (id, row) {
            (ID_OK, _) if self.dirty => self.save(),
            (ID_OK | ID_CANCEL, _) => return Outcome::Close,
            (ID_APPLY, _) => self.save(),
            (ID_OPEN_FILE, _) => self.open_file(),
            (ID_OPEN_PLUGINS, _) => self.open_plugins(),
            (_, Some(Row::Button(_, Action::ForgetLearned))) if code == BN_CLICKED => {
                self.forget_learned()
            }
            _ => {
                let plugin = id
                    .checked_sub(ID_PLUGIN)
                    .is_some_and(|i| usize::from(i) < self.plugins.len());
                let mark = id
                    .checked_sub(ID_MARK)
                    .is_some_and(|i| usize::from(i) < self.marks.len());
                let changed = match row {
                    Some(Row::List(..)) => code == CBN_SELCHANGE,
                    Some(Row::Check(..)) => code == BN_CLICKED,
                    _ => (plugin || mark) && code == BN_CLICKED,
                };
                if changed {
                    self.set_dirty(true);
                }
                return Outcome::Stay;
            }
        };
        match result {
            Ok(()) if id == ID_OK => Outcome::Close,
            Ok(()) => Outcome::Stay,
            Err(text) => Outcome::Failed(text),
        }
    }

    fn path(&self) -> Result<&Path, String> {
        self.file
            .path()
            .ok_or_else(|| "找不到存放設定的資料夾（%APPDATA%）。".to_owned())
    }

    /// The te.ime folder, which holds the settings file.
    fn dir(&self) -> Result<PathBuf, String> {
        self.path()?
            .parent()
            .map(Path::to_path_buf)
            .ok_or_else(|| "找不到存放設定的資料夾（%APPDATA%）。".to_owned())
    }

    /// Saves only what the controls changed, so a width the toggle key saved while the window
    /// was open stays (docs/adr/0034-punctuation-width.md), then shows what the file holds: read
    /// again whatever its stamp, so what the window shows is what the next save starts from.
    fn save(&mut self) -> Result<(), String> {
        let settings = self.read();
        let path = self.path()?.to_path_buf();
        file::save_changes(&path, &settings, self.file.settings())
            .map_err(|error| format!("無法儲存設定檔：\n{}\n\n{error}", path.display()))?;
        if let Some(dir) = path.parent() {
            share_folder(dir);
        }
        self.file.reload();
        self.show(&self.file.settings().clone());
        Ok(())
    }

    /// Asks first: the words cannot be brought back.
    fn forget_learned(&mut self) -> Result<(), String> {
        let dir = self.dir()?;
        let style = MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2;
        if !message(self.window, choices::FORGET_QUESTION, style) {
            return Ok(());
        }
        let forgotten = user_dict::forget_learned(&dir, None).map_err(|error| {
            let folder = dir.join(LEARNED_DIR);
            format!("無法清除記住的詞：\n{}\n\n{error}", folder.display())
        })?;
        message(
            self.window,
            &choices::forgotten(forgotten.words),
            MB_OK | MB_ICONINFORMATION,
        );
        Ok(())
    }

    /// Opens the plugins folder in Explorer, made first if there is none yet.
    fn open_plugins(&mut self) -> Result<(), String> {
        let folder = self.dir()?.join(PLUGINS_DIR);
        std::fs::create_dir_all(&folder)
            .map_err(|error| format!("無法建立外掛資料夾：\n{}\n\n{error}", folder.display()))?;
        let target = HSTRING::from(folder.as_os_str());
        // SAFETY: the strings outlive the call; our own window owns any error UI.
        let opened = unsafe {
            ShellExecuteW(
                Some(self.window),
                w!("open"),
                &target,
                None,
                None,
                SW_SHOWNORMAL,
            )
        };
        // ShellExecute reports success as a value above 32.
        if opened.0 as usize > 32 {
            Ok(())
        } else {
            Err(format!("無法開啟外掛資料夾：\n{}", folder.display()))
        }
    }

    /// Opens the file in the editor .ini files open with, after writing it first if there is
    /// none yet, so that it lists every option.
    fn open_file(&mut self) -> Result<(), String> {
        let path = self.path()?.to_path_buf();
        if !path.exists() {
            let saved = self.file.settings().clone();
            file::save(&path, &saved)
                .map_err(|error| format!("無法建立設定檔：\n{}\n\n{error}", path.display()))?;
            self.file.refresh();
        }
        let target = HSTRING::from(path.as_os_str());
        // SAFETY: the strings outlive the call; our own window owns any error UI.
        let opened = unsafe {
            ShellExecuteW(
                Some(self.window),
                w!("open"),
                &target,
                None,
                None,
                SW_SHOWNORMAL,
            )
        };
        // ShellExecute reports success as a value above 32.
        if opened.0 as usize > 32 {
            return Ok(());
        }
        // No program is associated with .ini files; Notepad is always there.
        let argument = HSTRING::from(format!("\"{}\"", path.display()));
        // SAFETY: as above.
        let opened = unsafe {
            ShellExecuteW(
                Some(self.window),
                w!("open"),
                w!("notepad.exe"),
                &argument,
                None,
                SW_SHOWNORMAL,
            )
        };
        if opened.0 as usize > 32 {
            Ok(())
        } else {
            Err(format!("無法開啟設定檔：\n{}", path.display()))
        }
    }

    /// The file may have been edited by hand while the window was in the background.
    /// Unsaved changes in the window are kept.
    fn reload_if_changed(&mut self) {
        if !self.dirty && self.file.refresh() {
            let settings = self.file.settings().clone();
            self.show(&settings);
        }
    }
}

fn scroll_position(panel: HWND) -> SCROLLINFO {
    let mut info = SCROLLINFO {
        cbSize: size_of::<SCROLLINFO>() as u32,
        fMask: SIF_ALL,
        ..Default::default()
    };
    // SAFETY: our own panel and a writable structure with its size set; on failure it stays
    // at position 0 with no range.
    let _ = unsafe { GetScrollInfo(panel, SB_VERT, &mut info) };
    info
}

/// Scrolls the panel's controls so that `position` is at its top, kept within the range.
fn scroll_panel(panel: HWND, position: i32) {
    let info = scroll_position(panel);
    let page = i32::try_from(info.nPage).unwrap_or(0);
    let last = (info.nMax - page + 1).max(0);
    let target = position.clamp(0, last);
    if target == info.nPos {
        return;
    }
    let moved = SCROLLINFO {
        fMask: SIF_POS,
        nPos: target,
        ..info
    };
    // SAFETY: our own panel and a complete structure; the controls move with the content.
    unsafe {
        SetScrollInfo(panel, SB_VERT, &moved, true);
        ScrollWindowEx(
            panel,
            0,
            info.nPos - target,
            None,
            None,
            None,
            None,
            SW_SCROLLCHILDREN | SW_INVALIDATE | SW_ERASE,
        );
    }
}

/// Scrolls by the lines per wheel notch the user set, or a page.
fn scroll_by_wheel(panel: HWND, wparam: WPARAM) {
    let notches = i32::from(((wparam.0 >> 16) & 0xffff) as u16 as i16);
    let mut lines = 3u32;
    // SAFETY: a writable u32, as this query fills.
    let _ = unsafe {
        SystemParametersInfoW(
            SPI_GETWHEELSCROLLLINES,
            0,
            Some((&raw mut lines).cast()),
            Default::default(),
        )
    };
    let info = scroll_position(panel);
    // u32::MAX is WHEEL_PAGESCROLL: a page per notch.
    let step = if lines == u32::MAX {
        i32::try_from(info.nPage).unwrap_or(0)
    } else {
        // SAFETY: our own panel.
        let row = scale(ROW_HEIGHT, unsafe { GetDpiForWindow(panel) });
        i32::try_from(lines).unwrap_or(i32::MAX).saturating_mul(row)
    };
    let pixels = WHEEL_REST.with(|rest| {
        let (pixels, left) = wheel_pixels(rest.get(), notches, step);
        rest.set(left);
        pixels
    });
    scroll_panel(panel, info.nPos.saturating_sub(pixels));
}

/// The panel scrolls; what its controls report goes on to the window, which handles it as
/// for its own controls.
unsafe extern "system" fn panel_proc(
    panel: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_COMMAND | WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            // SAFETY: the panel is a child of the window.
            match unsafe { GetParent(panel) } {
                Ok(window) => LRESULT(send(window, message, wparam.0, lparam.0)),
                // SAFETY: default handling of a message of our own window.
                Err(_) => unsafe { DefWindowProcW(panel, message, wparam, lparam) },
            }
        }
        WM_VSCROLL => {
            let info = scroll_position(panel);
            // SAFETY: our own panel.
            let line = scale(ROW_HEIGHT, unsafe { GetDpiForWindow(panel) });
            let page = i32::try_from(info.nPage).unwrap_or(0);
            let target = match (wparam.0 & 0xffff) as i32 {
                code if code == SB_LINEUP.0 => info.nPos - line,
                code if code == SB_LINEDOWN.0 => info.nPos + line,
                code if code == SB_PAGEUP.0 => info.nPos - page,
                code if code == SB_PAGEDOWN.0 => info.nPos + page,
                code if code == SB_THUMBTRACK.0 || code == SB_THUMBPOSITION.0 => info.nTrackPos,
                code if code == SB_TOP.0 => 0,
                code if code == SB_BOTTOM.0 => info.nMax,
                _ => info.nPos,
            };
            scroll_panel(panel, target);
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            scroll_by_wheel(panel, wparam);
            LRESULT(0)
        }
        // SAFETY: default handling of a message of our own window.
        _ => unsafe { DefWindowProcW(panel, message, wparam, lparam) },
    }
}

/// A closed drop-down list would take the wheel for a new selection while the page scrolls
/// past it; the panel scrolls instead. An open list still scrolls its entries.
unsafe extern "system" fn list_proc(
    list: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    if message == WM_MOUSEWHEEL && send(list, CB_GETDROPPEDSTATE, 0, 0) == 0 {
        // SAFETY: the list is a child of the panel.
        if let Ok(panel) = unsafe { GetParent(list) } {
            scroll_by_wheel(panel, wparam);
            return LRESULT(0);
        }
    }
    if message == WM_NCDESTROY {
        // SAFETY: removes the subclass `App::create` set on this control.
        let _ = unsafe { RemoveWindowSubclass(list, Some(list_proc), 0) };
    }
    // SAFETY: the next procedure in the chain handles the rest.
    unsafe { DefSubclassProc(list, message, wparam, lparam) }
}

fn paint(window: HWND) {
    let mut paint = PAINTSTRUCT::default();
    // SAFETY: our own window, painted between BeginPaint and EndPaint.
    unsafe {
        let dc = BeginPaint(window, &mut paint);
        let mut client = RECT::default();
        let _ = GetClientRect(window, &mut client);
        let footer = RECT {
            top: client.bottom - scale(FOOTER_HEIGHT, GetDpiForWindow(window)),
            ..client
        };
        FillRect(dc, &footer, GetSysColorBrush(COLOR_3DFACE));
        let _ = EndPaint(window, &paint);
    }
}

fn brush_result(brush: HBRUSH) -> LRESULT {
    LRESULT(brush.0 as isize)
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_COMMAND => {
            let id = (wparam.0 & 0xffff) as u16;
            let code = ((wparam.0 >> 16) & 0xffff) as u32;
            match with_app(|app| app.command(id, code)) {
                Some(Outcome::Close) => {
                    // SAFETY: our own window, on its thread.
                    let _ = unsafe { DestroyWindow(window) };
                }
                Some(Outcome::Failed(text)) => show_error(window, &text),
                Some(Outcome::Stay) | None => {}
            }
            LRESULT(0)
        }
        WM_ACTIVATE => {
            if (wparam.0 & 0xffff) as u32 != WA_INACTIVE {
                with_app(App::reload_if_changed);
            }
            // SAFETY: default handling restores the focus to the last focused control.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
        WM_DPICHANGED => {
            let dpi = (wparam.0 & 0xffff) as u32;
            // SAFETY: for this message `lparam` is NULL or points to the suggested rectangle.
            let suggested = unsafe { (lparam.0 as *const RECT).as_ref() }.copied();
            with_app(|app| app.layout(dpi, suggested));
            LRESULT(0)
        }
        // Labels and check boxes sit on the window color; the note is secondary text.
        WM_CTLCOLORSTATIC => {
            let dc = HDC(wparam.0 as *mut c_void);
            // SAFETY: the control is one of the panel's, the message forwarded by `panel_proc`;
            // its ID is only read.
            let id = unsafe { GetDlgCtrlID(HWND(lparam.0 as *mut c_void)) };
            let notes = [ID_NOTE, ID_PLUGINS_NOTE, ID_MARKS_NOTE].map(i32::from);
            let text = if notes.contains(&id) {
                COLOR_GRAYTEXT
            } else {
                COLOR_WINDOWTEXT
            };
            // SAFETY: the device context belongs to the control being drawn.
            unsafe {
                SetTextColor(dc, COLORREF(GetSysColor(text)));
                SetBkColor(dc, COLORREF(GetSysColor(COLOR_WINDOW)));
                brush_result(GetSysColorBrush(COLOR_WINDOW))
            }
        }
        // Push buttons sit on the footer, except those among the settings.
        WM_CTLCOLORBTN => {
            // SAFETY: a footer button of this window, or one of the panel's forwarded by
            // `panel_proc`; its ID is only read.
            let id = unsafe { GetDlgCtrlID(HWND(lparam.0 as *mut c_void)) };
            let footer = [ID_OK, ID_CANCEL, ID_APPLY, ID_OPEN_FILE].map(i32::from);
            let color = if footer.contains(&id) {
                COLOR_3DFACE
            } else {
                COLOR_WINDOW
            };
            // SAFETY: system brushes need no cleanup.
            brush_result(unsafe { GetSysColorBrush(color) })
        }
        WM_PAINT => {
            paint(window);
            LRESULT(0)
        }
        // The wheel over the footer, or with a footer button focused, scrolls the settings.
        WM_MOUSEWHEEL => {
            if let Some(panel) = with_app(|app| app.panel) {
                scroll_by_wheel(panel, wparam);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            // SAFETY: no preconditions.
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        // SAFETY: default handling of a message of our own window.
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

/// A second start shows the window that is already open instead.
fn bring_existing_forward() {
    // SAFETY: the handle found is only passed to these calls.
    unsafe {
        if let Ok(window) = FindWindowW(CLASS, PCWSTR::null()) {
            let _ = ShowWindow(window, SW_RESTORE);
            let _ = SetForegroundWindow(window);
        }
    }
}

fn register_class(instance: HINSTANCE) -> bool {
    // SAFETY: the icon is the resource build.rs links in; the sizes come from the system.
    let (icon, small) = unsafe {
        let small = LoadImageW(
            Some(instance),
            ICON,
            IMAGE_ICON,
            GetSystemMetrics(SM_CXSMICON),
            GetSystemMetrics(SM_CYSMICON),
            LR_DEFAULTCOLOR,
        );
        (
            LoadIconW(Some(instance), ICON).unwrap_or_default(),
            small.map(|handle| handle.0).unwrap_or_default(),
        )
    };
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(window_proc),
        hInstance: instance,
        hIcon: icon,
        hIconSm: HICON(small),
        // SAFETY: loads a system cursor.
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default(),
        // A system color index plus one, as the class background takes it.
        hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as usize as *mut c_void),
        lpszClassName: CLASS,
        ..Default::default()
    };
    let panel = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(panel_proc),
        hInstance: instance,
        hCursor: class.hCursor,
        hbrBackground: class.hbrBackground,
        lpszClassName: PANEL_CLASS,
        ..Default::default()
    };
    // SAFETY: the class structures are complete and the window procedures live for the program.
    unsafe { RegisterClassExW(&class) != 0 && RegisterClassExW(&panel) != 0 }
}

pub fn run() {
    // SAFETY: a named mutex this process holds until it exits.
    let mutex = unsafe { CreateMutexW(None, true, MUTEX) };
    // SAFETY: no preconditions; read right after the call that set it.
    if mutex.is_ok() && unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        bring_existing_forward();
        return;
    }
    let controls = INITCOMMONCONTROLSEX {
        dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_STANDARD_CLASSES,
    };
    // SAFETY: a complete structure; loads the common controls the manifest asks for.
    let _ = unsafe { InitCommonControlsEx(&controls) };
    // SAFETY: no preconditions.
    let Ok(module) = (unsafe { GetModuleHandleW(None) }) else {
        return;
    };
    let instance: HINSTANCE = module.into();
    if !register_class(instance) {
        return;
    }
    let title = HSTRING::from(choices::TITLE);
    // SAFETY: the class is registered above; the window is destroyed before the loop ends.
    let Ok(window) = (unsafe {
        CreateWindowExW(
            EX_STYLE,
            CLASS,
            &title,
            STYLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )
    }) else {
        return;
    };
    let mut app = App::create(window);
    // SAFETY: our own window.
    app.layout(unsafe { GetDpiForWindow(window) }, None);
    let first = app
        .fields
        .iter()
        .find(|field| !matches!(field.row, Row::Heading(_)))
        .map(|field| field.control);
    APP.with(|slot| *slot.borrow_mut() = Some(app));
    // SAFETY: our own window and controls.
    unsafe {
        let _ = ShowWindow(window, SW_SHOWNORMAL);
        let _ = SetForegroundWindow(window);
        if let Some(first) = first {
            let _ = SetFocus(Some(first));
        }
    }
    let mut message = MSG::default();
    let mut focus = HWND::default();
    // SAFETY: the message loop of this thread; messages for the window go through the dialog
    // manager first, for Tab and the mnemonics.
    unsafe {
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            if !IsDialogMessageW(window, &message).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            let now = GetFocus();
            if now != focus {
                focus = now;
                // A click focuses a control while the button is still down; scrolling it
                // away then would lose the click.
                if (WM_KEYFIRST..=WM_KEYLAST).contains(&message.message) {
                    with_app(|app| app.reveal(now));
                }
            }
        }
    }
    // The controls are gone; their fonts can go now.
    APP.with(|slot| slot.borrow_mut().take());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_scroll_only_when_the_work_area_is_too_short() {
        // 96 dpi: content 818, footer 52, frame 31.
        assert_eq!(client_height(818, 52, Some(1040 - 31), 180), 870);
        assert_eq!(client_height(818, 52, None, 180), 870);
        // A 875 px work area leaves 844 for the client: the panel shows 792 of 818.
        assert_eq!(client_height(818, 52, Some(875 - 31), 180), 844);
        // However short the work area, a few rows stay.
        assert_eq!(client_height(818, 52, Some(100), 180), 180);
    }

    #[test]
    fn a_window_moved_to_another_monitor_ends_within_its_work_area() {
        let area = RECT {
            left: 1920,
            top: 0,
            right: 3840,
            bottom: 1040,
        };
        assert_eq!(kept_within(100, 800, Some(area)), 100);
        assert_eq!(kept_within(600, 800, Some(area)), 240);
        // Taller than the area: its top stays visible
        assert_eq!(kept_within(600, 1200, Some(area)), 0);
        assert_eq!(kept_within(600, 800, None), 600);
    }

    #[test]
    fn small_wheel_turns_add_up_to_a_scroll() {
        // 96 dpi, 3 lines of 32 px a notch: 96 px per 120.
        let (mut rest, mut scrolled) = (0, 0);
        for _ in 0..10 {
            let (pixels, left) = wheel_pixels(rest, 12, 96);
            scrolled += pixels;
            rest = left;
        }
        assert_eq!((scrolled, rest), (96, 0));
        assert_eq!(wheel_pixels(0, 1, 96), (0, 96));
        assert_eq!(wheel_pixels(0, -120, 96), (-96, 0));
        // Turning back drops what was left the other way
        assert_eq!(wheel_pixels(96, -1, 96), (0, -96));
        assert_eq!(
            wheel_pixels(0, 120, i32::MAX),
            (i32::MAX / 120, i32::MAX % 120)
        );
    }
}
