//! The window: standard Win32 controls placed in code instead of a dialog resource, scaled to
//! the DPI of the monitor it is on, with dialog keyboard handling from `IsDialogMessageW`
//! (Tab, Alt+mnemonic, Enter for 確定, Esc for 取消, Ctrl+Tab for the next tab). The settings
//! sit on five tabs (docs/adr/0036-settings-tabs-and-shortcut-recording.md), each a panel that
//! scrolls when the window would be taller than the screen's work area. A bar above the tabs
//! reports lines of the settings file that are invalid; the footer buttons stay below.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

use te_core::keyedit::Adding;
use te_core::keymap::{Action as KeyAction, Bindings, KeyTrigger, list_label};
use te_core::plugins::{self, PLUGINS_DIR};
use te_core::settings::{self as core_settings, Section};
use te_core::user_dict::{self, CustomWordsFile, LEARNED_DIR};
use te_core::zhuyin::KEYMAPS_DIR;
use te_core::{Platform, Settings, SettingsFile, ZhuyinLayout};
use windows::Win32::Foundation::{
    COLORREF, ERROR_ALREADY_EXISTS, GetLastError, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT,
    WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, COLOR_3DFACE, COLOR_GRAYTEXT, COLOR_INFOBK, COLOR_INFOTEXT, COLOR_WINDOW,
    COLOR_WINDOWTEXT, CreateFontIndirectW, DT_CALCRECT, DT_NOPREFIX, DT_WORDBREAK, DeleteObject,
    DrawTextW, EndPaint, FW_BOLD, FillRect, GetDC, GetMonitorInfoW, GetSysColor, GetSysColorBrush,
    HBRUSH, HDC, HFONT, HGDIOBJ, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO, MapWindowPoints,
    MonitorFromRect, MonitorFromWindow, PAINTSTRUCT, RDW_ALLCHILDREN, RDW_ERASE, RDW_INVALIDATE,
    RedrawWindow, ReleaseDC, SelectObject, SetBkColor, SetTextColor,
};
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemServices::{SS_CENTERIMAGE, SS_ENDELLIPSIS, SS_NOPREFIX};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Accessibility::NotifyWinEvent;
use windows::Win32::UI::Controls::{
    ICC_STANDARD_CLASSES, ICC_TAB_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx, NMHDR,
    SetScrollInfo, TCIF_TEXT, TCITEMW, TCM_GETCURSEL, TCM_GETITEMRECT, TCM_INSERTITEMW,
    TCM_SETCURSEL, TCN_SELCHANGE, WC_TABCONTROLW,
};
use windows::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, GetDpiForWindow, GetSystemMetricsForDpi, SystemParametersInfoForDpi,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, GetKeyState, SetFocus, VK_CONTROL, VK_F1, VK_NEXT, VK_PRIOR, VK_SHIFT, VK_TAB,
};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    BN_CLICKED, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON, BS_PUSHBUTTON, CB_ADDSTRING, CB_GETCURSEL,
    CB_GETDROPPEDSTATE, CB_RESETCONTENT, CB_SETCURSEL, CB_SHOWDROPDOWN, CBN_CLOSEUP, CBN_SELCHANGE,
    CBN_SELENDCANCEL, CBS_DROPDOWNLIST, CHILDID_SELF, CW_USEDEFAULT, CreateWindowExW,
    DefWindowProcW, DestroyWindow, DispatchMessageW, EVENT_OBJECT_LIVEREGIONCHANGED, FindWindowW,
    GWL_STYLE, GWLP_ID, GetClientRect, GetDlgCtrlID, GetDlgItem, GetMessageW, GetParent,
    GetScrollInfo, GetSystemMetrics, GetWindowLongPtrW, GetWindowRect, GetWindowTextW, HICON,
    HMENU, HWND_TOP, IDC_ARROW, IDYES, IMAGE_ICON, IsChild, IsDialogMessageW, IsIconic, KillTimer,
    LR_DEFAULTCOLOR, LoadCursorW, LoadIconW, LoadImageW, MB_DEFBUTTON2, MB_ICONERROR,
    MB_ICONINFORMATION, MB_ICONQUESTION, MB_ICONWARNING, MB_OK, MB_YESNO, MESSAGEBOX_STYLE, MSG,
    MessageBoxW, MoveWindow, NONCLIENTMETRICSW, OBJID_CLIENT, PostQuitMessage, RegisterClassExW,
    SB_BOTTOM, SB_LINEDOWN, SB_LINEUP, SB_PAGEDOWN, SB_PAGEUP, SB_THUMBPOSITION, SB_THUMBTRACK,
    SB_TOP, SB_VERT, SCROLLINFO, SIF_ALL, SIF_PAGE, SIF_POS, SIF_RANGE, SIZE_RESTORED, SM_CXSMICON,
    SM_CXVSCROLL, SM_CYSMICON, SPI_GETNONCLIENTMETRICS, SPI_GETWHEELSCROLLLINES, SW_ERASE,
    SW_INVALIDATE, SW_RESTORE, SW_SCROLLCHILDREN, SW_SHOWNORMAL, SWP_NOACTIVATE, SWP_NOZORDER,
    ScrollWindowEx, SendMessageW, SetForegroundWindow, SetTimer, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, SystemParametersInfoW, TranslateMessage, WA_INACTIVE, WINDOW_EX_STYLE,
    WINDOW_STYLE, WM_ACTIVATE, WM_COMMAND, WM_CTLCOLORBTN, WM_CTLCOLORSTATIC, WM_DESTROY,
    WM_DPICHANGED, WM_KEYDOWN, WM_KEYFIRST, WM_KEYLAST, WM_MOUSEWHEEL, WM_NCDESTROY, WM_NOTIFY,
    WM_PAINT, WM_SETFOCUS, WM_SETFONT, WM_SIZE, WM_TIMER, WM_VSCROLL, WNDCLASSEXW, WS_CAPTION,
    WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_DISABLED, WS_EX_CONTROLPARENT, WS_MINIMIZEBOX,
    WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

use crate::catalog_client::{self, Auto, Channel, UpdateCheck};
use crate::choices::{
    self, AppList, Check, Command, List, MAX_BUTTONS, PAGES, PluginCheck, Row, Value,
};
use crate::code_apps;
use crate::controls::{checked, enable, scale, send, set_check, set_text, show, text};
use crate::dialogs::{self, MenuItem};
use crate::sync_client;
use crate::update_install;
use crate::update_row::{Step, Updates};
use crate::{file, focus, record, schedule};

const CLASS: PCWSTR = w!("te.ime.settings");
const PANEL_CLASS: PCWSTR = w!("te.ime.settings.panel");
const MUTEX: PCWSTR = w!("Local\\te.ime.settings");
/// MAKEINTRESOURCE(1): the icon group build.rs links in.
pub const ICON: PCWSTR = PCWSTR(std::ptr::without_provenance(1));

/// `IsDialogMessageW` sends IDOK for Enter and IDCANCEL for Esc.
const ID_OK: u16 = 1;
const ID_CANCEL: u16 = 2;
const ID_APPLY: u16 = 100;
const ID_OPEN_FILE: u16 = 101;
/// Secondary text, in gray.
const ID_NOTE: u16 = 102;
/// The problem bar, in the colors of tooltips.
const ID_BAR: u16 = 103;
const ID_BAR_BUTTON: u16 = 104;
const ID_TABS: u16 = 105;
const ID_GUIDE: u16 = 106;
/// Other controls are numbered from here, for the dialog manager.
const FIRST_ID: u16 = 1000;

/// Looks for what the thread of the update rows has to say. A timer keeps asking while a message box or
/// a dialog holds the app, where a message posted once would be lost.
const UPDATE_TIMER: usize = 1;
const UPDATE_POLL_MS: u32 = 100;
/// The same for the thread that reads the sync plugin's status, which takes a few hundredths of
/// a second.
const SYNC_TIMER: usize = 2;
const SYNC_POLL_MS: u32 = 30;
/// Menu entries of a key row: clear, remove key `i`, add tap `i`.
const MENU_CLEAR: u32 = 1;
const MENU_REMOVE: u32 = 100;
const MENU_TAP: u32 = 200;
const PLUGIN_NOTE_INDENT: i32 = 18;

const STYLE: WINDOW_STYLE =
    WINDOW_STYLE(WS_OVERLAPPED.0 | WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0);
const EX_STYLE: WINDOW_EX_STYLE = WS_EX_CONTROLPARENT;

// Layout in pixels at 96 DPI.
const MARGIN: i32 = 20;
const CONTENT_WIDTH: i32 = 572;
/// Every page has the same two columns: labels, then the lists, values and keys.
const LABEL_WIDTH: i32 = 190;
const FIELD_LEFT: i32 = LABEL_WIDTH + BUTTON_GAP;
const FIELD_WIDTH: i32 = CONTENT_WIDTH - FIELD_LEFT;
/// The keys of a key row; three small buttons fill the rest of the column.
const KEYS_WIDTH: i32 = 170;
const SMALL_BUTTON_WIDTH: i32 = 60;
const SYNC_BUTTON_WIDTH: i32 = 92;
const HEADING_HEIGHT: i32 = 30;
const SECTION_GAP: i32 = 12;
const ROW_HEIGHT: i32 = 32;
/// Height of a drop-down list when open.
const LIST_HEIGHT: i32 = 240;
const NOTE_GAP: i32 = 6;
/// The marks' check boxes fill rows of this many, each a mark wide.
const MARK_COLUMNS: usize = 7;
const MARK_HEIGHT: i32 = 26;
const BAR_HEIGHT: i32 = 36;
const TABS_GAP: i32 = 8;
const FOOTER_HEIGHT: i32 = 52;
/// The settings panel never shrinks below this many rows, however short the work area.
const MIN_ROWS_SHOWN: i32 = 4;
const BUTTON_HEIGHT: i32 = 28;
const BUTTON_WIDTH: i32 = 84;
const WIDE_BUTTON_WIDTH: i32 = 120;
const GUIDE_BUTTON_WIDTH: i32 = 104;
const BUTTON_GAP: i32 = 8;
/// Buttons among the settings, which have longer labels than those of the footer.
const ROW_BUTTON_WIDTH: i32 =
    (CONTENT_WIDTH - BUTTON_GAP * (MAX_BUTTONS as i32 - 1)) / MAX_BUTTONS as i32;

/// The client height for `content` between `frame` (the bar, tabs and footer), within
/// `available` (the work area less the window frame) but never below `minimum`; content
/// taller than what is left scrolls.
fn client_height(content: i32, frame: i32, available: Option<i32>, minimum: i32) -> i32 {
    let wanted = content + frame;
    available.map_or(wanted, |available| wanted.min(available.max(minimum)))
}

/// `top` moved up as far as needed for a window `height` tall to end within `area`, but not
/// above it.
fn kept_within(top: i32, height: i32, area: Option<RECT>) -> i32 {
    area.map_or(top, |area| top.min(area.bottom - height).max(area.top))
}

