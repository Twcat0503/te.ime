//! The text service: TSF events in, `te-core` key events through, composition updates out.
//!
//! TSF first asks `OnTestKeyDown` whether a key would be handled and only calls
//! `OnKeyDown` for keys answered yes. Keys the engine passes through therefore have to be
//! fed to it during the test call (a letter typed while Shift is held is not a lone Shift
//! tap), and keys that commit text before passing through are answered yes, committed in
//! `OnKeyDown`, then returned as not eaten so the application still receives them. An IMM32
//! application does not, so there the key is posted to it again (`replay.rs`).
//!
//! Releases are never eaten, so a conforming host sends only `OnTestKeyUp`. Some hosts call
//! `OnKeyDown`/`OnKeyUp` directly or after the test call; both callbacks therefore run the
//! same gate-aware handling, which is safe to see twice: the core takes the pending Shift
//! on the first release and keeps the first press time of a repeated press.
//!
//! A closed keyboard (`GUID_COMPARTMENT_KEYBOARD_OPENCLOSE` = 0, set by something outside
//! this service) passes every key to the application but still tracks Shift. The indicator
//! then looks like English mode, so a lone Shift tap or a click reopens the keyboard in
//! smart mode instead of toggling a mode the user cannot see.
//!
//! The mode lives in a global compartment: a Shift tap or a click on the mode button writes
//! it, and every text service (one per thread, in every application) follows its change
//! event. Focus changes re-read it and make the taskbar fetch the button again, so a
//! button that went missing while another thread had the focus comes back. While TSF cannot
//! give the shared mode, each process goes on with the last one it knew (ISSUE-0032). With
//! `mode_scope = app` the mode lives in the process instead, and the services of its other
//! threads take it on their next focus. Focus changes also read the settings file again if
//! it changed (docs/adr/0023-user-settings.md).
//!
//! The width of punctuation lives in another global compartment whatever the mode scope, so
//! the user's toggle key switches every application, and is saved as the
//! `chinese_punctuation` setting unless the application runs in an app container
//! (docs/adr/0034-punctuation-width.md).
//!
//! Applications such as Notepad end an open composition themselves when a shortcut arrives and
//! drop the key, so the engine commits the composition before a shortcut goes through and
//! Ctrl+A selects everything at once (ISSUE-0012). A selection made without a key (a mouse
//! drag) is caught by a text edit sink on the focused context: once the application selects
//! text or moves the caret out of the composition, the composition ends as shown, so the
//! next key edits that selection instead of a composition the user no longer looks at.

use std::cell::{Cell, RefCell};
use std::ffi::OsString;
use std::ops::Range;
use std::os::windows::ffi::OsStringExt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Mutex, OnceLock};

use te_core::code_mode::{
    CodeAppRuleAction, CodeAppRuleStatus, CodeModeEntry, CodeModeTracker, app_rule_status,
    match_app_entry,
};
use te_core::game_mode::{
    self, GameAppRuleAction, GameAppRuleStatus, GameModeTracker, code_mode_beside,
    game_app_rule_status,
};
use te_core::{CandidatePage, Engine, Key, KeyEvent, Mode, ModeScope, Settings};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, GetKeyboardState, VK_BACK, VK_CAPITAL, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN,
    VK_SHIFT,
};
use windows::Win32::UI::TextServices::{
    GUID_COMPARTMENT_EMPTYCONTEXT, GUID_COMPARTMENT_KEYBOARD_DISABLED,
    GUID_COMPARTMENT_KEYBOARD_OPENCLOSE, IEnumTfDisplayAttributeInfo, ITfCompartment,
    ITfCompartmentEventSink, ITfCompartmentEventSink_Impl, ITfComposition, ITfCompositionSink,
    ITfCompositionSink_Impl, ITfContext, ITfDisplayAttributeInfo, ITfDisplayAttributeProvider,
    ITfDisplayAttributeProvider_Impl, ITfDocumentMgr, ITfEditRecord, ITfFnConfigure,
    ITfFnConfigure_Impl, ITfFunction_Impl, ITfKeyEventSink, ITfKeyEventSink_Impl, ITfKeystrokeMgr,
    ITfLangBarItem, ITfLangBarItemMgr, ITfSource, ITfTextEditSink, ITfTextEditSink_Impl,
    ITfTextInputProcessor_Impl, ITfTextInputProcessorEx, ITfTextInputProcessorEx_Impl,
    ITfThreadMgr, ITfThreadMgrEventSink, ITfThreadMgrEventSink_Impl, TF_ES_ASYNCDONTCARE,
    TF_ES_READ, TF_ES_READWRITE, TF_ES_SYNC, TF_INVALID_COOKIE, TF_SD_READONLY,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
use windows::core::{
    BOOL, BSTR, ComObject, GUID, IUnknown, IUnknownImpl, Interface, Ref, Result, implement,
};

use crate::com::{Apartment, guard};
use crate::compartment;
use crate::display;
use crate::edit;
use crate::guids::{GUID_MODE_COMPARTMENT, GUID_PUNCTUATION_COMPARTMENT};
use crate::hint::{Anchor, CandidateView, Chooser, Hint, Placement};
use crate::keymap::{self, KeyState};
use crate::langbar::{Command, Indicator, ModeButton};
use crate::launch;
use crate::logger::{self, APP};
use crate::replay::{self, Replay};
use crate::sdl;
use crate::settings;

const READING_POINTS: i32 = 12;
const CANDIDATE_POINTS: i32 = 14;
const NOTICE_POINTS: i32 = 16;
const NOTICE_MS: u32 = 1200;

/// With `mode_scope = app`: the mode of this process, -1 until a text service starts it.
static PROCESS_MODE: AtomicI32 = AtomicI32::new(-1);
/// With `mode_scope = global`: the last shared mode this process knew, -1 before the first. TSF
/// keeps the shared one in a process of its own, which refuses programs on another desktop than
/// the user's and may start late, stop or hang.
static LAST_SHARED_MODE: AtomicI32 = AtomicI32::new(-1);
/// Basename of the host process executable for developer Code mode matching.
static HOST_EXE: OnceLock<Option<String>> = OnceLock::new();
/// In-process Code mode tracker for manual overrides and `code_mode_entry = english`.
static CODE_TRACKER: Mutex<CodeModeTracker> = Mutex::new(CodeModeTracker::new());
/// Whether the host is Minecraft Java Edition by its command line.
static HOST_JAVA_GAME: OnceLock<bool> = OnceLock::new();
/// In-process game mode overrides (docs/adr/0048-game-mode-minecraft.md).
static GAME_TRACKER: Mutex<GameModeTracker> = Mutex::new(GameModeTracker::new());

/// Minecraft Java Edition runs in a Java runtime like any Java program; its command line tells
/// it apart. The line holds the player's sign-in token, so it is only searched here, argument
/// by argument, and never kept or logged (decision 5).
fn host_is_java_game() -> bool {
    *HOST_JAVA_GAME.get_or_init(|| {
        host_exe_name().is_some_and(game_mode::is_java_launcher)
            && std::env::args_os().any(|argument| {
                argument
                    .to_str()
                    .is_some_and(game_mode::is_minecraft_command_line)
            })
    })
}

fn host_exe_name() -> Option<&'static str> {
    HOST_EXE
        .get_or_init(|| {
            let mut buffer = vec![0u16; 1024];
            // SAFETY: the buffer is writable for its whole length.
            let length = unsafe { GetModuleFileNameW(None, &mut buffer) } as usize;
            if length == 0 || length >= buffer.len() {
                return None;
            }
            let path = PathBuf::from(OsString::from_wide(&buffer[..length]));
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .as_deref()
}

/// Bits of the punctuation compartment: the width now, and the `chinese_punctuation` setting
/// it was stored under. A service that starts later keeps a width the toggle key chose; one
/// that reads a changed setting stores the setting's width for every application.
const HALF_WIDTH_NOW: i32 = 1;
const HALF_WIDTH_SETTING: i32 = 2;

fn punctuation_value(half_width: bool, setting_half_width: bool) -> i32 {
    let mut value = 0;
    if half_width {
        value |= HALF_WIDTH_NOW;
    }
    if setting_half_width {
        value |= HALF_WIDTH_SETTING;
    }
    value
}

struct State {
    engine: Engine,
    thread_mgr: Option<ITfThreadMgr>,
    client_id: u32,
    thread_mgr_cookie: u32,
    mode_compartment: Option<ITfCompartment>,
    mode_cookie: u32,
    punctuation_compartment: Option<ITfCompartment>,
    punctuation_cookie: u32,
    open_compartment: Option<ITfCompartment>,
    open_cookie: u32,
    atoms: Option<display::Atoms>,
    button: Option<ComObject<ModeButton>>,
    composition: Option<ITfComposition>,
    /// The focused context whose edits the text edit sink sees.
    edit_context: Option<ITfContext>,
    edit_cookie: u32,
    /// Set once `activate` has finished: TSF may report focus while sinks are being advised.
    active: bool,
    /// The thread had no document focus when this service started; see `reopen_after_start`.
    reopen_on_focus: bool,
    /// The settings the frontend applies itself; the engine keeps the rest.
    mode_scope: ModeScope,
    default_mode: Mode,
    font_scale: u32,
    /// `chinese_punctuation` is off in the settings last applied.
    half_width_setting: bool,
}

impl State {
    fn new(engine: Engine) -> Self {
        Self {
            engine,
            thread_mgr: None,
            client_id: 0,
            thread_mgr_cookie: TF_INVALID_COOKIE,
            mode_compartment: None,
            mode_cookie: TF_INVALID_COOKIE,
            punctuation_compartment: None,
            punctuation_cookie: TF_INVALID_COOKIE,
            open_compartment: None,
            open_cookie: TF_INVALID_COOKIE,
            atoms: None,
            button: None,
            composition: None,
            edit_context: None,
            edit_cookie: TF_INVALID_COOKIE,
            active: false,
            reopen_on_focus: false,
            mode_scope: ModeScope::Global,
            default_mode: Mode::Smart,
            font_scale: 100,
            half_width_setting: false,
        }
    }
}

impl Default for State {
    fn default() -> Self {
        let mut engine = Engine::new();
        engine.set_dictionary(te_data::dictionary());
        engine.set_word_list(te_data::word_list());
        engine.set_english_words(te_data::english_words());
        engine.set_user_dictionary(Some(settings::user_dictionary()));
        engine.set_commit_on_shortcut(true);
        Self::new(engine)
    }
}

/// Popups, kept apart from `State` so showing one never overlaps a borrow of it.
struct Ui {
    /// The reading of an unfinished syllable or the candidate list; the engine never has both.
    composition: Hint,
    notice: Rc<Hint>,
    replay: Replay,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gate {
    Open,
    /// The context takes no typing (read-only, keyboard disabled, no context): only Shift
    /// reaches the engine, so a lone Shift still switches the mode.
    ShiftOnly,
    /// The keyboard is closed (e.g. Ctrl+Space): every key belongs to the application, but
    /// Shift is still tracked so a lone tap can reopen it.
    Closed,
}

/// Never hold a borrow of `state` across a call into TSF: edit sessions and compartment
/// changes call back into this object synchronously.
#[implement(
    ITfTextInputProcessorEx,
    ITfThreadMgrEventSink,
    ITfKeyEventSink,
    ITfCompositionSink,
    ITfTextEditSink,
    ITfCompartmentEventSink,
    ITfDisplayAttributeProvider,
    ITfFnConfigure,
    Agile = false
)]
pub(crate) struct TextService {
    state: Apartment<Rc<RefCell<State>>>,
    ui: Apartment<Ui>,
}

impl TextService {
    pub fn new() -> Self {
        logger::init();
        Self {
            state: Apartment(Rc::new(RefCell::new(State::default()))),
            ui: Apartment(Ui {
                composition: Hint::new(READING_POINTS),
                notice: Rc::new(Hint::new(NOTICE_POINTS)),
                replay: Replay::default(),
            }),
        }
    }
}

fn now_ms() -> u32 {
    // SAFETY: no preconditions.
    let ticks = unsafe { GetTickCount64() };
    // The core compares wrapping millisecond counters, so truncation is intended.
    ticks as u32
}

fn modifier_state() -> KeyState {
    // SAFETY: GetKeyState has no preconditions; it reads this thread's keyboard state.
    let key_state = |vk: u16| unsafe { GetKeyState(i32::from(vk)) };
    let down = |vk: u16| key_state(vk) < 0;
    KeyState {
        shift: down(VK_SHIFT.0),
        control: down(VK_CONTROL.0),
        alt: down(VK_MENU.0),
        win: down(VK_LWIN.0) || down(VK_RWIN.0),
        caps_lock: key_state(VK_CAPITAL.0) & 1 != 0,
    }
}

fn read_key(wparam: WPARAM, lparam: LPARAM, released: bool) -> KeyEvent {
    keymap::key_event(
        wparam.0 as u32,
        keymap::scan_code(lparam.0),
        keymap::extended(lparam.0),
        modifier_state(),
        released,
        now_ms(),
    )
}

/// The keys that may have opened a text field in a game that showed no key in play
/// (docs/adr/0048-game-mode-minecraft.md decision 3A): `event` if it is a release, and the keys
/// this thread's keyboard state still holds, except the one `event` presses. Never logged.
fn opening_keys(event: KeyEvent) -> Vec<KeyEvent> {
    let mut held = [0u8; 256];
    // SAFETY: the buffer is the 256 bytes GetKeyboardState fills for this thread.
    if unsafe { GetKeyboardState(&mut held) }.is_err() {
        held = [0; 256];
    }
    let state = modifier_state();
    let time = now_ms();
    // Below VK_BACK are the mouse buttons.
    let mut keys: Vec<KeyEvent> = (u32::from(VK_BACK.0)..=0xFE)
        .filter(|&vk| held[vk as usize] & 0x80 != 0)
        .map(|vk| keymap::key_event(vk, 0, false, state, false, time))
        .filter(|key| event.released || key.key != event.key)
        .collect();
    if event.released {
        keys.push(event);
    }
    keys
}

/// Whether the window in front belongs to this thread: a game that drops its text field stays
/// in front, while switching to another window takes the document focus away as well.
fn foreground_on_this_thread() -> bool {
    // SAFETY: no preconditions; with no foreground window the thread is 0.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), None) == GetCurrentThreadId() }
}

/// Whether a game takes no text although TSF reports a text field: SDL up to 3.4 leaves the
/// input method attached to a game window that was not its first window (ISSUE-0021).
fn game_in_play(game_mode: bool, sdl_text_input: impl FnOnce() -> Option<bool>) -> bool {
    game_mode && sdl_text_input() == Some(false)
}

/// Shift and Control are logged with their side, for their taps; other keys only with what
/// happened to them (logging.md).
fn log_key(stage: &str, event: KeyEvent, gate: Gate, has_context: bool) {
    match event.key {
        Key::Shift(side) => log::debug!(
            target: APP,
            "{stage} shift {side:?} gate={gate:?} context={has_context}"
        ),
        Key::Control(side) => log::debug!(
            target: APP,
            "{stage} control {side:?} gate={gate:?} context={has_context}"
        ),
        _ => log::trace!(target: APP, "{stage} gate={gate:?} context={has_context}"),
    }
}

fn mode_value(mode: Mode) -> i32 {
    match mode {
        Mode::Smart => 0,
        Mode::English => 1,
    }
}

fn mode_from(value: i32) -> Option<Mode> {
    match value {
        0 => Some(Mode::Smart),
        1 => Some(Mode::English),
        _ => None,
    }
}

fn other_mode(mode: Mode) -> Mode {
    match mode {
        Mode::Smart => Mode::English,
        Mode::English => Mode::Smart,
    }
}

fn mode_indicator(mode: Mode) -> Indicator {
    match mode {
        Mode::Smart => Indicator::Smart,
        Mode::English => Indicator::English,
    }
}

/// `points` at `scale` percent, rounded.
fn scaled(points: i32, scale: u32) -> i32 {
    let scale = i32::try_from(scale).unwrap_or(100);
    (points * scale + 50) / 100
}

/// Saves `mode` where the settings keep it. The compartment notifies every text service;
/// the process's own mode is read by the others when they get focus.
fn store_mode(scope: ModeScope, shared: Option<&ITfCompartment>, client_id: u32, mode: Mode) {
    match scope {
        ModeScope::Global => {
            LAST_SHARED_MODE.store(mode_value(mode), Ordering::Relaxed);
            if let Some(shared) = shared
                && let Err(error) = compartment::write(shared, client_id, mode_value(mode))
            {
                log::warn!(target: APP, "mode compartment write failed: {error}");
            }
        }
        ModeScope::App => PROCESS_MODE.store(mode_value(mode), Ordering::Relaxed),
    }
}

/// The mode [`store_mode`] saved last, in any process with `mode_scope = global`; `Ok(None)`
/// while nothing has stored one yet. An error means that this process knows none and TSF cannot
/// tell whether the others share one.
fn stored_mode(scope: ModeScope, shared: Option<&ITfCompartment>) -> Result<Option<Mode>> {
    match scope {
        ModeScope::Global => {
            let value = shared.map_or(Ok(None), compartment::try_read);
            if let Ok(Some(value)) = value
                && let Some(mode) = mode_from(value)
            {
                LAST_SHARED_MODE.store(mode_value(mode), Ordering::Relaxed);
            }
            match mode_from(LAST_SHARED_MODE.load(Ordering::Relaxed)) {
                Some(mode) => Ok(Some(mode)),
                None => value.map(|_| None),
            }
        }
        ModeScope::App => Ok(mode_from(PROCESS_MODE.load(Ordering::Relaxed))),
    }
}

/// The stored mode, or `default`, stored from now on, when there is none: in the first text
/// service of the session, or of the process with `mode_scope = app` or while TSF cannot give
/// the shared mode. One that cannot be read may still be in use elsewhere, so only this process
/// takes the default then (ISSUE-0032).
fn stored_mode_or(
    scope: ModeScope,
    shared: Option<&ITfCompartment>,
    client_id: u32,
    default: Mode,
) -> Mode {
    let empty = match stored_mode(scope, shared) {
        Ok(Some(mode)) => return mode,
        Ok(None) => shared,
        Err(_) => None,
    };
    log::debug!(target: APP, "mode starts at the default {default:?}");
    store_mode(scope, empty, client_id, default);
    default
}

fn mode_notice(mode: Mode) -> &'static str {
    match mode {
        Mode::Smart => "中",
        Mode::English => "英",
    }
}

