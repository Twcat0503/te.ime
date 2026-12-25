//! The system's dialogs: choosing what to export, the file dialogs and the menu of a key row
//! (docs/adr/0036-settings-tabs-and-shortcut-recording.md decision 7).

use std::ffi::OsStr;
use std::path::PathBuf;

use te_core::settings::{Section, export_sections};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromWindow};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Controls::{
    EM_SETCUEBANNER, TASKDIALOG_BUTTON, TASKDIALOGCONFIG, TDCBF_CANCEL_BUTTON, TDCBF_OK_BUTTON,
    TDF_ALLOW_DIALOG_CANCELLATION, TDF_POSITION_RELATIVE_TO_WINDOW, TaskDialogIndirect,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT, FOS_PICKFOLDERS, FileOpenDialog, FileSaveDialog,
    IFileDialog, IFileOpenDialog, IFileSaveDialog, SIGDN_FILESYSPATH, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetWindowRect, MF_GRAYED, MF_SEPARATOR, MF_STRING,
    SW_SHOWNORMAL, SendMessageW, TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TPM_TOPALIGN,
    TrackPopupMenu,
};
use windows::core::{BOOL, HSTRING, Interface, PCWSTR, w};

use crate::{choices, window};

const IDOK: i32 = 1;
const BUTTON_NOTIFY: i32 = 110;
const BUTTON_OFF: i32 = 111;
const RADIO_ALL: i32 = 100;
const RADIO_KEYS: i32 = 101;

/// Opens a file, a folder or a page with the program the system has for it, or starts a program
/// with `arguments`; whether that worked.
pub fn shell_open(owner: HWND, target: impl AsRef<OsStr>, arguments: Option<&str>) -> bool {
    let target = HSTRING::from(target.as_ref());
    let arguments = arguments.map(HSTRING::from);
    let arguments = arguments
        .as_ref()
        .map_or(PCWSTR::null(), |text| PCWSTR(text.as_ptr()));
    // SAFETY: the strings outlive the call; our own window owns any error UI.
    let opened = unsafe {
        ShellExecuteW(
            Some(owner),
            w!("open"),
            &target,
            arguments,
            None,
            SW_SHOWNORMAL,
        )
    };
    // Up to 32 is an error code.
    opened.0 as usize > 32
}

/// Where a dialog of this size goes: centred on `owner`, inside the work area of its monitor.
pub fn place_over(owner: HWND, width: i32, height: i32) -> (i32, i32) {
    let mut rect = RECT::default();
    // SAFETY: our own window and a writable rectangle; on failure the rectangle stays empty and
    // the work area still keeps the dialog on the screen.
    let monitor = unsafe {
        let _ = GetWindowRect(owner, &mut rect);
        MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST)
    };
    centered_on(rect, window::work_area(monitor), width, height)
}

/// The top left corner that centres a dialog on `owner`. A dialog that would stick out of
/// `area` is moved back, its title bar first.
fn centered_on(owner: RECT, area: Option<RECT>, width: i32, height: i32) -> (i32, i32) {
    let x = owner.left + (owner.right - owner.left - width) / 2;
    let y = owner.top + (owner.bottom - owner.top - height) / 2;
    area.map_or((x, y), |area| {
        (
            x.min(area.right - width).max(area.left),
            y.min(area.bottom - height).max(area.top),
        )
    })
}

/// Which sections to export, asked with radio buttons and a check box for plugins; `None`
/// when cancelled.
pub fn ask_export(owner: HWND) -> Option<Vec<Section>> {
    let title = HSTRING::from(choices::TITLE);
    let instruction = HSTRING::from(choices::EXPORT_TITLE);
    let all = HSTRING::from(choices::EXPORT_ALL);
    let keys = HSTRING::from(choices::EXPORT_KEYS);
    let plugins = HSTRING::from(choices::EXPORT_PLUGINS);
    let radios = [
        TASKDIALOG_BUTTON {
            nButtonID: RADIO_ALL,
            pszButtonText: PCWSTR(all.as_ptr()),
        },
        TASKDIALOG_BUTTON {
            nButtonID: RADIO_KEYS,
            pszButtonText: PCWSTR(keys.as_ptr()),
        },
    ];
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        hwndParent: owner,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_POSITION_RELATIVE_TO_WINDOW,
        dwCommonButtons: TDCBF_OK_BUTTON | TDCBF_CANCEL_BUTTON,
        pszWindowTitle: PCWSTR(title.as_ptr()),
        pszMainInstruction: PCWSTR(instruction.as_ptr()),
        cRadioButtons: radios.len() as u32,
        pRadioButtons: radios.as_ptr(),
        nDefaultRadioButton: RADIO_ALL,
        pszVerificationText: PCWSTR(plugins.as_ptr()),
        ..Default::default()
    };
    let (mut button, mut radio, mut with_plugins) = (0, 0, BOOL(0));
    // SAFETY: the configuration and every string and array it points to outlive the modal
    // call; the outputs are writable.
    unsafe {
        TaskDialogIndirect(
            &config,
            Some(&mut button),
            Some(&mut radio),
            Some(&mut with_plugins),
        )
    }
    .ok()?;
    if button != IDOK {
        return None;
    }
    Some(export_sections(radio == RADIO_KEYS, with_plugins.as_bool()))
}

