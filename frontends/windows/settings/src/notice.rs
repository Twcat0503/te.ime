//! What the scheduled task runs: a check by te-plugin and, when it found something new, a
//! notification that opens the settings window (docs/adr/0051-automatic-updates.md). The
//! process stays until the user has clicked it, but not beyond the next run of the task.

use crate::catalog_client::UpdateCheck;

#[cfg(windows)]
pub use windows_notice::run;

#[derive(Debug, PartialEq, Eq)]
struct Notice {
    title: String,
    text: String,
}

/// `None` when neither te.ime nor a plugin has a new version.
fn notice(found: &UpdateCheck) -> Option<Notice> {
    let release = found.has_release().then(|| found.release_text(""));
    let plugins = found.plugins.is_ok().then(|| found.plugins_text());
    let mut lines = release.into_iter().chain(plugins.flatten());
    Some(Notice {
        title: lines.next()?,
        text: lines.next().unwrap_or_else(|| "按這裡開啟設定".to_owned()),
    })
}

/// `text` as a field of `N` UTF-16 units that ends with a zero, cut between characters.
fn field<const N: usize>(text: &str) -> [u16; N] {
    let mut units = [0; N];
    let mut used = 0;
    for character in text.chars() {
        let end = used + character.len_utf16();
        if end >= N {
            break;
        }
        character.encode_utf16(&mut units[used..end]);
        used = end;
    }
    units
}

#[cfg(windows)]
mod windows_notice {
    use std::cell::Cell;

    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::Networking::NetworkListManager::{
        INetworkCostManager, NLM_CONNECTION_COST_UNRESTRICTED, NetworkListManager,
    };
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Shell::{
        NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_LARGE_ICON, NIIF_RESPECT_QUIET_TIME,
        NIIF_USER, NIM_ADD, NIM_DELETE, NIN_BALLOONUSERCLICK, NOTIFYICONDATAW, Shell_NotifyIconW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, HWND_MESSAGE, LoadIconW,
        MSG, PostQuitMessage, RegisterClassW, SetTimer, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP,
        WM_LBUTTONUP, WM_TIMER, WNDCLASSW,
    };
    use windows::core::{PCWSTR, w};

    use super::{Notice, field, notice};
    use crate::catalog_client::{find_te_plugin, parse_background_json, run_te_plugin};
    use crate::{choices, dialogs, file, window};

    const CLASS: PCWSTR = w!("te.ime.UpdateNotice");
    const FROM_ICON: u32 = WM_APP;
    /// The interval of the task (`schedule.rs`). NIN_BALLOONTIMEOUT is no reason to end: under
    /// Do Not Disturb it comes at once, and the notification center drops the notification with
    /// the icon.
    const LONGEST_MS: u32 = 4 * 60 * 60 * 1000;

    thread_local! {
        static CLICKED: Cell<bool> = const { Cell::new(false) };
    }

    /// Nobody is there to read a failure; the next run tries again.
    pub fn run() {
        // SAFETY: once on this thread before any COM object.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        if let Some(notice) = check().ok().flatten()
            && show(&notice)
            && let Ok(program) = std::env::current_exe()
        {
            dialogs::shell_open(HWND::default(), program, None);
        }
    }

    fn check() -> Result<Option<Notice>, String> {
        let path = file::path().ok_or("no settings folder")?;
        let dir = path.parent().ok_or("no settings folder")?;
        let mut arguments = vec!["background-update", "--json"];
        if is_metered() {
            arguments.push("--metered");
        }
        let reply = run_te_plugin(&find_te_plugin()?, dir, &arguments)?;
        Ok(parse_background_json(&reply)?.and_then(|found| notice(&found)))
    }

    /// Whether the connection is paid for by volume, or close to its limit. A system that does
    /// not say has none that is.
    fn is_metered() -> bool {
        let mut cost = 0;
        // SAFETY: COM is initialized on this thread; no address means the default connection.
        let asked = unsafe {
            CoCreateInstance::<_, INetworkCostManager>(&NetworkListManager, None, CLSCTX_ALL)
                .and_then(|manager| manager.GetCost(&mut cost, std::ptr::null()))
        };
        asked.is_ok() && cost != 0 && cost & NLM_CONNECTION_COST_UNRESTRICTED.0 as u32 == 0
    }

