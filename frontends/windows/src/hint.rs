//! Small popups next to the text: the zhuyin reading while a syllable is typed (the blue box
//! of ADR-0003), the list of candidates, and a short notice when the mode changes. They never
//! take focus, so typing stays in the application; only a candidate list takes clicks, and a
//! click on a row chooses it.
//!
//! The windows are created in the application's thread and DPI context: the positions TSF
//! reports are in that context, and declaring a different DPI awareness from inside someone
//! else's process would change how their windows scale.

use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Foundation::{
    COLORREF, ERROR_CLASS_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT,
    COLOR_WINDOW, COLOR_WINDOWTEXT, ClientToScreen, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET,
    DEFAULT_PITCH, DRAW_TEXT_FORMAT, DT_CALCRECT, DT_CENTER, DT_LEFT, DT_NOPREFIX, DT_RIGHT,
    DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, EndPaint, FF_DONTCARE, FW_NORMAL, FillRect,
    GetDC, GetMonitorInfoW, GetSysColor, HDC, HFONT, InvalidateRect, MONITOR_DEFAULTTONEAREST,
    MONITORINFO, MonitorFromRect, OUT_DEFAULT_PRECIS, PAINTSTRUCT, ReleaseDC, SelectObject,
    SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW, NotifyWinEvent};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetCapture, GetFocus, ReleaseCapture, SetCapture,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, CS_DROPSHADOW, CreateWindowExW, DefWindowProcW, DestroyWindow,
    EVENT_OBJECT_IME_CHANGE, EVENT_OBJECT_IME_HIDE, EVENT_OBJECT_IME_SHOW, GUITHREADINFO,
    GWLP_USERDATA, GetClientRect, GetCursorPos, GetGUIThreadInfo, GetWindowLongPtrW, GetWindowRect,
    GetWindowThreadProcessId, HTCLIENT, HTTRANSPARENT, HWND_TOPMOST, IDC_ARROW, IsWindow,
    IsWindowVisible, KillTimer, LoadCursorW, MA_NOACTIVATE, OBJID_CLIENT, PostMessageW,
    RegisterClassExW, SPI_GETHIGHCONTRAST, SW_HIDE, SWP_NOACTIVATE, SWP_SHOWWINDOW,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetTimer, SetWindowLongPtrW, SetWindowPos, SetWindowTextW,
    ShowWindow, SystemParametersInfoW, WM_CAPTURECHANGED, WM_CLOSE, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEACTIVATE, WM_NCDESTROY, WM_NCHITTEST, WM_PAINT, WM_TIMER, WNDCLASSEXW,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{HSTRING, PCWSTR, w};

use crate::com::module;
use crate::icon;

const CLASS: PCWSTR = w!("te.ime.hint");
const HIDE_TIMER: usize = 1;

/// Where a popup goes: the screen rectangle of the text it belongs to, and the window that
/// shows that text. Owning the popup by that window keeps it in the same z-order band, which
/// Store apps need.
#[derive(Clone, Copy, Debug)]
pub struct Anchor {
    pub rect: RECT,
    pub owner: HWND,
}

