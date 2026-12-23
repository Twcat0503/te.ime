//! What the modal dialogs of the window share: the application lists, the plugin catalog and
//! sync. Each adds its controls and answers their commands.

use std::cell::RefCell;
use std::ffi::c_void;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    COLOR_WINDOW, COLOR_WINDOWTEXT, GetSysColor, GetSysColorBrush, HDC, HFONT, SetBkColor,
    SetTextColor,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::{CAccPropServices, IAccPropServices, Name_Property_GUID};
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetActiveWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWLP_USERDATA,
    GetMessageW, GetWindowLongPtrW, HMENU, IDC_ARROW, IDYES, IsDialogMessageW, LoadCursorW,
    MB_DEFBUTTON2, MB_ICONQUESTION, MB_ICONWARNING, MB_OK, MB_YESNO, MESSAGEBOX_STYLE, MSG,
    MessageBoxW, OBJID_CLIENT, RegisterClassExW, SW_SHOW, SetWindowLongPtrW, ShowWindow,
    TranslateMessage, WA_INACTIVE, WINDOW_EX_STYLE, WINDOW_STYLE, WM_ACTIVATE, WM_CTLCOLORSTATIC,
    WM_SETFOCUS, WM_SETFONT, WNDCLASSEXW, WNDPROC, WS_CAPTION, WS_CHILD, WS_EX_DLGMODALFRAME,
    WS_POPUP, WS_SYSMENU, WS_VISIBLE,
};
use windows::core::{HSTRING, PCWSTR};

use crate::controls::{scale, send};
use crate::{dialogs, focus};

// Layout in pixels at 96 DPI, as in the window.
pub const MARGIN: i32 = 20;
pub const GAP: i32 = 8;
pub const BUTTON_HEIGHT: i32 = 28;
pub const BUTTON_WIDTH: i32 = 84;
/// An edit box keeps its text at the top, so it is no taller than the text needs.
pub const FIELD_HEIGHT: i32 = 22;
/// How far below the top of a button beside it a field starts.
pub const FIELD_DROP: i32 = (BUTTON_HEIGHT - FIELD_HEIGHT) / 2;

const STYLE: WINDOW_STYLE = WINDOW_STYLE(WS_POPUP.0 | WS_CAPTION.0 | WS_SYSMENU.0);
const EX_STYLE: WINDOW_EX_STYLE = WS_EX_DLGMODALFRAME;

pub struct Modal {
    pub window: HWND,
    owner: HWND,
    font: Option<HFONT>,
    dpi: u32,
    /// The controls with a name of their own for screen readers.
    named: Vec<HWND>,
}

impl Modal {
    /// A dialog over `owner`, not shown yet, whose inside is `width` by `height`.
    pub fn new(
        owner: HWND,
        font: Option<HFONT>,
        class: PCWSTR,
        procedure: WNDPROC,
        title: &str,
        [width, height]: [i32; 2],
    ) -> Option<Self> {
        // SAFETY: our own module and window, a shared system cursor and brush, and strings and
        // structures that outlive the calls. Registering the class again fails and changes
        // nothing.
        unsafe {
            RegisterClassExW(&WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: procedure,
                hInstance: GetModuleHandleW(None).unwrap_or_default().into(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                hbrBackground: GetSysColorBrush(COLOR_WINDOW),
                lpszClassName: class,
                ..Default::default()
            });
            let dpi = GetDpiForWindow(owner).max(96);
            let mut frame = RECT {
                right: scale(width, dpi),
                bottom: scale(height, dpi),
                ..Default::default()
            };
            let _ = AdjustWindowRectExForDpi(&mut frame, STYLE, false, EX_STYLE, dpi);
            let (width, height) = (frame.right - frame.left, frame.bottom - frame.top);
            let (x, y) = dialogs::place_over(owner, width, height);
            let window = CreateWindowExW(
                EX_STYLE,
                class,
                &HSTRING::from(title),
                STYLE,
                x,
                y,
                width,
                height,
                Some(owner),
                None,
                None,
                None,
            )
            .ok()?;
            Some(Self {
                window,
                owner,
                font,
                dpi,
                named: Vec::new(),
            })
        }
    }

