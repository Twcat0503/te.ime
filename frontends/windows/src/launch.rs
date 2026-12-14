//! Opens te-settings.exe from the mode button's menu and from the Options button of the
//! Windows Settings app, where the settings are edited (docs/adr/0023-user-settings.md); the DLL
//! itself writes only the width of punctuation the toggle key or the menu chose
//! (docs/adr/0034-punctuation-width.md).

use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use windows::Win32::Foundation::{CloseHandle, E_FAIL, HANDLE, HWND};
use windows::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TokenIsAppContainer};
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::SystemInformation::GetWindowsDirectoryW;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::TextServices::{ITfFnConfigure, ITfFnConfigure_Impl, ITfFunction_Impl};
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow, SW_SHOWNORMAL};
use windows::core::{BSTR, GUID, HSTRING, Result, implement, w};

use crate::com::{guard, module};
use crate::logger::{self, APP};

const EXE: &str = "te-settings.exe";

/// Whether the menu offers the settings app: an app container can start no programs, and a
/// DLL run from the build folder has no app beside it.
pub fn settings_available() -> bool {
    !in_app_container() && settings_exe().is_some_and(|exe| exe.is_file())
}

/// install.ps1 puts the app in the folder above the DLL's `x64` / `x86` folder.
fn settings_exe() -> Option<PathBuf> {
    let mut buffer = vec![0u16; 1024];
    // SAFETY: the buffer is writable for its whole length.
    let length = unsafe { GetModuleFileNameW(Some(module()), &mut buffer) } as usize;
    if length == 0 || length >= buffer.len() {
        return None;
    }
    let dll = PathBuf::from(std::ffi::OsString::from_wide(&buffer[..length]));
    Some(dll.parent()?.parent()?.join(EXE))
}

fn windows_folder() -> Option<PathBuf> {
    let mut buffer = vec![0u16; 1024];
    // SAFETY: the buffer is writable for its whole length.
    let length = unsafe { GetWindowsDirectoryW(Some(&mut buffer)) } as usize;
    if length == 0 || length >= buffer.len() {
        return None;
    }
    Some(PathBuf::from(std::ffi::OsString::from_wide(
        &buffer[..length],
    )))
}

pub fn in_app_container() -> bool {
    let mut token = HANDLE::default();
    // SAFETY: the pseudo handle of this process; the token is closed below.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }.is_err() {
        return false;
    }
    let mut value = 0u32;
    let mut length = 0u32;
    // SAFETY: `value` is a writable u32, the size the query fills.
    let queried = unsafe {
        GetTokenInformation(
            token,
            TokenIsAppContainer,
            Some((&raw mut value).cast()),
            size_of::<u32>() as u32,
            &mut length,
        )
    };
    // SAFETY: opened above and not used after this.
    let _ = unsafe { CloseHandle(token) };
    queried.is_ok() && value != 0
}

/// The shell starts the app, not the application the menu belongs to: a child of a packaged
/// application would run inside its package, whose file system redirection would hide the
/// saved file from every other application, and a child of an elevated one would be elevated.
pub fn open_settings() -> bool {
    let (Some(exe), Some(windows)) = (settings_exe(), windows_folder()) else {
        log::warn!(target: APP, "settings app not found");
        return false;
    };
    let explorer = HSTRING::from(windows.join("explorer.exe").as_os_str());
    let argument = HSTRING::from(format!("\"{}\"", exe.display()));
    // SAFETY: lets the app take the foreground it would otherwise be refused; no handles.
    let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    // SAFETY: the strings outlive the call; no owner window is needed.
    let result =
        unsafe { ShellExecuteW(None, w!("open"), &explorer, &argument, None, SW_SHOWNORMAL) };
    // ShellExecute reports success as a value above 32.
    if result.0 as usize <= 32 {
        log::warn!(target: APP, "starting the settings app failed: {}", result.0 as usize);
        false
    } else {
        log::info!(target: APP, "settings app started");
        true
    }
}

/// `ITfFunction::GetDisplayName` of the Options button.
pub fn configure_name() -> Result<BSTR> {
    guard(|| Ok(BSTR::from("te.ime 設定")))
}

/// `ITfFnConfigure::Show`: returns once the app is started instead of when it closes, as it
/// is a separate program the shell starts and it may already be open.
pub fn configure_show() -> Result<()> {
    guard(|| {
        if settings_available() && open_settings() {
            Ok(())
        } else {
            log::warn!(target: APP, "settings app unavailable for the Options button");
            Err(E_FAIL.into())
        }
    })
}

/// What the class factory gives a caller that asks for `ITfFnConfigure` itself, so the
/// Options button of the Windows Settings app does not build an engine that is never
/// activated. The text service implements the interface too, for callers that create the
/// object first and ask for the interface afterwards.
#[implement(ITfFnConfigure)]
pub(crate) struct Configure;

impl Configure {
    pub fn new() -> Self {
        logger::init();
        Self
    }
}

impl ITfFunction_Impl for Configure_Impl {
    fn GetDisplayName(&self) -> Result<BSTR> {
        configure_name()
    }
}

impl ITfFnConfigure_Impl for Configure_Impl {
    fn Show(&self, _parent: HWND, _language: u16, _profile: *const GUID) -> Result<()> {
        configure_show()
    }
}