impl Anchor {
    /// The caret of this thread, or the mouse pointer when there is no caret.
    pub fn caret() -> Self {
        let mut info = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: the structure is a live local with its size set; points are converted in
        // place.
        unsafe {
            if GetGUIThreadInfo(GetCurrentThreadId(), &mut info).is_ok()
                && !info.hwndCaret.is_invalid()
            {
                let mut corners = [
                    POINT {
                        x: info.rcCaret.left,
                        y: info.rcCaret.top,
                    },
                    POINT {
                        x: info.rcCaret.right,
                        y: info.rcCaret.bottom,
                    },
                ];
                for corner in &mut corners {
                    let _ = ClientToScreen(info.hwndCaret, corner);
                }
                return Self {
                    rect: RECT {
                        left: corners[0].x,
                        top: corners[0].y,
                        right: corners[1].x,
                        bottom: corners[1].y,
                    },
                    owner: info.hwndCaret,
                };
            }
            let mut cursor = POINT::default();
            let _ = GetCursorPos(&mut cursor);
            Self {
                rect: RECT {
                    left: cursor.x,
                    top: cursor.y,
                    right: cursor.x,
                    bottom: cursor.y,
                },
                owner: GetFocus(),
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    Below,
    Above,
}

/// The open page of the candidate list, copied out of the engine so no borrow of it is held
/// while the popup is drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidateView {
    pub texts: Vec<String>,
    /// The select key of each candidate; empty while those keys still type.
    pub labels: Vec<char>,
    /// `None` while Enter still sends what was typed.
    pub highlighted: Option<usize>,
    pub page: usize,
    pub page_count: usize,
}

/// Called with the row index on the page when a candidate is clicked.
pub type Chooser = Rc<dyn Fn(usize)>;

/// A candidate row: the key that chooses it, then the text.
fn row_label(label: char, text: &str) -> String {
    format!("{label}. {text}")
}

/// The rows of a page; a candidate without a select key is only its text.
fn rows(view: &CandidateView) -> impl Iterator<Item = String> + '_ {
    view.texts
        .iter()
        .enumerate()
        .map(|(index, text)| match view.labels.get(index) {
            Some(&label) => row_label(label, text),
            None => text.clone(),
        })
}

/// The page counter below a list of several pages.
fn footer_text(page: usize, page_count: usize) -> Option<String> {
    (page_count > 1).then(|| format!("{}/{page_count}", page + 1))
}

/// What a screen reader gets as the popup's name: the rows in order.
fn accessible_name(view: &CandidateView) -> String {
    rows(view).collect::<Vec<_>>().join(" ")
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// What a popup draws. It is kept in the window's user data so `WM_PAINT` needs nothing from
/// the caller.
struct Content {
    points: i32,
    body: Body,
}

enum Body {
    Line(Vec<u16>),
    List(List),
}

struct List {
    rows: Vec<Vec<u16>>,
    highlighted: Option<usize>,
    footer: Option<Vec<u16>>,
    choose: Option<Chooser>,
    /// The row the left button went down on; a click chooses it only if released there.
    pressed: Cell<Option<usize>>,
}

impl List {
    /// `None` for a page without candidates: there is nothing to list.
    fn new(view: &CandidateView, choose: Option<Chooser>) -> Option<Self> {
        if view.texts.is_empty() {
            return None;
        }
        Some(Self {
            rows: rows(view).map(|row| units(&row)).collect(),
            highlighted: view.highlighted,
            footer: footer_text(view.page, view.page_count).map(|text| units(&text)),
            choose,
            pressed: Cell::new(None),
        })
    }

    fn lines(&self) -> impl Iterator<Item = &[u16]> {
        self.rows
            .iter()
            .map(Vec::as_slice)
            .chain(self.footer.as_deref())
    }

    fn line_count(&self) -> usize {
        self.rows.len() + usize::from(self.footer.is_some())
    }
}

/// Pixel sizes of a candidate list at one DPI, apart from the measured text. Every line, the
/// footer included, takes one row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Frame {
    border: i32,
    pad_x: i32,
    row_height: i32,
}

impl Frame {
    fn new(dpi: u32, text_height: i32) -> Self {
        Self {
            border: scale(1, dpi),
            pad_x: scale(8, dpi),
            row_height: text_height + scale(4, dpi),
        }
    }

    fn window_size(&self, text_width: i32, lines: usize) -> (i32, i32) {
        (
            text_width + 2 * self.pad_x + 2 * self.border,
            lines as i32 * self.row_height + 2 * self.border,
        )
    }

    /// Row `index` of a window whose client area is `client`; the highlight fills all of it.
    fn row(&self, index: usize, client: &RECT) -> RECT {
        let top = client.top + self.border + index as i32 * self.row_height;
        RECT {
            left: client.left + self.border,
            top,
            right: client.right - self.border,
            bottom: top + self.row_height,
        }
    }

    /// The candidate row at client height `y`, of `rows`; the footer and border are none.
    fn row_at(&self, y: i32, client: &RECT, rows: usize) -> Option<usize> {
        let offset = y - client.top - self.border;
        if offset < 0 || self.row_height <= 0 {
            return None;
        }
        let index = (offset / self.row_height) as usize;
        (index < rows).then_some(index)
    }