/// The work area of `monitor`.
pub fn work_area(monitor: HMONITOR) -> Option<RECT> {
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

/// The next tab after `current` of `count`, wrapping around.
fn turned(current: usize, count: usize, forward: bool) -> usize {
    if count == 0 {
        return 0;
    }
    if forward {
        (current + 1) % count
    } else {
        (current + count - 1) % count
    }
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

/// One action of the keys page.
struct KeyRow {
    action: KeyAction,
    label: HWND,
    keys: HWND,
    record: HWND,
    more: HWND,
    restore: HWND,
    /// What the checks find; hidden when they find nothing.
    note: HWND,
}

struct PluginRow {
    control: HWND,
    configure: Option<HWND>,
    remove: HWND,
    note: HWND,
    check: PluginCheck,
}

struct UpdateRow {
    label: HWND,
    version: HWND,
    check: HWND,
    source_label: HWND,
    source: HWND,
    /// Hidden with its label unless this is the installed program.
    auto_label: HWND,
    auto: HWND,
    /// What the check found; hidden until there is something to say, like the rest below.
    status: HWND,
    install: HWND,
    open: HWND,
    plugins: HWND,
    catalog: HWND,
}

enum Item {
    Heading(HWND),
    List {
        label: HWND,
        control: HWND,
        list: List,
        /// What each entry sets, in list order.
        values: Vec<Value>,
    },
    Check {
        control: HWND,
        check: Check,
        /// A button of the same row follows.
        more: bool,
    },
    Button {
        control: HWND,
        command: Command,
        /// 0 for the first of its row; `None` for one in the column of the lists.
        column: Option<usize>,
        /// Another button of the same row follows.
        more: bool,
    },
    Marks {
        /// Each mark's key and check box.
        marks: Vec<(char, HWND)>,
    },
    Plugins {
        empty_note: HWND,
        rows: Vec<PluginRow>,
    },
    Keys(KeyRow),
    Update(UpdateRow),
    /// Lines of the custom words files that are not read; hidden when there are none.
    WordsProblems(HWND),
}

struct Page {
    /// Holds the page's controls and scrolls them.
    panel: HWND,
    items: Vec<Item>,
}

struct App {
    window: HWND,
    tabs: HWND,
    pages: Vec<Page>,
    current: usize,
    bar: HWND,
    bar_button: HWND,
    recorder: HWND,
    /// The page and item of the key row being recorded.
    recording: Option<(usize, usize)>,
    file: SettingsFile,
    /// Valid custom `.ini` names in `<dir>/keymaps/`.
    custom_layouts: Vec<String>,
    code_mode_apps: Vec<String>,
    code_mode_exclude_apps: Vec<String>,
    game_mode_apps: Vec<String>,
    game_mode_exclude_apps: Vec<String>,
    ids: Ids,
    /// The keys actions have of their own, as the window shows them.
    keys: Bindings,
    open_file: HWND,
    guide: HWND,
    ok: HWND,
    cancel: HWND,
    apply: HWND,
    fonts: Option<Fonts>,
    updates: Updates,
    /// From the thread that works for the update rows.
    update_steps: Option<Receiver<Step>>,
    /// From the thread that reads the sync plugin's status.
    sync_status: Option<Receiver<Option<String>>>,
    /// The line of the sync plugin in the list, kept while it is read again.
    sync_line: Option<String>,
    /// What `Item::WordsProblems` shows.
    words_problems: String,
    /// The rows changed while the window was minimized.
    layout_due: bool,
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

/// A key the recording box got (`record.rs`).
pub fn recorded(key: KeyTrigger) {
    with_app(|app| app.key_recorded(key, true));
}

/// A key the recording box got before it lost the keyboard to `focus`.
pub fn recorded_after_leaving(key: KeyTrigger, focus: HWND) {
    with_app(|app| app.key_recorded_after_leaving(key, focus));
}

/// The recording box lost the keyboard to `focus`.
pub fn recording_left(focus: HWND) {
    with_app(|app| app.focus_left(focus));
}

/// Whether the control itself is shown: unlike `IsWindowVisible`, also before the window is.
fn is_shown(window: HWND) -> bool {
    // SAFETY: our own control.
    let style = unsafe { GetWindowLongPtrW(window, GWL_STYLE) };
    style as u32 & WS_VISIBLE.0 != 0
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

/// A scrolling panel; `IsDialogMessageW` still moves through its controls, as it is a control
/// parent, and skips them while it is hidden.
fn create_panel(parent: HWND, visible: bool) -> HWND {
    let shown = if visible { WS_VISIBLE.0 } else { 0 };
    // SAFETY: a child of our own window, of the class `run` registers.
    unsafe {
        CreateWindowExW(
            WS_EX_CONTROLPARENT,
            PANEL_CLASS,
            PCWSTR::null(),
            WINDOW_STYLE(WS_CHILD.0 | WS_VSCROLL.0 | WS_CLIPCHILDREN.0 | shown),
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

fn ask(owner: HWND, text: &str) -> bool {
    message(owner, text, MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2)
}

/// Lets text services in app containers read the te.ime folder and everything in it
/// (docs/adr/0026-forgetting-and-the-shared-folder.md); folders made by earlier versions only
/// shared the learned words. Applications outside app containers read it either way.
fn share_folder(dir: &Path) {
    if dir.is_dir() {
        let _ = crate::acl::allow_app_containers(dir, true);
    }
}

/// The height `text` of `control` takes, wrapped at `width`, in `font`; 0 for no text.
fn text_height(control: HWND, font: HFONT, width: i32) -> i32 {
    let mut buffer = [0u16; 1024];
    // SAFETY: our own control; the device context is released below and the font selected
    // into it only for the measurement.
    unsafe {
        let length = usize::try_from(GetWindowTextW(control, &mut buffer)).unwrap_or(0);
        if length == 0 {
            return 0;
        }
        let dc = GetDC(Some(control));
        let old = SelectObject(dc, HGDIOBJ(font.0));
        let mut rect = RECT {
            right: width,
            ..Default::default()
        };
        DrawTextW(
            dc,
            &mut buffer[..length],
            &mut rect,
            DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX,
        );
        SelectObject(dc, old);
        ReleaseDC(Some(control), dc);
        rect.bottom
    }
}

struct Ids(u16);

impl Ids {
    fn next(&mut self) -> u16 {
        self.0 += 1;
        self.0
    }
}

impl App {
    fn create(window: HWND) -> Self {
        let mut file = SettingsFile::new(file::path(), Platform::Windows);
        file.refresh();
        let dir = file.path().and_then(Path::parent).map(Path::to_path_buf);
        if let Some(dir) = &dir {
            share_folder(dir);
        }
        let custom_layouts = dir
            .as_deref()
            .map(ZhuyinLayout::list_custom_layouts)
            .unwrap_or_default();
        let mut ids = Ids(FIRST_ID);
        let bar = child(
            window,
            w!("STATIC"),
            "",
            SS_NOPREFIX.0 | SS_CENTERIMAGE.0,
            ID_BAR,
        );
        let bar_button = child(
            window,
            w!("BUTTON"),
            choices::PROBLEMS_BUTTON,
            WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
            ID_BAR_BUTTON,
        );
        show(bar, false);
        show(bar_button, false);
        let tabs = child(
            window,
            WC_TABCONTROLW,
            "",
            WS_TABSTOP.0 | WS_CLIPSIBLINGS.0,
            ID_TABS,
        );
        let mut pages = Vec::new();
        for (index, page) in PAGES.iter().enumerate() {
            let mut label: Vec<u16> = page.section.label().encode_utf16().chain([0]).collect();
            let item = TCITEMW {
                mask: TCIF_TEXT,
                pszText: PWSTR(label.as_mut_ptr()),
                ..Default::default()
            };
            send(tabs, TCM_INSERTITEMW, index, &raw const item as isize);
            let panel = create_panel(window, index == 0);
            let mut items = Vec::new();
            for row in page.rows {
                create_row(panel, *row, &mut ids, &mut items);
            }
            pages.push(Page { panel, items });
        }
        for page in &pages {
            for item in &page.items {
                let lists: &[HWND] = match item {
                    Item::List { control, .. } => &[*control],
                    Item::Update(row) => &[row.source, row.auto],
                    _ => &[],
                };
                for list in lists {
                    // SAFETY: our own control; the procedure lives as long as the program.
                    let _ = unsafe { SetWindowSubclass(*list, Some(list_proc), 0, 0) };
                }
            }
        }
        let keys_page = PAGES
            .iter()
            .position(|page| page.section == Section::Keys)
            .unwrap_or_default();
        let recorder = record::create(pages[keys_page].panel);
        let button = |text, style: i32, id| {
            child(window, w!("BUTTON"), text, WS_TABSTOP.0 | style as u32, id)
        };
        let open_file = button(choices::OPEN_FILE, BS_PUSHBUTTON, ID_OPEN_FILE);
        let guide = button(choices::GUIDE, BS_PUSHBUTTON, ID_GUIDE);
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
            tabs,
            pages,
            current: 0,
            bar,
            bar_button,
            recorder,
            recording: None,
            file,
            custom_layouts,
            code_mode_apps: Vec::new(),
            code_mode_exclude_apps: Vec::new(),
            game_mode_apps: Vec::new(),
            game_mode_exclude_apps: Vec::new(),
            ids,
            keys: Bindings::default(),
            open_file,
            guide,
            ok,
            cancel,
            apply,
            fonts: None,
            updates: Updates::new(update_install::can_install())
                .with_smart_app_control(update_install::smart_app_control_is_on()),
            update_steps: None,
            sync_status: None,
            sync_line: None,
            words_problems: String::new(),
            layout_due: false,
            dirty: false,
        };
        app.show(&app.file.settings().clone());
        app.set_dirty(false);
        app.show_problems();
        app.show_words_problems();
        app.read_update_settings();
        app
    }

    fn items(&self) -> impl Iterator<Item = &Item> {
        self.pages.iter().flat_map(|page| &page.items)
    }

    /// Sets every control to `settings`; the window is dirty or not as before.
    fn show(&mut self, settings: &Settings) {
        self.keys = settings.keys.clone();
        self.code_mode_apps = settings.code_mode_apps.clone();
        self.code_mode_exclude_apps = settings.code_mode_exclude_apps.clone();
        self.game_mode_apps = settings.game_mode_apps.clone();
        self.game_mode_exclude_apps = settings.game_mode_exclude_apps.clone();
        self.rebuild_marks(settings);
        self.rebuild_plugins(settings);
        let custom_layouts = &self.custom_layouts;
        for item in self.pages.iter_mut().flat_map(|page| &mut page.items) {
            match item {
                Item::List {
                    control,
                    list,
                    values,
                    ..
                } => {
                    let entries = list.entries_with_custom(settings, custom_layouts);
                    send(*control, CB_RESETCONTENT, 0, 0);
                    for label in &entries.labels {
                        let label = HSTRING::from(label.as_str());
                        send(*control, CB_ADDSTRING, 0, label.as_ptr() as isize);
                    }
                    send(*control, CB_SETCURSEL, entries.selected, 0);
                    *values = entries.values;
                }
                Item::Check { control, check, .. } => set_check(*control, check.get(settings)),
                Item::Marks { .. } | Item::Plugins { .. } => {}
                Item::Heading(_)
                | Item::Button { .. }
                | Item::Keys(_)
                | Item::Update(_)
                | Item::WordsProblems(_) => {}
            }
        }
        self.show_keys();
    }

    /// Rebuilds the mark check boxes on the Punctuation page for `settings`.
    fn rebuild_marks(&mut self, settings: &Settings) {
        let Some(punct_index) = PAGES
            .iter()
            .position(|page| page.section == Section::Punctuation)
        else {
            return;
        };
        let panel = self.pages[punct_index].panel;
        let map = settings.punctuation_map();
        let active_marks = map.marks();
        let mut rebuilt = false;
        for item in &mut self.pages[punct_index].items {
            let Item::Marks { marks } = item else {
                continue;
            };
            for (_, control) in marks.drain(..) {
                // SAFETY: child check box created by this window.
                let _ = unsafe { DestroyWindow(control) };
            }
            for mark in active_marks {
                let control = child(
                    panel,
                    w!("BUTTON"),
                    &choices::mark_label(mark),
                    WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32,
                    self.ids.next(),
                );
                if let Some(fonts) = &self.fonts {
                    send(control, WM_SETFONT, fonts.text.0 as usize, 1);
                }
                set_check(control, choices::mark_full_width(settings, mark.key));
                marks.push((mark.key, control));
            }
            rebuilt = true;
        }
        if rebuilt && self.fonts.is_some() {
            self.relayout_window();
        }
    }

    /// Rebuilds the plugin rows on the Plugins page from `<dir>/plugins` and `settings`.
    fn rebuild_plugins(&mut self, settings: &Settings) {
        let Some(plugins_index) = PAGES
            .iter()
            .position(|page| page.section == Section::Plugins)
        else {
            return;
        };
        let listed = self
            .dir()
            .ok()
            .map(|dir| plugins::list(&dir))
            .unwrap_or_default();
        let panel = self.pages[plugins_index].panel;
        let mut rebuilt = false;
        for item in &mut self.pages[plugins_index].items {
            let Item::Plugins { empty_note, rows } = item else {
                continue;
            };
            for row in rows.drain(..) {
                // SAFETY: child controls created by this window.
                unsafe {
                    let _ = DestroyWindow(row.control);
                    if let Some(configure) = row.configure {
                        let _ = DestroyWindow(configure);
                    }
                    let _ = DestroyWindow(row.remove);
                    let _ = DestroyWindow(row.note);
                }
            }
            show(*empty_note, listed.is_empty());
            for entry in &listed {
                let check = PluginCheck::new(entry);
                let disabled = if check.usable { 0 } else { WS_DISABLED.0 };
                let control = child(
                    panel,
                    w!("BUTTON"),
                    &check.label,
                    WS_TABSTOP.0 | disabled | BS_AUTOCHECKBOX as u32,
                    self.ids.next(),
                );
                let configure = (check.id == "sync"
                    && check.usable
                    && check.program_path.is_some())
                .then(|| {
                    child(
                        panel,
                        w!("BUTTON"),
                        choices::CONFIGURE_SYNC,
                        WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
                        self.ids.next(),
                    )
                });
                let remove = child(
                    panel,
                    w!("BUTTON"),
                    choices::REMOVE_PLUGIN,
                    WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
                    self.ids.next(),
                );
                let line = configure.and(self.sync_line.as_deref());
                let note = check.note(line);
                let note = child(panel, w!("STATIC"), &note, SS_NOPREFIX.0, ID_NOTE);
                if let Some(fonts) = &self.fonts {
                    for ctrl in [Some(control), configure, Some(remove), Some(note)]
                        .into_iter()
                        .flatten()
                    {
                        send(ctrl, WM_SETFONT, fonts.text.0 as usize, 1);
                    }
                }
                set_check(control, check.get(settings));
                rows.push(PluginRow {
                    control,
                    configure,
                    remove,
                    note,
                    check,
                });
            }
            rebuilt = true;
        }
        if rebuilt && self.fonts.is_some() {
            self.relayout_window();
        }
        self.read_sync_status();
    }

    /// The row of the sync plugin, when its program can run.
    fn sync_row(&self) -> Option<&PluginRow> {
        self.items().find_map(|item| match item {
            Item::Plugins { rows, .. } => rows.iter().find(|row| row.configure.is_some()),
            _ => None,
        })
    }

    /// Asks te-sync, on a thread of its own, whether this device syncs. Only while the list of
    /// plugins is shown and the plugin is on (docs/adr/0028-sync-plugin.md).
    fn read_sync_status(&mut self) {
        let on = |row: &&PluginRow| row.check.get(self.file.settings());
        let Some(exe) = self
            .sync_row()
            .filter(on)
            .and_then(|row| row.check.program_path.clone())
        else {
            self.sync_status = None;
            self.show_sync_line(None);
            return;
        };
        let Ok(dir) = self.dir() else {
            return;
        };
        if PAGES[self.current].section != Section::Plugins {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let status = sync_client::fetch_status(&exe, &dir);
            // The window may be gone by now.
            let _ = sender.send(sync_client::status_line(&status, sync_client::now_secs()));
        });
        self.sync_status = Some(receiver);
        // SAFETY: our own window; the timer ends with the answer or the window.
        unsafe { SetTimer(Some(self.window), SYNC_TIMER, SYNC_POLL_MS, None) };
    }

    fn poll_sync_status(&mut self) {
        match self.sync_status.as_ref().map(Receiver::try_recv) {
            Some(Err(TryRecvError::Empty)) => return,
            Some(Ok(line)) => self.show_sync_line(line),
            Some(Err(TryRecvError::Disconnected)) | None => {}
        }
        self.sync_status = None;
        // SAFETY: the timer `read_sync_status` set on our own window.
        let _ = unsafe { KillTimer(Some(self.window), SYNC_TIMER) };
    }

    fn show_sync_line(&mut self, line: Option<String>) {
        if line == self.sync_line {
            return;
        }
        if let Some(row) = self.sync_row() {
            set_text(row.note, &row.check.note(line.as_deref()));
        }
        self.sync_line = line;
        self.relayout_in_place(None);
    }

    /// The settings as the controls show them.
    fn read(&self) -> Settings {
        let mut settings = self.file.settings().clone();
        for item in self.items() {
            match item {
                Item::List {
                    control, values, ..
                } => {
                    let index = send(*control, CB_GETCURSEL, 0, 0);
                    if let Some(value) = usize::try_from(index).ok().and_then(|i| values.get(i)) {
                        value.apply(&mut settings);
                    }
                }
                Item::Check { control, check, .. } => check.set(&mut settings, checked(*control)),
                Item::Marks { marks } => {
                    for (key, control) in marks {
                        choices::set_mark_full_width(&mut settings, *key, checked(*control));
                    }
                }
                Item::Plugins { rows, .. } => {
                    for row in rows {
                        row.check.set(&mut settings, checked(row.control));
                    }
                }
                Item::Heading(_)
                | Item::Button { .. }
                | Item::Keys(_)
                | Item::Update(_)
                | Item::WordsProblems(_) => {}
            }
        }
        settings.keys = self.keys.clone();
        settings.code_mode_apps = self.code_mode_apps.clone();
        settings.code_mode_exclude_apps = self.code_mode_exclude_apps.clone();
        settings.game_mode_apps = self.game_mode_apps.clone();
        settings.game_mode_exclude_apps = self.game_mode_exclude_apps.clone();
        settings
    }

    /// Shows each action's keys and what the checks find.
    fn show_keys(&mut self) {
        let settings = self.read();
        let keymap = settings.keymap();
        let findings = settings.key_findings(Platform::Windows);
        for item in self.items() {
            let Item::Keys(row) = item else {
                continue;
            };
            set_text(
                row.keys,
                &list_label(keymap.keys(row.action), Platform::Windows),
            );
            let (text, serious) = choices::findings_text(&findings, row.action);
            set_text(row.note, &text);
            let id = if serious { 0 } else { ID_NOTE };
            // SAFETY: our own control; the ID only picks its text color.
            unsafe { SetWindowLongPtrW(row.note, GWLP_ID, id as isize) };
            let custom = self.keys.get(row.action).is_some();
            // SAFETY: only queried, then our own control gets the focus: a hidden
            // button cannot keep it.
            unsafe {
                if !custom && GetFocus() == row.restore {
                    let _ = SetFocus(Some(row.record));
                }
            }
            // A hidden button that is not disabled still answers the keyboard.
            enable(row.restore, custom);
            show(row.restore, custom);
        }
        self.relayout_keys();
        self.show_applying(&settings);
    }

    /// Greys out the settings that change nothing with the others as they are.
    fn show_applying(&self, settings: &Settings) {
        for item in self.items() {
            let (key, controls) = match item {
                Item::List {
                    label,
                    control,
                    list,
                    ..
                } => (list.key(), [Some(*control), Some(*label)]),
                Item::Check { control, check, .. } => (check.key(), [Some(*control), None]),
                _ => continue,
            };
            let applies = settings.applies(key);
            // SAFETY: only queried, then our own control gets the focus: a disabled one
            // cannot keep it.
            unsafe {
                if !applies && controls[0] == Some(GetFocus()) {
                    let _ = SetFocus(Some(self.tabs));
                }
            }
            for control in controls.into_iter().flatten() {
                enable(control, applies);
            }
        }
    }

    fn update_row(&self) -> Option<&UpdateRow> {
        self.items().find_map(|item| match item {
            Item::Update(row) => Some(row),
            _ => None,
        })
    }

    /// Runs `te-plugin` in the user's folder on a thread of its own.
    fn work_on_update(
        &mut self,
        work: impl FnOnce(&dyn Fn(&[&str]) -> Result<String, String>, &Sender<Step>) + Send + 'static,
    ) {
        let dir = self.dir();
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let te_plugin = |arguments: &[&str]| {
                let exe = catalog_client::find_te_plugin()?;
                catalog_client::run_te_plugin(&exe, dir.as_ref().map_err(String::clone)?, arguments)
            };
            work(&te_plugin, &sender);
        });
        self.update_steps = Some(receiver);
        // SAFETY: our own window; the timer ends with the work or the window.
        unsafe { SetTimer(Some(self.window), UPDATE_TIMER, UPDATE_POLL_MS, None) };
    }

    fn read_update_settings(&mut self) {
        self.updates.read_settings();
        self.work_on_update(|te_plugin, steps| {
            let settings = te_plugin(&["update-channel", "--json"])
                .and_then(|reply| catalog_client::parse_channel_json(&reply))
                .and_then(|channel| {
                    let reply = te_plugin(&["auto-update", "--json"])?;
                    Ok((channel, catalog_client::parse_auto_json(&reply)?))
                });
            let on = matches!(settings, Ok((_, Some(Auto::Notify | Auto::Download))));
            if on && update_install::can_install() {
                // Removing te.ime takes the task away but leaves the choice. A failure shows
                // when the user chooses again.
                let _ = schedule::ensure();
            }
            // The window may be gone by now, here and below.
            let _ = steps.send(Step::Settings(settings));
        });
        self.show_update();
    }

    /// After the settings were read: asks a user who has not chosen yet. One who has chosen to
    /// be told may have missed the notification, so the window looks by itself.
    fn follow_update_settings(&mut self) {
        if self.updates.take_question() {
            let auto = if dialogs::ask_auto_update(self.window) {
                Auto::Notify
            } else {
                Auto::Off
            };
            self.set_auto_update(auto);
        } else if self.updates.auto().is_some_and(|auto| auto != Auto::Off) {
            self.check_update();
        }
    }

    /// Takes effect at once, like the source. The task comes before the choice and goes after
    /// it, so whichever step fails, nothing runs that the user did not choose.
    fn set_auto_update(&mut self, chosen: Auto) {
        if self.updates.busy() {
            return;
        }
        self.updates.start_auto();
        self.work_on_update(move |te_plugin, steps| {
            let store = || {
                let reply = te_plugin(&["auto-update", chosen.as_str(), "--json"])?;
                catalog_client::parse_auto_json(&reply)?;
                Ok(chosen)
            };
            let set = if chosen == Auto::Off {
                store().and_then(|chosen| schedule::remove().map(|()| chosen))
            } else {
                schedule::ensure().and_then(|()| store())
            };
            let _ = steps.send(Step::Auto(set));
        });
        self.show_update();
    }

    fn auto_update_chosen(&mut self) {
        let Some(row) = self.update_row() else {
            return;
        };
        let chosen = usize::try_from(send(row.auto, CB_GETCURSEL, 0, 0))
            .ok()
            .and_then(|index| Auto::ALL.get(index).copied());
        if let Some(chosen) = chosen.filter(|chosen| Some(*chosen) != self.updates.auto()) {
            self.set_auto_update(chosen);
        }
    }

    /// Takes effect at once, as te-plugin keeps it: it is not one of the settings that 套用
    /// saves. te-plugin answers in a few hundredths of a second.
    fn set_update_source(&mut self) {
        let Some(row) = self.update_row() else {
            return;
        };
        let chosen = usize::try_from(send(row.source, CB_GETCURSEL, 0, 0))
            .ok()
            .and_then(|index| Channel::ALL.get(index).copied());
        let Some(chosen) = chosen.filter(|chosen| Some(*chosen) != self.updates.channel()) else {
            return;
        };
        if self.updates.busy() {
            return;
        }
        let set = self.dir().and_then(|dir| {
            let exe = catalog_client::find_te_plugin()?;
            let arguments = ["update-channel", chosen.as_str(), "--json"];
            let reply = catalog_client::run_te_plugin(&exe, &dir, &arguments)?;
            catalog_client::parse_channel_json(&reply)
        });
        self.updates.channel_set(set);
        self.show_update();
    }

    /// Nothing is checked until this button is pressed.
    fn check_update(&mut self) {
        if self.updates.busy() {
            return;
        }
        self.updates.start_check();
        self.work_on_update(|te_plugin, steps| {
            let check = te_plugin(&["check-update", "--json"])
                .and_then(|reply| catalog_client::parse_update_json(&reply))
                .unwrap_or_else(UpdateCheck::failed);
            let _ = steps.send(Step::Checked(check));
        });
        self.show_update();
    }

    fn install_update(&mut self) {
        let Some(channel) = self.updates.channel().filter(|_| !self.updates.busy()) else {
            return;
        };
        let owner = self.window.0 as isize;
        self.updates.start_install();
        self.work_on_update(move |te_plugin, steps| {
            let installed = te_plugin(&["download-update", "--json"])
                .and_then(|reply| catalog_client::parse_download_json(&reply))
                .and_then(|download| {
                    let _ = steps.send(Step::Installing);
                    let done = update_install::request(owner, &download.folder, channel)?;
                    Ok(done.then_some(download.version))
                });
            let _ = steps.send(Step::Installed(installed));
        });
        self.show_update();
    }

    fn poll_update(&mut self) {
        let mut settings_read = false;
        while let Some(steps) = &self.update_steps {
            match steps.try_recv() {
                Ok(step) => {
                    settings_read |= matches!(step, Step::Settings(Ok(_)));
                    self.updates.take(step);
                }
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => self.updates.lost(),
            }
            if !self.updates.busy() {
                self.update_steps = None;
            }
            self.show_update();
        }
        // SAFETY: the timer `work_on_update` set on our own window.
        let _ = unsafe { KillTimer(Some(self.window), UPDATE_TIMER) };
        if settings_read {
            self.follow_update_settings();
        }
    }

    /// Shows what the last action found, or that one is running.
    fn show_update(&mut self) {
        let Some(row) = self.update_row() else {
            return;
        };
        let busy = self.updates.busy();
        let status = self.updates.status(env!("CARGO_PKG_VERSION"));
        let plugins = self.updates.plugins_text();
        focus::hold(self.window);
        enable(row.check, !busy);
        let source = self
            .updates
            .channel()
            .and_then(|channel| Channel::ALL.iter().position(|known| *known == channel));
        for control in [row.source_label, row.source] {
            // With only the list off, the label's mnemonic would look for another control.
            enable(control, !busy && source.is_some());
        }
        send(row.source, CB_SETCURSEL, source.unwrap_or(usize::MAX), 0);
        let auto = self
            .updates
            .auto()
            .and_then(|auto| Auto::ALL.iter().position(|known| *known == auto));
        for control in [row.auto_label, row.auto] {
            enable(control, !busy && auto.is_some());
        }
        send(row.auto, CB_SETCURSEL, auto.unwrap_or(usize::MAX), 0);
        for (button, shown) in [
            (row.install, self.updates.offers_install()),
            (row.open, self.updates.page().is_some()),
            (row.catalog, self.updates.offers_plugins()),
        ] {
            // A hidden button that is not disabled still answers its mnemonic.
            enable(button, shown && !busy);
            show(button, shown);
        }
        let mut changed = [(row.status, status), (row.plugins, plugins)]
            .map(|(control, new)| (control, new.unwrap_or_default()))
            .to_vec();
        changed.retain(|(control, new)| text(*control) != *new);
        for (control, new) in &changed {
            set_text(*control, new);
            show(*control, !new.is_empty());
        }
        // SAFETY: only queried.
        let on_page = unsafe { IsChild(self.panel(), row.check) }.as_bool();
        let instead = if on_page { row.check } else { self.tabs };
        let last = [row.plugins, row.open, row.status]
            .into_iter()
            .find(|control| is_shown(*control));
        if busy {
            focus::keep_keys(self.window);
        } else {
            focus::release(self.window, instead);
        }
        if changed.is_empty() {
            return;
        }
        self.relayout_in_place(last);
        for (text, _) in changed {
            if is_shown(text) {
                // SAFETY: our own control; tells screen readers to read its new text.
                unsafe {
                    NotifyWinEvent(
                        EVENT_OBJECT_LIVEREGIONCHANGED,
                        text,
                        OBJID_CLIENT.0,
                        CHILDID_SELF as i32,
                    );
                }
            }
        }
    }

    /// The window again after rows came or went on the page shown, still scrolled to where it
    /// was, or as far as it takes to see `target`.
    fn relayout_in_place(&mut self, target: Option<HWND>) {
        if self.fonts.is_none() || self.postpone_layout() {
            return;
        }
        let panel = self.panel();
        let position = scroll_position(panel).nPos;
        self.relayout_window();
        scroll_panel(panel, position);
        self.cover_recorded();
        if let Some(target) = target {
            self.reveal(target);
        }
    }

    /// A minimized window has neither its size nor its monitor: it is laid out when it is back.
    fn postpone_layout(&mut self) -> bool {
        // SAFETY: only queries our own window.
        self.layout_due = unsafe { IsIconic(self.window) }.as_bool();
        self.layout_due
    }

    fn layout_if_due(&mut self) {
        if self.layout_due {
            self.relayout_in_place(None);
        }
    }

    fn open_release(&mut self) -> Result<(), String> {
        let Some(page) = self.updates.page() else {
            return Ok(());
        };
        if dialogs::shell_open(self.window, page, None) {
            Ok(())
        } else {
            Err(format!("無法開啟下載頁：\n{page}"))
        }
    }

    fn open_guide(&self) -> Result<(), String> {
        let page = choices::GUIDE_URL;
        if dialogs::shell_open(self.window, page, None) {
            Ok(())
        } else {
            Err(format!("無法開啟瀏覽器：\n{page}"))
        }
    }

    fn update_plugins(&mut self) -> Result<(), String> {
        self.browse_plugin_catalog()?;
        let installed: Vec<(String, String)> = plugins::list(&self.dir()?)
            .into_iter()
            .filter_map(|listed| listed.plugin.ok())
            .map(|plugin| (plugin.id, plugin.version))
            .collect();
        self.updates.forget_updated_plugins(&installed);
        self.show_update();
        Ok(())
    }

    fn set_dirty(&mut self, dirty: bool) {
        self.dirty = dirty;
        // SAFETY: our own controls.
        unsafe {
            // A disabled button cannot keep the focus; 確定 takes it.
            if !dirty && GetFocus() == self.apply {
                let _ = SetFocus(Some(self.ok));
            }
        }
        enable(self.apply, dirty);
    }

    /// Shows the bar when the last read of the file skipped lines; the window grows or
    /// shrinks with it.
    fn show_problems(&mut self) {
        let count = self.file.problems().len();
        let was_shown = is_shown(self.bar);
        if count > 0 {
            set_text(self.bar, &choices::problems_summary(count));
        }
        show(self.bar, count > 0);
        show(self.bar_button, count > 0);
        if was_shown != (count > 0) && self.fonts.is_some() {
            self.relayout_window();
        }
    }

    /// Shows which lines of the custom words files are not read, as they are now.
    fn show_words_problems(&mut self) {
        let Some(control) = self.items().find_map(|item| match item {
            Item::WordsProblems(control) => Some(*control),
            _ => None,
        }) else {
            return;
        };
        let problems: Vec<String> = self
            .dir()
            .map(|dir| {
                [CustomWordsFile::Phrases, CustomWordsFile::English]
                    .into_iter()
                    .filter_map(|file| file.problem(&dir))
                    .collect()
            })
            .unwrap_or_default();
        let text = problems.join("\n");
        if text == self.words_problems {
            return;
        }
        set_text(control, &text);
        show(control, !text.is_empty());
        self.relayout_in_place(Some(if text.is_empty() { self.tabs } else { control }));
        self.words_problems = text;
    }

    fn relayout_window(&mut self) {
        if self.postpone_layout() {
            return;
        }
        let mut rect = RECT::default();
        // SAFETY: our own window and a writable rectangle.
        let dpi = unsafe {
            let _ = GetWindowRect(self.window, &mut rect);
            GetDpiForWindow(self.window)
        };
        self.layout(dpi, Some(rect));
    }

    /// Places the controls of page `index` at their unscrolled places; returns its height.
    fn place_page(&self, index: usize, dpi: u32, fonts: &Fonts) -> i32 {
        let px = |value| scale(value, dpi);
        let place = |window: HWND, x, y, width, height| {
            // SAFETY: our own control.
            let _ = unsafe { MoveWindow(window, x, y, width, height, true) };
        };
        let left = px(MARGIN);
        let field_left = left + px(FIELD_LEFT);
        let width = px(CONTENT_WIDTH);
        let button_top = |y| y + (px(ROW_HEIGHT) - px(BUTTON_HEIGHT)) / 2;
        // The closed list's height follows its font; it is centered in the row.
        let place_list = |list: HWND, y| {
            place(list, field_left, y, px(FIELD_WIDTH), px(LIST_HEIGHT));
            let mut shown = RECT::default();
            // SAFETY: our own control and a writable rectangle.
            let _ = unsafe { GetWindowRect(list, &mut shown) };
            let offset = ((px(ROW_HEIGHT) - (shown.bottom - shown.top)) / 2).max(0);
            place(
                list,
                field_left,
                y + offset,
                px(FIELD_WIDTH),
                px(LIST_HEIGHT),
            );
        };
        let mut y = px(MARGIN) / 2;
        for (position, item) in self.pages[index].items.iter().enumerate() {
            match item {
                Item::Heading(control) => {
                    if position > 0 {
                        y += px(SECTION_GAP);
                    }
                    place(*control, left, y, width, px(HEADING_HEIGHT));
                    y += px(HEADING_HEIGHT);
                }
                Item::List { label, control, .. } => {
                    place(*label, left, y, px(LABEL_WIDTH), px(ROW_HEIGHT));
                    place_list(*control, y);
                    y += px(ROW_HEIGHT);
                }
                Item::Check { control, more, .. } => {
                    let width = if *more { px(LABEL_WIDTH) } else { width };
                    place(*control, left, y, width, px(ROW_HEIGHT));
                    if !more {
                        y += px(ROW_HEIGHT);
                    }
                }
                Item::Plugins { empty_note, rows } => {
                    // The buttons above act on the whole page, not on the first plugin.
                    y += px(SECTION_GAP);
                    if rows.is_empty() {
                        let height = text_height(*empty_note, fonts.text, width);
                        place(*empty_note, left, y, width, height);
                        y += height + px(NOTE_GAP);
                    } else {
                        let remove_x = left + width - px(SMALL_BUTTON_WIDTH);
                        let note_left = left + px(PLUGIN_NOTE_INDENT);
                        let note_width = width - px(PLUGIN_NOTE_INDENT);
                        for row in rows {
                            let check_width = if let Some(configure) = row.configure {
                                let sync_x = remove_x - px(SYNC_BUTTON_WIDTH + BUTTON_GAP);
                                place(
                                    configure,
                                    sync_x,
                                    button_top(y),
                                    px(SYNC_BUTTON_WIDTH),
                                    px(BUTTON_HEIGHT),
                                );
                                width - px(SMALL_BUTTON_WIDTH + SYNC_BUTTON_WIDTH + BUTTON_GAP * 2)
                            } else {
                                width - px(SMALL_BUTTON_WIDTH + BUTTON_GAP)
                            };
                            place(row.control, left, y, check_width, px(ROW_HEIGHT));
                            place(
                                row.remove,
                                remove_x,
                                button_top(y),
                                px(SMALL_BUTTON_WIDTH),
                                px(BUTTON_HEIGHT),
                            );
                            y += px(ROW_HEIGHT);
                            let height = text_height(row.note, fonts.text, note_width);
                            show(row.note, height > 0);
                            place(row.note, note_left, y, note_width, height);
                            if height > 0 {
                                y += height + px(NOTE_GAP);
                            }
                        }
                    }
                }
                Item::Button {
                    control,
                    column,
                    more,
                    ..
                } => {
                    let x = match column {
                        Some(column) => left + px((ROW_BUTTON_WIDTH + BUTTON_GAP) * *column as i32),
                        None => field_left,
                    };
                    place(
                        *control,
                        x,
                        button_top(y),
                        px(ROW_BUTTON_WIDTH),
                        px(BUTTON_HEIGHT),
                    );
                    if !more {
                        y += px(ROW_HEIGHT);
                    }
                }
                Item::WordsProblems(control) => {
                    if is_shown(*control) {
                        y += px(NOTE_GAP);
                        let height = text_height(*control, fonts.text, width);
                        place(*control, left, y, width, height);
                        y += height + px(NOTE_GAP);
                    }
                }
                Item::Marks { marks } => {
                    let column_width = width / MARK_COLUMNS as i32;
                    for (i, (_, control)) in marks.iter().enumerate() {
                        let column = (i % MARK_COLUMNS) as i32;
                        let row = (i / MARK_COLUMNS) as i32;
                        place(
                            *control,
                            left + column * column_width,
                            y + row * px(MARK_HEIGHT),
                            column_width,
                            px(MARK_HEIGHT),
                        );
                    }
                    y += marks.len().div_ceil(MARK_COLUMNS) as i32 * px(MARK_HEIGHT);
                }
                Item::Update(row) => {
                    // Lines up with the lists above: the values with their left edge, the
                    // buttons with their right one.
                    let button_width = px(WIDE_BUTTON_WIDTH);
                    let button_left = field_left + px(FIELD_WIDTH) - button_width;
                    let line = text_height(row.version, fonts.text, px(FIELD_WIDTH));
                    let inset = ((px(ROW_HEIGHT) - line) / 2).max(0);
                    place(row.label, left, y, px(LABEL_WIDTH), px(ROW_HEIGHT));
                    let lines: [(HWND, &[HWND]); 3] = [
                        (row.version, &[row.check]),
                        (row.status, &[row.install, row.open]),
                        (row.plugins, &[row.catalog]),
                    ];
                    for (text, buttons) in lines {
                        if text != row.version && !is_shown(text) {
                            continue;
                        }
                        let buttons = || {
                            let shown =
                                |button: &&HWND| **button == row.check || is_shown(**button);
                            buttons.iter().filter(shown)
                        };
                        let text_width = if buttons().next().is_some() {
                            px(FIELD_WIDTH - BUTTON_GAP) - button_width
                        } else {
                            px(FIELD_WIDTH)
                        };
                        let height = text_height(text, fonts.text, text_width);
                        place(text, field_left, y + inset, text_width, height);
                        let mut below = y;
                        for button in buttons() {
                            place(
                                *button,
                                button_left,
                                button_top(below),
                                button_width,
                                px(BUTTON_HEIGHT),
                            );
                            below += px(ROW_HEIGHT);
                        }
                        y = below.max(y + (height + inset * 2).max(px(ROW_HEIGHT)));
                        if text == row.version {
                            place(row.source_label, left, y, px(LABEL_WIDTH), px(ROW_HEIGHT));
                            place_list(row.source, y);
                            y += px(ROW_HEIGHT);
                            if is_shown(row.auto) {
                                place(row.auto_label, left, y, px(LABEL_WIDTH), px(ROW_HEIGHT));
                                place_list(row.auto, y);
                                y += px(ROW_HEIGHT);
                            }
                        }
                    }
                }
                Item::Keys(row) => {
                    place(row.label, left, y, px(LABEL_WIDTH), px(ROW_HEIGHT));
                    let mut x = field_left;
                    place(row.keys, x, y, px(KEYS_WIDTH), px(ROW_HEIGHT));
                    x += px(KEYS_WIDTH + BUTTON_GAP);
                    for button in [row.record, row.more, row.restore] {
                        place(
                            button,
                            x,
                            button_top(y),
                            px(SMALL_BUTTON_WIDTH),
                            px(BUTTON_HEIGHT),
                        );
                        x += px(SMALL_BUTTON_WIDTH + BUTTON_GAP);
                    }
                    y += px(ROW_HEIGHT);
                    let height = text_height(row.note, fonts.text, px(FIELD_WIDTH));
                    show(row.note, height > 0);
                    place(row.note, field_left, y, px(FIELD_WIDTH), height);
                    if height > 0 {
                        y += height + px(NOTE_GAP);
                    }
                }
            }
        }
        y + px(MARGIN) / 2
    }

    /// The keys page again after its notes changed, keeping where it was scrolled to.
    fn relayout_keys(&mut self) {
        let Some(fonts) = &self.fonts else {
            return;
        };
        let Some(index) = PAGES.iter().position(|page| page.section == Section::Keys) else {
            return;
        };
        let panel = self.pages[index].panel;
        let position = scroll_position(panel).nPos;
        scroll_panel(panel, 0);
        // SAFETY: our own panel.
        let dpi = unsafe { GetDpiForWindow(panel) };
        let content = self.place_page(index, dpi, fonts);
        let mut view = RECT::default();
        // SAFETY: our own panel and a writable rectangle.
        let _ = unsafe { GetClientRect(panel, &mut view) };
        set_range(panel, content, view.bottom);
        scroll_panel(panel, position);
        self.cover_recorded();
    }

    /// The box that records a shortcut lies over its row and does not move with the others.
    fn cover_recorded(&self) {
        if let Some((page, item)) = self.recording
            && let Some(Item::Keys(row)) = self.pages[page].items.get(item)
        {
            self.cover(row.keys);
        }
    }

    /// Places every control for `dpi` and sizes the window to fit, moving it to `suggested` (the
    /// system's rectangle after a DPI change, on the monitor it is moving to, or where it is
    /// when it only changes size) or centering it on its monitor.
    fn layout(&mut self, dpi: u32, suggested: Option<RECT>) {
        let fonts = Fonts::new(dpi);
        self.set_fonts(&fonts);
        let px = |value| scale(value, dpi);
        let content = (0..self.pages.len())
            .map(|index| self.place_page(index, dpi, &fonts))
            .max()
            .unwrap_or_default();

        let bar = if is_shown(self.bar) {
            px(BAR_HEIGHT)
        } else {
            0
        };
        let mut tab = RECT::default();
        send(self.tabs, TCM_GETITEMRECT, 0, &raw mut tab as isize);
        // Only the tabs themselves: the panel below stands for the page the control would frame.
        let tabs = tab.bottom;
        let header = bar + px(TABS_GAP) + tabs;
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
            header + footer,
            area.map(|area| area.bottom - area.top - frame_height),
            header + footer + px(ROW_HEIGHT) * MIN_ROWS_SHOWN,
        );
        let view = height - header - footer;
        let scrollbar = if view < content {
            // SAFETY: no preconditions.
            unsafe { GetSystemMetricsForDpi(SM_CXVSCROLL, dpi) }
        } else {
            0
        };
        let width = px(MARGIN) * 2 + px(CONTENT_WIDTH) + scrollbar;
        let place = |window: HWND, x, y, width, height| {
            // SAFETY: our own control.
            let _ = unsafe { MoveWindow(window, x, y, width, height, true) };
        };
        let bar_button_width = px(WIDE_BUTTON_WIDTH);
        place(
            self.bar,
            px(MARGIN),
            0,
            px(CONTENT_WIDTH) - bar_button_width,
            bar,
        );
        place(
            self.bar_button,
            width - px(MARGIN) - bar_button_width,
            (bar - px(BUTTON_HEIGHT)) / 2,
            bar_button_width,
            px(BUTTON_HEIGHT),
        );
        place(
            self.tabs,
            px(MARGIN) / 2,
            bar + px(TABS_GAP),
            width - px(MARGIN),
            tabs,
        );
        for (index, page) in self.pages.iter().enumerate() {
            // The controls are back at their unscrolled places.
            place(page.panel, 0, header, width, view);
            let content = self.place_page(index, dpi, &fonts);
            set_range(page.panel, content, view);
        }

        let button_top = header + view + (footer - px(BUTTON_HEIGHT)) / 2;
        let mut x = width - px(MARGIN);
        for button in [self.apply, self.cancel, self.ok] {
            x -= px(BUTTON_WIDTH);
            place(button, x, button_top, px(BUTTON_WIDTH), px(BUTTON_HEIGHT));
            x -= px(BUTTON_GAP);
        }
        let mut x = px(MARGIN);
        for (button, width) in [
            (self.open_file, WIDE_BUTTON_WIDTH),
            (self.guide, GUIDE_BUTTON_WIDTH),
        ] {
            place(button, x, button_top, px(width), px(BUTTON_HEIGHT));
            x += px(width + BUTTON_GAP);
        }
        // The old fonts go only now that no control uses them.
        self.fonts = Some(fonts);

        let (width, height) = (width + frame_width, height + frame_height);
        let (x, y) = match suggested {
            Some(rect) => (rect.left, kept_within(rect.top, height, area)),
            None => centered(area, width, height),
        };
        // SAFETY: our own window. Without CS_VREDRAW a new height would leave the footer's old
        // background where the panel now ends, so the whole window is painted again. The window
        // does not clip its children, so its background covers the panels' controls too: those
        // that did not move, such as a plugin's note, must be painted again.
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
            let _ = RedrawWindow(
                Some(self.window),
                None,
                None,
                RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN,
            );
        }
    }

    fn set_fonts(&self, fonts: &Fonts) {
        let set = |window: HWND, font: HFONT| {
            send(window, WM_SETFONT, font.0 as usize, 1);
        };
        for window in [
            self.bar,
            self.bar_button,
            self.tabs,
            self.recorder,
            self.open_file,
            self.guide,
            self.ok,
            self.cancel,
            self.apply,
        ] {
            set(window, fonts.text);
        }
        for item in self.items() {
            match item {
                Item::Heading(control) => set(*control, fonts.heading),
                Item::WordsProblems(control) => set(*control, fonts.text),
                Item::List { label, control, .. } => {
                    set(*label, fonts.text);
                    set(*control, fonts.text);
                }
                Item::Check { control, .. } | Item::Button { control, .. } => {
                    set(*control, fonts.text);
                }
                Item::Plugins { empty_note, rows } => {
                    set(*empty_note, fonts.text);
                    for row in rows {
                        for control in [Some(row.control), row.configure, Some(row.remove)]
                            .into_iter()
                            .flatten()
                            .chain([row.note])
                        {
                            set(control, fonts.text);
                        }
                    }
                }
                Item::Marks { marks } => {
                    for (_, control) in marks {
                        set(*control, fonts.text);
                    }
                }
                Item::Update(row) => {
                    for control in [
                        row.label,
                        row.version,
                        row.check,
                        row.source_label,
                        row.source,
                        row.auto_label,
                        row.auto,
                        row.status,
                        row.install,
                        row.open,
                        row.plugins,
                        row.catalog,
                    ] {
                        set(control, fonts.text);
                    }
                }
                Item::Keys(row) => {
                    for control in [
                        row.label,
                        row.keys,
                        row.record,
                        row.more,
                        row.restore,
                        row.note,
                    ] {
                        set(control, fonts.text);
                    }
                }
            }
        }
    }

    fn panel(&self) -> HWND {
        self.pages[self.current].panel
    }

    /// Shows tab `index`; the keyboard moves to the tabs if it was on the page that goes.
    fn select_page(&mut self, index: usize) {
        if index == self.current || index >= self.pages.len() {
            return;
        }
        self.stop_recording(false);
        let old = self.panel();
        // SAFETY: our own windows; the focus is only queried.
        let had_focus = unsafe { IsChild(old, GetFocus()) }.as_bool();
        self.current = index;
        send(self.tabs, TCM_SETCURSEL, index, 0);
        show(self.panel(), true);
        show(old, false);
        if had_focus {
            // SAFETY: our own control.
            let _ = unsafe { SetFocus(Some(self.tabs)) };
        }
        self.read_sync_status();
    }

    /// The tab control changed the selection itself.
    fn page_selected(&mut self) {
        if let Ok(index) = usize::try_from(send(self.tabs, TCM_GETCURSEL, 0, 0)) {
            self.select_page(index);
        }
    }

    fn turn_page(&mut self, forward: bool) {
        self.select_page(turned(self.current, self.pages.len(), forward));
    }

    /// Scrolls a control that Tab or a mnemonic moved the focus to into view.
    fn reveal(&self, focus: HWND) {
        let panel = self.panel();
        // SAFETY: our own panel; `focus` is only queried.
        if !unsafe { IsChild(panel, focus) }.as_bool() {
            return;
        }
        let mut shown = RECT::default();
        let mut view = RECT::default();
        // SAFETY: windows of this thread and writable rectangles.
        unsafe {
            let _ = GetWindowRect(focus, &mut shown);
            let _ = GetClientRect(panel, &mut view);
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
        unsafe { MapWindowPoints(None, Some(panel), &mut corners) };
        // SAFETY: our own panel.
        let margin = scale(SECTION_GAP, unsafe { GetDpiForWindow(panel) });
        let position = scroll_position(panel).nPos;
        if corners[0].y < 0 {
            scroll_panel(panel, position + corners[0].y - margin);
        } else if corners[1].y > view.bottom {
            scroll_panel(panel, position + corners[1].y - view.bottom + margin);
        }
    }

    fn command(&mut self, control: HWND, id: u16, code: u32) -> Outcome {
        let result = match id {
            // Enter while the window holds the keyboard for a disabled button was not meant to
            // close it, which would end the download without a word.
            ID_OK if focus::holds(self.window) && focus::on_window(self.window) => {
                return Outcome::Stay;
            }
            ID_OK if self.dirty => self.save(),
            ID_OK | ID_CANCEL => return Outcome::Close,
            ID_APPLY => self.save(),
            ID_OPEN_FILE => self.open_file(),
            ID_GUIDE => self.open_guide(),
            ID_BAR_BUTTON => {
                self.problem_details();
                Ok(())
            }
            _ => return self.control_command(control, code),
        };
        match result {
            Ok(()) if id == ID_OK => Outcome::Close,
            Ok(()) => Outcome::Stay,
            Err(text) => Outcome::Failed(text),
        }
    }

    fn control_command(&mut self, control: HWND, code: u32) -> Outcome {
        let mut found = None;
        for (page, items) in self.pages.iter().enumerate() {
            for (index, item) in items.items.iter().enumerate() {
                let hit = match item {
                    Item::List { control: c, .. }
                    | Item::Check { control: c, .. }
                    | Item::Button { control: c, .. } => *c == control,
                    Item::Plugins { rows, .. } => rows.iter().any(|row| {
                        row.control == control
                            || row.configure == Some(control)
                            || row.remove == control
                    }),
                    Item::Marks { marks } => marks.iter().any(|(_, c)| *c == control),
                    Item::Keys(row) => [row.record, row.more, row.restore].contains(&control),
                    Item::Update(row) => {
                        let buttons = [row.check, row.install, row.open, row.catalog];
                        buttons.contains(&control) || [row.source, row.auto].contains(&control)
                    }
                    Item::Heading(_) | Item::WordsProblems(_) => false,
                };
                if hit {
                    found = Some((page, index));
                }
            }
        }
        let Some((page, index)) = found else {
            return Outcome::Stay;
        };
        let list_changed = match &self.pages[page].items[index] {
            Item::List { list, .. } if code == CBN_SELCHANGE => Some(*list),
            _ => None,
        };
        let result = match &self.pages[page].items[index] {
            Item::List { .. } if code == CBN_SELCHANGE => {
                if matches!(
                    list_changed,
                    Some(List::ZhuyinLayout | List::PunctuationPreset)
                ) {
                    let mut settings = self.read();
                    if let Ok(dir) = self.dir() {
                        settings.resolve_custom_layout(&dir);
                    }
                    self.rebuild_marks(&settings);
                }
                self.set_dirty(true);
                self.show_keys();
                Ok(())
            }
            Item::Check { .. } | Item::Marks { .. } if code == BN_CLICKED => {
                self.set_dirty(true);
                self.show_applying(&self.read());
                Ok(())
            }
            Item::Plugins { rows, .. } if code == BN_CLICKED => {
                let configure_target = rows.iter().find_map(|row| {
                    (row.configure == Some(control))
                        .then(|| row.check.program_path.clone())
                        .flatten()
                });
                if let Some(program_path) = configure_target {
                    let dir = self.dir();
                    dir.map(|dir| {
                        let font = self.fonts.as_ref().map(|f| f.text);
                        crate::sync_dialog::show(self.window, font, &program_path, &dir);
                        if self.dirty {
                            self.read_sync_status();
                        } else {
                            self.reread();
                        }
                    })
                } else {
                    let remove_target = rows.iter().find_map(|row| {
                        (row.remove == control)
                            .then(|| (row.check.id.clone(), row.check.name.clone()))
                    });
                    if let Some((id, name)) = remove_target {
                        self.remove_plugin(&id, &name)
                    } else {
                        self.set_dirty(true);
                        Ok(())
                    }
                }
            }
            Item::Button { command, .. } if code == BN_CLICKED => self.run(*command),
            Item::Update(row) if control == row.source || control == row.auto => {
                let is_source = control == row.source;
                // Arrow keys in the open list only move along it until it closes, and closing it
                // without a choice leaves the list where they moved it.
                let open = send(control, CB_GETDROPPEDSTATE, 0, 0) != 0;
                if code == CBN_SELENDCANCEL {
                    self.show_update();
                } else if code == CBN_CLOSEUP || (code == CBN_SELCHANGE && !open) {
                    if is_source {
                        self.set_update_source();
                    } else {
                        self.auto_update_chosen();
                    }
                }
                Ok(())
            }
            Item::Update(row) if code == BN_CLICKED => {
                if control == row.check {
                    self.check_update();
                    Ok(())
                } else if control == row.install {
                    self.install_update();
                    Ok(())
                } else if control == row.open {
                    self.open_release()
                } else {
                    self.update_plugins()
                }
            }
            Item::Keys(row) if code == BN_CLICKED => {
                if control == row.record {
                    self.toggle_recording(page, index);
                } else if control == row.more {
                    self.more(row.action, row.more);
                } else {
                    self.keys.clear(row.action);
                    self.set_dirty(true);
                    self.show_keys();
                }
                Ok(())
            }
            _ => Ok(()),
        };
        match result {
            Ok(()) => Outcome::Stay,
            Err(text) => Outcome::Failed(text),
        }
    }

    fn run(&mut self, command: Command) -> Result<(), String> {
        match command {
            Command::ForgetLearned => self.forget_learned(),
            Command::BrowsePluginCatalog => self.browse_plugin_catalog(),
            Command::InstallPluginFolder => self.install_plugin_folder(),
            Command::ReloadPlugins => {
                let settings = self.read();
                self.rebuild_plugins(&settings);
                Ok(())
            }
            Command::OpenPhrases => self.open_custom_words(CustomWordsFile::Phrases, "自訂詞檔"),
            Command::OpenEnglishWords => {
                self.open_custom_words(CustomWordsFile::English, "自訂英文詞檔")
            }
            Command::OpenPlugins => self.open_subfolder(PLUGINS_DIR, "外掛資料夾"),
            Command::OpenKeymaps => self.open_subfolder(KEYMAPS_DIR, "鍵位資料夾"),
            Command::ManageCodeApps | Command::ManageGameApps => {
                let kind = if command == Command::ManageGameApps {
                    AppList::Game
                } else {
                    AppList::Code
                };
                let mut settings = self.read();
                let font = self.fonts.as_ref().map(|f| f.text);
                if code_apps::show(self.window, font, &mut settings, kind) {
                    self.code_mode_apps = settings.code_mode_apps;
                    self.code_mode_exclude_apps = settings.code_mode_exclude_apps;
                    self.game_mode_apps = settings.game_mode_apps;
                    self.game_mode_exclude_apps = settings.game_mode_exclude_apps;
                    self.set_dirty(true);
                }
                Ok(())
            }
            Command::ResetKeys => {
                let mut settings = self.read();
                settings.reset_keys();
                self.show(&settings);
                self.set_dirty(true);
                Ok(())
            }
            Command::ResetAll => self.reset_all(),
            Command::Export => self.export(),
            Command::Import => self.import(),
        }
    }

    fn toggle_recording(&mut self, page: usize, index: usize) {
        if self.recording == Some((page, index)) {
            self.stop_recording(true);
            return;
        }
        self.stop_recording(false);
        let Some(Item::Keys(row)) = self.pages[page].items.get(index) else {
            return;
        };
        let (keys, button) = (row.keys, row.record);
        set_text(button, choices::STOP);
        self.cover(keys);
        show(keys, false);
        self.recording = Some((page, index));
        record::start(self.recorder);
    }

    /// Puts the recording box over `keys`, a little larger.
    fn cover(&self, keys: HWND) {
        let mut rect = RECT::default();
        // SAFETY: our own controls and a writable rectangle.
        unsafe {
            let _ = GetWindowRect(keys, &mut rect);
            let mut corners = [
                POINT {
                    x: rect.left,
                    y: rect.top,
                },
                POINT {
                    x: rect.right,
                    y: rect.bottom,
                },
            ];
            MapWindowPoints(None, Some(self.pages[self.current].panel), &mut corners);
            let inset = scale(2, GetDpiForWindow(keys));
            let _ = SetWindowPos(
                self.recorder,
                Some(HWND_TOP),
                corners[0].x,
                corners[0].y + inset,
                corners[1].x - corners[0].x,
                corners[1].y - corners[0].y - inset * 2,
                SWP_NOACTIVATE,
            );
        }
    }

    /// Ends the recording, if any; `refocus` gives the keyboard to its 錄製 button, as when the
    /// recording ends by a key rather than by the user moving elsewhere.
    fn stop_recording(&mut self, refocus: bool) {
        let Some((page, index)) = self.recording.take() else {
            return;
        };
        let Some(Item::Keys(row)) = self.pages[page].items.get(index) else {
            return;
        };
        set_text(row.record, choices::RECORD);
        show(row.keys, true);
        if refocus {
            // SAFETY: our own control.
            let _ = unsafe { SetFocus(Some(row.record)) };
        }
        record::stop();
    }

    /// The keyboard left the recording box: the recording ends, unless it went to the
    /// recording's own 取消 button, whose click ends it.
    fn focus_left(&mut self, focus: HWND) {
        if !self.cancels_recording(focus) {
            self.stop_recording(false);
        }
    }

    fn cancels_recording(&self, control: HWND) -> bool {
        self.recording.is_some_and(|(page, index)| {
            matches!(self.pages[page].items.get(index), Some(Item::Keys(row)) if row.record == control)
        })
    }

    /// Takes the key without moving the keyboard back, which would undo the click that moved
    /// it; a click on 取消 drops the key.
    fn key_recorded_after_leaving(&mut self, key: KeyTrigger, focus: HWND) {
        if !self.cancels_recording(focus) {
            self.key_recorded(key, false);
        }
    }

    fn key_recorded(&mut self, key: KeyTrigger, refocus: bool) {
        let Some((page, index)) = self.recording else {
            return;
        };
        let Some(Item::Keys(row)) = self.pages[page].items.get(index) else {
            return;
        };
        let action = row.action;
        self.stop_recording(refocus);
        self.add_key(action, key);
    }

    /// Gives `action` the key after the checks and the user agree.
    fn add_key(&mut self, action: KeyAction, key: KeyTrigger) {
        let mut settings = self.read();
        let take_from = match settings.adding_key(action, key, Platform::Windows) {
            Adding::Nothing => return,
            Adding::Refused(text) => {
                message(self.window, &text, MB_OK | MB_ICONWARNING);
                return;
            }
            Adding::Ask {
                warnings,
                question,
                take_from,
            } => {
                if !ask(self.window, &choices::question_text(&warnings, &question)) {
                    return;
                }
                take_from
            }
            Adding::Add => Vec::new(),
        };
        settings.add_key(action, key, &take_from);
        self.keys = settings.keys;
        self.set_dirty(true);
        self.show_keys();
    }

    /// The menu of a key row: remove one of its keys or all of them, or add a tap.
    fn more(&mut self, action: KeyAction, button: HWND) {
        let settings = self.read();
        let keys = settings.keymap().keys(action).to_vec();
        let taps = action.taps();
        let mut items: Vec<Option<MenuItem>> = keys
            .iter()
            .enumerate()
            .map(|(i, key)| {
                Some(MenuItem {
                    id: MENU_REMOVE + i as u32,
                    text: format!("移除「{}」", choices::key_label(*key)),
                    enabled: true,
                })
            })
            .collect();
        items.push(Some(MenuItem {
            id: MENU_CLEAR,
            text: choices::CLEAR_ALL.to_owned(),
            enabled: !keys.is_empty(),
        }));
        if !taps.is_empty() {
            items.push(None);
            items.extend(taps.iter().enumerate().map(|(i, tap)| {
                Some(MenuItem {
                    id: MENU_TAP + i as u32,
                    text: format!("加入「{}」", choices::key_label(*tap)),
                    enabled: !keys.iter().any(|key| key.overlaps(*tap)),
                })
            }));
        }
        let Some(chosen) = dialogs::menu(self.window, button, &items) else {
            return;
        };
        if let Some(tap) = chosen
            .checked_sub(MENU_TAP)
            .and_then(|i| taps.get(i as usize))
        {
            self.add_key(action, *tap);
            return;
        }
        let removed = match chosen {
            MENU_CLEAR => None,
            _ => match chosen
                .checked_sub(MENU_REMOVE)
                .and_then(|i| keys.get(i as usize))
            {
                Some(key) => Some(*key),
                None => return,
            },
        };
        let mut settings = settings;
        match settings.remove_key(action, removed) {
            Ok(()) => {
                self.keys = settings.keys;
                self.set_dirty(true);
                self.show_keys();
            }
            Err(text) => {
                message(self.window, &text, MB_OK | MB_ICONWARNING);
            }
        }
    }

    fn path(&self) -> Result<&Path, String> {
        self.file
            .path()
            .ok_or_else(|| "找不到設定資料夾（%APPDATA%）".to_owned())
    }

    /// The te.ime folder, which holds the settings file.
    fn dir(&self) -> Result<PathBuf, String> {
        self.path()?
            .parent()
            .map(Path::to_path_buf)
            .ok_or_else(|| "找不到設定資料夾（%APPDATA%）".to_owned())
    }

    /// Shows what the file now holds: read again whatever its stamp, so what the window shows
    /// is what the next save starts from.
    fn reread(&mut self) {
        if let Ok(dir) = self.dir() {
            share_folder(&dir);
        }
        self.file.reload();
        self.show(&self.file.settings().clone());
        self.set_dirty(false);
        self.show_problems();
    }

    /// Saves only what the controls changed, so a width the toggle key saved while the window
    /// was open stays (docs/adr/0034-punctuation-width.md).
    fn save(&mut self) -> Result<(), String> {
        self.stop_recording(false);
        let settings = self.read();
        let path = self.path()?.to_path_buf();
        file::save_changes(&path, &settings, self.file.settings())
            .map_err(|error| format!("無法儲存設定檔：\n{}\n\n{error}", path.display()))?;
        self.reread();
        Ok(())
    }

    fn reset_all(&mut self) -> Result<(), String> {
        if !ask(self.window, choices::RESET_ALL_QUESTION) {
            return Ok(());
        }
        let path = self.path()?.to_path_buf();
        file::reset_all(&path)
            .map_err(|error| format!("無法重設設定檔：\n{}\n\n{error}", path.display()))?;
        self.reread();
        Ok(())
    }

    /// Writes the settings the window shows to a file the user picks.
    fn export(&mut self) -> Result<(), String> {
        let Some(sections) = dialogs::ask_export(self.window) else {
            return Ok(());
        };
        let Some(target) = dialogs::save_path(self.window) else {
            return Ok(());
        };
        let text = self.read().export(&sections, Platform::Windows);
        std::fs::write(&target, text)
            .map_err(|error| format!("無法匯出設定：\n{}\n\n{error}", target.display()))?;
        message(
            self.window,
            &format!("已匯出：\n{}", target.display()),
            MB_OK | MB_ICONINFORMATION,
        );
        Ok(())
    }

    /// Reads a file the user picks, shows what it would change and imports it into the
    /// settings file after a backup.
    fn import(&mut self) -> Result<(), String> {
        if self.dirty && !ask(self.window, choices::DISCARD_QUESTION) {
            return Ok(());
        }
        let Some(source) = dialogs::open_path(self.window) else {
            return Ok(());
        };
        let text = core_settings::read_import(&source)
            .map_err(|error| format!("無法讀取：\n{}\n\n{error}", source.display()))?;
        let preview = core_settings::preview_import(self.file.settings(), &text, Platform::Windows)
            .map_err(|error| format!("{}\n\n{}", source.display(), error.describe()))?;
        if preview.changed.is_empty() {
            message(
                self.window,
                choices::SAME_SETTINGS,
                MB_OK | MB_ICONINFORMATION,
            );
            return Ok(());
        }
        let name = source
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let summary = choices::import_summary(&name, &preview);
        if !message(self.window, &summary, MB_YESNO | MB_ICONQUESTION) {
            return Ok(());
        }
        let path = self.path()?.to_path_buf();
        file::import(&path, &text)
            .map_err(|error| format!("無法匯入設定：\n{}\n\n{error}", path.display()))?;
        self.reread();
        Ok(())
    }

    /// Lists the lines the last read skipped and offers to open the file.
    fn problem_details(&mut self) {
        let details = choices::problems_details(self.file.problems());
        if message(self.window, &details, MB_YESNO | MB_ICONINFORMATION)
            && let Err(text) = self.open_file()
        {
            show_error(self.window, &text);
        }
    }

    /// Asks first: the words cannot be brought back.
    fn forget_learned(&mut self) -> Result<(), String> {
        let dir = self.dir()?;
        if !ask(self.window, choices::FORGET_QUESTION) {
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

    /// Picks a local plugin folder, inspects it, asks confirmation, and installs into `plugins/<id>`.
    fn browse_plugin_catalog(&mut self) -> Result<(), String> {
        let dir = self.dir()?;
        let exe = crate::catalog_client::find_te_plugin()?;
        let font = self.fonts.as_ref().map(|f| f.text);
        crate::catalog_dialog::show(self.window, font, &exe, &dir);
        let settings = self.read();
        self.rebuild_plugins(&settings);
        Ok(())
    }

    fn install_plugin_folder(&mut self) -> Result<(), String> {
        let dir = self.dir()?;
        let Some(source) = dialogs::open_folder(self.window, "選擇外掛資料夾") else {
            return Ok(());
        };
        let plugin = plugins::inspect_folder(&source)
            .map_err(|error| format!("無法安裝外掛：\n{}\n\n{error}", source.display()))?;
        let already_installed = dir.join(PLUGINS_DIR).join(&plugin.id).exists();
        let summary = choices::plugin_install_summary(&plugin, already_installed);
        if !message(self.window, &summary, MB_YESNO | MB_ICONQUESTION) {
            return Ok(());
        }
        let installed = plugins::install_from_folder(&dir, &source, already_installed)
            .map_err(|error| format!("無法安裝外掛：\n{}\n\n{error}", source.display()))?;
        let settings = self.read();
        self.rebuild_plugins(&settings);
        message(
            self.window,
            &choices::plugin_installed_notice(&installed.name),
            MB_OK | MB_ICONINFORMATION,
        );
        Ok(())
    }

    /// Asks confirmation, removes `<dir>/plugins/<id>/`, and clears any stale `disabled_plugins`
    /// entry in the settings file without discarding unsaved edits on other pages.
    fn remove_plugin(&mut self, id: &str, name: &str) -> Result<(), String> {
        let dir = self.dir()?;
        if !ask(self.window, &choices::plugin_remove_question(id, name)) {
            return Ok(());
        }
        let removed = plugins::remove(&dir, id)
            .map_err(|error| format!("無法移除外掛「{id}」：\n{error}"))?;
        if !removed {
            let settings = self.read();
            self.rebuild_plugins(&settings);
            return Err(format!("找不到外掛「{id}」"));
        }
        let mut settings = self.read();
        settings.set_plugin_enabled(id, true);
        if self
            .file
            .settings()
            .disabled_plugins
            .iter()
            .any(|d| d == id)
            && let Ok(path) = self.path().map(Path::to_path_buf)
        {
            let base = self.file.settings().clone();
            let mut edited = base.clone();
            edited.set_plugin_enabled(id, true);
            if file::save_changes(&path, &edited, &base).is_ok() {
                self.file.reload();
            }
        }
        self.rebuild_plugins(&settings);
        Ok(())
    }

    /// Opens `subfolder` under the te.ime folder in Explorer, made first if there is none yet.
    fn open_subfolder(&mut self, subfolder: &str, name: &str) -> Result<(), String> {
        let folder = self.dir()?.join(subfolder);
        std::fs::create_dir_all(&folder)
            .map_err(|error| format!("無法建立{name}：\n{}\n\n{error}", folder.display()))?;
        if dialogs::shell_open(self.window, &folder, None) {
            Ok(())
        } else {
            Err(format!("無法開啟{name}：\n{}", folder.display()))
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
        self.open_in_editor(&path, "設定檔")
    }

    /// The user's own words with readings, or their own English words.
    fn open_custom_words(&self, file: CustomWordsFile, name: &str) -> Result<(), String> {
        let dir = self.dir()?;
        let path = file
            .made_in(&dir)
            .map_err(|error| format!("無法建立{name}：\n{}\n\n{error}", dir.display()))?;
        share_folder(&dir);
        self.open_in_editor(&path, name)
    }

    /// Opens a text file with the program its type opens with; without one, with Notepad, which
    /// is always there.
    fn open_in_editor(&self, path: &Path, name: &str) -> Result<(), String> {
        let argument = format!("\"{}\"", path.display());
        if dialogs::shell_open(self.window, path, None)
            || dialogs::shell_open(self.window, "notepad.exe", Some(&argument))
        {
            Ok(())
        } else {
            Err(format!("無法開啟{name}：\n{}", path.display()))
        }
    }

    /// The file may have been edited by hand while the window was in the background.
    /// Unsaved changes in the window are kept.
    fn reload_if_changed(&mut self) {
        if !self.dirty && self.file.refresh() {
            let settings = self.file.settings().clone();
            self.show(&settings);
        } else {
            self.read_sync_status();
        }
        self.show_problems();
        self.show_words_problems();
    }
}

/// The controls of one row of `PAGES`, added to `items`.
fn create_row(panel: HWND, row: Row, ids: &mut Ids, items: &mut Vec<Item>) {
    let static_style = SS_NOPREFIX.0 | SS_CENTERIMAGE.0;
    let button = |text: &str, style: i32, id| {
        child(panel, w!("BUTTON"), text, WS_TABSTOP.0 | style as u32, id)
    };
    match row {
        Row::Heading(text) => items.push(Item::Heading(child(
            panel,
            w!("STATIC"),
            text,
            static_style,
            0,
        ))),
        Row::List(text, list) => items.push(Item::List {
            label: child(panel, w!("STATIC"), text, SS_CENTERIMAGE.0, 0),
            control: child(
                panel,
                w!("COMBOBOX"),
                "",
                WS_TABSTOP.0 | WS_VSCROLL.0 | CBS_DROPDOWNLIST as u32,
                ids.next(),
            ),
            list,
            values: Vec::new(),
        }),
        Row::Check(text, check) => items.push(Item::Check {
            control: button(text, BS_AUTOCHECKBOX, ids.next()),
            check,
            more: false,
        }),
        Row::CheckAndButton(text, check, button_text, command) => items.extend([
            Item::Check {
                control: button(text, BS_AUTOCHECKBOX, ids.next()),
                check,
                more: true,
            },
            Item::Button {
                control: button(button_text, BS_PUSHBUTTON, ids.next()),
                command,
                column: None,
                more: false,
            },
        ]),
        Row::Button(text, command) => items.push(Item::Button {
            control: button(text, BS_PUSHBUTTON, ids.next()),
            command,
            column: None,
            more: false,
        }),
        Row::Buttons(buttons) => {
            for (column, &(text, command)) in buttons.iter().enumerate() {
                items.push(Item::Button {
                    control: button(text, BS_PUSHBUTTON, ids.next()),
                    command,
                    column: Some(column),
                    more: column + 1 < buttons.len(),
                });
            }
        }
        Row::WordsProblems => {
            let control = child(panel, w!("STATIC"), "", SS_NOPREFIX.0, 0);
            show(control, false);
            items.push(Item::WordsProblems(control));
        }
        Row::Marks => items.push(Item::Marks { marks: Vec::new() }),
        Row::Update => {
            let text = |text| child(panel, w!("STATIC"), text, SS_NOPREFIX.0, 0);
            let list = |id| {
                let style = WS_TABSTOP.0 | WS_VSCROLL.0 | CBS_DROPDOWNLIST as u32;
                child(panel, w!("COMBOBOX"), "", style, id)
            };
            let row = UpdateRow {
                label: child(panel, w!("STATIC"), choices::VERSION, static_style, 0),
                version: text(env!("CARGO_PKG_VERSION")),
                check: button(choices::CHECK_UPDATE, BS_PUSHBUTTON, ids.next()),
                source_label: child(
                    panel,
                    w!("STATIC"),
                    choices::UPDATE_SOURCE,
                    SS_CENTERIMAGE.0,
                    0,
                ),
                source: list(ids.next()),
                auto_label: child(
                    panel,
                    w!("STATIC"),
                    choices::AUTO_UPDATE,
                    SS_CENTERIMAGE.0,
                    0,
                ),
                auto: list(ids.next()),
                status: text(""),
                install: button(choices::INSTALL_UPDATE, BS_PUSHBUTTON, ids.next()),
                open: button(choices::OPEN_RELEASE, BS_PUSHBUTTON, ids.next()),
                plugins: text(""),
                catalog: button(choices::UPDATE_PLUGINS, BS_PUSHBUTTON, ids.next()),
            };
            for later in [row.status, row.install, row.open, row.plugins, row.catalog] {
                show(later, false);
            }
            for later in [row.install, row.open, row.catalog] {
                enable(later, false);
            }
            for channel in Channel::ALL {
                let label = HSTRING::from(channel.label());
                send(row.source, CB_ADDSTRING, 0, label.as_ptr() as isize);
            }
            for auto in Auto::ALL {
                let label = HSTRING::from(auto.label());
                send(row.auto, CB_ADDSTRING, 0, label.as_ptr() as isize);
            }
            for control in [row.auto_label, row.auto] {
                show(control, update_install::can_install());
            }
            items.push(Item::Update(row));
        }
        Row::Plugins => {
            let empty_note = child(
                panel,
                w!("STATIC"),
                choices::NO_PLUGINS,
                SS_NOPREFIX.0,
                ID_NOTE,
            );
            items.push(Item::Plugins {
                empty_note,
                rows: Vec::new(),
            });
        }
        Row::Keys(context) => {
            for action in choices::actions(context) {
                let label = child(panel, w!("STATIC"), action.label(), static_style, 0);
                let keys = child(panel, w!("STATIC"), "", static_style | SS_ENDELLIPSIS.0, 0);
                let record = button(choices::RECORD, BS_PUSHBUTTON, ids.next());
                let more = button(choices::MORE, BS_PUSHBUTTON, ids.next());
                let restore = button(choices::RESTORE, BS_PUSHBUTTON, ids.next());
                let note = child(panel, w!("STATIC"), "", SS_NOPREFIX.0, ID_NOTE);
                items.push(Item::Keys(KeyRow {
                    action,
                    label,
                    keys,
                    record,
                    more,
                    restore,
                    note,
                }));
            }
        }
    }
}

fn centered(area: Option<RECT>, width: i32, height: i32) -> (i32, i32) {
    let Some(area) = area else {
        return (CW_USEDEFAULT, CW_USEDEFAULT);
    };
    (
        area.left + ((area.right - area.left - width) / 2).max(0),
        area.top + ((area.bottom - area.top - height) / 2).max(0),
    )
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

/// Sets the scroll range of a panel whose controls are at their unscrolled places.
fn set_range(panel: HWND, content: i32, view: i32) {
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
    unsafe { SetScrollInfo(panel, SB_VERT, &range, true) };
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

/// The footer, and the problem bar while it shows, in their own colors.
fn paint(window: HWND) {
    let mut paint = PAINTSTRUCT::default();
    // SAFETY: our own window and its own bar, painted between BeginPaint and EndPaint.
    unsafe {
        let dc = BeginPaint(window, &mut paint);
        let mut client = RECT::default();
        let _ = GetClientRect(window, &mut client);
        let footer = RECT {
            top: client.bottom - scale(FOOTER_HEIGHT, GetDpiForWindow(window)),
            ..client
        };
        FillRect(dc, &footer, GetSysColorBrush(COLOR_3DFACE));
        if let Ok(tabs) = GetDlgItem(Some(window), i32::from(ID_TABS)) {
            let mut shown = RECT::default();
            let _ = GetClientRect(tabs, &mut shown);
            let mut end = [POINT {
                x: 0,
                y: shown.bottom,
            }];
            MapWindowPoints(Some(tabs), Some(window), &mut end);
            let header = RECT {
                bottom: end[0].y,
                ..client
            };
            FillRect(dc, &header, GetSysColorBrush(COLOR_3DFACE));
        }
        if let Ok(bar) = GetDlgItem(Some(window), i32::from(ID_BAR))
            && is_shown(bar)
        {
            let mut shown = RECT::default();
            let _ = GetClientRect(bar, &mut shown);
            let strip = RECT {
                bottom: shown.bottom,
                ..client
            };
            FillRect(dc, &strip, GetSysColorBrush(COLOR_INFOBK));
        }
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
            let control = HWND(lparam.0 as *mut c_void);
            match with_app(|app| app.command(control, id, code)) {
                Some(Outcome::Close) => {
                    with_app(|app| app.stop_recording(false));
                    // SAFETY: our own window, on its thread.
                    let _ = unsafe { DestroyWindow(window) };
                }
                Some(Outcome::Failed(text)) => show_error(window, &text),
                Some(Outcome::Stay) | None => {}
            }
            LRESULT(0)
        }
        WM_NOTIFY => {
            // SAFETY: for this message `lparam` points to the header of the notification.
            let header = unsafe { (lparam.0 as *const NMHDR).as_ref() };
            if header.is_some_and(|header| header.code == TCN_SELCHANGE) {
                with_app(App::page_selected);
            }
            LRESULT(0)
        }
        WM_ACTIVATE => {
            if (wparam.0 & 0xffff) as u32 != WA_INACTIVE {
                with_app(App::reload_if_changed);
            } else {
                focus::remember(window);
            }
            // SAFETY: default handling, which gives the window itself the focus.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
        WM_SETFOCUS => {
            // The control that started a job on the update rows gets it back with the answer.
            if !focus::holds(window) {
                focus::restore(window);
            }
            LRESULT(0)
        }
        WM_SIZE => {
            if wparam.0 as u32 == SIZE_RESTORED {
                with_app(App::layout_if_due);
                // The controls of a minimized window take no focus: a job that ended meanwhile
                // left it with the window.
                if focus::on_window(window) && !focus::holds(window) {
                    focus::restore(window);
                }
            }
            // SAFETY: default handling.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
        WM_DPICHANGED => {
            let dpi = (wparam.0 & 0xffff) as u32;
            // SAFETY: for this message `lparam` is NULL or points to the suggested rectangle.
            let suggested = unsafe { (lparam.0 as *const RECT).as_ref() }.copied();
            with_app(|app| app.layout(dpi, suggested));
            LRESULT(0)
        }
        // Labels and check boxes sit on the window color; notes are secondary text, the bar
        // takes the colors of tooltips.
        WM_CTLCOLORSTATIC => {
            let dc = HDC(wparam.0 as *mut c_void);
            // SAFETY: the control is this window's or one of the panels', the message
            // forwarded by `panel_proc`; its ID is only read.
            let id = unsafe { GetDlgCtrlID(HWND(lparam.0 as *mut c_void)) };
            let (text, background) = match u16::try_from(id) {
                Ok(ID_NOTE) => (COLOR_GRAYTEXT, COLOR_WINDOW),
                Ok(ID_BAR) => (COLOR_INFOTEXT, COLOR_INFOBK),
                _ => (COLOR_WINDOWTEXT, COLOR_WINDOW),
            };
            // SAFETY: the device context belongs to the control being drawn.
            unsafe {
                SetTextColor(dc, COLORREF(GetSysColor(text)));
                SetBkColor(dc, COLORREF(GetSysColor(background)));
                brush_result(GetSysColorBrush(background))
            }
        }
        // Push buttons sit on the footer or the bar, except those among the settings.
        WM_CTLCOLORBTN => {
            // SAFETY: a button of this window, or one of the panels' forwarded by
            // `panel_proc`; its ID is only read.
            let id = unsafe { GetDlgCtrlID(HWND(lparam.0 as *mut c_void)) };
            let color = match u16::try_from(id) {
                Ok(ID_OK | ID_CANCEL | ID_APPLY | ID_OPEN_FILE | ID_GUIDE) => COLOR_3DFACE,
                Ok(ID_BAR_BUTTON) => COLOR_INFOBK,
                _ => COLOR_WINDOW,
            };
            // SAFETY: system brushes need no cleanup.
            brush_result(unsafe { GetSysColorBrush(color) })
        }
        WM_PAINT => {
            paint(window);
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == UPDATE_TIMER => {
            with_app(App::poll_update);
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == SYNC_TIMER => {
            with_app(App::poll_sync_status);
            LRESULT(0)
        }
        // The wheel over the footer, or with a footer button focused, scrolls the settings.
        WM_MOUSEWHEEL => {
            if let Some(panel) = with_app(|app| app.panel()) {
                scroll_by_wheel(panel, wparam);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            focus::forget(window);
            // SAFETY: no preconditions.
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        // SAFETY: default handling of a message of our own window.
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

/// Ctrl+Tab, Ctrl+Shift+Tab, Ctrl+PageDown and Ctrl+PageUp turn the tabs, as in property
/// sheets; true when `message` was one of them.
fn turns_page(message: &MSG) -> bool {
    if message.message != WM_KEYDOWN {
        return false;
    }
    // SAFETY: GetKeyState has no preconditions; it reads this thread's keyboard state.
    let down = |vk: u16| unsafe { GetKeyState(i32::from(vk)) } < 0;
    if !down(VK_CONTROL.0) {
        return false;
    }
    let forward = match message.wParam.0 as u16 {
        vk if vk == VK_TAB.0 => !down(VK_SHIFT.0),
        vk if vk == VK_NEXT.0 => true,
        vk if vk == VK_PRIOR.0 => false,
        _ => return false,
    };
    // An open list closes with the change, and has to say so while the app can hear it.
    // SAFETY: reads this thread's focus; only a list knows the message.
    send(unsafe { GetFocus() }, CB_SHOWDROPDOWN, 0, 0);
    with_app(|app| app.turn_page(forward));
    true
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
    unsafe {
        RegisterClassExW(&class) != 0
            && RegisterClassExW(&panel) != 0
            && record::register(instance, class.hCursor)
    }
}

pub fn run() {
    // SAFETY: a named mutex this process holds until it exits.
    let mutex = unsafe { CreateMutexW(None, true, MUTEX) };
    // SAFETY: no preconditions; read right after the call that set it.
    if mutex.is_ok() && unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        bring_existing_forward();
        return;
    }
    // SAFETY: once on this thread before any COM object; the file dialogs need an apartment.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
    let controls = INITCOMMONCONTROLSEX {
        dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_STANDARD_CLASSES | ICC_TAB_CLASSES,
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
    let first = app.pages[0].items.iter().find_map(|item| match item {
        Item::List { control, .. } | Item::Check { control, .. } => Some(*control),
        _ => None,
    });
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
    // manager first, for Tab and the mnemonics, except keys for the recording box.
    unsafe {
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            let key = (WM_KEYFIRST..=WM_KEYLAST).contains(&message.message);
            if key && record::active() == Some(message.hwnd) {
                DispatchMessageW(&message);
                continue;
            }
            if turns_page(&message) {
                continue;
            }
            if message.message == WM_KEYDOWN && message.wParam.0 == usize::from(VK_F1.0) {
                let _ = SendMessageW(window, WM_COMMAND, Some(WPARAM(ID_GUIDE.into())), None);
                continue;
            }
            if !IsDialogMessageW(window, &message).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            let now = GetFocus();
            if now != focus {
                focus = now;
                // A click focuses a control while the button is still down; scrolling it
                // away then would lose the click.
                if key {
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
        // 96 dpi: content 818, bar, tabs and footer 92, frame 31.
        assert_eq!(client_height(818, 92, Some(1040 - 31), 220), 910);
        assert_eq!(client_height(818, 92, None, 220), 910);
        // A 875 px work area leaves 844 for the client: the panel shows 752 of 818.
        assert_eq!(client_height(818, 92, Some(875 - 31), 220), 844);
        // However short the work area, a few rows stay.
        assert_eq!(client_height(818, 92, Some(100), 220), 220);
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

    #[test]
    fn tabs_turn_around_at_either_end() {
        assert_eq!(turned(0, 5, true), 1);
        assert_eq!(turned(4, 5, true), 0);
        assert_eq!(turned(0, 5, false), 4);
        assert_eq!(turned(0, 0, true), 0);
    }
}
