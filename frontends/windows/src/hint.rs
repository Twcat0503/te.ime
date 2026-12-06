//! Small popups next to the text: the zhuyin reading while a syllable is typed (the blue box
//! of ADR-0003) and a short notice when the mode changes. They never take focus or clicks, so
//! typing stays in the application.
//!
//! The windows are created in the application's thread and DPI context: the positions TSF
//! reports are in that context, and declaring a different DPI awareness from inside someone
//! else's process would change how their windows scale.

use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Foundation::{
    COLORREF, ERROR_CLASS_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, COLOR_WINDOW, COLOR_WINDOWTEXT,
    ClientToScreen, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET, DEFAULT_PITCH, DT_CALCRECT,
    DT_CENTER, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, EndPaint,
    FF_DONTCARE, FW_NORMAL, FillRect, GetDC, GetMonitorInfoW, GetSysColor, HDC, HFONT,
    InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect, OUT_DEFAULT_PRECIS,
    PAINTSTRUCT, ReleaseDC, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW, NotifyWinEvent};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, CS_DROPSHADOW, CreateWindowExW, DefWindowProcW, DestroyWindow,
    EVENT_OBJECT_IME_CHANGE, EVENT_OBJECT_IME_HIDE, EVENT_OBJECT_IME_SHOW, GUITHREADINFO,
    GWLP_USERDATA, GetClientRect, GetCursorPos, GetGUIThreadInfo, GetWindowLongPtrW, GetWindowRect,
    GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, HTTRANSPARENT, HWND_TOPMOST,
    IsWindow, IsWindowVisible, KillTimer, MA_NOACTIVATE, OBJID_CLIENT, PostMessageW,
    RegisterClassExW, SPI_GETHIGHCONTRAST, SW_HIDE, SWP_NOACTIVATE, SWP_SHOWWINDOW,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetTimer, SetWindowLongPtrW, SetWindowPos, SetWindowTextW,
    ShowWindow, SystemParametersInfoW, WM_CLOSE, WM_MOUSEACTIVATE, WM_NCHITTEST, WM_PAINT,
    WM_TIMER, WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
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

struct Palette {
    background: COLORREF,
    text: COLORREF,
    border: COLORREF,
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
/// blue frame like the ASUS reading box.
fn palette() -> Palette {
    if high_contrast() {
        // SAFETY: GetSysColor has no preconditions.
        let (background, text) =
            unsafe { (GetSysColor(COLOR_WINDOW), GetSysColor(COLOR_WINDOWTEXT)) };
        return Palette {
            background: COLORREF(background),
            text: COLORREF(text),
            border: COLORREF(text),
        };
    }
    if icon::apps_are_dark() {
        Palette {
            background: COLORREF(0x002B_2B2B),
            text: COLORREF(0x00FF_FFFF),
            border: COLORREF(0x00FF_C24C),
        }
    } else {
        Palette {
            background: COLORREF(0x00FF_FFFF),
            text: COLORREF(0x001A_1A1A),
            border: COLORREF(0x00C0_6700),
        }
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

/// Draws or measures `text` in the popup font of `window`.
fn draw_text(dc: HDC, window: HWND, text: &mut [u16], rect: &mut RECT, measure: bool) {
    // SAFETY: GWLP_USERDATA of our own windows holds the font size set at creation.
    let points = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as i32;
    let font = create_font(points.max(1), window_dpi(window));
    let format = DT_SINGLELINE
        | DT_NOPREFIX
        | if measure {
            DT_CALCRECT
        } else {
            DT_CENTER | DT_VCENTER
        };
    // SAFETY: the font is selected out and deleted before returning.
    unsafe {
        let old = SelectObject(dc, font.into());
        DrawTextW(dc, text, rect, format);
        SelectObject(dc, old);
        let _ = DeleteObject(font.into());
    }
}

fn paint(window: HWND) {
    let mut paint = PAINTSTRUCT::default();
    let mut rect = RECT::default();
    let colors = palette();
    let border = scale(1, window_dpi(window));
    // SAFETY: standard WM_PAINT handling on our own window; brushes are deleted after use.
    unsafe {
        let mut text = vec![0u16; GetWindowTextLengthW(window).max(0) as usize + 1];
        let len = GetWindowTextW(window, &mut text).max(0) as usize;
        let dc = BeginPaint(window, &mut paint);
        let _ = GetClientRect(window, &mut rect);
        let frame = CreateSolidBrush(colors.border);
        FillRect(dc, &rect, frame);
        let _ = DeleteObject(frame.into());
        let mut inner = RECT {
            left: rect.left + border,
            top: rect.top + border,
            right: rect.right - border,
            bottom: rect.bottom - border,
        };
        let fill = CreateSolidBrush(colors.background);
        FillRect(dc, &inner, fill);
        let _ = DeleteObject(fill.into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, colors.text);
        draw_text(dc, window, &mut text[..len], &mut inner, false);
        let _ = EndPaint(window, &paint);
    }
}

fn hide_window(window: HWND) {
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
        WM_NCHITTEST => Some(LRESULT(HTTRANSPARENT as isize)),
        WM_TIMER if wparam.0 == HIDE_TIMER => {
            hide_window(window);
            Some(LRESULT(0))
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
    points: i32,
}

impl Hint {
    pub fn new(points: i32) -> Self {
        Self {
            window: Cell::new(HWND::default()),
            owner: Cell::new(HWND::default()),
            points,
        }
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
        // SAFETY: stores the font size in our own window's user data.
        unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, self.points as _) };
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
        let mut units: Vec<u16> = text.encode_utf16().collect();
        let dpi = window_dpi(window);
        let mut size = RECT::default();
        // SAFETY: the DC is released below; the text buffer is a live local.
        unsafe {
            let _ = SetWindowTextW(window, &HSTRING::from(text));
            let dc = GetDC(Some(window));
            draw_text(dc, window, &mut units, &mut size, true);
            ReleaseDC(Some(window), dc);
        }
        let width = size.right - size.left + scale(16, dpi);
        let height = size.bottom - size.top + scale(8, dpi);
        let (x, y) = if keep_place {
            (anchor.rect.left, anchor.rect.top)
        } else {
            place(anchor.rect, width, height, scale(2, dpi), placement)
        };
        // SAFETY: positions our own window without activating it.
        unsafe {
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

/// Puts a `width` x `height` popup next to `anchor`, inside the work area of its monitor.
fn place(anchor: RECT, width: i32, height: i32, gap: i32, placement: Placement) -> (i32, i32) {
    let mut monitor = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: the structure is a live local with its size set.
    let work = unsafe {
        let handle = MonitorFromRect(&anchor, MONITOR_DEFAULTTONEAREST);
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
    };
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
    let x = anchor
        .left
        .clamp(work.left, (work.right - width).max(work.left));
    let y = y.clamp(work.top, (work.bottom - height).max(work.top));
    (x, y)
}
