//! Keeps the keyboard on a control of the window and its dialogs. Windows forgets where it was
//! when that control is disabled or another window takes the focus, and the keyboard would start
//! over at the first control, or do nothing at all.

use std::ffi::c_void;

use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetActiveWindow, GetFocus, IsWindowEnabled, SetFocus,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GetAncestor, GetNextDlgTabItem, GetPropW, IsChild, IsWindowVisible, RemovePropW,
    SetPropW,
};
use windows::core::{PCWSTR, w};

/// The control that had the keyboard last, kept with its window.
const LAST: PCWSTR = w!("te.ime.settings.focus");

/// Set while the control that had the keyboard may be disabled.
const HOLD: PCWSTR = w!("te.ime.settings.hold");

fn last(window: HWND) -> HWND {
    // SAFETY: our own window; the property is what `keep` put there, or null.
    HWND(unsafe { GetPropW(window, LAST) }.0)
}

fn keep(window: HWND, control: HWND) {
    // SAFETY: our own window; only the number is kept, and checked before it is used.
    let _ = unsafe { SetPropW(window, LAST, Some(HANDLE(control.0.cast::<c_void>()))) };
}

/// Before the window goes.
pub fn forget(window: HWND) {
    // SAFETY: our own window.
    unsafe {
        let _ = RemovePropW(window, LAST);
        let _ = RemovePropW(window, HOLD);
    }
}

/// Whether `control` still is one of `window` and takes the keyboard.
fn takes_keys(window: HWND, control: HWND) -> bool {
    // SAFETY: all three only query a handle, and answer false for one that is gone.
    !control.is_invalid()
        && unsafe {
            IsChild(window, control).as_bool()
                && IsWindowVisible(control).as_bool()
                && IsWindowEnabled(control).as_bool()
        }
}

/// The control of `window` that has the keyboard.
pub fn current(window: HWND) -> Option<HWND> {
    // SAFETY: reads this thread's focus and compares it with a live window.
    let focus = unsafe { GetFocus() };
    // SAFETY: `window` is live; `IsChild` accepts any handle.
    (!focus.is_invalid() && unsafe { IsChild(window, focus) }.as_bool()).then_some(focus)
}

/// When `window` loses the keyboard, or before its controls are disabled.
pub fn remember(window: HWND) {
    if let Some(control) = current(window) {
        keep(window, control);
    }
}

/// After controls were disabled: without any focus not even Esc would arrive.
pub fn keep_keys(window: HWND) {
    // SAFETY: this thread's focus and its live window. One in the background is left there; it
    // gets the focus when it comes forward.
    unsafe {
        if GetFocus().is_invalid() && GetActiveWindow() == window {
            let _ = SetFocus(Some(window));
        }
    }
}

pub fn set(control: HWND) {
    // SAFETY: a live control of this thread's window.
    unsafe {
        keep(GetAncestor(control, GA_ROOT), control);
        let _ = SetFocus(Some(control));
    }
}

/// Whether the control that had the keyboard is disabled, as during a job.
pub fn waits(window: HWND) -> bool {
    let control = last(window);
    !control.is_invalid() && !takes_keys(window, control)
}

/// Whether the keyboard is with `window` itself and none of its controls.
pub fn on_window(window: HWND) -> bool {
    // SAFETY: reads this thread's focus.
    unsafe { GetFocus() == window }
}

/// Before controls of `window` are disabled or hidden: if one of them has the keyboard, the
/// window itself gets it until [`release`], for as long as a job takes.
pub fn hold(window: HWND) {
    remember(window);
    // SAFETY: our own window; only whether the property is there counts.
    let _ = unsafe { SetPropW(window, HOLD, Some(HANDLE(window.0.cast::<c_void>()))) };
}

pub fn holds(window: HWND) -> bool {
    // SAFETY: our own window.
    !unsafe { GetPropW(window, HOLD) }.is_invalid() && waits(window)
}

/// After the job, or right after the change: the keyboard goes back to the control that had it, or to `instead` when that
/// one is no longer there. A window in the background gets it there when it comes forward.
pub fn release(window: HWND, instead: HWND) {
    // SAFETY: our own window.
    if unsafe { RemovePropW(window, HOLD) }.is_err() {
        return;
    }
    if waits(window) {
        keep(window, instead);
    }
    keep_keys(window);
    if on_window(window) {
        restore(window);
    }
}

/// Puts the keyboard back where it was, or on the first control of what is shown now, unless a
/// control that takes it has it.
pub fn restore(window: HWND) {
    if current(window).is_some_and(|control| takes_keys(window, control)) {
        return;
    }
    let control = last(window);
    if takes_keys(window, control) {
        set(control);
        return;
    }
    // SAFETY: only queries our own window.
    if let Ok(first) = unsafe { GetNextDlgTabItem(window, None, false) }
        && takes_keys(window, first)
    {
        set(first);
    }
}
