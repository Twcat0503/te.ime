//! The input mode button. Windows 8 and later show the `GUID_LBI_INPUTMODE` item as the
//! 中/英 icon in the taskbar's input indicator. A left click toggles the mode. A right click
//! arrives in `OnClick`, which shows the menu itself with `TrackPopupMenuEx`, owned by the
//! focused window of the thread (a transient invisible window only when there is none); a
//! host that builds the menu from the item instead calls `InitMenu` and `OnMenuSelect`. Both
//! paths use the same item table.

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, Ordering};

use te_core::Mode;
use windows::Win32::Foundation::{
    E_INVALIDARG, ERROR_CLASS_ALREADY_EXISTS, ERROR_SUCCESS, GetLastError, HWND, LPARAM, LRESULT,
    POINT, RECT, SetLastError, WPARAM,
};
use windows::Win32::Graphics::Gdi::HBITMAP;
use windows::Win32::System::Ole::{CONNECT_E_CANNOTCONNECT, CONNECT_E_NOCONNECTION};
use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
use windows::Win32::UI::TextServices::{
    GUID_LBI_INPUTMODE, ITfLangBarItem, ITfLangBarItem_Impl, ITfLangBarItemButton,
    ITfLangBarItemButton_Impl, ITfLangBarItemSink, ITfMenu, ITfSource, ITfSource_Impl,
    TF_LANGBARITEMINFO, TF_LBI_CLK_RIGHT, TF_LBI_ICON, TF_LBI_STATUS, TF_LBI_STYLE_BTN_BUTTON,
    TF_LBI_STYLE_SHOWNINTRAY, TF_LBI_TEXT, TF_LBI_TOOLTIP, TF_LBMENUF_CHECKED, TF_LBMENUF_GRAYED,
    TF_LBMENUF_SEPARATOR, TfLBIClick,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    GetCursorPos, GetSystemMetrics, HICON, HMENU, MF_CHECKED, MF_GRAYED, MF_SEPARATOR, MF_STRING,
    PostMessageW, RegisterClassExW, SM_MENUDROPALIGNMENT, SetForegroundWindow, TPM_BOTTOMALIGN,
    TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTALIGN, TPM_RIGHTBUTTON, TrackPopupMenuEx,
    WM_NULL, WNDCLASSEXW, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{
    BOOL, BSTR, GUID, HSTRING, IUnknown, Interface, PCWSTR, Ref, Result, implement, w,
};

use crate::com::{Apartment, guard, module};
use crate::guids::CLSID_TEXT_SERVICE;
use crate::icon;
use crate::launch;
use crate::logger::APP;

const ID_SMART: u32 = 1;
const ID_ENGLISH: u32 = 2;
const ID_SETTINGS: u32 = 3;
const ID_FULL_WIDTH: u32 = 4;
const ID_CODE_MODE: u32 = 5;
const ID_CODE_APP_PIN: u32 = 6;
const ID_GAME_MODE: u32 = 7;
const ID_GAME_APP_PIN: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Indicator {
    Smart,
    English,
    /// The keyboard is closed (`GUID_COMPARTMENT_KEYBOARD_OPENCLOSE`): every key goes to the
    /// application.
    Closed,
}

impl Indicator {
    fn glyph(self) -> char {
        match self {
            Self::Smart => '中',
            Self::English | Self::Closed => '英',
        }
    }

    fn text(self) -> &'static str {
        match self {
            Self::Smart => "智慧注音",
            Self::English => "英文",
            Self::Closed => "已關閉",
        }
    }

    fn tooltip(self) -> &'static str {
        match self {
            Self::Smart => "te.ime：智慧注音（按一下切換）",
            Self::English => "te.ime：英文（按一下切換）",
            Self::Closed => "te.ime：已關閉（按一下開啟）",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Command {
    Toggle,
    Set(Mode),
    /// Switches the width of punctuation (docs/adr/0034-punctuation-width.md).
    TogglePunctuation,
    ToggleCodeMode,
    PinCodeApp,
    /// docs/adr/0048-game-mode-minecraft.md
    ToggleGameMode,
    PinGameApp,
    OpenSettings,
}

#[derive(Clone)]
enum Entry {
    Item {
        id: u32,
        label: Cow<'static, str>,
        checked: bool,
        enabled: bool,
    },
    Separator,
}

fn pin_entry(id: u32, pin: Option<&(String, bool)>) -> Option<Entry> {
    pin.map(|(label, enabled)| Entry::Item {
        id,
        label: Cow::Owned(label.clone()),
        checked: false,
        enabled: *enabled,
    })
}

fn command_for(id: u32) -> Option<Command> {
    match id {
        ID_SMART => Some(Command::Set(Mode::Smart)),
        ID_ENGLISH => Some(Command::Set(Mode::English)),
        ID_FULL_WIDTH => Some(Command::TogglePunctuation),
        ID_CODE_MODE => Some(Command::ToggleCodeMode),
        ID_CODE_APP_PIN => Some(Command::PinCodeApp),
        ID_GAME_MODE => Some(Command::ToggleGameMode),
        ID_GAME_APP_PIN => Some(Command::PinGameApp),
        ID_SETTINGS => Some(Command::OpenSettings),
        _ => None,
    }
}

struct Inner {
    indicator: Cell<Indicator>,
    /// Whether Smart mode types full-width punctuation; only the menu shows it.
    full_width: Cell<bool>,
    /// Whether developer Code mode is active; only the menu shows it.
    code_mode: Cell<bool>,
    /// Dynamic label and enabled flag for pinning the current host app.
    code_app_pin: RefCell<Option<(String, bool)>>,
    game_mode: Cell<bool>,
    /// Like `code_app_pin`, for game mode.
    game_app_pin: RefCell<Option<(String, bool)>>,
    /// TSF and the taskbar may each advise a sink, and again after the taskbar restarts.
    sinks: RefCell<Vec<(u32, ITfLangBarItemSink)>>,
    next_cookie: Cell<u32>,
    on_command: Box<dyn Fn(Command)>,
    /// Whether the menu offers te-settings.exe; looked up once per button.
    settings: bool,
}

impl Inner {
    /// The one menu both paths show. A closed keyboard types English, so it checks 英文.
    fn entries(&self) -> Vec<Entry> {
        let indicator = self.indicator.get();
        let item = |id, label, checked| Entry::Item {
            id,
            label: Cow::Borrowed(label),
            checked,
            enabled: true,
        };
        let mut items = vec![
            item(ID_SMART, "智慧注音", indicator == Indicator::Smart),
            item(
                ID_ENGLISH,
                "英文",
                matches!(indicator, Indicator::English | Indicator::Closed),
            ),
            Entry::Separator,
            item(ID_FULL_WIDTH, "全形標點", self.full_width.get()),
            item(ID_CODE_MODE, "Code 模式", self.code_mode.get()),
        ];
        items.extend(pin_entry(
            ID_CODE_APP_PIN,
            self.code_app_pin.borrow().as_ref(),
        ));
        items.push(item(ID_GAME_MODE, "遊戲模式", self.game_mode.get()));
        items.extend(pin_entry(
            ID_GAME_APP_PIN,
            self.game_app_pin.borrow().as_ref(),
        ));
        items.push(Entry::Separator);
        items.push(Entry::Item {
            id: ID_SETTINGS,
            label: Cow::Borrowed("設定…"),
            checked: false,
            enabled: self.settings,
        });
        items
    }

    fn pin_enabled(pin: &RefCell<Option<(String, bool)>>) -> bool {
        pin.borrow().as_ref().is_some_and(|(_, enabled)| *enabled)
    }
}

#[implement(ITfLangBarItem, ITfLangBarItemButton, ITfSource, Agile = false)]
pub(crate) struct ModeButton {
    inner: Apartment<Inner>,
}

impl ModeButton {
    /// `on_command` runs for clicks and menu choices.
    pub fn new(indicator: Indicator, on_command: impl Fn(Command) + 'static) -> Self {
        Self {
            inner: Apartment(Inner {
                indicator: Cell::new(indicator),
                full_width: Cell::new(true),
                code_mode: Cell::new(false),
                code_app_pin: RefCell::new(None),
                game_mode: Cell::new(false),
                game_app_pin: RefCell::new(None),
                sinks: RefCell::new(Vec::new()),
                next_cookie: Cell::new(1),
                on_command: Box::new(on_command),
                settings: launch::settings_available(),
            }),
        }
    }

    pub fn set_indicator(&self, indicator: Indicator) {
        if self.inner.indicator.replace(indicator) == indicator {
            return;
        }
        log::debug!(
            target: APP,
            "indicator {indicator:?} sinks={}",
            self.inner.sinks.borrow().len()
        );
        self.notify(TF_LBI_ICON | TF_LBI_TOOLTIP | TF_LBI_TEXT);
    }

    /// The menu reads it when it opens, so the taskbar has nothing to fetch again.
    pub fn set_full_width_punctuation(&self, on: bool) {
        self.inner.full_width.set(on);
    }

    /// Updates whether developer Code mode is checked in the button menu.
    pub fn set_code_mode(&self, on: bool) {
        self.inner.code_mode.set(on);
    }

    /// Updates the menu item for permanently pinning/excluding the current host executable.
    pub fn set_code_app_pin(&self, pin: Option<(String, bool)>) {
        *self.inner.code_app_pin.borrow_mut() = pin;
    }

    /// Updates whether game mode is checked in the button menu.
    pub fn set_game_mode(&self, on: bool) {
        self.inner.game_mode.set(on);
    }

    /// Updates the menu item that puts the current host in game mode or takes it out.
    pub fn set_game_app_pin(&self, pin: Option<(String, bool)>) {
        *self.inner.game_app_pin.borrow_mut() = pin;
    }

    /// Asks the taskbar to fetch the icon, text and status again even if nothing changed,
    /// e.g. after focus returns to this thread.
    pub fn resend(&self) {
        self.notify(TF_LBI_ICON | TF_LBI_TOOLTIP | TF_LBI_TEXT | TF_LBI_STATUS);
    }

    fn notify(&self, flags: u32) {
        // A sink may ask for the icon right away, so no borrow is held while it runs.
        let sinks: Vec<ITfLangBarItemSink> = self
            .inner
            .sinks
            .borrow()
            .iter()
            .map(|(_, sink)| sink.clone())
            .collect();
        for sink in sinks {
            // SAFETY: the sink is a live object handed to AdviseSink.
            if let Err(error) = unsafe { sink.OnUpdate(flags) } {
                log::warn!(target: APP, "button update failed: {error}");
            }
        }
    }

    #[cfg(test)]
    pub fn checked_items(&self) -> Vec<Cow<'static, str>> {
        let checked = |entry| match entry {
            Entry::Item {
                label,
                checked: true,
                ..
            } => Some(label),
            _ => None,
        };
        self.inner
            .entries()
            .into_iter()
            .filter_map(checked)
            .collect()
    }

    /// A host may report a grayed item as chosen; it runs nothing.
    fn run(&self, id: u32) {
        match command_for(id) {
            Some(Command::OpenSettings) if !self.inner.settings => {}
            Some(Command::PinCodeApp) if !Inner::pin_enabled(&self.inner.code_app_pin) => {}
            Some(Command::PinGameApp) if !Inner::pin_enabled(&self.inner.game_app_pin) => {}
            Some(command) => (self.inner.on_command)(command),
            None => {}
        }
    }

    fn show_menu(&self) {
        let Some(owner) = MenuOwner::acquire() else {
            log::warn!(target: APP, "no window to own the menu");
            return;
        };
        let built = build_menu(self.inner.entries());
        let menu = match built {
            Ok(menu) => menu,
            Err(error) => {
                log::warn!(target: APP, "building the menu failed: {error}");
                return;
            }
        };
        // The point TSF passes is in the taskbar's DPI context; the cursor position is in
        // this thread's, which is what TrackPopupMenuEx expects.
        let mut cursor = POINT::default();
        // SAFETY: the menu and the owner window are live locals of this thread.
        let (chosen, error) = unsafe {
            let _ = GetCursorPos(&mut cursor);
            let align = if GetSystemMetrics(SM_MENUDROPALIGNMENT) == 0 {
                TPM_LEFTALIGN
            } else {
                TPM_RIGHTALIGN
            };
            let flags =
                (TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | align).0;
            SetLastError(ERROR_SUCCESS);
            let chosen = TrackPopupMenuEx(menu.0, flags, cursor.x, cursor.y, owner.handle(), None);
            (chosen.0, GetLastError())
        };
        // Both are gone before the command runs: it may show windows of its own.
        drop(menu);
        drop(owner);
        match (chosen, error) {
            (0, ERROR_SUCCESS) => log::debug!(target: APP, "menu closed without a choice"),
            (0, error) => log::warn!(target: APP, "showing the menu failed: error {}", error.0),
            (id, _) => {
                log::debug!(target: APP, "menu choice {id}");
                self.run(id as u32);
            }
        }
    }
}

struct PopupMenu(HMENU);

impl Drop for PopupMenu {
    fn drop(&mut self) {
        // SAFETY: the menu was created by `build_menu` and is destroyed once.
        let _ = unsafe { DestroyMenu(self.0) };
    }
}

fn build_menu(entries: Vec<Entry>) -> Result<PopupMenu> {
    // SAFETY: the menu is owned by the returned guard from here on.
    let menu = PopupMenu(unsafe { CreatePopupMenu() }?);
    for entry in entries {
        let (flags, id, label) = match entry {
            Entry::Separator => (MF_SEPARATOR, 0, HSTRING::new()),
            Entry::Item {
                id,
                label,
                checked,
                enabled,
            } => {
                let mut flags = MF_STRING;
                if checked {
                    flags |= MF_CHECKED;
                }
                if !enabled {
                    flags |= MF_GRAYED;
                }
                (flags, id, HSTRING::from(label.as_ref()))
            }
        };
        // SAFETY: `menu` is live and `label` outlives the call, which copies it.
        unsafe { AppendMenuW(menu.0, flags, id as usize, &label) }?;
    }
    Ok(menu)
}

/// The window that owns the menu. The taskbar's click reaches `OnClick` in the thread of the
/// application once it has focus again, so its focused window is the owner: nothing is
/// activated, which keeps the application's focus and TSF's focus events undisturbed.
enum MenuOwner {
    Focused(HWND),
    Transient(TransientOwner),
}

impl MenuOwner {
    fn acquire() -> Option<Self> {
        // SAFETY: GetFocus has no preconditions.
        let focus = unsafe { GetFocus() };
        if !focus.is_invalid() {
            return Some(Self::Focused(focus));
        }
        let window = TransientOwner::create()?;
        // Without foreground rights the menu would not close when the user clicks elsewhere.
        // SAFETY: the window was just created by this thread.
        let _ = unsafe { SetForegroundWindow(window.0) };
        Some(Self::Transient(window))
    }

    fn handle(&self) -> HWND {
        match self {
            Self::Focused(window) => *window,
            Self::Transient(window) => window.0,
        }
    }
}

/// An invisible top-level window of this thread, for when the thread has no focused window.
/// The popup used for notices (`WS_EX_NOACTIVATE`) cannot take this role: it can never become
/// the foreground window.
struct TransientOwner(HWND);

const OWNER_CLASS: PCWSTR = w!("te.ime.menu");

unsafe extern "system" fn owner_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: forwards the message unchanged to the default procedure.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

fn register_owner_class() -> bool {
    // Only success is remembered, so a failure in one moment is retried later.
    static REGISTERED: AtomicBool = AtomicBool::new(false);
    if REGISTERED.load(Ordering::Relaxed) {
        return true;
    }
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(owner_proc),
        hInstance: module().into(),
        lpszClassName: OWNER_CLASS,
        ..Default::default()
    };
    // SAFETY: the class structure is complete; the DLL is never unloaded, so the window
    // procedure outlives the class.
    let registered =
        unsafe { RegisterClassExW(&class) != 0 || GetLastError() == ERROR_CLASS_ALREADY_EXISTS };
    REGISTERED.store(registered, Ordering::Relaxed);
    registered
}