    fn text_area(&self, row: RECT) -> RECT {
        RECT {
            left: row.left + self.pad_x,
            right: row.right - self.pad_x,
            ..row
        }
    }
}

struct Palette {
    background: COLORREF,
    text: COLORREF,
    border: COLORREF,
    highlight: COLORREF,
    highlight_text: COLORREF,
}

fn high_contrast() -> bool {
    let mut contrast = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    // SAFETY: the structure is a live local with its size set.
    let queried = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            contrast.cbSize,
            Some((&raw mut contrast).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    queried.is_ok() && contrast.dwFlags.contains(HCF_HIGHCONTRASTON)
}

/// High contrast uses the user's colours; otherwise the popup follows the app theme with a
/// blue frame that sets it apart from the text, and the highlighted candidate is filled with
/// it.
fn palette() -> Palette {
    if high_contrast() {
        // SAFETY: GetSysColor has no preconditions.
        let (background, text, highlight, highlight_text) = unsafe {
            (
                GetSysColor(COLOR_WINDOW),
                GetSysColor(COLOR_WINDOWTEXT),
                GetSysColor(COLOR_HIGHLIGHT),
                GetSysColor(COLOR_HIGHLIGHTTEXT),
            )
        };
        return Palette {
            background: COLORREF(background),
            text: COLORREF(text),
            border: COLORREF(text),
            highlight: COLORREF(highlight),
            highlight_text: COLORREF(highlight_text),
        };
    }
    let (background, text, accent) = if icon::apps_are_dark() {
        (0x002B_2B2B, 0x00FF_FFFF, 0x00FF_C24C)
    } else {
        (0x00FF_FFFF, 0x001A_1A1A, 0x00C0_6700)
    };
    Palette {
        background: COLORREF(background),
        text: COLORREF(text),
        border: COLORREF(accent),
        highlight: COLORREF(accent),
        highlight_text: COLORREF(background),
    }
}

fn scale(value: i32, dpi: u32) -> i32 {
    (value * dpi as i32 + 48) / 96
}

fn window_dpi(window: HWND) -> u32 {
    // SAFETY: GetDpiForWindow returns 0 for an invalid window, handled below.
    match unsafe { GetDpiForWindow(window) } {
        0 => 96,
        dpi => dpi,
    }
}

fn create_font(points: i32, dpi: u32) -> HFONT {
    // SAFETY: plain GDI object creation; the caller deletes the font.
    unsafe {
        CreateFontW(
            -(points * dpi as i32 / 72),
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
            w!("Microsoft JhengHei UI"),
        )
    }
}

/// Runs `body` with the popup font selected into `dc`.
fn with_font<T>(dc: HDC, points: i32, dpi: u32, body: impl FnOnce() -> T) -> T {
    let font = create_font(points.max(1), dpi);
    // SAFETY: the font is selected out and deleted below, before it can be used again.
    let old = unsafe { SelectObject(dc, font.into()) };
    let result = body();
    // SAFETY: restores what was selected before and deletes the font created above.
    unsafe {
        SelectObject(dc, old);
        let _ = DeleteObject(font.into());
    }
    result
}

/// Draws `text` in `rect`, or measures it with `DT_CALCRECT`, in the font selected into `dc`.
fn draw(dc: HDC, text: &[u16], rect: &mut RECT, format: DRAW_TEXT_FORMAT) {
    // DrawTextW takes a mutable buffer because some flags edit the text.
    let mut buffer = text.to_vec();
    // SAFETY: the buffer and the rectangle are live locals.
    unsafe { DrawTextW(dc, &mut buffer, rect, DT_SINGLELINE | DT_NOPREFIX | format) };
}

fn text_size(dc: HDC, text: &[u16]) -> (i32, i32) {
    let mut rect = RECT::default();
    draw(dc, text, &mut rect, DT_CALCRECT);
    (rect.right - rect.left, rect.bottom - rect.top)
}

/// Frame and window size of `list`, measured in the font selected into `dc`.
fn list_layout(dc: HDC, list: &List, dpi: u32) -> (Frame, i32, i32) {
    let (mut text_width, mut text_height) = (0, 0);
    for line in list.lines() {
        let (width, height) = text_size(dc, line);
        text_width = text_width.max(width);
        text_height = text_height.max(height);
    }
    let frame = Frame::new(dpi, text_height);
    let (width, height) = frame.window_size(text_width, list.line_count());
    (frame, width, height)
}

/// Window size that fits `content`.
fn measure(window: HWND, content: &Content, dpi: u32) -> (i32, i32) {
    // SAFETY: the DC is released below.
    let dc = unsafe { GetDC(Some(window)) };
    let size = with_font(dc, content.points, dpi, || match &content.body {
        Body::Line(text) => {
            let (width, height) = text_size(dc, text);
            (width + scale(16, dpi), height + scale(8, dpi))
        }
        Body::List(list) => {
            let (_, width, height) = list_layout(dc, list, dpi);
            (width, height)
        }
    });
    // SAFETY: releases the DC acquired above.
    unsafe { ReleaseDC(Some(window), dc) };
    size
}

fn fill(dc: HDC, rect: &RECT, color: COLORREF) {
    // SAFETY: plain GDI calls; the brush is deleted after use.
    unsafe {
        let brush = CreateSolidBrush(color);
        FillRect(dc, rect, brush);
        let _ = DeleteObject(brush.into());
    }
}

fn paint_list(dc: HDC, client: &RECT, list: &List, colors: &Palette, dpi: u32) {
    let (frame, ..) = list_layout(dc, list, dpi);
    for (index, line) in list.rows.iter().enumerate() {
        let row = frame.row(index, client);
        let chosen = list.highlighted == Some(index);
        if chosen {
            fill(dc, &row, colors.highlight);
        }
        // SAFETY: plain GDI call on the paint DC.
        unsafe {
            SetTextColor(
                dc,
                if chosen {
                    colors.highlight_text
                } else {
                    colors.text
                },
            )
        };
        draw(dc, line, &mut frame.text_area(row), DT_LEFT | DT_VCENTER);
    }
    if let Some(footer) = &list.footer {
        let row = frame.row(list.rows.len(), client);
        // SAFETY: plain GDI call on the paint DC.
        unsafe { SetTextColor(dc, colors.text) };
        draw(dc, footer, &mut frame.text_area(row), DT_RIGHT | DT_VCENTER);
    }
}

/// Runs `body` on the content of `window`, if it has any. `body` must not replace it.
fn with_content<T>(window: HWND, body: impl FnOnce(&Content) -> T) -> Option<T> {
    // SAFETY: GWLP_USERDATA of our own windows is 0 or the box leaked in `Hint::ensure`.
    let content = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *const Content;
    // SAFETY: the box lives until WM_NCDESTROY and is only touched from the window's thread;
    // the reference ends with `body`, which cannot reach `set_content`.
    unsafe { content.as_ref() }.map(body)
}

fn set_content(window: HWND, content: Content) {
    // SAFETY: GWLP_USERDATA of our own windows is 0 or the box leaked in `Hint::ensure`.
    let slot = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *mut Content;
    // SAFETY: called from the window's thread outside of painting, so no reference to the
    // old content is alive while it is replaced; dropping it calls nothing back.
    if let Some(slot) = unsafe { slot.as_mut() } {
        *slot = content;
    }
}

fn release_content(window: HWND) {
    // SAFETY: clearing the slot first makes sure the box leaked in `Hint::ensure` is freed
    // once; nothing reads it after WM_NCDESTROY.
    let content = unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, 0) } as *mut Content;
    if !content.is_null() {
        // SAFETY: the pointer came from `Box::into_raw` and was just taken out of the slot.
        drop(unsafe { Box::from_raw(content) });
    }
}

