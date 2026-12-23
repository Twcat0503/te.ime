//! What the window and its dialogs do with a control of their own.

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, BM_SETCHECK, GetWindowTextLengthW, GetWindowTextW, SW_HIDE, SW_SHOW, SendMessageW,
    SetWindowTextW, ShowWindow,
};
use windows::core::HSTRING;

/// Pixels at 96 DPI as those of `dpi`.
pub fn scale(value: i32, dpi: u32) -> i32 {
    value * i32::try_from(dpi).unwrap_or(96) / 96
}

pub fn send(window: HWND, message: u32, wparam: usize, lparam: isize) -> isize {
    // SAFETY: messages to this thread's own controls with by-value arguments, or pointers that
    // outlive the call.
    unsafe { SendMessageW(window, message, Some(WPARAM(wparam)), Some(LPARAM(lparam))) }.0
}

pub fn set_text(window: HWND, text: &str) {
    let text = HSTRING::from(text);
    // SAFETY: our own control; the string outlives the call.
    let _ = unsafe { SetWindowTextW(window, &text) };
}

pub fn text(window: HWND) -> String {
    // SAFETY: our own control.
    let length = unsafe { GetWindowTextLengthW(window) };
    let mut buffer = vec![0u16; usize::try_from(length).unwrap_or(0) + 1];
    // SAFETY: our own control and a writable buffer.
    let read = unsafe { GetWindowTextW(window, &mut buffer) };
    String::from_utf16_lossy(&buffer[..usize::try_from(read).unwrap_or(0)])
}

pub fn show(window: HWND, shown: bool) {
    // SAFETY: our own control.
    let _ = unsafe { ShowWindow(window, if shown { SW_SHOW } else { SW_HIDE }) };
}

pub fn enable(window: HWND, enabled: bool) {
    // SAFETY: our own control.
    let _ = unsafe { EnableWindow(window, enabled) };
}

pub fn set_check(control: HWND, on: bool) {
    let state = if on { BST_CHECKED } else { BST_UNCHECKED };
    send(control, BM_SETCHECK, state.0 as usize, 0);
}

pub fn checked(control: HWND) -> bool {
    send(control, BM_GETCHECK, 0, 0) == BST_CHECKED.0 as isize
}
