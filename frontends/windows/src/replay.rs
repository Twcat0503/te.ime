//! Hands a key to an IMM32 application after the text the key ended
//! (docs/issues/0022-english-commit-key-lost-in-imm-apps.md).
//!
//! Windows asks the text service about a key before the application sees it, and replaces a
//! key answered yes with `VK_PROCESSKEY` in applications without TSF. Declining it in
//! `OnKeyDown` does not bring it back, so a shortcut that ends a composition did nothing
//! there. Committing during the question keeps the key but reverses the order: IMM32 posts
//! the text, which then lands after Ctrl+A and replaces everything it selected. The key is
//! therefore posted again, behind the text.

use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Foundation::{
    ERROR_CLASS_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, WPARAM,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
use windows::Win32::UI::TextServices::{ITfContext, TF_SS_TRANSITORY, TS_SS_NOHIDDENTEXT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA, GetClassNameW,
    GetWindowLongPtrW, HWND_MESSAGE, PostMessageW, RegisterClassExW, SetWindowLongPtrW,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_KEYDOWN, WM_SYSKEYDOWN, WNDCLASSEXW,
};
use windows::core::{PCWSTR, w};

use crate::com::module;
use crate::logger::APP;

const CLASS: PCWSTR = w!("te.ime.replay");

/// Posted messages are handled in order. `FIRST` is handled after IMM32 has posted the result
/// (once `OnKeyDown` returns), `LAST` after the window has turned that into posted characters.
/// Held modifiers still count when the key arrives: their release is input, which waits until
/// no posted message is left.
const FIRST: u32 = WM_APP;
const LAST: u32 = WM_APP + 2;

/// Bit 29 of a keystroke's `LPARAM`: Alt is held.
const ALT_HELD: isize = 1 << 29;

/// SDL reads the scan code and ignores `VK_PROCESSKEY`, so its windows have the key already and
/// would act on it twice.
const SDL_CLASS: &str = "SDL_app";

/// Whether the static flags of a context say that Windows made it for an IMM32 application.
/// Applications with a text store of their own set neither flag or, as Chromium does, both; one
/// taken for IMM32 by mistake still gets the key once, since the service keeps the original.
fn is_imm32(static_flags: u32) -> bool {
    static_flags & (TF_SS_TRANSITORY | TS_SS_NOHIDDENTEXT) == TF_SS_TRANSITORY
}

/// The message that delivers a keystroke with this `LPARAM`.
fn key_message(lparam: isize) -> u32 {
    if lparam & ALT_HELD == 0 {
        WM_KEYDOWN
    } else {
        WM_SYSKEYDOWN
    }
}

/// The focused window, if it does not get a key declined in `OnKeyDown`.
pub fn window_without_key(context: &ITfContext) -> Option<HWND> {
    // SAFETY: the context is live.
    let status = unsafe { context.GetStatus() }.ok()?;
    if !is_imm32(status.dwStaticFlags) {
        return None;
    }
    // SAFETY: no preconditions.
    let focus = unsafe { GetFocus() };
    if focus.is_invalid() {
        return None;
    }
    let mut class = [0u16; 32];
    // SAFETY: writes at most the length of the buffer.
    let len = unsafe { GetClassNameW(focus, &mut class) };
    let name = String::from_utf16_lossy(&class[..usize::try_from(len).unwrap_or(0)]);
    (name != SDL_CLASS).then_some(focus)
}

fn post(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> bool {
    // SAFETY: the parameters are plain numbers; a window that is gone is an error.
    let posted = unsafe { PostMessageW(Some(window), message, wparam, lparam) };
    if let Err(error) = &posted {
        log::warn!(target: APP, "key not handed back: {error}");
    }
    posted.is_ok()
}

/// The text has arrived. A key meant for a window that lost the focus since is dropped.
fn deliver(window: HWND, wparam: WPARAM, lparam: LPARAM) {
    // SAFETY: GWLP_USERDATA of our own windows holds a window handle, never dereferenced.
    let target = HWND(unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as _);
    // SAFETY: no preconditions.
    if target.is_invalid() || unsafe { GetFocus() } != target {
        return;
    }
    post(target, key_message(lparam.0), wparam, lparam);
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // A panic must not unwind into the application's message loop.
    let handled = catch_unwind(AssertUnwindSafe(|| match message {
        LAST => {
            deliver(window, wparam, lparam);
            true
        }
        FIRST..LAST => {
            post(window, message + 1, wparam, lparam);
            true
        }
        _ => false,
    }));
    if handled.unwrap_or(false) {
        return LRESULT(0);
    }
    // SAFETY: forwards the message unchanged to the default procedure.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

fn register_class() -> bool {
    // Only success is remembered, so a failure in one moment is retried later.
    static REGISTERED: AtomicBool = AtomicBool::new(false);
    if REGISTERED.load(Ordering::Relaxed) {
        return true;
    }
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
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

/// A message-only window, created on first use in the thread of the text service that owns it.
#[derive(Debug, Default)]
pub struct Replay {
    window: Cell<HWND>,
}

impl Replay {
    fn ensure(&self) -> Option<HWND> {
        if !self.window.get().is_invalid() {
            return Some(self.window.get());
        }
        if !register_class() {
            return None;
        }
        // SAFETY: the class is registered by this module; the window is destroyed in
        // `destroy` on this thread.
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                CLASS,
                PCWSTR::null(),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                Some(module().into()),
                None,
            )
        }
        .ok()?;
        self.window.set(window);
        Some(window)
    }

    /// Hands the key of a keystroke message to `target` once the text committed while that
    /// message was handled has arrived. Returns whether the key is on its way.
    pub fn key(&self, target: HWND, wparam: WPARAM, lparam: LPARAM) -> bool {
        let Some(window) = self.ensure() else {
            log::warn!(target: APP, "key not handed back: no window");
            return false;
        };
        // SAFETY: stores a plain number in our own window's user data.
        unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, target.0 as _) };
        log::debug!(target: APP, "key follows the text it ended");
        post(window, FIRST, wparam, lparam)
    }

    pub fn destroy(&self) {
        let window = self.window.take();
        if !window.is_invalid() {
            // SAFETY: our own window; from another thread this fails and changes nothing.
            let _ = unsafe { DestroyWindow(window) };
        }
    }
}

impl Drop for Replay {
    fn drop(&mut self) {
        self.destroy();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_context_windows_made_is_imm32() {
        const TS_SS_REGIONS: u32 = 2;
        assert!(is_imm32(TF_SS_TRANSITORY));
        // Chromium, Firefox, WPF and a text store without flags.
        for flags in [
            TF_SS_TRANSITORY | TS_SS_NOHIDDENTEXT,
            TS_SS_NOHIDDENTEXT,
            TS_SS_REGIONS,
            0,
        ] {
            assert!(!is_imm32(flags));
        }
    }

    #[test]
    fn alt_makes_a_system_key() {
        assert_eq!(key_message(0x001E_0001), WM_KEYDOWN);
        assert_eq!(key_message(0x2025_0001), WM_SYSKEYDOWN);
    }
}