/// One character, like 中／英, as on macOS where the notice badge holds only one.
fn punctuation_notice(full_width: bool) -> &'static str {
    if full_width { "全" } else { "半" }
}

/// One character, like 中／英, shown when a key toggles developer Code mode.
fn code_notice(on: bool) -> &'static str {
    if on { "碼" } else { "常" }
}

/// Saves the engine's width of punctuation in the shared compartment, which notifies every
/// text service; the button's menu shows it.
fn publish_punctuation(state: &RefCell<State>) {
    let (shared, client_id, value, full_width, button) = {
        let state = state.borrow();
        let full_width = state.engine.full_width_punctuation();
        (
            state.punctuation_compartment.clone(),
            state.client_id,
            punctuation_value(!full_width, state.half_width_setting),
            full_width,
            state.button.clone(),
        )
    };
    if let Some(button) = button {
        button.set_full_width_punctuation(full_width);
    }
    if let Some(shared) = shared
        && let Err(error) = compartment::write(&shared, client_id, value)
    {
        log::warn!(target: APP, "punctuation compartment write failed: {error}");
    }
}

/// The toggle key or the menu switched the width of punctuation: saved as the setting unless
/// the application may not write the file, then shared with every application under the
/// setting the file now holds.
fn switch_punctuation(state: &RefCell<State>) {
    let full_width = state.borrow().engine.full_width_punctuation();
    if settings::save_punctuation(full_width) {
        state.borrow_mut().half_width_setting = !full_width;
    }
    publish_punctuation(state);
}

fn code_app_pin_info(
    exe: Option<&str>,
    settings: &Settings,
) -> Option<(String, CodeAppRuleAction)> {
    let exe = exe.filter(|s| !s.is_empty())?;
    let pair = match app_rule_status(
        Some(exe),
        false,
        settings.code_mode_auto_ide,
        &settings.code_mode_apps,
        &settings.code_mode_exclude_apps,
    ) {
        CodeAppRuleStatus::Included(_) => (
            format!("清除「{exe}」的 Code 模式規則"),
            CodeAppRuleAction::Clear,
        ),
        CodeAppRuleStatus::BuiltIn => (
            format!("在「{exe}」不開啟 Code 模式"),
            CodeAppRuleAction::Exclude,
        ),
        CodeAppRuleStatus::None | CodeAppRuleStatus::Excluded => (
            format!("在「{exe}」一律開啟 Code 模式"),
            CodeAppRuleAction::Include(None),
        ),
    };
    Some(pair)
}

/// The menu item that puts the host in game mode, takes it out or clears its rule
/// (docs/adr/0048-game-mode-minecraft.md decision 6).
fn game_app_pin_info(
    exe: Option<&str>,
    settings: &Settings,
) -> Option<(String, GameAppRuleAction)> {
    let exe = exe.filter(|s| !s.is_empty())?;
    let pair = match game_app_rule_status(
        Some(exe),
        host_is_java_game(),
        settings.game_mode_auto,
        &settings.game_mode_apps,
        &settings.game_mode_exclude_apps,
    ) {
        GameAppRuleStatus::Included => (
            format!("清除「{exe}」的遊戲模式規則"),
            GameAppRuleAction::Clear,
        ),
        GameAppRuleStatus::BuiltIn => (
            format!("在「{exe}」不使用遊戲模式"),
            GameAppRuleAction::Exclude,
        ),
        GameAppRuleStatus::None | GameAppRuleStatus::Excluded => (
            format!("在「{exe}」使用遊戲模式"),
            GameAppRuleAction::Include,
        ),
    };
    Some(pair)
}

fn app_scope_should_publish(scope: ModeScope, forced: Option<Mode>) -> bool {
    scope == ModeScope::App && forced.is_some()
}

/// The mode of an engine in Code mode: a host that stays in Code mode goes on with it.
fn code_mode_choice(state: &RefCell<State>) -> Option<Mode> {
    let s = state.borrow();
    s.engine.code_mode().then(|| s.engine.mode())
}