/// Whether to look for updates in the background; closing the dialog means no.
pub fn ask_auto_update(owner: HWND) -> bool {
    let title = HSTRING::from(choices::TITLE);
    let instruction = HSTRING::from(choices::AUTO_QUESTION);
    let content = HSTRING::from(choices::AUTO_CONSEQUENCE);
    let (notify, off) = (
        HSTRING::from(choices::AUTO_NOTIFY),
        HSTRING::from(choices::AUTO_OFF),
    );
    let buttons = [
        TASKDIALOG_BUTTON {
            nButtonID: BUTTON_NOTIFY,
            pszButtonText: PCWSTR(notify.as_ptr()),
        },
        TASKDIALOG_BUTTON {
            nButtonID: BUTTON_OFF,
            pszButtonText: PCWSTR(off.as_ptr()),
        },
    ];
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        hwndParent: owner,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_POSITION_RELATIVE_TO_WINDOW,
        pszWindowTitle: PCWSTR(title.as_ptr()),
        pszMainInstruction: PCWSTR(instruction.as_ptr()),
        pszContent: PCWSTR(content.as_ptr()),
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        nDefaultButton: BUTTON_OFF,
        ..Default::default()
    };
    let mut button = 0;
    // SAFETY: the configuration and every string and array it points to outlive the modal
    // call; the output is writable.
    let asked = unsafe { TaskDialogIndirect(&config, Some(&mut button), None, None) };
    asked.is_ok() && button == BUTTON_NOTIFY
}

/// Where to save an export; `None` when cancelled.
pub fn save_path(owner: HWND) -> Option<PathBuf> {
    // SAFETY: COM is initialized on this thread by `window::run`.
    let dialog: IFileSaveDialog =
        unsafe { CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER) }.ok()?;
    let name = HSTRING::from(choices::EXPORT_FILE_NAME);
    // SAFETY: the string outlives the call.
    unsafe {
        dialog.SetFileName(&name).ok()?;
        let options = dialog.GetOptions().ok()?;
        dialog
            .SetOptions(options | FOS_OVERWRITEPROMPT | FOS_FORCEFILESYSTEM)
            .ok()?;
    }
    show_file_dialog(
        &dialog.cast().ok()?,
        owner,
        choices::FILE_TYPE,
        w!("*.ini;*.txt"),
        Some(w!("ini")),
    )
}

/// Which file to import; `None` when cancelled.
pub fn open_path(owner: HWND) -> Option<PathBuf> {
    // SAFETY: COM is initialized on this thread by `window::run`.
    let dialog: IFileOpenDialog =
        unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER) }.ok()?;
    // SAFETY: a dialog just made.
    unsafe {
        let options = dialog.GetOptions().ok()?;
        dialog.SetOptions(options | FOS_FORCEFILESYSTEM).ok()?;
    }
    show_file_dialog(
        &dialog.cast().ok()?,
        owner,
        choices::FILE_TYPE,
        w!("*.ini;*.txt"),
        Some(w!("ini")),
    )
}

/// Picks an executable or `.lnk` shortcut (dereferenced by the Shell dialog) for Code mode rules.
pub fn open_program_path(owner: HWND) -> Option<PathBuf> {
    // SAFETY: COM is initialized on this thread by `window::run`.
    let dialog: IFileOpenDialog =
        unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER) }.ok()?;
    // SAFETY: a dialog just made; default options dereference `.lnk` shortcuts cleanly.
    unsafe {
        let options = dialog.GetOptions().ok()?;
        dialog.SetOptions(options | FOS_FORCEFILESYSTEM).ok()?;
    }
    show_file_dialog(
        &dialog.cast().ok()?,
        owner,
        choices::EXE_FILE_TYPE,
        w!("*.exe;*.lnk"),
        Some(w!("exe")),
    )
}

/// Picks a folder on the file system; `None` when cancelled.
pub fn open_folder(owner: HWND, title: &str) -> Option<PathBuf> {
    // SAFETY: COM is initialized on this thread by `window::run`.
    let dialog: IFileOpenDialog =
        unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER) }.ok()?;
    let title = HSTRING::from(title);
    // SAFETY: a dialog just made; `title` outlives `SetTitle`; the returned path string is freed
    // with the COM task allocator.
    unsafe {
        let options = dialog.GetOptions().ok()?;
        dialog
            .SetOptions(options | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)
            .ok()?;
        dialog.SetTitle(&title).ok()?;
        dialog.Show(Some(owner)).ok()?;
        let item = dialog.GetResult().ok()?;
        let path = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let text = path.to_string();
        CoTaskMemFree(Some(path.0.cast()));
        text.ok().map(PathBuf::from)
    }
}