impl TransientOwner {
    fn create() -> Option<Self> {
        if !register_owner_class() {
            return None;
        }
        // SAFETY: the class is registered above; the window is destroyed in `drop` on this
        // thread.
        unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                OWNER_CLASS,
                PCWSTR::null(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(module().into()),
                None,
            )
        }
        .ok()
        .map(Self)
    }
}

impl Drop for TransientOwner {
    fn drop(&mut self) {
        // SAFETY: the window belongs to this thread, which also destroys it. The null message
        // goes to the thread's queue, not the window, so it survives the window and wakes the
        // message loop that the menu's foreground change may have stalled.
        unsafe {
            let _ = DestroyWindow(self.0);
            let _ = PostMessageW(None, WM_NULL, WPARAM(0), LPARAM(0));
        }
    }
}

fn description() -> [u16; 32] {
    let mut text = [0u16; 32];
    for (slot, unit) in text
        .iter_mut()
        .take(31)
        .zip("te.ime 輸入模式".encode_utf16())
    {
        *slot = unit;
    }
    text
}

impl ITfLangBarItem_Impl for ModeButton_Impl {
    fn GetInfo(&self, info: *mut TF_LANGBARITEMINFO) -> Result<()> {
        guard(|| {
            if info.is_null() {
                return Err(E_INVALIDARG.into());
            }
            // SAFETY: checked non-null; TSF passes a writable structure.
            unsafe {
                info.write(TF_LANGBARITEMINFO {
                    clsidService: CLSID_TEXT_SERVICE,
                    guidItem: GUID_LBI_INPUTMODE,
                    dwStyle: TF_LBI_STYLE_BTN_BUTTON | TF_LBI_STYLE_SHOWNINTRAY,
                    ulSort: 0,
                    szDescription: description(),
                })
            };
            Ok(())
        })
    }