/// Game mode and Code mode for the host. Game mode wins where both match, and then Code mode
/// sets no mode either. With `mode_scope = global` only a Code mode that starts in English has
/// a mode of its own, `choice` or else English; every other host shares its mode.
fn apply_code_focus_decision(
    state: &RefCell<State>,
    settings: &Settings,
    choice: Option<Mode>,
    app_mode_uninitialized: bool,
) -> Option<Mode> {
    let game = GAME_TRACKER
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .focus_app(
            host_exe_name(),
            host_is_java_game(),
            settings.game_mode_auto,
            &settings.game_mode_apps,
            &settings.game_mode_exclude_apps,
        );
    let (current_mode, app_scope, shared) = {
        let s = state.borrow();
        (
            s.engine.mode(),
            s.mode_scope == ModeScope::App,
            s.mode_compartment.clone(),
        )
    };
    let decision = CODE_TRACKER
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .focus_app(
            host_exe_name(),
            false,
            settings.code_mode_auto_ide,
            settings.code_mode_entry,
            &settings.code_mode_apps,
            &settings.code_mode_exclude_apps,
            current_mode,
            app_scope,
            app_mode_uninitialized,
        );
    // No rule matches after Code mode was turned on by hand: the tracker takes the same entry.
    let entry = match_app_entry(
        host_exe_name(),
        false,
        settings.code_mode_auto_ide,
        &settings.code_mode_apps,
        &settings.code_mode_exclude_apps,
        settings.code_mode_entry,
    )
    .unwrap_or(settings.code_mode_entry);
    let forced = if game { None } else { decision.force_mode };
    let code_mode = code_mode_beside(game, decision.code_mode);
    let mode = if app_scope {
        forced
    } else if code_mode && entry == CodeModeEntry::English {
        forced.or(choice).or(Some(Mode::English))
    } else {
        // What the tracker saved on the way in may be older than the shared mode.
        stored_mode(ModeScope::Global, shared.as_ref())
            .ok()
            .flatten()
            .or(forced)
    };
    let mut s = state.borrow_mut();
    s.engine.set_game_mode(game);
    s.engine.set_code_mode(code_mode);
    if let Some(mode) = mode {
        s.engine.set_mode(mode);
    }
    forced
}

/// Everything the button and its menu show, from the engine and the rules in `settings`.
fn sync_button(state: &RefCell<State>, settings: &Settings) {
    let (button, open, full_width, code_mode, game_mode, mode) = {
        let s = state.borrow();
        (
            s.button.clone(),
            s.open_compartment.clone(),
            s.engine.full_width_punctuation(),
            s.engine.code_mode(),
            s.engine.game_mode(),
            s.engine.mode(),
        )
    };
    if let Some(button) = button {
        let closed = open.as_ref().and_then(compartment::read) == Some(0);
        let writable = !launch::in_app_container();
        button.set_full_width_punctuation(full_width);
        button.set_code_mode(code_mode);
        button.set_game_mode(game_mode);
        button.set_indicator(if closed {
            Indicator::Closed
        } else {
            mode_indicator(mode)
        });
        button.set_code_app_pin(
            code_app_pin_info(host_exe_name(), settings).map(|(label, _)| (label, writable)),
        );
        button.set_game_app_pin(
            game_app_pin_info(host_exe_name(), settings).map(|(label, _)| (label, writable)),
        );
    }
}

/// Puts a rule the menu just saved for the host into effect. Other settings and the user's words
/// wait for the next focus as usual: a new keyboard layout drops the composition, which is still
/// open in the document here (ISSUE-0031).
fn follow_app_rule(state: &RefCell<State>, settings: &Settings) {
    let (shared, client_id, scope) = {
        let s = state.borrow();
        (s.mode_compartment.clone(), s.client_id, s.mode_scope)
    };
    let app_mode_uninitialized =
        scope == ModeScope::App && PROCESS_MODE.load(Ordering::Relaxed) < 0;
    let choice = code_mode_choice(state);
    let forced = apply_code_focus_decision(state, settings, choice, app_mode_uninitialized);
    if app_scope_should_publish(scope, forced)
        && let Some(mode) = forced
    {
        store_mode(scope, shared.as_ref(), client_id, mode);
    }
    sync_button(state, settings);
}

/// Runs `body` on the engine. After a panic in it the engine starts over with nothing composed
/// and the answer is `None` (docs/adr/0053-crash-policy.md); [`guard`] alone would leave the
/// engine half changed for the next key.
fn on_engine<T>(engine: &mut Engine, body: impl FnOnce(&mut Engine) -> T) -> Option<T> {
    let result = catch_unwind(AssertUnwindSafe(|| body(engine))).ok();
    if result.is_none() {
        engine.recover();
    }
    result
}

/// What the engine shows, read while a panic is still caught: conversion runs here.
#[derive(Debug, Default)]
struct View {
    commit: Option<String>,
    preedit: String,
    /// In UTF-16 units, as `marked`.
    caret: usize,
    marked: Option<Range<usize>>,
    /// The reading, or the completion while there is none.
    hint: String,
    candidates: Option<CandidateView>,
}

impl View {
    fn of(engine: &Engine) -> Self {
        let (preedit, caret) = engine.preedit_with_cursor();
        let reading = engine.reading();
        Self {
            commit: engine.commit_text().map(str::to_owned),
            caret: utf16_offset(&preedit, caret),
            marked: engine.selection().map(|range| utf16_range(&preedit, range)),
            preedit,
            hint: if reading.is_empty() {
                engine.completion().unwrap_or_default()
            } else {
                reading
            },
            candidates: engine.candidates().map(candidate_view),
        }
    }
}

/// What a key event changed besides the composition.
#[derive(Debug, Clone, Copy, Default)]
struct Changes {
    mode: bool,
    punctuation: bool,
    code_mode: bool,
    game_mode: bool,
}

/// What one key leaves to show in the document.
#[derive(Debug, Clone)]
struct Update {
    commit: Option<String>,
    preedit: edit::Preedit,
}

/// The engine counts positions in characters; TSF positions are UTF-16 units, which differ for
/// characters outside the Basic Multilingual Plane. A position past the end stays at the end.
fn utf16_offset(preedit: &str, chars: usize) -> usize {
    preedit.chars().take(chars).map(char::len_utf16).sum()
}

/// A range of characters of `preedit`, in UTF-16 units.
fn utf16_range(preedit: &str, (start, end): (usize, usize)) -> Range<usize> {
    utf16_offset(preedit, start)..utf16_offset(preedit, end)
}

fn candidate_view(page: CandidatePage<'_>) -> CandidateView {
    CandidateView {
        texts: page.texts.into_iter().map(str::to_owned).collect(),
        labels: page.labels,
        highlighted: page.highlighted,
        page: page.page,
        page_count: page.page_count,
    }
}

/// Applies `update` inside an edit session. `composition` always ends up holding the
/// composition still open in the document, whether or not an edit fails.
fn apply_update(
    cookie: u32,
    context: &ITfContext,
    sink: &ITfCompositionSink,
    update: &Update,
    composition: &mut Option<ITfComposition>,
    anchor: Option<&Cell<Option<Anchor>>>,
) -> Result<()> {
    if let Some(text) = &update.commit {
        edit::commit(cookie, context, composition.as_ref(), text)?;
        *composition = None;
    }
    if !update.preedit.text.is_empty() {
        let shown = edit::show(cookie, context, composition.as_ref(), sink, &update.preedit)?;
        if let Some(anchor) = anchor {
            anchor.set(edit::composition_anchor(cookie, context, &shown));
        }
        *composition = Some(shown);
    } else if let Some(open) = composition.as_ref() {
        edit::clear(cookie, open)?;
        *composition = None;
    }
    Ok(())
}

/// The context a composition is open in.
fn composition_context(composition: &ITfComposition) -> Option<ITfContext> {
    // SAFETY: the composition is live; its range belongs to the context to edit.
    unsafe { composition.GetRange().and_then(|range| range.GetContext()) }.ok()
}