fn paint(window: HWND) {
    let mut paint = PAINTSTRUCT::default();
    let mut client = RECT::default();
    let colors = palette();
    let dpi = window_dpi(window);
    let border = scale(1, dpi);
    // SAFETY: standard WM_PAINT handling on our own window; EndPaint closes what BeginPaint
    // opened.
    let dc = unsafe {
        let dc = BeginPaint(window, &mut paint);
        let _ = GetClientRect(window, &mut client);
        dc
    };
    fill(dc, &client, colors.border);
    let inner = RECT {
        left: client.left + border,
        top: client.top + border,
        right: client.right - border,
        bottom: client.bottom - border,
    };
    fill(dc, &inner, colors.background);
    // SAFETY: plain GDI calls on the paint DC.
    unsafe {
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, colors.text);
    }
    with_content(window, |content| {
        with_font(dc, content.points, dpi, || match &content.body {
            Body::Line(text) => {
                let mut area = inner;
                draw(dc, text, &mut area, DT_CENTER | DT_VCENTER);
            }
            Body::List(list) => paint_list(dc, &client, list, &colors, dpi),
        });
    });
    // SAFETY: closes the paint started above.
    unsafe {
        let _ = EndPaint(window, &paint);
    }
}

/// The list shown in `window`, if it takes clicks.
fn with_clickable_list<T>(window: HWND, body: impl FnOnce(&Content, &List) -> T) -> Option<T> {
    with_content(window, |content| match &content.body {
        Body::List(list) if list.choose.is_some() => Some(body(content, list)),
        _ => None,
    })
    .flatten()
}

