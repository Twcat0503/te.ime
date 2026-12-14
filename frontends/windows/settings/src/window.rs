//! The window: standard Win32 controls placed in code instead of a dialog resource, scaled to
//! the DPI of the monitor it is on, with dialog keyboard handling from `IsDialogMessageW`
//! (Tab, Alt+mnemonic, Enter for 確定, Esc for 取消).

use std::cell::RefCell;
use std::ffi::c_void;
use std::path::{Path, PathBuf};

use te_core::plugins::{self, PLUGINS_DIR};
use te_core::punctuation::MARKS;
use te_core::user_dict::{self, LEARNED_DIR};
use te_core::{Platform, Settings, SettingsFile};
use windows::Win32::Foundation::{
    COLORREF, ERROR_ALREADY_EXISTS, GetLastError, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, COLOR_3DFACE, COLOR_GRAYTEXT, COLOR_WINDOW, COLOR_WINDOWTEXT, CreateFontIndirectW,
    DeleteObject, EndPaint, FW_BOLD, FillRect, GetMonitorInfoW, GetSysColor, GetSysColorBrush,
    HBRUSH, HDC, HFONT, HGDIOBJ, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    PAINTSTRUCT, SetBkColor, SetTextColor,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemServices::{SS_CENTERIMAGE, SS_NOPREFIX};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Controls::{
    BST_CHECKED, BST_UNCHECKED, ICC_STANDARD_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx,
};
use windows::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, GetDpiForWindow, SystemParametersInfoForDpi,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, GetFocus, SetFocus};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, BM_SETCHECK, BN_CLICKED, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON, BS_PUSHBUTTON,
    CB_ADDSTRING, CB_GETCURSEL, CB_RESETCONTENT, CB_SETCURSEL, CBN_SELCHANGE, CBS_DROPDOWNLIST,
    CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW,
    GetClientRect, GetDlgCtrlID, GetMessageW, GetSystemMetrics, GetWindowRect, HICON, HMENU,
    IDC_ARROW, IDYES, IMAGE_ICON, IsDialogMessageW, LR_DEFAULTCOLOR, LoadCursorW, LoadIconW,
    LoadImageW, MB_DEFBUTTON2, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MB_YESNO,
    MESSAGEBOX_STYLE, MSG, MessageBoxW, MoveWindow, NONCLIENTMETRICSW, PostQuitMessage,
    RegisterClassExW, SM_CXSMICON, SM_CYSMICON, SPI_GETNONCLIENTMETRICS, SW_RESTORE, SW_SHOWNORMAL,
    SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetForegroundWindow, SetWindowPos, ShowWindow,
    TranslateMessage, WA_INACTIVE, WINDOW_EX_STYLE, WINDOW_STYLE, WM_ACTIVATE, WM_COMMAND,
    WM_CTLCOLORBTN, WM_CTLCOLORSTATIC, WM_DESTROY, WM_DPICHANGED, WM_PAINT, WM_SETFONT,
    WNDCLASSEXW, WS_CAPTION, WS_CHILD, WS_DISABLED, WS_EX_CONTROLPARENT, WS_MINIMIZEBOX,
    WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};
use windows::core::{HSTRING, PCWSTR, w};

use crate::choices::{self, Action, PluginCheck, ROWS, Row, Value};
use crate::file;

const CLASS: PCWSTR = w!("te.ime.settings");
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
/// The window does not scroll: further plugins are turned on and off in the settings file.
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
const BUTTON_HEIGHT: i32 = 28;
const BUTTON_WIDTH: i32 = 84;
const WIDE_BUTTON_WIDTH: i32 = 120;
/// Buttons among the settings, which have longer labels than those of the footer.
const ROW_BUTTON_WIDTH: i32 = 160;
const BUTTON_GAP: i32 = 8;