/// COM identity: two interface pointers may differ for one object, their `IUnknown` may not.
fn same_object(a: &impl Interface, b: &impl Interface) -> bool {
    match (a.cast::<IUnknown>(), b.cast::<IUnknown>()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

fn unadvise(source: Option<&impl Interface>, cookie: u32) {
    if let Some(source) = source
        && cookie != TF_INVALID_COOKIE
    {
        // SAFETY: removes a sink this service advised; failure leaves nothing to undo.
        unsafe {
            if let Ok(source) = source.cast::<ITfSource>() {
                let _ = source.UnadviseSink(cookie);
            }
        }
    }
}

/// A click on the mode button. Writing the compartments notifies every text service; this
/// one is also updated directly in case TSF does not notify the writer. A closed keyboard
/// looks like English, so a click on it opens it in smart mode, as a Shift tap does.
fn run_command(state: &Weak<RefCell<State>>, command: Command) {
    let Some(state) = state.upgrade() else {
        return;
    };
    if let Command::OpenSettings = command {
        launch::open_settings();
        return;
    }
    if let Command::TogglePunctuation = command {
        {
            let mut state = state.borrow_mut();
            let full_width = !state.engine.full_width_punctuation();
            log::debug!(target: APP, "command full-width punctuation -> {full_width}");
            state.engine.set_full_width_punctuation(full_width);
        }
        switch_punctuation(&state);
        return;
    }
    if let Command::ToggleCodeMode = command {
        let on = {
            let mut state = state.borrow_mut();
            let on = !state.engine.code_mode();
            log::debug!(target: APP, "command code mode -> {on}");
            state.engine.set_code_mode(on);
            on
        };
        CODE_TRACKER
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .record_manual_toggle(host_exe_name(), false, on);
        let button = state.borrow().button.clone();
        if let Some(button) = button {
            button.set_code_mode(on);
        }
        return;
    }
    if let Command::ToggleGameMode = command {
        let on = {
            let mut state = state.borrow_mut();
            let on = !state.engine.game_mode();
            log::debug!(target: APP, "command game mode -> {on}");
            state.engine.set_game_mode(on);
            on
        };
        GAME_TRACKER
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .record_manual_toggle(host_exe_name(), on);
        let button = state.borrow().button.clone();
        if let Some(button) = button {
            button.set_game_mode(on);
        }
        return;
    }
    if matches!(command, Command::PinCodeApp | Command::PinGameApp) {
        let Some(exe) = host_exe_name() else {
            return;
        };
        let current = settings::without_words();
        let saved = if let Command::PinGameApp = command {
            game_app_pin_info(Some(exe), &current)
                .is_some_and(|(_, action)| settings::save_game_app_rule(exe, action))
        } else {
            code_app_pin_info(Some(exe), &current)
                .is_some_and(|(_, action)| settings::save_code_app_rule(exe, action))
        };
        if !saved {
            return;
        }
        // A rule saved for either mode may change both: one application is not in both lists.
        CODE_TRACKER
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear_manual_override(Some(exe), false);
        GAME_TRACKER
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear_manual_override(Some(exe));
        follow_app_rule(&state, &settings::without_words());
        return;
    }
    let (shared, open, client_id, mode, scope) = {
        let state = state.borrow();
        (
            state.mode_compartment.clone(),
            state.open_compartment.clone(),
            state.client_id,
            state.engine.mode(),
            state.mode_scope,
        )
    };
    let closed = open.as_ref().and_then(compartment::read) == Some(0);
    let target = match command {
        Command::Toggle if closed => Mode::Smart,
        Command::Toggle => other_mode(mode),
        Command::Set(mode) => mode,
        Command::OpenSettings
        | Command::TogglePunctuation
        | Command::ToggleCodeMode
        | Command::PinCodeApp
        | Command::ToggleGameMode
        | Command::PinGameApp => return,
    };
    log::debug!(target: APP, "command {command:?} closed={closed} mode={mode:?} -> {target:?}");
    // The engine first, so the notifications the writes below trigger already show `target`.
    state.borrow_mut().engine.set_mode(target);
    let mut still_closed = false;
    if closed
        && let Some(open) = &open
        && let Err(error) = compartment::write(open, client_id, 1)
    {
        log::warn!(target: APP, "opening the keyboard failed: {error}");
        still_closed = true;
    }
    store_mode(scope, shared.as_ref(), client_id, target);
    let button = state.borrow().button.clone();
    if let Some(button) = button {
        button.set_indicator(if still_closed {
            Indicator::Closed
        } else {
            mode_indicator(target)
        });
    }
}

impl TextService_Impl {
    /// Runs `body` on the engine and reports whether it changed the mode or the width of
    /// punctuation. After a panic in it the answer is `None` and the composition is gone from
    /// the document as well.
    fn with_engine<T>(&self, body: impl FnOnce(&mut Engine) -> T) -> (Option<T>, Changes) {
        let (result, changes) = {
            let mut state = self.state.borrow_mut();
            let mode = state.engine.mode();
            let full_width = state.engine.full_width_punctuation();
            let code_mode = state.engine.code_mode();
            let game_mode = state.engine.game_mode();
            let result = on_engine(&mut state.engine, body);
            let changes = Changes {
                mode: state.engine.mode() != mode,
                punctuation: state.engine.full_width_punctuation() != full_width,
                code_mode: state.engine.code_mode() != code_mode,
                game_mode: state.engine.game_mode() != game_mode,
            };
            (result, changes)
        };
        if result.is_none() {
            self.render_open_composition();
        }
        (result, changes)
    }

    fn is_open(&self) -> bool {
        let open = self.state.borrow().open_compartment.clone();
        open.as_ref().and_then(compartment::read) != Some(0)
    }

    /// Whether keys in `context` go through the engine. Applications mark contexts that take
    /// no typing (password boxes, read-only views); SampleIME and chewing pass keys there.
    fn gate(&self, context: Option<&ITfContext>) -> Gate {
        if !self.is_open() {
            return Gate::Closed;
        }
        let Some(context) = context else {
            return Gate::ShiftOnly;
        };
        if compartment::is_on(context, &GUID_COMPARTMENT_KEYBOARD_DISABLED)
            || compartment::is_on(context, &GUID_COMPARTMENT_EMPTYCONTEXT)
        {
            return Gate::ShiftOnly;
        }
        // SAFETY: the context is live.
        let read_only = unsafe { context.GetStatus() }
            .is_ok_and(|status| status.dwDynamicFlags & TF_SD_READONLY != 0);
        let game_mode = self.state.borrow().engine.game_mode();
        if read_only || game_in_play(game_mode, sdl::text_input_active) {
            Gate::ShiftOnly
        } else {
            Gate::Open
        }
    }

    fn indicator(&self) -> Indicator {
        if !self.is_open() {
            return Indicator::Closed;
        }
        mode_indicator(self.state.borrow().engine.mode())
    }

    fn refresh_button(&self) {
        let indicator = self.indicator();
        let button = self.state.borrow().button.clone();
        if let Some(button) = button {
            button.set_indicator(indicator);
        }
    }

    fn publish_mode(&self) {
        let (scope, shared, client_id, mode) = {
            let state = self.state.borrow();
            (
                state.mode_scope,
                state.mode_compartment.clone(),
                state.client_id,
                state.engine.mode(),
            )
        };
        store_mode(scope, shared.as_ref(), client_id, mode);
    }

    fn follow_stored_mode(&self) {
        let (scope, shared, client_id, default) = {
            let state = self.state.borrow();
            (
                state.mode_scope,
                state.mode_compartment.clone(),
                state.client_id,
                state.default_mode,
            )
        };
        let mode = stored_mode_or(scope, shared.as_ref(), client_id, default);
        let mut state = self.state.borrow_mut();
        if state.engine.mode() != mode {
            log::debug!(target: APP, "mode followed -> {mode:?}");
            state.engine.set_mode(mode);
        }
    }

    /// Reads the settings file again if it changed and applies it, so a saved change shows
    /// in the next window the user types in.
    fn apply_settings(&self) {
        let settings = settings::current();
        self.with_engine(|engine| engine.apply_settings(&settings));
        {
            let mut state = self.state.borrow_mut();
            state.mode_scope = settings.mode_scope;
            state.default_mode = settings.default_mode;
            state.font_scale = settings.font_scale;
            state.half_width_setting = !settings.chinese_punctuation;
        }
        self.ui
            .composition
            .set_points(scaled(READING_POINTS, settings.font_scale));
        self.ui
            .notice
            .set_points(scaled(NOTICE_POINTS, settings.font_scale));
    }

    /// Takes the shared width of punctuation, unless it was stored under another
    /// `chinese_punctuation` setting than the one just read: then the setting's width is
    /// stored, for every application.
    fn follow_stored_punctuation(&self) {
        let (shared, half_width_setting) = {
            let state = self.state.borrow();
            (
                state.punctuation_compartment.clone(),
                state.half_width_setting,
            )
        };
        let stored = shared.as_ref().and_then(compartment::read);
        match stored {
            Some(value) if (value & HALF_WIDTH_SETTING != 0) == half_width_setting => {
                let full_width = value & HALF_WIDTH_NOW == 0;
                self.state
                    .borrow_mut()
                    .engine
                    .set_full_width_punctuation(full_width);
                let button = self.state.borrow().button.clone();
                if let Some(button) = button {
                    button.set_full_width_punctuation(full_width);
                }
            }
            _ => {
                log::debug!(target: APP, "punctuation starts at the setting");
                self.state
                    .borrow_mut()
                    .engine
                    .set_full_width_punctuation(!half_width_setting);
                publish_punctuation(&self.state);
            }
        }
    }

    /// The toggle key switched the width of punctuation: every application follows, and the
    /// user sees the new width next to the text.
    fn punctuation_changed(&self, context: Option<&ITfContext>) {
        let full_width = self.state.borrow().engine.full_width_punctuation();
        log::debug!(target: APP, "full-width punctuation changed by a key -> {full_width}");
        switch_punctuation(&self.state);
        if !self.state.borrow().engine.switch_notice() {
            return;
        }
        let anchor = context.and_then(|context| self.caret_anchor(context));
        self.ui.notice.flash(
            punctuation_notice(full_width),
            anchor,
            Placement::Above,
            NOTICE_MS,
        );
    }

    /// A key toggled developer Code mode: remember the per-process override, keep the menu
    /// checkbox in sync, and flash a short badge when `switch_notice` is on.
    fn code_mode_changed(&self, context: Option<&ITfContext>) {
        let (code_mode, switch_notice, button) = {
            let state = self.state.borrow();
            (
                state.engine.code_mode(),
                state.engine.switch_notice(),
                state.button.clone(),
            )
        };
        log::debug!(target: APP, "code mode changed by a key -> {code_mode}");
        CODE_TRACKER
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .record_manual_toggle(host_exe_name(), false, code_mode);
        if let Some(button) = button {
            button.set_code_mode(code_mode);
        }
        if !switch_notice {
            return;
        }
        let anchor = context.and_then(|context| self.caret_anchor(context));
        self.ui
            .notice
            .flash(code_notice(code_mode), anchor, Placement::Above, NOTICE_MS);
    }

    /// A key toggled game mode: remembered for this application, like Code mode, and checked in
    /// the menu. No notice: the switch notices are 中／英, 全／半 and Code mode's.
    fn game_mode_changed(&self) {
        let (game_mode, button) = {
            let state = self.state.borrow();
            (state.engine.game_mode(), state.button.clone())
        };
        log::debug!(target: APP, "game mode changed by a key -> {game_mode}");
        GAME_TRACKER
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .record_manual_toggle(host_exe_name(), game_mode);
        if let Some(button) = button {
            button.set_game_mode(game_mode);
        }
    }

    /// Tells the engine whether the application takes typing now, before `event` if a key
    /// told. In game mode a text field that opens may switch the mode, shown on the button
    /// only, and one that goes away ends the composition (docs/adr/0048-game-mode-minecraft.md).
    fn follow_text_field(&self, present: bool, event: Option<KeyEvent>) {
        let (changed, _) = self.with_engine(|engine| {
            let opening = match event {
                Some(event) if present && engine.in_game() => opening_keys(event),
                _ => Vec::new(),
            };
            engine.set_text_field(present, &opening)
        });
        let (game_mode, composing) = {
            let state = self.state.borrow();
            (state.engine.game_mode(), state.composition.is_some())
        };
        if !game_mode {
            return;
        }
        if !present && composing {
            self.finish_composition();
        }
        if changed == Some(true) {
            log::debug!(target: APP, "game text field opened");
            self.publish_mode();
            self.refresh_button();
        }
    }

    /// A game that keeps its keys from the input method (Minecraft 26.3 on, IMBlocker) drops the
    /// document focus with its text field, and no key tells. Switching to another window drops
    /// it as well, so it counts only while this thread's window stays in front.
    fn follow_document_focus(&self, document: bool) {
        let game_mode = self.state.borrow().engine.game_mode();
        if document || !game_mode || !foreground_on_this_thread() {
            return;
        }
        log::debug!(target: APP, "no document focus in front: no game text field");
        self.follow_text_field(false, None);
    }

    fn app_mode_uninitialized(&self) -> bool {
        self.state.borrow().mode_scope == ModeScope::App && PROCESS_MODE.load(Ordering::Relaxed) < 0
    }

    /// Updates developer Code mode (and optional `code_mode_entry = english` / per-app entry) from
    /// the host `.exe` name and current settings.
    fn follow_code_mode(&self, app_mode_uninitialized: bool, choice: Option<Mode>) {
        let settings = settings::current();
        let scope = self.state.borrow().mode_scope;
        let forced =
            apply_code_focus_decision(&self.state, &settings, choice, app_mode_uninitialized);
        if app_scope_should_publish(scope, forced) {
            self.publish_mode();
        }
        sync_button(&self.state, &settings);
    }

    /// The caret position in `context`. Synchronous sessions are granted while a key is
    /// handled; otherwise the popup falls back to the system caret.
    fn caret_anchor(&self, context: &ITfContext) -> Option<Anchor> {
        let client_id = self.state.borrow().client_id;
        let found = Rc::new(Cell::new(None));
        let slot = Rc::clone(&found);
        let target = context.clone();
        edit::request(context, client_id, TF_ES_SYNC | TF_ES_READ, move |cookie| {
            slot.set(edit::selection_anchor(cookie, &target));
            Ok(())
        })
        .ok()?;
        found.get()
    }

    /// The engine switched modes on a key: every application follows, and the user sees the
    /// new mode next to the text. Above the text, so it does not cover the reading.
    fn mode_changed(&self, context: Option<&ITfContext>) {
        let mode = self.state.borrow().engine.mode();
        log::debug!(target: APP, "mode changed by a key -> {mode:?}");
        self.publish_mode();
        self.refresh_button();
        let published = mode;
        let mode = self.state.borrow().engine.mode();
        if mode != published {
            log::warn!(target: APP, "mode reverted to {mode:?} while publishing");
        }
        if !self.state.borrow().engine.switch_notice() {
            return;
        }
        let anchor = context.and_then(|context| self.caret_anchor(context));
        self.ui
            .notice
            .flash(mode_notice(mode), anchor, Placement::Above, NOTICE_MS);
    }

    /// Outside an editable context, or while the keyboard is closed, only Shift and Control
    /// reach the engine, for their lone taps; another key press cancels a pending tap, as it
    /// would while typing. In a game every key reaches it, which keeps them all and only notes
    /// the last one.
    fn track_shift_only(&self, event: KeyEvent, context: Option<&ITfContext>, gate: Gate) {
        let (_, changed) = self.with_engine(|engine| {
            if engine.in_game() || matches!(event.key, Key::Shift(_) | Key::Control(_)) {
                engine.process_key(event);
            } else if !event.released {
                // Seen as a modifier, the key disarms Shift without touching a composition.
                engine.process_key(KeyEvent {
                    key: Key::Modifier,
                    ..event
                });
            }
        });
        if changed.punctuation {
            self.punctuation_changed(context);
        }
        if changed.code_mode {
            self.code_mode_changed(context);
        }
        if changed.game_mode {
            self.game_mode_changed();
        }
        if !changed.mode {
            return;
        }
        if gate == Gate::Closed {
            self.reopen_keyboard(context);
        } else {
            self.mode_changed(context);
        }
    }

    /// A lone Shift tap on a closed keyboard. The closed indicator looks like English, so
    /// the tap means 中 whatever mode the engine held when the keyboard was closed.
    fn reopen_keyboard(&self, context: Option<&ITfContext>) {
        let (open, client_id) = {
            let state = self.state.borrow();
            (state.open_compartment.clone(), state.client_id)
        };
        self.state.borrow_mut().engine.set_mode(Mode::Smart);
        if let Some(open) = &open
            && let Err(error) = compartment::write(open, client_id, 1)
        {
            log::warn!(target: APP, "opening the keyboard failed: {error}");
            return;
        }
        log::debug!(target: APP, "closed keyboard reopened by a Shift tap");
        self.mode_changed(context);
    }

    /// A key release from `OnTestKeyUp` or `OnKeyUp`; releases are never eaten.
    fn key_released(
        &self,
        stage: &str,
        context: Option<&ITfContext>,
        wparam: WPARAM,
        lparam: LPARAM,
    ) {
        let event = read_key(wparam, lparam, true);
        let gate = self.gate(context);
        log_key(stage, event, gate, context.is_some());
        self.follow_text_field(gate == Gate::Open, Some(event));
        if gate == Gate::Open {
            let (_, changed) = self.with_engine(|engine| engine.process_key(event));
            if changed.mode {
                // `mode_switch_composition` may have committed or cleared the composition.
                if let Some(context) = context
                    && let Err(error) = self.render(context)
                {
                    log::warn!(target: APP, "render after a mode switch failed: {error}");
                }
                self.mode_changed(context);
            }
            // A lone tap may be bound to switching the width as well.
            if changed.punctuation {
                self.punctuation_changed(context);
            }
            if changed.code_mode {
                self.code_mode_changed(context);
            }
            if changed.game_mode {
                self.game_mode_changed();
            }
        } else {
            self.track_shift_only(event, context, gate);
        }
    }

    /// Focus came back to this thread. The settings file or another thread may have changed
    /// the mode meanwhile, and the taskbar may have lost the button, so it is asked for the
    /// icon again, or the button is added again if adding it failed earlier.
    fn sync_on_focus(&self) {
        if !self.state.borrow().active {
            return;
        }
        self.apply_settings();
        let choice = code_mode_choice(&self.state);
        let app_mode_uninitialized = self.app_mode_uninitialized();
        self.follow_stored_mode();
        self.follow_code_mode(app_mode_uninitialized, choice);
        self.follow_stored_punctuation();
        let (button, code_mode, thread_mgr) = {
            let state = self.state.borrow();
            (
                state.button.clone(),
                state.engine.code_mode(),
                state.thread_mgr.clone(),
            )
        };
        match (button, thread_mgr) {
            (Some(button), _) => {
                button.set_indicator(self.indicator());
                button.set_code_mode(code_mode);
                button.resend();
            }
            (None, Some(thread_mgr)) => self.add_button(&thread_mgr),
            (None, None) => {}
        }
    }

    /// Shows the engine's commit text, preedit and reading (or completion) or candidate list, in
    /// that order (AGENTS.md). The engine has already given up the commit text, so when the application
    /// refuses a synchronous session the update is queued instead of dropped.
    fn render(&self, context: &ITfContext) -> Result<()> {
        let view = on_engine(&mut self.state.borrow_mut().engine, |engine| {
            View::of(engine)
        });
        self.show(context, view.unwrap_or_default())
    }

    /// [`TextService_Impl::render`] in the context of the open composition, for a change that
    /// comes with no context or outside any key event.
    fn render_open_composition(&self) {
        let composition = self.state.borrow().composition.clone();
        match composition.as_ref().and_then(composition_context) {
            Some(context) => {
                if let Err(error) = self.render(&context) {
                    log::warn!(target: APP, "composition update failed: {error}");
                }
            }
            None => self.ui.composition.hide(),
        }
    }

    fn show(&self, context: &ITfContext, view: View) -> Result<()> {
        let View {
            commit,
            preedit,
            caret,
            marked,
            hint,
            candidates,
        } = view;
        let (atoms, client_id, font_scale) = {
            let state = self.state.borrow();
            (state.atoms, state.client_id, state.font_scale)
        };
        let update = Update {
            commit: commit.filter(|text| !text.is_empty()),
            preedit: edit::Preedit {
                text: preedit,
                caret,
                marked,
                atoms,
            },
        };
        let anchor = Rc::new(Cell::new(None));
        let ran = Rc::new(Cell::new(false));
        let found = (!hint.is_empty() || candidates.is_some()).then(|| Rc::clone(&anchor));
        let action = self.edit_action(context, update.clone(), found, Rc::clone(&ran));
        let mut result = edit::request(context, client_id, TF_ES_SYNC | TF_ES_READWRITE, action);
        if result.is_err() && !ran.get() {
            log::warn!(target: APP, "synchronous edit refused, queueing the update");
            let action = self.edit_action(context, update, None, ran);
            result = edit::request(
                context,
                client_id,
                TF_ES_ASYNCDONTCARE | TF_ES_READWRITE,
                action,
            );
        }
        match &candidates {
            Some(view) => self.ui.composition.show_candidates(
                view,
                scaled(CANDIDATE_POINTS, font_scale),
                anchor.get(),
                Placement::Below,
                self.chooser(),
            ),
            None if hint.is_empty() => self.ui.composition.hide(),
            None => self
                .ui
                .composition
                .show(&hint, anchor.get(), Placement::Below),
        }
        result
    }

    /// What a click on the candidate list does. The popup holds the service weakly: a strong
    /// reference in the window's content would keep the service alive until the window goes.
    fn chooser(&self) -> Option<Chooser> {
        let sink: ITfKeyEventSink = self.to_interface();
        let weak = sink.downgrade().ok()?;
        Some(Rc::new(move |index| {
            if let Some(sink) = weak.upgrade()
                && let Ok(service) = sink.cast_object_ref::<TextService>()
            {
                service.candidate_clicked(index);
            }
        }))
    }

    /// Row `index` of the candidate list was clicked: chosen as its digit key would be, then
    /// shown in the context of the open composition. The click arrives outside any key event,
    /// so `render` usually falls back to an asynchronous edit.
    fn candidate_clicked(&self, index: usize) {
        let (chosen, _) = self.with_engine(|engine| engine.choose_candidate(index));
        if chosen != Some(true) {
            return;
        }
        log::debug!(target: APP, "candidate chosen by a click");
        self.render_open_composition();
    }

    /// The edit session body of one update. `ran` tells the caller the session was entered,
    /// so a failure inside it is not retried (the commit may already be in the document).
    fn edit_action(
        &self,
        context: &ITfContext,
        update: Update,
        anchor: Option<Rc<Cell<Option<Anchor>>>>,
        ran: Rc<Cell<bool>>,
    ) -> impl FnOnce(u32) -> Result<()> + 'static {
        let state = Rc::clone(&self.state.0);
        let sink: ITfCompositionSink = self.to_interface();
        let target = context.clone();
        move |cookie| {
            ran.set(true);
            let mut composition = state.borrow_mut().composition.take();
            let result = apply_update(
                cookie,
                &target,
                &sink,
                &update,
                &mut composition,
                anchor.as_deref(),
            );
            // Kept on failure too: an open composition that is forgotten keeps its underline
            // in the document, and the next key would start a second one beside it.
            state.borrow_mut().composition = composition;
            result
        }
    }

    /// Focus moved away or the service is switched off: what the user sees stays in the
    /// document as typed, exactly once (ADR-0003), and the engine starts over.
    fn finish_composition(&self) {
        self.ui.composition.hide();
        let (composition, client_id) = {
            let mut state = self.state.borrow_mut();
            state.engine.reset();
            (state.composition.take(), state.client_id)
        };
        let Some(composition) = composition else {
            return;
        };
        if let Some(context) = composition_context(&composition) {
            let _ = edit::request(
                &context,
                client_id,
                TF_ES_ASYNCDONTCARE | TF_ES_READWRITE,
                move |cookie| edit::finish(cookie, composition),
            );
        }
    }

    /// Moves the text edit sink to the top context of `document`, where keys and compositions
    /// go, as SampleIME does; `None` only stops watching. Without the sink typing still works.
    fn watch_edits(&self, document: Option<&ITfDocumentMgr>) {
        let (watched, cookie) = {
            let mut state = self.state.borrow_mut();
            (
                state.edit_context.take(),
                std::mem::replace(&mut state.edit_cookie, TF_INVALID_COOKIE),
            )
        };
        unadvise(watched.as_ref(), cookie);
        let Some(document) = document else {
            return;
        };
        let sink: ITfTextEditSink = self.to_interface();
        // SAFETY: live objects; the cookie is kept to unadvise on the next focus or Deactivate.
        let advised = unsafe {
            document.GetTop().and_then(|context| {
                let cookie = context
                    .cast::<ITfSource>()?
                    .AdviseSink(&ITfTextEditSink::IID, &sink)?;
                Ok((context, cookie))
            })
        };
        match advised {
            Ok((context, cookie)) => {
                let mut state = self.state.borrow_mut();
                state.edit_context = Some(context);
                state.edit_cookie = cookie;
            }
            Err(error) => log::debug!(target: APP, "text edits not watched: {error}"),
        }
    }

    /// Text services open the keyboard when they start, as SampleIME and chewing do; the
    /// user can close it again to type straight into the application.
    fn open_keyboard(
        &self,
        thread_mgr: &ITfThreadMgr,
        client_id: u32,
        sink: &ITfCompartmentEventSink,
    ) {
        let Some(open) = compartment::get(thread_mgr, &GUID_COMPARTMENT_KEYBOARD_OPENCLOSE) else {
            return;
        };
        let _ = compartment::write(&open, client_id, 1);
        // SAFETY: live objects; the cookie is kept for Deactivate.
        let cookie = unsafe {
            open.cast::<ITfSource>()
                .and_then(|source| source.AdviseSink(&ITfCompartmentEventSink::IID, sink))
        };
        let mut state = self.state.borrow_mut();
        state.open_cookie = cookie.unwrap_or(TF_INVALID_COOKIE);
        state.open_compartment = Some(open);
    }

    /// On a thread that starts without focus (each Notepad tab), something outside this
    /// service closes the keyboard before the first document focus, so every new tab would
    /// start closed (ISSUE-0011). Only that first focus is corrected: later closes, such as
    /// Ctrl+Space, are the user's. A game closes it on purpose and stays closed
    /// (docs/adr/0048-game-mode-minecraft.md).
    fn reopen_after_start(&self) {
        let (open, client_id) = {
            let mut state = self.state.borrow_mut();
            if !state.active || !state.reopen_on_focus {
                return;
            }
            state.reopen_on_focus = false;
            if state.engine.game_mode() {
                return;
            }
            (state.open_compartment.clone(), state.client_id)
        };
        let Some(open) = open else {
            return;
        };
        if compartment::read(&open) != Some(0) {
            return;
        }
        match compartment::write(&open, client_id, 1) {
            Ok(()) => log::debug!(target: APP, "keyboard reopened on the first focus"),
            Err(error) => log::warn!(target: APP, "reopening the keyboard failed: {error}"),
        }
    }

    /// Typing works without it: the mode then stays this process's own. The compartment is kept
    /// even if only its changes cannot be watched, so the next focus reads it again.
    fn watch_mode(&self, thread_mgr: &ITfThreadMgr, sink: &ITfCompartmentEventSink) {
        // SAFETY: live objects; the cookie is kept for Deactivate.
        let watched = unsafe {
            thread_mgr
                .GetGlobalCompartment()
                .and_then(|global| global.GetCompartment(&GUID_MODE_COMPARTMENT))
                .and_then(|shared| {
                    self.state.borrow_mut().mode_compartment = Some(shared.clone());
                    shared
                        .cast::<ITfSource>()?
                        .AdviseSink(&ITfCompartmentEventSink::IID, sink)
                })
        };
        match watched {
            Ok(cookie) => self.state.borrow_mut().mode_cookie = cookie,
            Err(error) => log::warn!(target: APP, "mode compartment not watched: {error}"),
        }
    }

    /// Typing works without it: the width then stays this service's own.
    fn watch_punctuation(&self, thread_mgr: &ITfThreadMgr, sink: &ITfCompartmentEventSink) {
        // SAFETY: live objects; the cookie is kept for Deactivate.
        let watched = unsafe {
            thread_mgr
                .GetGlobalCompartment()
                .and_then(|global| global.GetCompartment(&GUID_PUNCTUATION_COMPARTMENT))
                .and_then(|shared| {
                    let cookie = shared
                        .cast::<ITfSource>()?
                        .AdviseSink(&ITfCompartmentEventSink::IID, sink)?;
                    Ok((shared, cookie))
                })
        };
        match watched {
            Ok((shared, cookie)) => {
                let mut state = self.state.borrow_mut();
                state.punctuation_compartment = Some(shared);
                state.punctuation_cookie = cookie;
            }
            Err(error) => log::warn!(target: APP, "punctuation compartment not watched: {error}"),
        }
    }

    /// Typing works without the button (e.g. where there is no language bar), so a failure
    /// here is not an activation failure.
    fn add_button(&self, thread_mgr: &ITfThreadMgr) {
        let weak = Rc::downgrade(&self.state.0);
        let button = ComObject::new(ModeButton::new(self.indicator(), move |command| {
            run_command(&weak, command)
        }));
        let item: ITfLangBarItem = button.to_interface();
        // SAFETY: live objects; the item is removed in Deactivate.
        let added = unsafe {
            thread_mgr
                .cast::<ITfLangBarItemMgr>()
                .and_then(|items| items.AddItem(&item))
        };
        match added {
            Ok(()) => {
                self.state.borrow_mut().button = Some(button);
                sync_button(&self.state, &settings::current());
            }
            Err(error) => log::warn!(target: APP, "adding the mode button failed: {error}"),
        }
    }

    fn activate(&self, thread_mgr: &ITfThreadMgr, client_id: u32) -> Result<()> {
        // SAFETY: a live thread manager; no document focus comes back as an error.
        let focused = unsafe { thread_mgr.GetFocus() }.is_ok();
        {
            let mut state = self.state.borrow_mut();
            state.thread_mgr = Some(thread_mgr.clone());
            state.client_id = client_id;
            state.reopen_on_focus = !focused;
        }
        let thread_sink: ITfThreadMgrEventSink = self.to_interface();
        let key_sink: ITfKeyEventSink = self.to_interface();
        let compartment_sink: ITfCompartmentEventSink = self.to_interface();
        // SAFETY: all objects are live COM interfaces; cookies are stored for Deactivate.
        unsafe {
            let cookie = thread_mgr
                .cast::<ITfSource>()?
                .AdviseSink(&ITfThreadMgrEventSink::IID, &thread_sink)?;
            self.state.borrow_mut().thread_mgr_cookie = cookie;
            thread_mgr
                .cast::<ITfKeystrokeMgr>()?
                .AdviseKeyEventSink(client_id, &key_sink, true)?;
        }
        self.watch_mode(thread_mgr, &compartment_sink);
        self.watch_punctuation(thread_mgr, &compartment_sink);
        self.apply_settings();
        let app_mode_uninitialized = self.app_mode_uninitialized();
        self.follow_stored_mode();
        self.follow_code_mode(app_mode_uninitialized, None);
        self.open_keyboard(thread_mgr, client_id, &compartment_sink);
        // SAFETY: a live thread manager; no document focus comes back as an error.
        let focus = unsafe { thread_mgr.GetFocus() }.ok();
        self.watch_edits(focus.as_ref());
        self.state.borrow_mut().atoms = display::register_atoms().ok();
        self.add_button(thread_mgr);
        self.follow_stored_punctuation();
        self.state.borrow_mut().active = true;
        self.follow_document_focus(focus.is_some());
        let state = self.state.borrow();
        log::info!(
            target: APP,
            "activated version={} mode={:?} open={} attribute={} button={}",
            te_core::VERSION,
            state.engine.mode(),
            state.open_compartment.is_some(),
            state.atoms.is_some(),
            state.button.is_some()
        );
        Ok(())
    }

    fn deactivate(&self) {
        log::info!(target: APP, "deactivated");
        self.finish_composition();
        self.watch_edits(None);
        self.ui.composition.destroy();
        self.ui.notice.destroy();
        self.ui.replay.destroy();
        let (thread_mgr, client_id, thread_cookie, shared, mode_cookie, open, open_cookie, button) = {
            let mut state = self.state.borrow_mut();
            state.atoms = None;
            state.active = false;
            state.reopen_on_focus = false;
            (
                state.thread_mgr.take(),
                state.client_id,
                std::mem::replace(&mut state.thread_mgr_cookie, TF_INVALID_COOKIE),
                state.mode_compartment.take(),
                std::mem::replace(&mut state.mode_cookie, TF_INVALID_COOKIE),
                state.open_compartment.take(),
                std::mem::replace(&mut state.open_cookie, TF_INVALID_COOKIE),
                state.button.take(),
            )
        };
        let (punctuation, punctuation_cookie) = {
            let mut state = self.state.borrow_mut();
            (
                state.punctuation_compartment.take(),
                std::mem::replace(&mut state.punctuation_cookie, TF_INVALID_COOKIE),
            )
        };
        unadvise(punctuation.as_ref(), punctuation_cookie);
        // SAFETY: removes what `activate` registered; failures leave nothing to do.
        unsafe {
            if let Some(thread_mgr) = &thread_mgr {
                if let Some(button) = &button
                    && let Ok(items) = thread_mgr.cast::<ITfLangBarItemMgr>()
                {
                    let item: ITfLangBarItem = button.to_interface();
                    let _ = items.RemoveItem(&item);
                }
                if let Ok(keystrokes) = thread_mgr.cast::<ITfKeystrokeMgr>() {
                    let _ = keystrokes.UnadviseKeyEventSink(client_id);
                }
                if thread_cookie != TF_INVALID_COOKIE
                    && let Ok(source) = thread_mgr.cast::<ITfSource>()
                {
                    let _ = source.UnadviseSink(thread_cookie);
                }
            }
        }
        unadvise(shared.as_ref(), mode_cookie);
        unadvise(open.as_ref(), open_cookie);
    }
}

impl ITfTextInputProcessor_Impl for TextService_Impl {
    fn Activate(&self, thread_mgr: Ref<ITfThreadMgr>, client_id: u32) -> Result<()> {
        self.ActivateEx(thread_mgr, client_id, 0)
    }

    fn Deactivate(&self) -> Result<()> {
        guard(|| {
            self.deactivate();
            Ok(())
        })
    }
}

impl ITfTextInputProcessorEx_Impl for TextService_Impl {
    fn ActivateEx(&self, thread_mgr: Ref<ITfThreadMgr>, client_id: u32, _flags: u32) -> Result<()> {
        guard(|| {
            let thread_mgr = thread_mgr.ok()?;
            let result = self.activate(thread_mgr, client_id);
            if let Err(error) = &result {
                log::error!(target: APP, "activation failed: {error}");
                self.deactivate();
            }
            result
        })
    }
}

impl ITfThreadMgrEventSink_Impl for TextService_Impl {
    fn OnInitDocumentMgr(&self, _document: Ref<ITfDocumentMgr>) -> Result<()> {
        Ok(())
    }

    fn OnUninitDocumentMgr(&self, _document: Ref<ITfDocumentMgr>) -> Result<()> {
        Ok(())
    }

    fn OnSetFocus(&self, focus: Ref<ITfDocumentMgr>, _previous: Ref<ITfDocumentMgr>) -> Result<()> {
        guard(|| {
            log::debug!(target: APP, "document focus document={}", focus.is_some());
            self.finish_composition();
            self.watch_edits(focus.as_ref());
            self.ui.notice.hide();
            if focus.is_some() {
                self.reopen_after_start();
                self.sync_on_focus();
            }
            self.follow_document_focus(focus.is_some());
            Ok(())
        })
    }

    fn OnPushContext(&self, _context: Ref<ITfContext>) -> Result<()> {
        Ok(())
    }

    fn OnPopContext(&self, _context: Ref<ITfContext>) -> Result<()> {
        Ok(())
    }
}

impl ITfKeyEventSink_Impl for TextService_Impl {
    fn OnSetFocus(&self, foreground: BOOL) -> Result<()> {
        guard(|| {
            log::debug!(target: APP, "key sink foreground={}", foreground.as_bool());
            if foreground.as_bool() {
                self.sync_on_focus();
                // A game may have dropped its text field while another window was in front.
                let thread_mgr = self.state.borrow().thread_mgr.clone();
                if let Some(thread_mgr) = thread_mgr {
                    // SAFETY: a live thread manager; no document focus comes back as an error.
                    let document = unsafe { thread_mgr.GetFocus() }.is_ok();
                    self.follow_document_focus(document);
                }
            } else {
                self.ui.composition.hide();
                self.ui.notice.hide();
            }
            Ok(())
        })
    }

    fn OnTestKeyDown(
        &self,
        context: Ref<ITfContext>,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> Result<BOOL> {
        guard(|| {
            let event = read_key(wparam, lparam, false);
            let gate = self.gate(context.as_ref());
            log_key("test down", event, gate, context.is_some());
            self.follow_text_field(gate == Gate::Open, Some(event));
            if gate != Gate::Open {
                self.track_shift_only(event, context.as_ref(), gate);
                return Ok(BOOL::from(false));
            }
            let (wanted, changed) = self.with_engine(|engine| {
                if engine.wants_key(event) {
                    return true;
                }
                engine.process_key(event);
                false
            });
            if changed.mode {
                self.mode_changed(context.as_ref());
            }
            if changed.punctuation {
                self.punctuation_changed(context.as_ref());
            }
            if changed.code_mode {
                self.code_mode_changed(context.as_ref());
            }
            if changed.game_mode {
                self.game_mode_changed();
            }
            Ok(BOOL::from(wanted.unwrap_or(false)))
        })
    }

    /// Reached for keys answered yes in the test call, and for hosts that skip the test.
    fn OnKeyDown(&self, context: Ref<ITfContext>, wparam: WPARAM, lparam: LPARAM) -> Result<BOOL> {
        guard(|| {
            let event = read_key(wparam, lparam, false);
            let gate = self.gate(context.as_ref());
            log_key("down", event, gate, context.is_some());
            self.follow_text_field(gate == Gate::Open, Some(event));
            if gate != Gate::Open {
                self.track_shift_only(event, context.as_ref(), gate);
                return Ok(BOOL::from(false));
            }
            let (done, changed) = self.with_engine(|engine| {
                let handled = engine.process_key(event);
                (handled, View::of(engine))
            });
            // After a panic the key belongs to the application, which may not see it any more,
            // as with a key that ended a composition.
            let (mut handled, hand_back) = match done {
                Some((handled, view)) => {
                    let commits = view.commit.is_some();
                    // The engine has moved on either way: an error here must not hand the key
                    // to the application as well.
                    if let Some(context) = context.as_ref()
                        && let Err(error) = self.show(context, view)
                    {
                        log::warn!(target: APP, "composition update failed: {error}");
                    }
                    (handled, commits)
                }
                None => (false, true),
            };
            if !handled
                && hand_back
                && let Some(window) = context.as_ref().and_then(replay::window_without_key)
            {
                handled = self.ui.replay.key(window, wparam, lparam);
            }
            if changed.mode {
                self.mode_changed(context.as_ref());
            }
            if changed.punctuation {
                self.punctuation_changed(context.as_ref());
            }
            if changed.code_mode {
                self.code_mode_changed(context.as_ref());
            }
            if changed.game_mode {
                self.game_mode_changed();
            }
            Ok(BOOL::from(handled))
        })
    }

    /// Releases are never consumed, so a conforming host never calls OnKeyUp; a Shift
    /// release toggles the mode here.
    fn OnTestKeyUp(
        &self,
        context: Ref<ITfContext>,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> Result<BOOL> {
        guard(|| {
            self.key_released("test up", context.as_ref(), wparam, lparam);
            Ok(BOOL::from(false))
        })
    }

    /// For hosts that skip the test call.
    fn OnKeyUp(&self, context: Ref<ITfContext>, wparam: WPARAM, lparam: LPARAM) -> Result<BOOL> {
        guard(|| {
            self.key_released("up", context.as_ref(), wparam, lparam);
            Ok(BOOL::from(false))
        })
    }

    fn OnPreservedKey(&self, _context: Ref<ITfContext>, _guid: *const GUID) -> Result<BOOL> {
        Ok(BOOL::from(false))
    }
}

impl ITfCompositionSink_Impl for TextService_Impl {
    /// The application ended the composition (e.g. a click elsewhere); its text stays as
    /// shown, without the underline, and the engine forgets it.
    fn OnCompositionTerminated(&self, cookie: u32, composition: Ref<ITfComposition>) -> Result<()> {
        guard(|| {
            if let Some(composition) = composition.as_ref() {
                edit::plain(cookie, composition);
            }
            {
                let mut state = self.state.borrow_mut();
                state.composition = None;
                state.engine.reset();
            }
            self.ui.composition.hide();
            Ok(())
        })
    }
}

impl ITfTextEditSink_Impl for TextService_Impl {
    /// Called after every edit of the watched context, this service's own included; those
    /// always leave the caret inside the composition.
    fn OnEndEdit(
        &self,
        context: Ref<ITfContext>,
        cookie: u32,
        record: Ref<ITfEditRecord>,
    ) -> Result<()> {
        guard(|| {
            let (Some(context), Some(record)) = (context.as_ref(), record.as_ref()) else {
                return Ok(());
            };
            // SAFETY: the record is live for the duration of this call.
            let moved = unsafe { record.GetSelectionStatus() }.is_ok_and(|moved| moved.as_bool());
            log::trace!(target: APP, "edit ended selection_moved={moved}");
            if !moved {
                return Ok(());
            }
            let composition = self.state.borrow().composition.clone();
            let Some(composition) = composition else {
                log::trace!(target: APP, "selection moved without a composition");
                return Ok(());
            };
            // A selection in another context says nothing about this composition.
            let here = composition_context(&composition)
                .is_some_and(|composed| same_object(&composed, context));
            if !here {
                log::trace!(target: APP, "selection moved in another context");
                return Ok(());
            }
            if edit::caret_in_composition(cookie, context, &composition) {
                return Ok(());
            }
            log::debug!(target: APP, "selection left the composition");
            self.finish_composition();
            Ok(())
        })
    }
}

impl ITfCompartmentEventSink_Impl for TextService_Impl {
    fn OnChange(&self, guid: *const GUID) -> Result<()> {
        guard(|| {
            if guid.is_null() {
                return Ok(());
            }
            // SAFETY: checked non-null; TSF passes a valid GUID.
            let guid = unsafe { *guid };
            if guid == GUID_MODE_COMPARTMENT {
                let (shared, scope) = {
                    let state = self.state.borrow();
                    (state.mode_compartment.clone(), state.mode_scope)
                };
                let value = shared.as_ref().and_then(compartment::read);
                log::debug!(target: APP, "mode compartment changed value={value:?}");
                if scope == ModeScope::Global
                    && let Some(mode) = value.and_then(mode_from)
                {
                    LAST_SHARED_MODE.store(mode_value(mode), Ordering::Relaxed);
                    self.state.borrow_mut().engine.set_mode(mode);
                }
                self.refresh_button();
            } else if guid == GUID_PUNCTUATION_COMPARTMENT {
                let shared = self.state.borrow().punctuation_compartment.clone();
                let value = shared.as_ref().and_then(compartment::read);
                log::debug!(target: APP, "punctuation compartment changed value={value:?}");
                if let Some(value) = value {
                    let full_width = value & HALF_WIDTH_NOW == 0;
                    self.state
                        .borrow_mut()
                        .engine
                        .set_full_width_punctuation(full_width);
                    let button = self.state.borrow().button.clone();
                    if let Some(button) = button {
                        button.set_full_width_punctuation(full_width);
                    }
                }
            } else if guid == GUID_COMPARTMENT_KEYBOARD_OPENCLOSE {
                log::debug!(target: APP, "keyboard open={}", self.is_open());
                if !self.is_open() {
                    self.finish_composition();
                    self.ui.notice.hide();
                }
                self.refresh_button();
            }
            Ok(())
        })
    }
}

/// TSF creates a separate instance to ask for display attributes; it is never activated.
impl ITfDisplayAttributeProvider_Impl for TextService_Impl {
    fn EnumDisplayAttributeInfo(&self) -> Result<IEnumTfDisplayAttributeInfo> {
        guard(|| Ok(display::AttributeEnum::new().into()))
    }

    fn GetDisplayAttributeInfo(&self, guid: *const GUID) -> Result<ITfDisplayAttributeInfo> {
        guard(|| display::info(guid))
    }
}

impl ITfFunction_Impl for TextService_Impl {
    fn GetDisplayName(&self) -> Result<BSTR> {
        launch::configure_name()
    }
}

/// The Options button of the Windows Settings app may create the service and then ask it for
/// this interface instead of asking the class factory for it directly.
impl ITfFnConfigure_Impl for TextService_Impl {
    fn Show(&self, _parent: HWND, _language: u16, _profile: *const GUID) -> Result<()> {
        launch::configure_show()
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::MutexGuard;
    use std::sync::atomic::AtomicBool;

    use te_core::Platform;
    use windows::Win32::Foundation::E_FAIL;
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::TextServices::ITfCompartment_Impl;

    use super::*;
    use crate::variant;

    /// Tests that use the state of the process or its settings folder run one at a time, each
    /// from a clean start.
    fn exclusive() -> MutexGuard<'static, ()> {
        static ALONE: Mutex<()> = Mutex::new(());
        let guard = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        PROCESS_MODE.store(-1, Ordering::Relaxed);
        LAST_SHARED_MODE.store(-1, Ordering::Relaxed);
        *CODE_TRACKER.lock().unwrap_or_else(|e| e.into_inner()) = CodeModeTracker::new();
        *GAME_TRACKER.lock().unwrap_or_else(|e| e.into_inner()) = GameModeTracker::new();
        // A failed run leaves it behind, and a later process can get the same ID.
        let _ = fs::remove_dir_all(settings::user_folder());
        guard
    }

    /// While `silent` it refuses to be read but takes writes: TSF's server came back in between.
    #[implement(ITfCompartment)]
    #[derive(Default)]
    struct FakeCompartment {
        value: Mutex<Option<i32>>,
        silent: AtomicBool,
    }

    impl ITfCompartment_Impl for FakeCompartment_Impl {
        fn SetValue(&self, _client_id: u32, value: *const VARIANT) -> Result<()> {
            // SAFETY: the caller passes a readable VARIANT.
            *self.value.lock().unwrap() = variant::as_i4(unsafe { &*value });
            Ok(())
        }

        fn GetValue(&self) -> Result<VARIANT> {
            if self.silent.load(Ordering::Relaxed) {
                return Err(E_FAIL.into());
            }
            let value = *self.value.lock().unwrap();
            Ok(value.map(variant::i4).unwrap_or_default())
        }
    }

    #[test]
    fn the_shared_mode_wins_and_its_last_value_is_kept() {
        let _alone = exclusive();
        let compartment = ComObject::new(FakeCompartment::default());
        let shared: ITfCompartment = compartment.to_interface();
        let stored = || stored_mode(ModeScope::Global, Some(&shared)).unwrap();
        assert_eq!(stored(), None);
        *compartment.value.lock().unwrap() = Some(1);
        assert_eq!(stored(), Some(Mode::English));
        compartment.silent.store(true, Ordering::Relaxed);
        assert_eq!(stored(), Some(Mode::English));
        compartment.silent.store(false, Ordering::Relaxed);
        *compartment.value.lock().unwrap() = Some(0);
        assert_eq!(stored(), Some(Mode::Smart));
    }

    #[test]
    fn only_an_empty_shared_mode_takes_the_default() {
        let _alone = exclusive();
        let compartment = ComObject::new(FakeCompartment::default());
        let shared: ITfCompartment = compartment.to_interface();
        let start = |default| stored_mode_or(ModeScope::Global, Some(&shared), 0, default);
        *compartment.value.lock().unwrap() = Some(1);
        compartment.silent.store(true, Ordering::Relaxed);
        assert_eq!(start(Mode::Smart), Mode::Smart);
        assert_eq!(*compartment.value.lock().unwrap(), Some(1));
        compartment.silent.store(false, Ordering::Relaxed);
        assert_eq!(start(Mode::Smart), Mode::English);

        LAST_SHARED_MODE.store(-1, Ordering::Relaxed);
        *compartment.value.lock().unwrap() = None;
        assert_eq!(start(Mode::English), Mode::English);
        assert_eq!(*compartment.value.lock().unwrap(), Some(1));
    }

    #[test]
    fn the_mode_goes_on_while_tsf_cannot_share_it() {
        let _alone = exclusive();
        let stored = |scope| stored_mode(scope, None).unwrap();
        assert_eq!(stored(ModeScope::Global), None);
        store_mode(ModeScope::Global, None, 0, Mode::English);
        assert_eq!(stored(ModeScope::Global), Some(Mode::English));
        assert_eq!(stored(ModeScope::App), None);
    }

    #[test]
    fn a_rule_from_the_menu_keeps_the_composition() {
        let _alone = exclusive();
        let mut state = State::default();
        for key in "su3cl3".chars() {
            state.engine.process_key(KeyEvent::press(Key::Char(key)));
        }
        let button = ComObject::new(ModeButton::new(Indicator::Smart, |_| {}));
        state.button = Some(button.clone());
        let state = Rc::new(RefCell::new(state));
        let shown = || state.borrow().engine.preedit().to_owned();
        assert_eq!(shown(), "你好");
        // Another program changed the user's words and the layout since the last focus.
        let folder = settings::user_folder();
        fs::write(folder.join("user-phrases.txt"), "妳好\tㄋㄧˇ ㄏㄠˇ\n").unwrap();
        fs::write(folder.join("settings.ini"), "zhuyin_layout = eten41\n").unwrap();
        run_command(&Rc::downgrade(&state), Command::PinGameApp);
        assert!(state.borrow().engine.game_mode());
        assert!(button.checked_items().contains(&"遊戲模式".into()));
        assert_eq!(shown(), "你好");
        // Both were waiting for the next focus.
        let settings = settings::current();
        assert_eq!(shown(), "妳好");
        state.borrow_mut().engine.apply_settings(&settings);
        assert_eq!(shown(), "");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_mode_a_rule_starts_with_is_stored() {
        let _alone = exclusive();
        let mut state = State::new(Engine::new());
        state.mode_scope = ModeScope::App;
        let state = RefCell::new(state);
        let file = format!("code_mode_apps = {}:english", host_exe_name().unwrap());
        follow_app_rule(&state, &Settings::parse(&file, Platform::Windows).settings);
        assert!(state.borrow().engine.code_mode());
        assert_eq!(
            stored_mode(ModeScope::App, None).unwrap(),
            Some(Mode::English)
        );
    }

    /// `rule` names the setting the host is listed in.
    fn follow_rule(state: &RefCell<State>, rule: &str) {
        let host = host_exe_name().unwrap();
        let file = format!("code_mode_entry = english\n{rule} = {host}");
        follow_app_rule(state, &Settings::parse(&file, Platform::Windows).settings);
    }

    /// The host in a Code mode that starts in English, while the applications share 中.
    fn in_english_code_mode() -> (ComObject<FakeCompartment>, RefCell<State>) {
        let compartment = ComObject::new(FakeCompartment::default());
        *compartment.value.lock().unwrap() = Some(mode_value(Mode::Smart));
        let mut state = State::new(Engine::new());
        state.mode_compartment = Some(compartment.to_interface());
        let state = RefCell::new(state);
        follow_rule(&state, "code_mode_apps");
        assert!(state.borrow().engine.code_mode());
        assert_eq!(state.borrow().engine.mode(), Mode::English);
        (compartment, state)
    }

    #[test]
    fn the_host_shares_the_mode_again_once_a_rule_ends_code_mode() {
        let _alone = exclusive();
        for rule in ["code_mode_exclude_apps", "game_mode_apps"] {
            for shared in [Mode::Smart, Mode::English] {
                let (compartment, state) = in_english_code_mode();
                *compartment.value.lock().unwrap() = Some(mode_value(shared));
                follow_rule(&state, rule);
                assert!(!state.borrow().engine.code_mode(), "{rule}");
                assert_eq!(state.borrow().engine.mode(), shared, "{rule}");
                assert_eq!(
                    *compartment.value.lock().unwrap(),
                    Some(mode_value(shared)),
                    "{rule}"
                );
            }
        }
    }

    #[test]
    fn the_last_known_mode_is_used_when_code_mode_ends_while_tsf_is_silent() {
        let _alone = exclusive();
        let (compartment, state) = in_english_code_mode();
        store_mode(
            ModeScope::Global,
            Some(&compartment.to_interface()),
            0,
            Mode::English,
        );
        compartment.silent.store(true, Ordering::Relaxed);
        follow_rule(&state, "code_mode_exclude_apps");
        assert_eq!(state.borrow().engine.mode(), Mode::English);
    }

    #[test]
    fn a_rule_that_changes_nothing_keeps_the_mode_chosen_in_code_mode() {
        let _alone = exclusive();
        let (_, state) = in_english_code_mode();
        for mode in [Mode::Smart, Mode::English] {
            state.borrow_mut().engine.set_mode(mode);
            follow_rule(&state, "code_mode_apps");
            assert!(state.borrow().engine.code_mode());
            assert_eq!(state.borrow().engine.mode(), mode);
        }
    }

    #[test]
    fn code_mode_starts_in_english_again_after_a_break() {
        let _alone = exclusive();
        let (_, state) = in_english_code_mode();
        state.borrow_mut().engine.set_mode(Mode::Smart);
        state.borrow_mut().engine.set_code_mode(false);
        follow_rule(&state, "code_mode_apps");
        assert_eq!(state.borrow().engine.mode(), Mode::English);

        follow_rule(&state, "game_mode_apps");
        assert_eq!(state.borrow().engine.mode(), Mode::Smart);
        follow_rule(&state, "code_mode_apps");
        assert_eq!(state.borrow().engine.mode(), Mode::English);
    }

    #[test]
    fn code_mode_turned_on_by_hand_keeps_its_mode_like_one_from_a_rule() {
        let _alone = exclusive();
        let (_, state) = in_english_code_mode();
        follow_rule(&state, "code_mode_exclude_apps");
        state.borrow_mut().engine.set_code_mode(true);
        CODE_TRACKER
            .lock()
            .unwrap()
            .record_manual_toggle(host_exe_name(), false, true);
        for mode in [Mode::English, Mode::Smart] {
            state.borrow_mut().engine.set_mode(mode);
            follow_rule(&state, "code_mode_exclude_apps");
            assert!(state.borrow().engine.code_mode());
            assert_eq!(state.borrow().engine.mode(), mode);
        }
    }

    #[test]
    fn the_button_shows_what_the_engine_holds() {
        let mut engine = Engine::new();
        engine.set_mode(Mode::English);
        engine.set_full_width_punctuation(false);
        engine.set_game_mode(true);
        let button = ComObject::new(ModeButton::new(Indicator::Smart, |_| {}));
        let state = RefCell::new(State::new(engine));
        state.borrow_mut().button = Some(button.clone());
        sync_button(&state, &Settings::defaults(Platform::Windows));
        assert_eq!(button.checked_items(), ["英文", "遊戲模式"]);
    }

    #[test]
    fn the_punctuation_compartment_keeps_the_width_and_its_setting() {
        assert_eq!(punctuation_value(false, false), 0);
        assert_eq!(punctuation_value(true, false), HALF_WIDTH_NOW);
        assert_eq!(punctuation_value(false, true), HALF_WIDTH_SETTING);
        assert_eq!(
            punctuation_value(true, true),
            HALF_WIDTH_NOW | HALF_WIDTH_SETTING
        );
    }

    #[test]
    fn a_panic_on_the_engine_starts_it_over() {
        let mut engine = Engine::new();
        let key = |c| KeyEvent::press(Key::Char(c));
        assert_eq!(
            on_engine(&mut engine, |engine| engine.process_key(key('s'))),
            Some(true)
        );
        assert_eq!(View::of(&engine).preedit, "s");
        let failed: Option<()> = on_engine(&mut engine, |engine| {
            engine.process_key(key('u'));
            panic!("injected failure");
        });
        assert_eq!(failed, None);
        assert_eq!(View::of(&engine).preedit, "");
        assert!(engine.wants_key(key('s')));
        for _ in 0..2 {
            on_engine(&mut engine, |_| panic!("injected failure"));
        }
        assert!(!engine.wants_key(key('s')));
    }

    #[test]
    fn a_game_is_in_play_only_when_sdl_says_so() {
        assert!(game_in_play(true, || Some(false)));
        assert!(!game_in_play(true, || Some(true)));
        assert!(!game_in_play(true, || None));
        assert!(!game_in_play(false, || unreachable!()));
    }

    #[test]
    fn caret_counts_ascii_one_unit_per_character() {
        assert_eq!(utf16_offset("abc", 0), 0);
        assert_eq!(utf16_offset("abc", 2), 2);
        assert_eq!(utf16_offset("abc", 3), 3);
    }

    #[test]
    fn caret_counts_cjk_one_unit_per_character() {
        assert_eq!(utf16_offset("你好嗎", 1), 1);
        assert_eq!(utf16_offset("ㄋㄧˇ好", 3), 3);
    }

    #[test]
    fn caret_counts_two_units_for_a_supplementary_plane_character() {
        assert_eq!(utf16_offset("𠮷a", 1), 2);
        assert_eq!(utf16_offset("a𠮷b", 2), 3);
        assert_eq!(utf16_offset("a𠮷b", 3), 4);
    }

    #[test]
    fn caret_past_the_end_stays_at_the_end() {
        assert_eq!(utf16_offset("你好", 9), 2);
        assert_eq!(utf16_offset("𠮷", 9), 2);
        assert_eq!(utf16_offset("", 3), 0);
    }

    #[test]
    fn marked_range_counts_one_unit_per_character_in_the_basic_plane() {
        assert_eq!(utf16_range("abc", (1, 3)), 1..3);
        assert_eq!(utf16_range("你好嗎", (0, 2)), 0..2);
    }

    #[test]
    fn marked_range_moves_past_a_supplementary_plane_character_before_it() {
        assert_eq!(utf16_range("𠮷ab", (1, 3)), 2..4);
        assert_eq!(utf16_range("a𠮷bc", (2, 4)), 3..5);
    }

    #[test]
    fn marked_range_grows_by_a_supplementary_plane_character_inside_it() {
        assert_eq!(utf16_range("a𠮷b", (0, 2)), 0..3);
        assert_eq!(utf16_range("a𠮷b", (1, 3)), 1..4);
        assert_eq!(utf16_range("𠮷𠮷", (0, 2)), 0..4);
        assert_eq!(utf16_range("𠮷a𠮷", (1, 3)), 2..5);
    }
}