/// The candidate row under client height `y` of `window`.
fn row_under(window: HWND, y: i32) -> Option<usize> {
    with_clickable_list(window, |content, list| {
        let mut client = RECT::default();
        let dpi = window_dpi(window);
        // SAFETY: reads our own window's client area; the DC is released below.
        let dc = unsafe {
            let _ = GetClientRect(window, &mut client);
            GetDC(Some(window))
        };
        let (frame, ..) = with_font(dc, content.points, dpi, || list_layout(dc, list, dpi));
        // SAFETY: releases the DC acquired above.
        unsafe { ReleaseDC(Some(window), dc) };
        frame.row_at(y, &client, list.rows.len())
    })
    .flatten()
}

fn client_y(lparam: LPARAM) -> i32 {
    // The high word is a signed coordinate: negative above the window while it has capture.
    i32::from((lparam.0 >> 16) as u16 as i16)
}

/// Capturing the mouse makes the release come here even off the popup, so a press that is
/// dragged away and released elsewhere chooses nothing.
fn press(window: HWND, y: i32) {
    let row = row_under(window, y);
    with_clickable_list(window, |_, list| list.pressed.set(row));
    if row.is_some() {
        // SAFETY: captures the mouse for our own window on its thread; released on button up.
        unsafe { SetCapture(window) };
    }
}

fn release_capture(window: HWND) {
    // SAFETY: only releases a capture our own window holds.
    unsafe {
        if GetCapture() == window {
            let _ = ReleaseCapture();
        }
    }
}

/// Chooses the pressed row if the button comes up on it. The chooser is cloned out of the
/// content first: choosing redraws the popup, which replaces the content.
fn release(window: HWND, y: i32) {
    let pressed = with_clickable_list(window, |_, list| list.pressed.take()).flatten();
    release_capture(window);
    let Some(row) = pressed.filter(|&row| row_under(window, y) == Some(row)) else {
        return;
    };
    if let Some(choose) = with_clickable_list(window, |_, list| list.choose.clone()).flatten() {
        choose(row);
    }
}