    fn GetStatus(&self) -> Result<u32> {
        guard(|| Ok(0))
    }

    fn Show(&self, _show: BOOL) -> Result<()> {
        guard(|| Ok(()))
    }

    fn GetTooltipString(&self) -> Result<BSTR> {
        guard(|| Ok(BSTR::from(self.inner.indicator.get().tooltip())))
    }
}

impl ITfLangBarItemButton_Impl for ModeButton_Impl {
    fn OnClick(&self, click: TfLBIClick, _point: &POINT, _area: *const RECT) -> Result<()> {
        guard(|| {
            log::debug!(target: APP, "button click right={}", click == TF_LBI_CLK_RIGHT);
            if click == TF_LBI_CLK_RIGHT {
                self.show_menu();
            } else {
                (self.inner.on_command)(Command::Toggle);
            }
            Ok(())
        })
    }

    fn InitMenu(&self, menu: Ref<ITfMenu>) -> Result<()> {
        guard(|| {
            let menu = menu.ok()?;
            log::debug!(target: APP, "button menu requested by the host");
            for entry in self.inner.entries() {
                let (id, flags, label): (u32, u32, Cow<'static, str>) = match entry {
                    Entry::Separator => (0, TF_LBMENUF_SEPARATOR, Cow::Borrowed("")),
                    Entry::Item {
                        id,
                        label,
                        checked,
                        enabled,
                    } => {
                        let mut flags = 0;
                        if checked {
                            flags |= TF_LBMENUF_CHECKED;
                        }
                        if !enabled {
                            flags |= TF_LBMENUF_GRAYED;
                        }
                        (id, flags, label)
                    }
                };
                let label: Vec<u16> = label.as_ref().encode_utf16().collect();
                // SAFETY: `menu` is live for the call; no bitmaps and no submenu are asked for.
                unsafe {
                    menu.AddMenuItem(
                        id,
                        flags,
                        HBITMAP::default(),
                        HBITMAP::default(),
                        &label,
                        std::ptr::null_mut(),
                    )
                }?;
            }
            Ok(())
        })
    }