    /// Whether the user clicked the notification or its icon.
    fn show(notice: &Notice) -> bool {
        // SAFETY: a class and a message-only window of this thread; the icon is the resource
        // build.rs links in, and the data outlives the calls.
        unsafe {
            let Ok(module) = GetModuleHandleW(None) else {
                return false;
            };
            let class = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: module.into(),
                lpszClassName: CLASS,
                ..Default::default()
            };
            RegisterClassW(&class);
            let Ok(owner) = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                CLASS,
                PCWSTR::null(),
                WINDOW_STYLE::default(),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                Some(module.into()),
                None,
            ) else {
                return false;
            };
            let icon = LoadIconW(Some(module.into()), window::ICON).unwrap_or_default();
            let data = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: owner,
                uFlags: NIF_ICON | NIF_INFO | NIF_MESSAGE | NIF_TIP,
                uCallbackMessage: FROM_ICON,
                hIcon: icon,
                hBalloonIcon: icon,
                szTip: field(choices::TITLE),
                szInfoTitle: field(&notice.title),
                szInfo: field(&notice.text),
                dwInfoFlags: NIIF_USER | NIIF_LARGE_ICON | NIIF_RESPECT_QUIET_TIME,
                ..Default::default()
            };
            if !Shell_NotifyIconW(NIM_ADD, &data).as_bool() {
                return false;
            }
            SetTimer(Some(owner), 1, LONGEST_MS, None);
            let mut message = MSG::default();
            while GetMessageW(&mut message, None, 0, 0).0 > 0 {
                DispatchMessageW(&message);
            }
            let _ = Shell_NotifyIconW(NIM_DELETE, &data);
        }
        CLICKED.get()
    }

    unsafe extern "system" fn window_proc(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let event = lparam.0 as u32;
        let clicked =
            message == FROM_ICON && (event == NIN_BALLOONUSERCLICK || event == WM_LBUTTONUP);
        if clicked || message == WM_TIMER {
            CLICKED.set(clicked || CLICKED.get());
            // SAFETY: ends the loop of this thread.
            unsafe { PostQuitMessage(0) };
            return LRESULT(0);
        }
        // SAFETY: the arguments as they came.
        unsafe { DefWindowProcW(window, message, wparam, lparam) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog_client::{NewRelease, PluginUpdate};

    fn found(release: bool, plugins: &[&str]) -> UpdateCheck {
        UpdateCheck {
            release: Ok(release.then(|| NewRelease {
                version: "0.1.0-beta.13".to_owned(),
                page: None,
            })),
            plugins: Ok(plugins
                .iter()
                .map(|name| PluginUpdate {
                    id: "x".to_owned(),
                    name: (*name).to_owned(),
                    version: "2".to_owned(),
                })
                .collect()),
            ..UpdateCheck::failed(String::new())
        }
    }

    #[test]
    fn a_notice_names_what_is_new() {
        let text = |release, plugins: &[&str]| {
            notice(&found(release, plugins)).map(|notice| (notice.title, notice.text))
        };
        let pair = |title: &str, text: &str| Some((title.to_owned(), text.to_owned()));
        assert_eq!(text(false, &[]), None);
        assert_eq!(
            text(true, &[]),
            pair("有新版 0.1.0-beta.13", "按這裡開啟設定")
        );
        assert_eq!(
            text(false, &["甲", "乙"]),
            pair("外掛有新版：甲、乙", "按這裡開啟設定")
        );
        assert_eq!(
            text(true, &["甲"]),
            pair("有新版 0.1.0-beta.13", "外掛有新版：甲")
        );
        assert_eq!(notice(&UpdateCheck::failed("斷線".to_owned())), None);
    }

    #[test]
    fn a_field_is_cut_between_characters_and_ends_with_a_zero() {
        assert_eq!(field::<4>("ab"), [97, 98, 0, 0]);
        assert_eq!(field::<4>("abcd"), [97, 98, 99, 0]);
        // Two units each: the second one does not fit whole.
        assert_eq!(field::<4>("😀😀"), [0xD83D, 0xDE00, 0, 0]);
    }
}
