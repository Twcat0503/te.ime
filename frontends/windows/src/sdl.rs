//! Asks an SDL 3 application whether it takes text now
//! (docs/adr/0048-game-mode-minecraft.md, docs/issues/0021-minecraft-shift-toggles-mode.md).
//!
//! SDL detaches the input method while no text field is open, but up to 3.4 only from the first
//! window the application created. Minecraft 26.3 with OpenGL creates a hidden window first, so
//! its game window keeps the input method in play, and TSF reports a text field all the time.
//! SDL itself knows better, and this DLL runs in the same process.

use std::ffi::c_void;

use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::core::{s, w};

type GetKeyboardFocus = unsafe extern "C" fn() -> *mut c_void;
type TextInputActive = unsafe extern "C" fn(*mut c_void) -> bool;

/// Whether the focused SDL window takes text; `None` without SDL 3 or a focused SDL window.
/// Looked up each time: the application may load or unload SDL at any moment.
///
/// Call it on the thread that runs the application's window, as SDL requires.
pub fn text_input_active() -> Option<bool> {
    // SAFETY: a static string; the handle is only used below, on the window's own thread,
    // where the application cannot unload the library meanwhile.
    let sdl = unsafe { GetModuleHandleW(w!("SDL3.dll")) }.ok()?;
    text_input_active_in(sdl)
}

fn text_input_active_in(sdl: HMODULE) -> Option<bool> {
    // SAFETY: a loaded module and static names.
    let (focus, active) = unsafe {
        (
            GetProcAddress(sdl, s!("SDL_GetKeyboardFocus"))?,
            GetProcAddress(sdl, s!("SDL_TextInputActive"))?,
        )
    };
    // SAFETY: the signatures are SDL 3's, whose ABI is stable; both functions only read state.
    let (focus, active) = unsafe {
        (
            std::mem::transmute::<unsafe extern "system" fn() -> isize, GetKeyboardFocus>(focus),
            std::mem::transmute::<unsafe extern "system" fn() -> isize, TextInputActive>(active),
        )
    };
    // SAFETY: SDL returns its focused window or null, and the window is alive on its thread.
    unsafe {
        let window = focus();
        (!window.is_null()).then(|| active(window))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_process_without_sdl_has_no_answer() {
        assert_eq!(text_input_active(), None);
    }

    #[test]
    fn a_module_without_the_functions_has_no_answer() {
        // SAFETY: kernel32 is loaded in every process.
        let module = unsafe { GetModuleHandleW(w!("kernel32.dll")) }.unwrap();
        assert_eq!(text_input_active_in(module), None);
    }
}