fn scale(value: i32, dpi: u32) -> i32 {
    value * i32::try_from(dpi).unwrap_or(96) / 96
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
        let mut fields = Vec::new();
        let mut marks = Vec::new();
        for (index, row) in ROWS.iter().enumerate() {
            let id = ID_ROW + index as u16;
            let field = match *row {
                Row::Heading(text) => Field {
                    row: *row,
                    label: None,
                    control: child(
                        window,
                        w!("STATIC"),
                        text,
                        SS_NOPREFIX.0 | SS_CENTERIMAGE.0,
                        0,
                    ),
                    values: Vec::new(),
                },
                Row::List(text, _) => Field {
                    row: *row,
                    label: Some(child(window, w!("STATIC"), text, SS_CENTERIMAGE.0, 0)),
                    control: child(
                        window,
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
                        window,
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
                        window,
                        w!("BUTTON"),
                        text,
                        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
                        id,
                    ),
                    values: Vec::new(),
                },
                Row::Marks(text) => {
                    let note = child(window, w!("STATIC"), text, SS_NOPREFIX.0, ID_MARKS_NOTE);
                    for (i, mark) in MARKS.iter().enumerate() {
                        let control = child(
                            window,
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
        let mut file = SettingsFile::new(file::path(), Platform::Windows);
        file.refresh();
        let dir = file.path().and_then(Path::parent).map(Path::to_path_buf);
        if let Some(dir) = &dir {
            share_folder(dir);
        }
        let listed = dir.as_deref().map(plugins::list).unwrap_or_default();
        let plugins_heading = child(
            window,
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
                    window,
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
        .map(|text| child(window, w!("STATIC"), &text, SS_NOPREFIX.0, ID_PLUGINS_NOTE));
        let note = child(window, w!("STATIC"), choices::NOTE, SS_NOPREFIX.0, ID_NOTE);
        let button = |text, style: i32, id| {
            child(window, w!("BUTTON"), text, WS_TABSTOP.0 | style as u32, id)
        };
        let open_plugins = button(choices::OPEN_PLUGINS, BS_PUSHBUTTON, ID_OPEN_PLUGINS);
        let open_file = button(choices::OPEN_FILE, BS_PUSHBUTTON, ID_OPEN_FILE);
        let ok = button(choices::OK, BS_DEFPUSHBUTTON, ID_OK);
        let cancel = button(choices::CANCEL, BS_PUSHBUTTON, ID_CANCEL);
        let apply = child(
            window,
            w!("BUTTON"),
            choices::APPLY,
            WS_TABSTOP.0 | WS_DISABLED.0 | BS_PUSHBUTTON as u32,
            ID_APPLY,
        );
        let mut app = Self {
            window,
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

    /// Places every control for `dpi` and sizes the window to fit, moving it to `position`
    /// (the system's suggestion after a DPI change) or centering it on its monitor.
    fn layout(&mut self, dpi: u32, position: Option<(i32, i32)>) {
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

        let button_top = y + (px(FOOTER_HEIGHT) - px(BUTTON_HEIGHT)) / 2;
        let right = left + px(CONTENT_WIDTH);
        let mut x = right;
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

        let mut frame = RECT {
            left: 0,
            top: 0,
            right: right + px(MARGIN),
            bottom: y + px(FOOTER_HEIGHT),
        };
        // SAFETY: a writable rectangle; our own window.
        unsafe {
            let _ = AdjustWindowRectExForDpi(&mut frame, STYLE, false, EX_STYLE, dpi);
            let (width, height) = (frame.right - frame.left, frame.bottom - frame.top);
            let (x, y) = position.unwrap_or_else(|| self.centered(width, height));
            let _ = SetWindowPos(
                self.window,
                None,
                x,
                y,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    fn centered(&self, width: i32, height: i32) -> (i32, i32) {
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: our own window and a writable structure with its size set.
        let found = unsafe {
            GetMonitorInfoW(
                MonitorFromWindow(self.window, MONITOR_DEFAULTTONEAREST),
                &mut info,
            )
        };
        if !found.as_bool() {
            return (CW_USEDEFAULT, CW_USEDEFAULT);
        }
        let area = info.rcWork;
        (
            area.left + ((area.right - area.left - width) / 2).max(0),
            area.top + ((area.bottom - area.top - height) / 2).max(0),
        )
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
    /// was open stays (docs/adr/0034-punctuation-width.md), then shows what the file holds.
    fn save(&mut self) -> Result<(), String> {
        let settings = self.read();
        let path = self.path()?.to_path_buf();
        let saved = file::save_changes(&path, &settings, self.file.settings())
            .map_err(|error| format!("無法儲存設定檔：\n{}\n\n{error}", path.display()))?;
        if let Some(dir) = path.parent() {
            share_folder(dir);
        }
        self.file.refresh();
        self.show(&saved);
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
            // SAFETY: for this message `lparam` points to the suggested window rectangle.
            let suggested = unsafe { *(lparam.0 as *const RECT) };
            with_app(|app| app.layout(dpi, Some((suggested.left, suggested.top))));
            LRESULT(0)
        }
        // Labels and check boxes sit on the window color; the note is secondary text.
        WM_CTLCOLORSTATIC => {
            let dc = HDC(wparam.0 as *mut c_void);
            // SAFETY: the control is a child of this window.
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
            // SAFETY: the control is a child of this window.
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
    // SAFETY: the class structure is complete and the window procedure lives for the program.
    unsafe { RegisterClassExW(&class) != 0 }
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
    // SAFETY: the message loop of this thread; messages for the window go through the dialog
    // manager first, for Tab and the mnemonics.
    unsafe {
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            if !IsDialogMessageW(window, &message).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
    // The controls are gone; their fonts can go now.
    APP.with(|slot| slot.borrow_mut().take());
}