/// Shows a file dialog with `first_label` / `first_spec` and returns the chosen path.
fn show_file_dialog(
    dialog: &IFileDialog,
    owner: HWND,
    first_label: &str,
    first_spec: PCWSTR,
    default_ext: Option<PCWSTR>,
) -> Option<PathBuf> {
    let first = HSTRING::from(first_label);
    let all = HSTRING::from(choices::ALL_FILES);
    let types = [
        COMDLG_FILTERSPEC {
            pszName: PCWSTR(first.as_ptr()),
            pszSpec: first_spec,
        },
        COMDLG_FILTERSPEC {
            pszName: PCWSTR(all.as_ptr()),
            pszSpec: w!("*.*"),
        },
    ];
    // SAFETY: the strings outlive the calls; the path the result returns is freed with the
    // allocator COM gave it from.
    unsafe {
        dialog.SetFileTypes(&types).ok()?;
        if let Some(ext) = default_ext {
            dialog.SetDefaultExtension(ext).ok()?;
        }
        dialog.Show(Some(owner)).ok()?;
        let item = dialog.GetResult().ok()?;
        let path = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let text = path.to_string();
        CoTaskMemFree(Some(path.0.cast()));
        text.ok().map(PathBuf::from)
    }
}

/// Grey text inside an empty edit box that says what to type; the common controls version 6
/// the manifest asks for draws it.
pub fn set_cue(edit: HWND, text: &str) {
    let text = HSTRING::from(text);
    // SAFETY: `edit` is one of our own edit controls and `text` outlives the call, which
    // copies the string.
    unsafe {
        SendMessageW(
            edit,
            EM_SETCUEBANNER,
            Some(WPARAM(1)),
            Some(LPARAM(text.as_ptr() as isize)),
        );
    }
}

/// One entry of a menu: what it returns, its text, and whether it can be chosen.
pub struct MenuItem {
    pub id: u32,
    pub text: String,
    pub enabled: bool,
}

/// Shows `items` below `button`, a `None` item as a separator; the chosen ID, or `None`.
pub fn menu(owner: HWND, button: HWND, items: &[Option<MenuItem>]) -> Option<u32> {
    // SAFETY: a menu made and destroyed here; the strings outlive the calls; `button` is one
    // of our own controls.
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        for item in items {
            match item {
                Some(item) => {
                    let text = HSTRING::from(item.text.as_str());
                    let flags = if item.enabled {
                        MF_STRING
                    } else {
                        MF_STRING | MF_GRAYED
                    };
                    let _ = AppendMenuW(menu, flags, item.id as usize, &text);
                }
                None => {
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                }
            }
        }
        let mut rect = RECT::default();
        let _ = GetWindowRect(button, &mut rect);
        let at = POINT {
            x: rect.left,
            y: rect.bottom,
        };
        let chosen = TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD | TPM_NONOTIFY,
            at.x,
            at.y,
            None,
            owner,
            None,
        );
        let _ = DestroyMenu(menu);
        u32::try_from(chosen.0).ok().filter(|&id| id != 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: RECT = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };

    fn rect(left: i32, top: i32, width: i32, height: i32) -> RECT {
        RECT {
            left,
            top,
            right: left + width,
            bottom: top + height,
        }
    }

    #[test]
    fn a_dialog_is_centred_on_its_owner() {
        let owner = rect(600, 100, 640, 800);
        assert_eq!(centered_on(owner, Some(AREA), 600, 500), (620, 250));
        assert_eq!(centered_on(owner, None, 600, 500), (620, 250));
    }

    #[test]
    fn a_dialog_stays_inside_the_work_area() {
        let left_above = rect(-300, -200, 400, 300);
        assert_eq!(centered_on(left_above, Some(AREA), 600, 500), (0, 0));
        let right_below = rect(1800, 900, 400, 300);
        assert_eq!(centered_on(right_below, Some(AREA), 600, 500), (1320, 540));
        let second_monitor = rect(-1900, 100, 640, 800);
        let area = rect(-1920, 0, 1920, 1040);
        assert_eq!(
            centered_on(second_monitor, Some(area), 600, 500),
            (-1880, 250)
        );
    }

    #[test]
    fn a_dialog_larger_than_the_work_area_keeps_its_title_bar() {
        let owner = rect(600, 100, 640, 800);
        assert_eq!(centered_on(owner, Some(AREA), 2000, 1200), (0, 0));
    }
}