    fn OnMenuSelect(&self, id: u32) -> Result<()> {
        guard(|| {
            log::debug!(target: APP, "host menu choice {id}");
            self.run(id);
            Ok(())
        })
    }

    /// The caller destroys the icon, so a new one is drawn each time.
    fn GetIcon(&self) -> Result<HICON> {
        guard(|| {
            icon::mode_icon(self.inner.indicator.get().glyph(), icon::taskbar_is_dark())
                .inspect_err(|error| log::warn!(target: APP, "drawing the icon failed: {error}"))
        })
    }

    fn GetText(&self) -> Result<BSTR> {
        guard(|| Ok(BSTR::from(self.inner.indicator.get().text())))
    }
}

impl ITfSource_Impl for ModeButton_Impl {
    fn AdviseSink(&self, iid: *const GUID, sink: Ref<IUnknown>) -> Result<u32> {
        guard(|| {
            // SAFETY: TSF passes a valid GUID pointer or null.
            if iid.is_null() || unsafe { *iid } != ITfLangBarItemSink::IID {
                return Err(CONNECT_E_CANNOTCONNECT.into());
            }
            let sink = sink.ok()?.cast::<ITfLangBarItemSink>()?;
            let cookie = self.inner.next_cookie.get();
            self.inner.next_cookie.set(cookie.wrapping_add(1).max(1));
            let mut sinks = self.inner.sinks.borrow_mut();
            sinks.push((cookie, sink));
            log::debug!(target: APP, "button sink advised cookie={cookie} sinks={}", sinks.len());
            Ok(cookie)
        })
    }

