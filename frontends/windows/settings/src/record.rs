//! The box that records a key (docs/adr/0036-settings-tabs-and-shortcut-recording.md
//! decisions 3 and 4): a window of its own class instead of a text field, with no input context,
//! so te.ime does not compose in it. While it records, the message loop hands it every key
//! without the dialog manager or `TranslateMessage`, and it answers Alt and F10 itself so they
//! open no system menu. The keys turn into events as typing reads them (`keymap.rs`).

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use te_core::keymap::{Recorded, Recorder};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, COLOR_HIGHLIGHT, COLOR_WINDOW, COLOR_WINDOWTEXT, DT_CENTER, DT_END_ELLIPSIS,
    DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DrawTextW, EndPaint, FillRect, FrameRect, GetSysColor,
    GetSysColorBrush, HFONT, HGDIOBJ, InvalidateRect, PAINTSTRUCT, SelectObject, SetBkMode,
    SetTextColor, TRANSPARENT,
};
use windows::Win32::UI::Input::Ime::{HIMC, ImmAssociateContextEx};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, SetFocus, VK_CAPITAL, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DLGC_WANTALLKEYS, DefWindowProcW, GetClientRect, GetWindowTextW, HCURSOR,
    RegisterClassExW, SW_HIDE, SW_SHOW, SetWindowTextW, ShowWindow, WINDOW_EX_STYLE, WM_GETDLGCODE,
    WM_GETFONT, WM_KEYDOWN, WM_KEYUP, WM_KILLFOCUS, WM_LBUTTONDOWN, WM_PAINT, WM_SETFONT,
    WM_SYSKEYDOWN, WM_SYSKEYUP, WNDCLASSEXW, WS_CHILD,
};
use windows::core::{HSTRING, PCWSTR, w};

use crate::choices;
use crate::keymap::{self, KeyState};

const CLASS: PCWSTR = w!("te.ime.settings.recorder");

thread_local! {
    /// The box while it records.
    static ACTIVE: Cell<Option<HWND>> = const { Cell::new(None) };
    static STATE: RefCell<Recorder> = RefCell::new(Recorder::default());
    static FONT: Cell<HFONT> = const { Cell::new(HFONT(std::ptr::null_mut())) };
}

pub fn register(instance: HINSTANCE, cursor: HCURSOR) -> bool {
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(recorder_proc),
        hInstance: instance,
        hCursor: cursor,
        lpszClassName: CLASS,
        ..Default::default()
    };
    // SAFETY: a complete class structure; the procedure lives as long as the program.
    unsafe { RegisterClassExW(&class) != 0 }
}

/// The box, hidden until a recording starts.
pub fn create(parent: HWND) -> HWND {
    // SAFETY: a child of our own panel, of the class `register` registered.
    let recorder = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            CLASS,
            PCWSTR::null(),
            WS_CHILD,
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
    .unwrap_or_default();
    // SAFETY: our own window; no input context means no input method composes in it.
    let _ = unsafe { ImmAssociateContextEx(recorder, HIMC::default(), 0) };
    recorder
}

/// Shows the box and gives it the keyboard.
pub fn start(recorder: HWND) {
    STATE.with(|state| *state.borrow_mut() = Recorder::default());
    ACTIVE.with(|active| active.set(Some(recorder)));
    set_text(recorder, choices::RECORDING);
    // SAFETY: our own window.
    unsafe {
        let _ = ShowWindow(recorder, SW_SHOW);
        let _ = SetFocus(Some(recorder));
    }
}

pub fn stop() {
    if let Some(recorder) = ACTIVE.with(|active| active.take()) {
        // SAFETY: our own window.
        let _ = unsafe { ShowWindow(recorder, SW_HIDE) };
    }
}

/// The box while it records.
pub fn active() -> Option<HWND> {
    ACTIVE.with(Cell::get)
}

/// Screen readers read the window text, so the box keeps what it shows there.
fn set_text(recorder: HWND, text: &str) {
    let text = HSTRING::from(text);
    // SAFETY: our own window; the string outlives the call.
    unsafe {
        let _ = SetWindowTextW(recorder, &text);
        let _ = InvalidateRect(Some(recorder), None, true);
    }
}

fn read_key(wparam: WPARAM, lparam: LPARAM, released: bool) -> te_core::KeyEvent {
    // SAFETY: GetKeyState has no preconditions; it reads this thread's keyboard state.
    let key_state = |vk: u16| unsafe { GetKeyState(i32::from(vk)) };
    let down = |vk: u16| key_state(vk) < 0;
    let state = KeyState {
        shift: down(VK_SHIFT.0),
        control: down(VK_CONTROL.0),
        alt: down(VK_MENU.0),
        win: down(VK_LWIN.0) || down(VK_RWIN.0),
        caps_lock: key_state(VK_CAPITAL.0) & 1 != 0,
    };
    keymap::key_event(
        wparam.0 as u32,
        keymap::scan_code(lparam.0),
        keymap::extended(lparam.0),
        state,
        released,
        0,
    )
}

fn paint(recorder: HWND) {
    let mut paint = PAINTSTRUCT::default();
    let mut buffer = [0u16; 128];
    // SAFETY: our own window, painted between BeginPaint and EndPaint with system brushes;
    // the font is the one the window gave it and stays selected only here.
    unsafe {
        let dc = BeginPaint(recorder, &mut paint);
        let mut rect = RECT::default();
        let _ = GetClientRect(recorder, &mut rect);
        FillRect(dc, &rect, GetSysColorBrush(COLOR_WINDOW));
        FrameRect(dc, &rect, GetSysColorBrush(COLOR_HIGHLIGHT));
        let old = SelectObject(dc, HGDIOBJ(FONT.with(Cell::get).0));
        SetTextColor(
            dc,
            windows::Win32::Foundation::COLORREF(GetSysColor(COLOR_WINDOWTEXT)),
        );
        SetBkMode(dc, TRANSPARENT);
        let length = usize::try_from(GetWindowTextW(recorder, &mut buffer)).unwrap_or(0);
        DrawTextW(
            dc,
            &mut buffer[..length],
            &mut rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
        );
        SelectObject(dc, old);
        let _ = EndPaint(recorder, &paint);
    }
}

unsafe extern "system" fn recorder_proc(
    recorder: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let recording = active() == Some(recorder);
    match message {
        WM_GETDLGCODE => LRESULT(DLGC_WANTALLKEYS as isize),
        WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP if recording => {
            let released = matches!(message, WM_KEYUP | WM_SYSKEYUP);
            let event = read_key(wparam, lparam, released);
            match STATE.with(|state| state.borrow_mut().feed(event)) {
                Recorded::Waiting => {}
                Recorded::Unnamed => set_text(recorder, choices::UNNAMED),
                Recorded::Key(key) => crate::window::recorded(key),
            }
            LRESULT(0)
        }
        WM_KILLFOCUS => {
            if recording {
                crate::window::recording_left(HWND(wparam.0 as *mut c_void));
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            // SAFETY: our own window.
            let _ = unsafe { SetFocus(Some(recorder)) };
            LRESULT(0)
        }
        WM_SETFONT => {
            FONT.with(|font| font.set(HFONT(wparam.0 as *mut c_void)));
            LRESULT(0)
        }
        WM_GETFONT => LRESULT(FONT.with(Cell::get).0 as isize),
        WM_PAINT => {
            paint(recorder);
            LRESULT(0)
        }
        // SAFETY: default handling of a message of our own window.
        _ => unsafe { DefWindowProcW(recorder, message, wparam, lparam) },
    }
}