fn hide_window(window: HWND) {
    release_capture(window);
    // SAFETY: called on our own window from its thread.
    unsafe {
        let _ = KillTimer(Some(window), HIDE_TIMER);
        if IsWindowVisible(window).as_bool() {
            let _ = ShowWindow(window, SW_HIDE);
            NotifyWinEvent(
                EVENT_OBJECT_IME_HIDE,
                window,
                OBJID_CLIENT.0,
                CHILDID_SELF as i32,
            );
        }
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // A panic must not unwind into the application's message loop.
    let handled = catch_unwind(AssertUnwindSafe(|| match message {
        WM_PAINT => {
            paint(window);
            Some(LRESULT(0))
        }
        WM_MOUSEACTIVATE => Some(LRESULT(MA_NOACTIVATE as isize)),
        WM_NCHITTEST => Some(LRESULT(
            if with_clickable_list(window, |_, _| ()).is_some() {
                HTCLIENT as isize
            } else {
                HTTRANSPARENT as isize
            },
        )),
        WM_LBUTTONDOWN => {
            press(window, client_y(lparam));
            Some(LRESULT(0))
        }
        WM_LBUTTONUP => {
            release(window, client_y(lparam));
            Some(LRESULT(0))
        }
        WM_CAPTURECHANGED => {
            with_clickable_list(window, |_, list| list.pressed.set(None));
            Some(LRESULT(0))
        }
        WM_TIMER if wparam.0 == HIDE_TIMER => {
            hide_window(window);
            Some(LRESULT(0))
        }
        WM_NCDESTROY => {
            release_content(window);
            None
        }
        _ => None,
    }));
    match handled {
        Ok(Some(result)) => result,
        // SAFETY: forwards the message unchanged to the default procedure.
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

fn register_class() -> bool {
    // Only success is remembered, so a failure in one moment is retried later.
    static REGISTERED: AtomicBool = AtomicBool::new(false);
    if REGISTERED.load(Ordering::Relaxed) {
        return true;
    }
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: CS_DROPSHADOW,
        lpfnWndProc: Some(window_proc),
        // SAFETY: loads a shared system cursor; there is nothing to free.
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default(),
        hInstance: module().into(),
        lpszClassName: CLASS,
        ..Default::default()
    };
    // SAFETY: the class structure is complete; the DLL is never unloaded, so the window
    // procedure outlives the class.
    let registered =
        unsafe { RegisterClassExW(&class) != 0 || GetLastError() == ERROR_CLASS_ALREADY_EXISTS };
    REGISTERED.store(registered, Ordering::Relaxed);
    registered
}

fn same_thread(window: HWND) -> bool {
    // SAFETY: both calls accept any handle value.
    unsafe { GetWindowThreadProcessId(window, None) == GetCurrentThreadId() }
}

/// One popup window, created on first use in the thread of the text service that owns it.
#[derive(Debug)]
pub struct Hint {
    window: Cell<HWND>,
    owner: Cell<HWND>,
    points: Cell<i32>,
}

impl Hint {
    /// `points` is the font size of the text shown with [`Hint::show`].
    pub fn new(points: i32) -> Self {
        Self {
            window: Cell::new(HWND::default()),
            owner: Cell::new(HWND::default()),
            points: Cell::new(points),
        }
    }

    /// Changes the font size of text shown from now on.
    pub fn set_points(&self, points: i32) {
        self.points.set(points);
    }

    fn live_window(&self) -> Option<HWND> {
        let window = self.window.get();
        // SAFETY: IsWindow accepts any handle value.
        (!window.is_invalid() && unsafe { IsWindow(Some(window)) }.as_bool()).then_some(window)
    }

    /// The popup window, recreated when the owner changes: an owner can only be set at
    /// creation. Owners from another thread are not used, since that would tie the two
    /// threads' input together.
    fn ensure(&self, owner: HWND) -> Option<HWND> {
        let owner = if owner.is_invalid() || !same_thread(owner) {
            HWND::default()
        } else {
            owner
        };
        if let Some(window) = self.live_window()
            && self.owner.get() == owner
        {
            return Some(window);
        }
        self.destroy();
        if !register_class() {
            return None;
        }
        // SAFETY: the class is registered by this module; the window is destroyed in
        // `destroy` on this thread.
        let window = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
                CLASS,
                PCWSTR::null(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                (!owner.is_invalid()).then_some(owner),
                None,
                Some(module().into()),
                None,
            )
        }
        .ok()?;
        let empty = Box::new(Content {
            points: self.points.get(),
            body: Body::Line(Vec::new()),
        });
        // SAFETY: stores the content in our own window's user data; WM_NCDESTROY frees it.
        unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, Box::into_raw(empty) as _) };
        self.window.set(window);
        self.owner.set(owner);
        Some(window)
    }

    pub fn is_visible(&self) -> bool {
        // SAFETY: IsWindowVisible accepts any handle value.
        self.live_window()
            .is_some_and(|window| unsafe { IsWindowVisible(window) }.as_bool())
    }

    /// Shows `text` next to `anchor`; with no anchor a visible popup keeps its place.
    pub fn show(&self, text: &str, anchor: Option<Anchor>, placement: Placement) {
        let content = Content {
            points: self.points.get(),
            body: Body::Line(units(text)),
        };
        self.present(content, text, anchor, placement);
    }

    /// Shows a page of candidates in a font of `points`, next to `anchor`. A click on a row
    /// calls `choose` with its index; without `choose` the list lets clicks through.
    pub fn show_candidates(
        &self,
        view: &CandidateView,
        points: i32,
        anchor: Option<Anchor>,
        placement: Placement,
        choose: Option<Chooser>,
    ) {
        let Some(list) = List::new(view, choose) else {
            self.hide();
            return;
        };
        let content = Content {
            points,
            body: Body::List(list),
        };
        self.present(content, &accessible_name(view), anchor, placement);
    }

    /// Puts `content` in the popup, named `name` for screen readers, and shows it.
    fn present(&self, content: Content, name: &str, anchor: Option<Anchor>, placement: Placement) {
        let (anchor, keep_place) = match anchor {
            Some(anchor) => (anchor, false),
            None if self.is_visible() => (
                Anchor {
                    rect: self.current_rect(),
                    owner: self.owner.get(),
                },
                true,
            ),
            None => (Anchor::caret(), false),
        };
        let Some(window) = self.ensure(anchor.owner) else {
            return;
        };
        let was_visible = self.is_visible();
        let dpi = window_dpi(window);
        let (width, height) = measure(window, &content, dpi);
        set_content(window, content);
        let (x, y) = if keep_place {
            clamp_to_work(
                anchor.rect.left,
                anchor.rect.top,
                width,
                height,
                anchor.rect,
            )
        } else {
            place(anchor.rect, width, height, scale(2, dpi), placement)
        };
        // SAFETY: names and positions our own window without activating it.
        unsafe {
            let _ = SetWindowTextW(window, &HSTRING::from(name));
            let _ = SetWindowPos(
                window,
                Some(HWND_TOPMOST),
                x,
                y,
                width,
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            let _ = InvalidateRect(Some(window), None, true);
            NotifyWinEvent(
                if was_visible {
                    EVENT_OBJECT_IME_CHANGE
                } else {
                    EVENT_OBJECT_IME_SHOW
                },
                window,
                OBJID_CLIENT.0,
                CHILDID_SELF as i32,
            );
        }
    }

    /// Shows `text` and hides it again after `ms` milliseconds.
    pub fn flash(&self, text: &str, anchor: Option<Anchor>, placement: Placement, ms: u32) {
        self.show(text, anchor, placement);
        if let Some(window) = self.live_window() {
            // SAFETY: the timer belongs to our own window and is killed when it hides.
            unsafe { SetTimer(Some(window), HIDE_TIMER, ms, None) };
        }
    }

    pub fn hide(&self) {
        if let Some(window) = self.live_window() {
            hide_window(window);
        }
    }

    pub fn destroy(&self) {
        let Some(window) = self.live_window() else {
            return;
        };
        self.window.set(HWND::default());
        // SAFETY: a window can only be destroyed by its own thread; from any other thread
        // it is asked to close itself.
        unsafe {
            if same_thread(window) {
                let _ = DestroyWindow(window);
            } else {
                let _ = PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }

    fn current_rect(&self) -> RECT {
        let mut rect = RECT::default();
        if let Some(window) = self.live_window() {
            // SAFETY: reads our own window's position into a live local.
            let _ = unsafe { GetWindowRect(window, &mut rect) };
        }
        rect
    }
}

impl Drop for Hint {
    fn drop(&mut self) {
        self.destroy();
    }
}

/// The work area of the monitor nearest to `reference`.
fn work_area(reference: RECT) -> RECT {
    let mut monitor = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: the structure is a live local with its size set.
    unsafe {
        let handle = MonitorFromRect(&reference, MONITOR_DEFAULTTONEAREST);
        if GetMonitorInfoW(handle, &mut monitor).as_bool() {
            monitor.rcWork
        } else {
            RECT {
                left: i32::MIN / 2,
                top: i32::MIN / 2,
                right: i32::MAX / 2,
                bottom: i32::MAX / 2,
            }
        }
    }
}

/// Moves the top-left corner `(x, y)` of a `width` x `height` window so it lies inside `work`;
/// a window larger than `work` keeps its top-left edge visible.
fn clamp_into(work: RECT, x: i32, y: i32, width: i32, height: i32) -> (i32, i32) {
    (
        x.clamp(work.left, (work.right - width).max(work.left)),
        y.clamp(work.top, (work.bottom - height).max(work.top)),
    )
}

/// Keeps a window of `width` x `height` at `(x, y)` inside the work area of the monitor
/// nearest to `reference`. The popup changes size with its content, so a popup that stays
/// where it was could otherwise grow past the screen edge.
fn clamp_to_work(x: i32, y: i32, width: i32, height: i32, reference: RECT) -> (i32, i32) {
    clamp_into(work_area(reference), x, y, width, height)
}

/// Puts a `width` x `height` popup next to `anchor`, inside the work area of its monitor.
fn place(anchor: RECT, width: i32, height: i32, gap: i32, placement: Placement) -> (i32, i32) {
    let work = work_area(anchor);
    let below = anchor.bottom + gap;
    let above = anchor.top - gap - height;
    let fits_below = below + height <= work.bottom;
    let fits_above = above >= work.top;
    let y = match placement {
        Placement::Below if fits_below || !fits_above => below,
        Placement::Above if fits_above || !fits_below => above,
        Placement::Below => above,
        Placement::Above => below,
    };
    clamp_into(work, anchor.left, y, width, height)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(texts: &[&str], highlighted: usize, page: usize, page_count: usize) -> CandidateView {
        CandidateView {
            texts: texts.iter().map(|&text| text.to_owned()).collect(),
            labels: ('1'..='9').take(texts.len()).collect(),
            highlighted: Some(highlighted),
            page,
            page_count,
        }
    }

    #[test]
    fn rows_start_with_their_select_key() {
        assert_eq!(row_label('1', "的"), "1. 的");
        assert_eq!(row_label('a', "得到"), "a. 得到");
        let mut page = view(&["的", "得"], 0, 0, 1);
        assert_eq!(accessible_name(&page), "1. 的 2. 得");
        page.labels = vec!['j', 'k'];
        assert_eq!(accessible_name(&page), "j. 的 k. 得");
        page.labels.clear();
        assert_eq!(accessible_name(&page), "的 得");
    }

    #[test]
    fn footer_only_for_several_pages() {
        assert_eq!(footer_text(0, 0), None);
        assert_eq!(footer_text(0, 1), None);
        assert_eq!(footer_text(0, 3).as_deref(), Some("1/3"));
        assert_eq!(footer_text(2, 3).as_deref(), Some("3/3"));
    }

    #[test]
    fn name_lists_the_rows() {
        assert_eq!(
            accessible_name(&view(&["的", "地", "得"], 1, 0, 1)),
            "1. 的 2. 地 3. 得"
        );
    }

    #[test]
    fn list_keeps_rows_highlight_and_footer() {
        let list = List::new(&view(&["的", "地"], 1, 1, 4), None).unwrap();
        assert_eq!(list.rows, [units("1. 的"), units("2. 地")]);
        assert_eq!(list.highlighted, Some(1));
        assert_eq!(list.footer, Some(units("2/4")));
        assert_eq!(list.line_count(), 3);
        assert_eq!(list.lines().count(), 3);
    }

    #[test]
    fn single_page_list_has_no_footer() {
        let list = List::new(&view(&["的"], 0, 0, 1), None).unwrap();
        assert_eq!(list.footer, None);
        assert_eq!(list.line_count(), 1);
    }

    #[test]
    fn empty_page_is_not_listed() {
        assert!(List::new(&view(&[], 0, 0, 0), None).is_none());
    }

    #[test]
    fn scale_rounds_to_the_nearest_pixel() {
        assert_eq!(scale(8, 96), 8);
        assert_eq!(scale(1, 96), 1);
        assert_eq!(scale(8, 192), 16);
        assert_eq!(scale(1, 144), 2);
    }

    #[test]
    fn clamp_keeps_a_grown_popup_on_the_work_area() {
        let work = RECT {
            left: 0,
            top: 0,
            right: 1000,
            bottom: 800,
        };
        assert_eq!(clamp_into(work, 100, 100, 200, 300), (100, 100));
        assert_eq!(clamp_into(work, 900, 700, 200, 300), (800, 500));
        assert_eq!(clamp_into(work, -50, -20, 200, 300), (0, 0));
        assert_eq!(clamp_into(work, 100, 100, 2000, 1600), (0, 0));
    }

    #[test]
    fn frame_stacks_rows_inside_the_border() {
        let frame = Frame::new(96, 20);
        assert_eq!(
            frame,
            Frame {
                border: 1,
                pad_x: 8,
                row_height: 24
            }
        );
        assert_eq!(frame.window_size(50, 3), (68, 74));
        let client = RECT {
            left: 0,
            top: 0,
            right: 68,
            bottom: 74,
        };
        let second = frame.row(1, &client);
        assert_eq!(
            (second.left, second.top, second.right, second.bottom),
            (1, 25, 67, 49)
        );
        let text = frame.text_area(second);
        assert_eq!((text.left, text.right), (9, 59));
        assert_eq!((text.top, text.bottom), (25, 49));
        let last = frame.row(2, &client);
        assert_eq!(last.bottom, client.bottom - frame.border);
    }

    #[test]
    fn clicks_land_on_candidate_rows_only() {
        let frame = Frame::new(96, 20);
        let client = RECT {
            left: 0,
            top: 0,
            right: 68,
            bottom: 74,
        };
        assert_eq!(frame.row_at(0, &client, 2), None);
        assert_eq!(frame.row_at(1, &client, 2), Some(0));
        assert_eq!(frame.row_at(24, &client, 2), Some(0));
        assert_eq!(frame.row_at(25, &client, 2), Some(1));
        assert_eq!(frame.row_at(48, &client, 2), Some(1));
        assert_eq!(frame.row_at(49, &client, 2), None, "the footer row");
        assert_eq!(frame.row_at(-5, &client, 2), None);
        assert_eq!(frame.row_at(500, &client, 2), None);
    }

    #[test]
    fn client_y_is_signed() {
        assert_eq!(client_y(LPARAM(0x0010_0005)), 16);
        assert_eq!(client_y(LPARAM(((-5i16 as u16 as isize) << 16) | 5)), -5);
    }
}