    fn UnadviseSink(&self, cookie: u32) -> Result<()> {
        guard(|| {
            let mut sinks = self.inner.sinks.borrow_mut();
            let Some(position) = sinks.iter().position(|(known, _)| *known == cookie) else {
                return Err(CONNECT_E_NOCONNECTION.into());
            };
            sinks.remove(position);
            log::debug!(target: APP, "button sink removed cookie={cookie} sinks={}", sinks.len());
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::{Arc, Mutex};

    use windows::Win32::UI::TextServices::{ITfLangBarItemSink_Impl, ITfMenu_Impl};
    use windows::core::{ComObject, OutRef};

    use super::*;

    #[implement(ITfLangBarItemSink)]
    struct CountingSink(Arc<AtomicU32>);

    impl ITfLangBarItemSink_Impl for CountingSink_Impl {
        fn OnUpdate(&self, _flags: u32) -> Result<()> {
            self.0.fetch_add(1, Ordering::Relaxed);
            Ok(())
        }
    }

    #[implement(ITfMenu)]
    struct RecordingMenu(Mutex<Vec<(u32, u32, String)>>);

    impl ITfMenu_Impl for RecordingMenu_Impl {
        fn AddMenuItem(
            &self,
            uid: u32,
            flags: u32,
            _bitmap: HBITMAP,
            _mask: HBITMAP,
            text: &PCWSTR,
            len: u32,
            _submenu: OutRef<ITfMenu>,
        ) -> Result<()> {
            let label = if len == 0 {
                String::new()
            } else {
                // SAFETY: the caller passes `len` UTF-16 units at `text`.
                String::from_utf16_lossy(unsafe {
                    std::slice::from_raw_parts(text.0, len as usize)
                })
            };
            self.0.lock().unwrap().push((uid, flags, label));
            Ok(())
        }
    }

    fn button(indicator: Indicator) -> ComObject<ModeButton> {
        ComObject::new(ModeButton::new(indicator, |_| {}))
    }

    fn advise(source: &ITfSource) -> (u32, Arc<AtomicU32>) {
        let updates = Arc::new(AtomicU32::new(0));
        let sink: ITfLangBarItemSink = CountingSink(Arc::clone(&updates)).into();
        // SAFETY: live objects; the IID matches the sink.
        let cookie = unsafe { source.AdviseSink(&ITfLangBarItemSink::IID, &sink) }.unwrap();
        (cookie, updates)
    }

    #[test]
    fn every_advised_sink_is_updated() {
        let button = button(Indicator::Smart);
        let source: ITfSource = button.to_interface();
        let (first, first_updates) = advise(&source);
        let (second, second_updates) = advise(&source);
        assert_ne!(first, 0);
        assert_ne!(second, 0);
        assert_ne!(first, second);

        button.set_indicator(Indicator::Smart);
        assert_eq!(first_updates.load(Ordering::Relaxed), 0);

        button.set_indicator(Indicator::English);
        assert_eq!(first_updates.load(Ordering::Relaxed), 1);
        assert_eq!(second_updates.load(Ordering::Relaxed), 1);

        button.resend();
        assert_eq!(first_updates.load(Ordering::Relaxed), 2);
        assert_eq!(second_updates.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn unadvise_removes_only_that_sink() {
        let button = button(Indicator::Smart);
        let source: ITfSource = button.to_interface();
        let (first, first_updates) = advise(&source);
        let (second, second_updates) = advise(&source);

        // SAFETY: live object and a cookie it handed out.
        unsafe { source.UnadviseSink(first) }.unwrap();
        button.resend();
        assert_eq!(first_updates.load(Ordering::Relaxed), 0);
        assert_eq!(second_updates.load(Ordering::Relaxed), 1);

        // SAFETY: as above; the cookie is already gone.
        let again = unsafe { source.UnadviseSink(first) };
        assert_eq!(again.unwrap_err().code(), CONNECT_E_NOCONNECTION);
        // SAFETY: as above.
        unsafe { source.UnadviseSink(second) }.unwrap();
    }

    #[test]
    fn advise_rejects_other_interfaces() {
        let button = button(Indicator::Smart);
        let source: ITfSource = button.to_interface();
        let sink: ITfLangBarItemSink = CountingSink(Arc::default()).into();
        // SAFETY: live objects; the IID deliberately does not match.
        let result = unsafe { source.AdviseSink(&ITfSource::IID, &sink) };
        assert_eq!(result.unwrap_err().code(), CONNECT_E_CANNOTCONNECT);
    }

    #[test]
    fn host_menu_lists_the_shared_items() {
        for (indicator, smart, english, full_width, code_mode, game_mode) in [
            (Indicator::Smart, TF_LBMENUF_CHECKED, 0, true, false, true),
            (
                Indicator::English,
                0,
                TF_LBMENUF_CHECKED,
                false,
                true,
                false,
            ),
            (Indicator::Closed, 0, TF_LBMENUF_CHECKED, true, false, false),
        ] {
            let button = button(indicator);
            button.set_full_width_punctuation(full_width);
            button.set_code_mode(code_mode);
            button.set_code_app_pin(Some(("在「code.exe」一律開啟 Code 模式".to_owned(), true)));
            button.set_game_mode(game_mode);
            button.set_game_app_pin(Some(("在「javaw.exe」不使用遊戲模式".to_owned(), false)));
            let item: ITfLangBarItemButton = button.to_interface();
            let menu = ComObject::new(RecordingMenu(Mutex::default()));
            let interface: ITfMenu = menu.to_interface();
            // SAFETY: live objects.
            unsafe { item.InitMenu(&interface) }.unwrap();
            let items = menu.0.lock().unwrap().clone();
            // Offered only where te-settings.exe sits above the DLL's folder.
            let settings = if button.inner.settings {
                0
            } else {
                TF_LBMENUF_GRAYED
            };
            assert_eq!(
                items,
                [
                    (ID_SMART, smart, "智慧注音".to_string()),
                    (ID_ENGLISH, english, "英文".to_string()),
                    (0, TF_LBMENUF_SEPARATOR, String::new()),
                    (
                        ID_FULL_WIDTH,
                        if full_width { TF_LBMENUF_CHECKED } else { 0 },
                        "全形標點".to_string()
                    ),
                    (
                        ID_CODE_MODE,
                        if code_mode { TF_LBMENUF_CHECKED } else { 0 },
                        "Code 模式".to_string()
                    ),
                    (
                        ID_CODE_APP_PIN,
                        0,
                        "在「code.exe」一律開啟 Code 模式".to_string()
                    ),
                    (
                        ID_GAME_MODE,
                        if game_mode { TF_LBMENUF_CHECKED } else { 0 },
                        "遊戲模式".to_string()
                    ),
                    (
                        ID_GAME_APP_PIN,
                        TF_LBMENUF_GRAYED,
                        "在「javaw.exe」不使用遊戲模式".to_string()
                    ),
                    (0, TF_LBMENUF_SEPARATOR, String::new()),
                    (ID_SETTINGS, settings, "設定…".to_string()),
                ],
                "{indicator:?}"
            );
        }
    }

    #[test]
    fn host_menu_choices_run_commands() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let record = Arc::clone(&seen);
        let button = ComObject::new(ModeButton::new(Indicator::Smart, move |command| {
            record.lock().unwrap().push(format!("{command:?}"));
        }));
        button.set_code_app_pin(Some(("pin".to_owned(), true)));
        button.set_game_app_pin(Some(("pin".to_owned(), true)));
        let item: ITfLangBarItemButton = button.to_interface();
        for id in [
            ID_ENGLISH,
            ID_SETTINGS,
            ID_SMART,
            ID_FULL_WIDTH,
            ID_CODE_MODE,
            ID_CODE_APP_PIN,
            ID_GAME_MODE,
            ID_GAME_APP_PIN,
            99,
        ] {
            // SAFETY: live object.
            unsafe { item.OnMenuSelect(id) }.unwrap();
        }
        let expected: &[&str] = if button.inner.settings {
            &[
                "Set(English)",
                "OpenSettings",
                "Set(Smart)",
                "TogglePunctuation",
                "ToggleCodeMode",
                "PinCodeApp",
                "ToggleGameMode",
                "PinGameApp",
            ]
        } else {
            &[
                "Set(English)",
                "Set(Smart)",
                "TogglePunctuation",
                "ToggleCodeMode",
                "PinCodeApp",
                "ToggleGameMode",
                "PinGameApp",
            ]
        };
        assert_eq!(*seen.lock().unwrap(), expected);
    }

    #[test]
    fn grayed_pins_run_nothing() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let record = Arc::clone(&seen);
        let button = ComObject::new(ModeButton::new(Indicator::Smart, move |command| {
            record.lock().unwrap().push(format!("{command:?}"));
        }));
        button.set_code_app_pin(Some(("pin".to_owned(), false)));
        button.set_game_app_pin(Some(("pin".to_owned(), false)));
        let item: ITfLangBarItemButton = button.to_interface();
        for id in [ID_CODE_APP_PIN, ID_GAME_APP_PIN] {
            // SAFETY: live object.
            unsafe { item.OnMenuSelect(id) }.unwrap();
        }
        button.set_game_app_pin(None);
        // SAFETY: live object.
        unsafe { item.OnMenuSelect(ID_GAME_APP_PIN) }.unwrap();
        assert!(seen.lock().unwrap().is_empty());
    }

    #[test]
    fn closed_reads_as_english() {
        assert_eq!(Indicator::Closed.glyph(), '英');
        assert_eq!(Indicator::Closed.text(), "已關閉");
    }
}