    pub fn add(&self, class: PCWSTR, text: &str, style: u32, id: i32, rect: [i32; 4]) -> HWND {
        let [x, y, width, height] = rect.map(|px| scale(px, self.dpi));
        // SAFETY: a child of our own window; the system class and the text outlive the call.
        let control = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                class,
                &HSTRING::from(text),
                WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | style),
                x,
                y,
                width,
                height,
                Some(self.window),
                Some(HMENU(id as isize as *mut c_void)),
                None,
                None,
            )
        }
        .unwrap_or_default();
        if let Some(font) = self.font {
            send(control, WM_SETFONT, font.0 as usize, 1);
        }
        control
    }

    /// Names a control for screen readers, where no label before it does.
    pub fn name(&mut self, control: HWND, name: &str) {
        // SAFETY: COM is initialized on this thread by `window::run`; the control is live and
        // the name outlives the call. Without the service the control still works.
        unsafe {
            let _ = CoCreateInstance::<_, IAccPropServices>(
                &CAccPropServices,
                None,
                CLSCTX_INPROC_SERVER,
            )
            .and_then(|service| {
                service.SetHwndPropStr(
                    control,
                    OBJID_CLIENT.0 as u32,
                    CHILDID_SELF,
                    Name_Property_GUID,
                    &HSTRING::from(name),
                )
            });
        }
        self.named.push(control);
    }

    /// Shows the dialog, with the keyboard on `first`, and waits until `done` says that `state`
    /// is. The owner takes no input meanwhile.
    pub fn run<T>(
        self,
        state: &RefCell<T>,
        first: Option<HWND>,
        opened: impl FnOnce(),
        done: impl Fn(&T) -> bool,
    ) {
        // SAFETY: `state` outlives the loop and is cleared after it; the windows are ours, and
        // the names go before the controls they belong to.
        unsafe {
            SetWindowLongPtrW(
                self.window,
                GWLP_USERDATA,
                std::ptr::from_ref(state) as isize,
            );
            let _ = EnableWindow(self.owner, false);
            let _ = ShowWindow(self.window, SW_SHOW);
            let _ = SetActiveWindow(self.window);
            if let Some(first) = first {
                focus::set(first);
            }
            opened();
            let mut message = MSG::default();
            while !done(&state.borrow()) && GetMessageW(&mut message, None, 0, 0).0 > 0 {
                if !IsDialogMessageW(self.window, &message).as_bool() {
                    let _ = TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
            SetWindowLongPtrW(self.window, GWLP_USERDATA, 0);
            self.clear_names();
            focus::forget(self.window);
            let _ = EnableWindow(self.owner, true);
            let _ = SetActiveWindow(self.owner);
            let _ = DestroyWindow(self.window);
        }
    }

    fn clear_names(&self) {
        if self.named.is_empty() {
            return;
        }
        // SAFETY: as in `name`; the array lives for the calls.
        unsafe {
            let Ok(service) = CoCreateInstance::<_, IAccPropServices>(
                &CAccPropServices,
                None,
                CLSCTX_INPROC_SERVER,
            ) else {
                return;
            };
            for &control in &self.named {
                let _ = service.ClearHwndProps(
                    control,
                    OBJID_CLIENT.0 as u32,
                    CHILDID_SELF,
                    &[Name_Property_GUID],
                );
            }
        }
    }
}

/// The state of the dialog, while it runs.
///
/// # Safety
///
/// `window` is the dialog of a [`Modal`] that runs with a `RefCell<T>`.
pub unsafe fn state<'a, T>(window: HWND) -> Option<&'a RefCell<T>> {
    // SAFETY: null, or what `run` put there and clears before the state goes.
    unsafe { (GetWindowLongPtrW(window, GWLP_USERDATA) as *const RefCell<T>).as_ref() }
}

/// What every dialog does with a message it does not answer itself.
pub fn default_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_CTLCOLORSTATIC => {
            let dc = HDC(wparam.0 as *mut c_void);
            // SAFETY: the device context belongs to the control being drawn; system brushes
            // need no cleanup.
            unsafe {
                SetTextColor(dc, COLORREF(GetSysColor(COLOR_WINDOWTEXT)));
                SetBkColor(dc, COLORREF(GetSysColor(COLOR_WINDOW)));
                LRESULT(GetSysColorBrush(COLOR_WINDOW).0 as isize)
            }
        }
        // The dialog itself gets the focus when it opens, and again after a message box or
        // another window: it belongs on a control.
        WM_SETFOCUS => {
            // One that a job disabled gets it back when the job ends.
            if !focus::waits(window) {
                focus::restore(window);
            }
            LRESULT(0)
        }
        _ => {
            if message == WM_ACTIVATE && wparam.0 as u32 & 0xffff == WA_INACTIVE {
                focus::remember(window);
            }
            // SAFETY: default handling of a message of our own window.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
    }
}

fn message_box(dialog: HWND, title: &str, text: &str, style: MESSAGEBOX_STYLE) -> bool {
    // SAFETY: our own window; the strings outlive the call.
    unsafe {
        MessageBoxW(
            Some(dialog),
            &HSTRING::from(text),
            &HSTRING::from(title),
            style,
        ) == IDYES
    }
}

pub fn tell(dialog: HWND, title: &str, text: &str, icon: MESSAGEBOX_STYLE) {
    message_box(dialog, title, text, MB_OK | icon);
}

/// Asks with "No" as the default answer.
pub fn ask(dialog: HWND, title: &str, text: &str, warning: bool) -> bool {
    let icon = if warning {
        MB_ICONWARNING
    } else {
        MB_ICONQUESTION
    };
    message_box(dialog, title, text, MB_YESNO | icon | MB_DEFBUTTON2)
}
