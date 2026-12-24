//! C ABI of te.ime. The header `include/te_ime.h` is generated from this file by cbindgen.
//!
//! Contract for frontends:
//! - One `TeEngine` per input context; not thread-safe, call from one thread. The input
//!   mode is shared by all engines in the process (`te_engine_mode`), or by the engines of one
//!   application when the settings say so (`te_engine_set_app`).
//! - When an input context gets focus, call `te_settings_refresh` and then
//!   `te_engine_apply_settings`: the user's settings file is read again only if it changed
//!   (docs/adr/0023-user-settings.md).
//! - After `te_engine_process_key` / `te_engine_flush` / `te_engine_choose_candidate`, commit
//!   `te_engine_commit_text` (if not NULL) first, then render `te_engine_preedit` with the
//!   caret at `te_engine_cursor` and, while `te_engine_selection` reports a marked phrase, that
//!   phrase drawn apart from the rest, show `te_engine_reading` in a hint popup (or, while it
//!   is empty, `te_engine_completion`; hidden when both are empty), and show the candidate window while `te_engine_candidates_open`
//!   (docs/adr/0014-candidates-and-correction.md). A key release that switches the mode may
//!   commit or clear the composition too (the `mode_switch_composition` setting): when
//!   `te_engine_mode` changed, do all of this after a release as well. Returned strings are
//!   UTF-8, owned by the engine and valid until the next call that takes a mutable engine
//!   pointer.
//! - Every engine converts completed readings with the built-in dictionary (`te-data`,
//!   docs/adr/0013-builtin-dictionary.md) and the user's words in the te.ime folder
//!   (docs/adr/0025-user-dictionary-and-learning.md); frontends load nothing themselves.
//! - Settings windows edit the settings file through `te_settings_editor_*` and forget learned
//!   words with `te_user_words_forget`, so every platform writes the same file the same way.
//! - The width of punctuation (`te_engine_punctuation`) is shared by every engine in the
//!   process, whatever the mode scope, and saved as the `chinese_punctuation` setting when the
//!   user's toggle key or `te_engine_set_punctuation` switches it; query it after every key
//!   event to show a change (docs/adr/0034-punctuation-width.md).
//! - An internal error (a Rust panic) never crosses `te_engine_*` or `te_settings_refresh`: the
//!   composition is dropped, so there is nothing to commit or show, and the function answers as
//!   it does for NULL, a key therefore "not consumed". Render again whenever `te_engine_preedit`
//!   became empty while a preedit is shown, after a key release or a refused candidate as well.
//!   After three of them the engine consumes no more keys (docs/adr/0053-crash-policy.md).
//! - After a menu action and after `te_engine_apply_settings`, render again if a preedit is
//!   shown: besides such an error, a changed setting may drop the composition or convert it anew,
//!   and the mode and Code mode change which reading and completion are offered.
//! - Only C types cross this boundary.

use std::collections::BTreeMap;
use std::ffi::{CStr, CString, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use log::{Level, LevelFilter, Log, Metadata, Record};
use te_core::code_mode::{
    BUILTIN_IDE_APPS, CodeAppRuleAction, CodeAppRuleStatus, CodeModeEntry, CodeModeTracker,
    app_rule_status, is_generic_client, matches_builtin_ide, normalize_app_id, parse_app_rule,
};
use te_core::keycheck::{self, Finding, Issue};
use te_core::keyedit::Adding;
use te_core::keymap::{self, Action, Context, KeyTrigger, Preset, Recorded, Recorder};
use te_core::plugins::{self, InstallError, Kind, Listed, Plugin};
use te_core::punctuation::MARKS;
use te_core::settings::{Problem, ProblemKind};
use te_core::user_dict::CustomWordsFile;
use te_core::{
    BuiltInLayout, CapsLockCase, Engine, Key, KeyEvent, Mode, ModeScope, Modifiers, Platform,
    PunctuationPreset, Settings, SettingsFile, ShiftToggle, Side, UserDictionary, ZhuyinLayout,
};
use te_core::{log_target, settings, user_dict};

pub const TE_KEY_CHAR: u32 = 0;
pub const TE_KEY_SPACE: u32 = 1;
pub const TE_KEY_ENTER: u32 = 2;
pub const TE_KEY_BACKSPACE: u32 = 3;
pub const TE_KEY_ESCAPE: u32 = 4;
pub const TE_KEY_TAB: u32 = 5;
pub const TE_KEY_LEFT: u32 = 6;
pub const TE_KEY_RIGHT: u32 = 7;
pub const TE_KEY_UP: u32 = 8;
pub const TE_KEY_DOWN: u32 = 9;
/// Send both press and release of a Shift key on its own; a lone tap toggles the mode.
pub const TE_KEY_SHIFT_LEFT: u32 = 10;
pub const TE_KEY_SHIFT_RIGHT: u32 = 11;
/// Any other modifier key on its own, such as Fn, or one the frontend cannot tell apart from the
/// `TE_KEY_CONTROL_LEFT` to `TE_KEY_CAPS_LOCK` keys. Never consumed; send it so a Shift held
/// across a shortcut is not taken as a lone tap.
pub const TE_KEY_MODIFIER: u32 = 12;
pub const TE_KEY_DELETE: u32 = 13;
pub const TE_KEY_HOME: u32 = 14;
pub const TE_KEY_END: u32 = 15;
pub const TE_KEY_PAGE_UP: u32 = 16;
pub const TE_KEY_PAGE_DOWN: u32 = 17;
pub const TE_KEY_INSERT: u32 = 18;
/// A function key: `codepoint` is its number, 1 to 24; any other number is `TE_KEY_OTHER`.
pub const TE_KEY_FUNCTION: u32 = 19;
/// Modifier keys on their own, each side apart: send both press and release, as for Shift, so a
/// lone tap of Control can be bound to an action (docs/adr/0035-keymap-actions-and-presets.md).
/// Never consumed.
pub const TE_KEY_CONTROL_LEFT: u32 = 20;
pub const TE_KEY_CONTROL_RIGHT: u32 = 21;
pub const TE_KEY_ALT_LEFT: u32 = 22;
pub const TE_KEY_ALT_RIGHT: u32 = 23;
pub const TE_KEY_SUPER_LEFT: u32 = 24;
pub const TE_KEY_SUPER_RIGHT: u32 = 25;
pub const TE_KEY_CAPS_LOCK: u32 = 26;
pub const TE_KEY_OTHER: u32 = 255;

pub const TE_MODE_SMART: u32 = 0;
pub const TE_MODE_ENGLISH: u32 = 1;

pub const TE_SHIFT_TOGGLE_BOTH: u32 = 0;
pub const TE_SHIFT_TOGGLE_LEFT: u32 = 1;
pub const TE_SHIFT_TOGGLE_RIGHT: u32 = 2;
pub const TE_SHIFT_TOGGLE_OFF: u32 = 3;

pub const TE_CAPS_LOCK_UPPERCASE: u32 = 0;
pub const TE_CAPS_LOCK_LOWERCASE: u32 = 1;

/// `mode_scope` of the settings: one mode for every application, or one per application.
pub const TE_MODE_SCOPE_GLOBAL: u32 = 0;
pub const TE_MODE_SCOPE_APP: u32 = 1;

/// The width of the punctuation Smart mode types now (docs/adr/0034-punctuation-width.md).
pub const TE_PUNCTUATION_FULL_WIDTH: u32 = 0;
pub const TE_PUNCTUATION_HALF_WIDTH: u32 = 1;

// Plain literals (not `1 << n`) so Swift imports them as constants.
pub const TE_MOD_SHIFT: u32 = 1;
pub const TE_MOD_CONTROL: u32 = 2;
pub const TE_MOD_ALT: u32 = 4;
pub const TE_MOD_SUPER: u32 = 8;
pub const TE_MOD_CAPS_LOCK: u32 = 16;
/// Set for keys on the numeric keypad; they always type their own character.
pub const TE_MOD_KEYPAD: u32 = 32;

pub const TE_LOG_OFF: u32 = 0;
pub const TE_LOG_ERROR: u32 = 1;
pub const TE_LOG_WARN: u32 = 2;
pub const TE_LOG_INFO: u32 = 3;
pub const TE_LOG_DEBUG: u32 = 4;
pub const TE_LOG_TRACE: u32 = 5;

/// Most candidates on one page. The `candidate_select_keys` setting decides how many a page
/// holds and which keys choose them (`te_engine_candidate_label`).
pub const TE_CANDIDATES_PER_PAGE: usize = 9;

/// `TePluginInfo::kind`: a data pack te.ime reads, or a program the user runs on its own
/// (docs/adr/0027-plugin-descriptor-and-data-packs.md).
pub const TE_PLUGIN_DATA: u32 = 0;
pub const TE_PLUGIN_PROGRAM: u32 = 1;

/// Return codes of `te_settings_editor_install_plugin_folder`
/// (docs/adr/0043-plugin-distribution-and-management.md).
pub const TE_PLUGIN_INSTALL_OK: u32 = 0;
pub const TE_PLUGIN_INSTALL_EXISTS: u32 = 1;
pub const TE_PLUGIN_INSTALL_ERROR: u32 = 2;

/// `TeAction::context`: where an action's keys are compared
/// (docs/adr/0035-keymap-actions-and-presets.md decision 3).
pub const TE_CONTEXT_GLOBAL: u32 = 0;
pub const TE_CONTEXT_COMPOSING: u32 = 1;
pub const TE_CONTEXT_CANDIDATES: u32 = 2;

/// `TeKeyFinding::level`, worst first (docs/adr/0035-keymap-actions-and-presets.md decision 6):
/// not saved; offer to take the key from `other`; warn and save once confirmed; a note.
pub const TE_FINDING_FORBIDDEN: u32 = 0;
pub const TE_FINDING_CONFLICT: u32 = 1;
pub const TE_FINDING_RESERVED: u32 = 2;
pub const TE_FINDING_SHADOWED: u32 = 3;

/// Results of `te_settings_editor_record_key`: no key yet, a key that can be bound, or a key
/// no binding can name.
pub const TE_RECORDED_WAITING: u32 = 0;
pub const TE_RECORDED_KEY: u32 = 1;
pub const TE_RECORDED_UNNAMED: u32 = 2;

/// Results of `te_settings_editor_adding_key`: the action already has the key, it can be added,
/// the user must be asked first, or it cannot be added.
pub const TE_ADDING_NOTHING: u32 = 0;
pub const TE_ADDING_ADD: u32 = 1;
pub const TE_ADDING_ASK: u32 = 2;
pub const TE_ADDING_REFUSED: u32 = 3;

/// `TeSettingsProblem::kind`: a line without `=`, an unknown name, a value the setting does
/// not take, a required action left without a usable key, a file too large to read, a file that
/// could not be read.
pub const TE_PROBLEM_MALFORMED: u32 = 0;
pub const TE_PROBLEM_UNKNOWN_KEY: u32 = 1;
pub const TE_PROBLEM_INVALID_VALUE: u32 = 2;
pub const TE_PROBLEM_REQUIRED_KEYS: u32 = 3;
pub const TE_PROBLEM_TOO_LARGE: u32 = 4;
pub const TE_PROBLEM_UNREADABLE: u32 = 5;
pub const TE_PROBLEM_INVALID_KEYMAP: u32 = 6;
pub const TE_PROBLEM_PUNCTUATION_ON_ZHUYIN_KEY: u32 = 7;

/// `te_engine_code_app_rule` return values (docs/adr/0042-code-mode.md).
pub const TE_CODE_APP_RULE_NONE: u32 = 0;
pub const TE_CODE_APP_RULE_BUILTIN: u32 = 1;
pub const TE_CODE_APP_RULE_INCLUDED: u32 = 2;
pub const TE_CODE_APP_RULE_EXCLUDED: u32 = 3;

/// Actions accepted by `te_engine_pin_code_app` and `te_settings_editor_set_code_app_rule`.
pub const TE_CODE_APP_PIN_INCLUDE: u32 = 0;
pub const TE_CODE_APP_PIN_INCLUDE_SMART: u32 = 1;
pub const TE_CODE_APP_PIN_INCLUDE_ENGLISH: u32 = 2;
pub const TE_CODE_APP_PIN_EXCLUDE: u32 = 3;
pub const TE_CODE_APP_PIN_CLEAR: u32 = 4;

/// A key event in US-QWERTY terms. `kind` is a `TE_KEY_*` value; `codepoint` is the Unicode
/// scalar the key produces when `kind == TE_KEY_CHAR`; `modifiers` is a set of `TE_MOD_*` bits.
/// `time_ms` is a monotonic clock in milliseconds that may wrap around, used to time Shift
/// taps: the event's own timestamp, or the time it was received.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct TeKeyEvent {
    pub kind: u32,
    pub codepoint: u32,
    pub modifiers: u32,
    pub released: bool,
    pub time_ms: u32,
}

impl TeKeyEvent {
    fn to_core(self) -> KeyEvent {
        let key = match self.kind {
            TE_KEY_CHAR => char::from_u32(self.codepoint).map_or(Key::Other, Key::Char),
            TE_KEY_SPACE => Key::Space,
            TE_KEY_ENTER => Key::Enter,
            TE_KEY_BACKSPACE => Key::Backspace,
            TE_KEY_ESCAPE => Key::Escape,
            TE_KEY_TAB => Key::Tab,
            TE_KEY_LEFT => Key::Left,
            TE_KEY_RIGHT => Key::Right,
            TE_KEY_UP => Key::Up,
            TE_KEY_DOWN => Key::Down,
            TE_KEY_SHIFT_LEFT => Key::Shift(Side::Left),
            TE_KEY_SHIFT_RIGHT => Key::Shift(Side::Right),
            TE_KEY_MODIFIER => Key::Modifier,
            TE_KEY_DELETE => Key::Delete,
            TE_KEY_HOME => Key::Home,
            TE_KEY_END => Key::End,
            TE_KEY_PAGE_UP => Key::PageUp,
            TE_KEY_PAGE_DOWN => Key::PageDown,
            TE_KEY_INSERT => Key::Insert,
            TE_KEY_FUNCTION => u8::try_from(self.codepoint)
                .ok()
                .filter(|n| (1..=24).contains(n))
                .map_or(Key::Other, Key::Function),
            TE_KEY_CONTROL_LEFT => Key::Control(Side::Left),
            TE_KEY_CONTROL_RIGHT => Key::Control(Side::Right),
            TE_KEY_ALT_LEFT => Key::Alt(Side::Left),
            TE_KEY_ALT_RIGHT => Key::Alt(Side::Right),
            TE_KEY_SUPER_LEFT => Key::Super(Side::Left),
            TE_KEY_SUPER_RIGHT => Key::Super(Side::Right),
            TE_KEY_CAPS_LOCK => Key::CapsLock,
            _ => Key::Other,
        };
        KeyEvent {
            key,
            modifiers: Modifiers::from_bits_truncate(self.modifiers),
            released: self.released,
            time_ms: self.time_ms,
        }
    }
}

/// The input mode is shared by every engine in the process, like conventional input
/// methods: a lone Shift in one window switches all of them.
static MODE: AtomicU32 = AtomicU32::new(TE_MODE_SMART);

/// The user's settings file, shared by every engine in the process.
static SETTINGS: Mutex<Option<SettingsFile>> = Mutex::new(None);
/// Set by the first `te_settings_refresh`, which also starts the shared mode at the default.
static SETTINGS_READ: AtomicBool = AtomicBool::new(false);
/// Copies of the settings read on every key, kept apart so keys never wait on `SETTINGS`.
static SCOPE: AtomicU32 = AtomicU32::new(TE_MODE_SCOPE_GLOBAL);
static DEFAULT_MODE: AtomicU32 = AtomicU32::new(TE_MODE_SMART);
/// With `TE_MODE_SCOPE_APP`: the mode of each application named by `te_engine_set_app`.
static APP_MODES: Mutex<BTreeMap<String, u32>> = Mutex::new(BTreeMap::new());
/// In-memory per-app manual Code mode overrides, recent apps, and save/restore state.
static CODE_TRACKER: Mutex<CodeModeTracker> = Mutex::new(CodeModeTracker::new());
/// The width of punctuation, shared by every engine in the process: the toggle key in one
/// window switches all of them.
static PUNCTUATION: AtomicU32 = AtomicU32::new(TE_PUNCTUATION_FULL_WIDTH);
/// The width the `chinese_punctuation` setting gave at the last `te_settings_refresh`, or that
/// this process last saved as the setting; `PUNCTUATION` follows the setting only when it
/// changes. `u32::MAX` before the first read.
static PUNCTUATION_SETTING: AtomicU32 = AtomicU32::new(u32::MAX);
static SETTINGS_PATH: OnceLock<Option<CString>> = OnceLock::new();
static BUILTIN_IDE_CSTRS: OnceLock<Vec<CString>> = OnceLock::new();
/// The user's words (docs/adr/0025-user-dictionary-and-learning.md) and the data packs they
/// installed (docs/adr/0027-plugin-descriptor-and-data-packs.md), shared by every engine in
/// the process; opened by the first `te_engine_new` from the folder of the settings file.
static USER: Mutex<Option<Arc<UserDictionary>>> = Mutex::new(None);

fn user_dictionary() -> Option<Arc<UserDictionary>> {
    let mut guard = USER.lock().unwrap_or_else(|e| e.into_inner());
    // Tests never touch the user's own folder; the one that needs files sets its own.
    if guard.is_none() && !cfg!(test) {
        let (dir, disabled) = with_settings(|file| {
            let dir = file.path().and_then(Path::parent).map(Path::to_path_buf);
            (dir, file.settings().disabled_plugins.clone())
        });
        *guard = Some(Arc::new(match dir {
            Some(dir) => UserDictionary::open_with_disabled(&dir, true, &disabled),
            None => UserDictionary::new(),
        }));
    }
    guard.clone()
}

fn settings_file() -> MutexGuard<'static, Option<SettingsFile>> {
    let mut guard = SETTINGS.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        *guard = Some(SettingsFile::new(
            settings::default_path(),
            Platform::current(),
        ));
    }
    guard
}

fn with_settings<T>(body: impl FnOnce(&mut SettingsFile) -> T) -> T {
    let mut guard = settings_file();
    // `settings_file` has just filled it.
    body(guard.as_mut().expect("settings file is set"))
}

fn app_modes() -> MutexGuard<'static, BTreeMap<String, u32>> {
    APP_MODES.lock().unwrap_or_else(|e| e.into_inner())
}

fn code_tracker() -> MutexGuard<'static, CodeModeTracker> {
    CODE_TRACKER.lock().unwrap_or_else(|e| e.into_inner())
}

/// Where an engine's mode is kept.
enum ModeHome<'a> {
    Process,
    App(&'a str),
    /// `TE_MODE_SCOPE_APP` without an application name: the engine's own mode.
    Engine,
}

impl TeEngine {
    fn mode_home(&self) -> ModeHome<'_> {
        if SCOPE.load(Ordering::Relaxed) != TE_MODE_SCOPE_APP {
            return ModeHome::Process;
        }
        match &self.app {
            Some(app) => ModeHome::App(app),
            None => ModeHome::Engine,
        }
    }

    fn shared_mode(&self) -> u32 {
        match self.mode_home() {
            ModeHome::Process => MODE.load(Ordering::Relaxed),
            ModeHome::App(app) => app_modes()
                .get(app)
                .copied()
                .unwrap_or_else(|| DEFAULT_MODE.load(Ordering::Relaxed)),
            ModeHome::Engine => mode_to_c(self.engine.mode()),
        }
    }

    fn load_mode(&mut self) {
        let mode = mode_from_c(self.shared_mode()).unwrap_or_default();
        self.engine.set_mode(mode);
    }

    /// Applies the settings the engine handles, and the mode and Code mode they give the
    /// application.
    fn apply_settings(&mut self) {
        let settings = with_settings(|file| file.settings().clone());
        self.engine.apply_settings(&settings);
        if !self.settings_applied {
            self.settings_applied = true;
            self.engine.set_mode(settings.default_mode);
        }
        let app_scope = settings.mode_scope == ModeScope::App;
        let (current_mode, app_mode_uninitialized) = match self.mode_home() {
            ModeHome::Process => (
                mode_from_c(MODE.load(Ordering::Relaxed)).unwrap_or(settings.default_mode),
                false,
            ),
            ModeHome::App(app) => {
                let stored = app_modes().get(app).copied();
                (
                    stored
                        .and_then(mode_from_c)
                        .unwrap_or(settings.default_mode),
                    stored.is_none(),
                )
            }
            ModeHome::Engine => (self.engine.mode(), false),
        };
        let decision = code_tracker().focus_app(
            self.app.as_deref(),
            self.is_terminal,
            settings.code_mode_auto_ide,
            settings.code_mode_entry,
            &settings.code_mode_apps,
            &settings.code_mode_exclude_apps,
            current_mode,
            app_scope,
            app_mode_uninitialized,
        );
        self.engine.set_code_mode(decision.code_mode);
        if let Some(mode) = decision.force_mode {
            self.engine.set_mode(mode);
            self.store_mode();
        }
        self.sync_if_composing();
    }

    /// After a setter: another Zhuyin layout drops the composition, `smart_english` converts it
    /// anew, and the mode and Code mode decide which reading and completion are offered. There is
    /// no text to commit while a preedit is stored, so none is lost.
    fn sync_if_composing(&mut self) {
        if !self.preedit.is_empty() {
            self.sync();
        }
    }

    fn store_mode(&self) {
        let mode = mode_to_c(self.engine.mode());
        match self.mode_home() {
            ModeHome::Process => MODE.store(mode, Ordering::Relaxed),
            ModeHome::App(app) => {
                app_modes().insert(app.to_owned(), mode);
            }
            ModeHome::Engine => {}
        }
    }

    fn load_punctuation(&mut self) {
        let full_width = PUNCTUATION.load(Ordering::Relaxed) == TE_PUNCTUATION_FULL_WIDTH;
        self.engine.set_full_width_punctuation(full_width);
    }

    /// Shares the engine's width with every engine and, when it changed, saves it as the
    /// setting.
    fn store_punctuation(&self) {
        let width = punctuation_to_c(self.engine.full_width_punctuation());
        if PUNCTUATION.swap(width, Ordering::Relaxed) != width {
            save_punctuation(width);
        }
    }
}

/// Saves `width` as the `chinese_punctuation` setting, so settings windows show the width the
/// toggle key or a menu chose and it outlasts a restart (docs/adr/0034-punctuation-width.md).
/// When the file cannot be written the width still holds in this process: the setting it was
/// stored under stays, so `te_settings_refresh` keeps the width until the setting changes.
fn save_punctuation(width: u32) {
    // Tests never touch the user's own file; the ones that save set a file of their own.
    if cfg!(test) && SETTINGS.lock().unwrap_or_else(|e| e.into_inner()).is_none() {
        return;
    }
    let (path, platform) =
        with_settings(|file| (file.path().map(Path::to_path_buf), file.platform()));
    let Some(path) = path else {
        return;
    };
    let value = if width == TE_PUNCTUATION_FULL_WIDTH {
        "on"
    } else {
        "off"
    };
    match settings::save_value(&path, "chinese_punctuation", value, platform, |_| {}) {
        Ok(_) => PUNCTUATION_SETTING.store(width, Ordering::Relaxed),
        Err(error) => {
            log::warn!(target: log_target::CONFIG, "punctuation width not saved: {}", error.kind());
        }
    }
}

fn punctuation_to_c(full_width: bool) -> u32 {
    if full_width {
        TE_PUNCTUATION_FULL_WIDTH
    } else {
        TE_PUNCTUATION_HALF_WIDTH
    }
}

fn mode_to_c(mode: Mode) -> u32 {
    match mode {
        Mode::Smart => TE_MODE_SMART,
        Mode::English => TE_MODE_ENGLISH,
    }
}

fn mode_from_c(value: u32) -> Option<Mode> {
    match value {
        TE_MODE_SMART => Some(Mode::Smart),
        TE_MODE_ENGLISH => Some(Mode::English),
        _ => None,
    }
}

/// Opaque engine handle.
#[derive(Debug)]
pub struct TeEngine {
    engine: Engine,
    preedit: CString,
    /// UTF-8 byte offset of the caret in `preedit`.
    cursor: usize,
    /// UTF-8 byte offsets in `preedit` of the phrase being marked with Shift+←/→.
    selection: Option<(usize, usize)>,
    reading: CString,
    completion: CString,
    commit: Option<CString>,
    candidates: Option<Candidates>,
    /// The application the engine types into, for `TE_MODE_SCOPE_APP` and Code mode.
    app: Option<String>,
    /// Normalized non-generic application identifier for `te_engine_app_id`.
    app_cstr: Option<CString>,
    /// Whether the focused widget is a terminal (e.g. IBus `IBUS_INPUT_PURPOSE_TERMINAL`).
    is_terminal: bool,
    /// The first `te_engine_apply_settings` starts an engine with its own mode at the default.
    settings_applied: bool,
    #[cfg(test)]
    fail_next_sync: bool,
}

/// The open candidate page, copied so the strings outlive the core's borrow.
#[derive(Debug)]
struct Candidates {
    texts: Vec<CString>,
    /// Code points of the select keys, one per text or none.
    labels: Vec<u32>,
    /// The number of texts when none is highlighted.
    highlighted: usize,
    page: usize,
    page_count: usize,
}

impl TeEngine {
    fn new() -> Self {
        let mut engine = Engine::new();
        engine.set_dictionary(te_data::dictionary());
        engine.set_word_list(te_data::word_list());
        engine.set_english_words(te_data::english_words());
        engine.set_user_dictionary(user_dictionary());
        Self {
            engine,
            preedit: CString::default(),
            cursor: 0,
            selection: None,
            reading: CString::default(),
            completion: CString::default(),
            commit: None,
            candidates: None,
            app: None,
            app_cstr: None,
            is_terminal: false,
            settings_applied: false,
            #[cfg(test)]
            fail_next_sync: false,
        }
    }

    /// What [`TeEngine::sync`] gives for an engine with nothing composed.
    fn show_nothing(&mut self) {
        self.preedit = CString::default();
        self.cursor = 0;
        self.selection = None;
        self.reading = CString::default();
        self.completion = CString::default();
        self.commit = None;
        self.candidates = None;
    }

    fn sync(&mut self) {
        #[cfg(test)]
        assert!(
            !std::mem::take(&mut self.fail_next_sync),
            "injected failure"
        );
        let (preedit, caret) = self.engine.preedit_with_cursor();
        let cursor = byte_offset(&preedit, caret);
        self.preedit = to_c_string(&preedit);
        // A preedit dropped for containing NUL is "", and the caret must stay inside it.
        self.cursor = cursor.min(self.preedit.as_bytes().len());
        // For the same reason a marked phrase that no longer fits in the preedit is dropped.
        self.selection = self
            .engine
            .selection()
            .map(|(start, end)| (byte_offset(&preedit, start), byte_offset(&preedit, end)))
            .filter(|&(start, end)| start < end && end <= self.preedit.as_bytes().len());
        self.reading = to_c_string(&self.engine.reading());
        self.completion = to_c_string(&self.engine.completion().unwrap_or_default());
        self.commit = self.engine.commit_text().map(to_c_string);
        self.candidates = self.engine.candidates().map(|page| Candidates {
            highlighted: page.highlighted.unwrap_or(page.texts.len()),
            texts: page.texts.into_iter().map(to_c_string).collect(),
            labels: page.labels.into_iter().map(u32::from).collect(),
            page: page.page,
            page_count: page.page_count,
        });
    }
}

/// Runs `body` on the engine; NULL answers `otherwise`. So does a panic, which must not unwind
/// into the frontend or end its process: the engine starts over with nothing composed
/// (docs/adr/0053-crash-policy.md).
fn with_engine<T>(
    engine: Option<&mut TeEngine>,
    otherwise: T,
    body: impl FnOnce(&mut TeEngine) -> T,
) -> T {
    let Some(engine) = engine else {
        return otherwise;
    };
    match catch_unwind(AssertUnwindSafe(|| body(engine))) {
        Ok(result) => result,
        Err(_) => {
            engine.engine.recover();
            engine.show_nothing();
            otherwise
        }
    }
}

/// [`with_engine`] for functions that leave the engine as it is. Those that only hand out what
/// `TeEngine::sync` stored cannot fail and do without it.
fn read_engine<T>(engine: Option<&TeEngine>, otherwise: T, body: impl FnOnce(&TeEngine) -> T) -> T {
    engine
        .and_then(|engine| catch_unwind(AssertUnwindSafe(|| body(engine))).ok())
        .unwrap_or(otherwise)
}

fn to_c_string(text: &str) -> CString {
    CString::new(text).unwrap_or_else(|_| {
        log::warn!(target: te_core::log_target::FFI, "dropped text containing NUL");
        CString::default()
    })
}

/// Byte offset of character `chars` in `text`, or its length past the end.
fn byte_offset(text: &str, chars: usize) -> usize {
    text.char_indices()
        .nth(chars)
        .map_or(text.len(), |(i, _)| i)
}

/// Returns the library version, e.g. "0.1.0". The string is static.
#[unsafe(no_mangle)]
pub extern "C" fn te_version() -> *const c_char {
    concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr().cast()
}

/// Creates an engine with the built-in dictionary and the user's words, which every engine of
/// the process shares and which learns the candidates chosen in it. Free it with
/// `te_engine_free`. NULL if an internal error kept it from being created; every function takes
/// that as an engine that handles nothing.
#[unsafe(no_mangle)]
pub extern "C" fn te_engine_new() -> *mut TeEngine {
    te_core::log_panics();
    catch_unwind(|| Box::into_raw(Box::new(TeEngine::new()))).unwrap_or(std::ptr::null_mut())
}

/// Frees an engine. NULL is ignored.
///
/// # Safety
/// `engine` must be NULL or a pointer from `te_engine_new` that has not been freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_free(engine: *mut TeEngine) {
    if !engine.is_null() {
        // SAFETY: guaranteed by the caller contract above.
        let engine = unsafe { Box::from_raw(engine) };
        let _ = catch_unwind(AssertUnwindSafe(|| drop(engine)));
    }
}

/// Feeds a key event. Returns true if the engine consumed it; false means the application
/// should receive the key (after the commit text, if any, has been committed).
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_process_key(engine: *mut TeEngine, event: TeKeyEvent) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let engine = unsafe { engine.as_mut() };
    with_engine(engine, false, |engine| {
        engine.load_mode();
        engine.load_punctuation();
        let was_code = engine.engine.code_mode();
        let handled = engine.engine.process_key(event.to_core());
        let now_code = engine.engine.code_mode();
        if now_code != was_code {
            code_tracker().record_manual_toggle(
                engine.app.as_deref(),
                engine.is_terminal,
                now_code,
            );
        }
        engine.store_mode();
        engine.store_punctuation();
        engine.sync();
        handled
    })
}

/// Moves the whole composition into the commit text exactly as `te_engine_preedit` shows it,
/// for when focus leaves the text field and the framework does not commit the preedit itself.
/// Repeated calls commit nothing more. Returns true if there was anything to commit.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_flush(engine: *mut TeEngine) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let engine = unsafe { engine.as_mut() };
    with_engine(engine, false, |engine| {
        let flushed = engine.engine.flush();
        engine.sync();
        flushed
    })
}

/// Discards the composition without committing, for when the framework has already committed
/// the visible preedit.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_reset(engine: *mut TeEngine) {
    // SAFETY: guaranteed by the caller contract above.
    let engine = unsafe { engine.as_mut() };
    with_engine(engine, (), |engine| {
        engine.engine.reset();
        engine.sync();
    });
}

/// Current input mode (`TE_MODE_*`) of the engine, shared with the other engines as the
/// settings say, for the mode indicator. Query after every key event and focus change: a lone
/// Shift tap in this or another engine changes it. Returns `TE_MODE_SMART` for NULL.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_mode(engine: *const TeEngine) -> u32 {
    // SAFETY: guaranteed by the caller contract above.
    let engine = unsafe { engine.as_ref() };
    read_engine(engine, TE_MODE_SMART, TeEngine::shared_mode)
}

/// Sets the shared input mode (`TE_MODE_*`), e.g. from a mode menu; the composition is
/// kept. Returns false and changes nothing for NULL or an unknown value.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_set_mode(engine: *mut TeEngine, mode: u32) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let engine = unsafe { engine.as_mut() };
    with_engine(engine, false, |engine| {
        let Some(mode) = mode_from_c(mode) else {
            return false;
        };
        engine.engine.set_mode(mode);
        engine.store_mode();
        engine.sync_if_composing();
        true
    })
}

/// Whether to show the mode or the width of punctuation next to the cursor when a key changes
/// it (the `switch_notice` setting); taskbars, menus and status areas show them regardless.
/// Returns true for NULL, the default.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_switch_notice(engine: *const TeEngine) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    unsafe { engine.as_ref() }.is_none_or(|engine| engine.engine.switch_notice())
}

/// The width of the punctuation Smart mode types now (`TE_PUNCTUATION_*`), shared by every
/// engine in the process: the `chinese_punctuation` setting, which the user's toggle key and
/// `te_engine_set_punctuation` switch and save. Query after every key event to show a change.
/// Returns `TE_PUNCTUATION_FULL_WIDTH` for NULL.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_punctuation(engine: *const TeEngine) -> u32 {
    // SAFETY: guaranteed by the caller contract above.
    match unsafe { engine.as_ref() } {
        Some(_) => PUNCTUATION.load(Ordering::Relaxed),
        None => TE_PUNCTUATION_FULL_WIDTH,
    }
}

/// Sets the shared width of punctuation (`TE_PUNCTUATION_*`), e.g. from a menu, and saves a
/// changed width as the `chinese_punctuation` setting; the composition is kept. When the file
/// cannot be written (the reason goes to the log) the width holds in this process only. Returns
/// false and changes nothing for NULL or an unknown value.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_set_punctuation(engine: *mut TeEngine, width: u32) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let engine = unsafe { engine.as_mut() };
    with_engine(engine, false, |engine| {
        let full_width = match width {
            TE_PUNCTUATION_FULL_WIDTH => true,
            TE_PUNCTUATION_HALF_WIDTH => false,
            _ => return false,
        };
        engine.engine.set_full_width_punctuation(full_width);
        engine.store_punctuation();
        true
    })
}

/// Names the application the engine types into (UTF-8, e.g. a bundle identifier or program
/// name), so that with `mode_scope = app` the engines of one application share a mode. NULL
/// or "" clears it: the engine then keeps its own mode. Returns false for a NULL engine.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`; `app` must be NULL or a
/// NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_set_app(engine: *mut TeEngine, app: *const c_char) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let engine = unsafe { engine.as_mut() };
    with_engine(engine, false, |engine| {
        let app = if app.is_null() {
            None
        } else {
            // SAFETY: non-NULL `app` is NUL-terminated per the contract above.
            let name = unsafe { CStr::from_ptr(app) }.to_string_lossy();
            Some(name.into_owned()).filter(|name| !name.is_empty())
        };
        engine.app_cstr = app
            .as_deref()
            .and_then(normalize_app_id)
            .filter(|id| !is_generic_client(id))
            .map(|id| to_c_string(&id));
        engine.app = app;
        true
    })
}

/// Normalized non-generic application identifier currently set on `engine`, or NULL when unset or
/// generic (such as `xim`). Valid until the next `te_engine_set_app` or `te_engine_free`.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_app_id(engine: *const TeEngine) -> *const c_char {
    // SAFETY: guaranteed by the caller contract above.
    unsafe { engine.as_ref() }
        .and_then(|engine| engine.app_cstr.as_ref())
        .map_or(std::ptr::null(), |app| app.as_ptr())
}

fn code_app_rule_action(action: u32) -> Option<CodeAppRuleAction> {
    match action {
        TE_CODE_APP_PIN_INCLUDE => Some(CodeAppRuleAction::Include(None)),
        TE_CODE_APP_PIN_INCLUDE_SMART => {
            Some(CodeAppRuleAction::Include(Some(CodeModeEntry::Smart)))
        }
        TE_CODE_APP_PIN_INCLUDE_ENGLISH => {
            Some(CodeAppRuleAction::Include(Some(CodeModeEntry::English)))
        }
        TE_CODE_APP_PIN_EXCLUDE => Some(CodeAppRuleAction::Exclude),
        TE_CODE_APP_PIN_CLEAR => Some(CodeAppRuleAction::Clear),
        _ => None,
    }
}

/// Reports which Code mode rule governs the engine's current application (`TE_CODE_APP_RULE_*`).
/// Returns `TE_CODE_APP_RULE_NONE` for NULL.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_code_app_rule(engine: *const TeEngine) -> u32 {
    // SAFETY: guaranteed by the caller contract above.
    let engine = unsafe { engine.as_ref() };
    read_engine(engine, TE_CODE_APP_RULE_NONE, |engine| {
        let settings = with_settings(|file| file.settings().clone());
        match app_rule_status(
            engine.app.as_deref(),
            engine.is_terminal,
            settings.code_mode_auto_ide,
            &settings.code_mode_apps,
            &settings.code_mode_exclude_apps,
        ) {
            CodeAppRuleStatus::None => TE_CODE_APP_RULE_NONE,
            CodeAppRuleStatus::BuiltIn => TE_CODE_APP_RULE_BUILTIN,
            CodeAppRuleStatus::Included(_) => TE_CODE_APP_RULE_INCLUDED,
            CodeAppRuleStatus::Excluded => TE_CODE_APP_RULE_EXCLUDED,
        }
    })
}

/// When `te_engine_code_app_rule` is `TE_CODE_APP_RULE_INCLUDED`, returns `"smart"`, `"english"`,
/// or `""` (follows `code_mode_entry`). Returned pointer is static; never NULL.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_code_app_entry(engine: *const TeEngine) -> *const c_char {
    // SAFETY: guaranteed by the caller contract above.
    let engine = unsafe { engine.as_ref() };
    read_engine(engine, c"".as_ptr(), |engine| {
        let settings = with_settings(|file| file.settings().clone());
        match app_rule_status(
            engine.app.as_deref(),
            engine.is_terminal,
            settings.code_mode_auto_ide,
            &settings.code_mode_apps,
            &settings.code_mode_exclude_apps,
        ) {
            CodeAppRuleStatus::Included(Some(CodeModeEntry::Smart)) => c"smart".as_ptr(),
            CodeAppRuleStatus::Included(Some(CodeModeEntry::English)) => c"english".as_ptr(),
            _ => c"".as_ptr(),
        }
    })
}

/// Persists a per-application Code mode rule (`TE_CODE_APP_PIN_*`) for the current non-generic
/// application in `settings.ini`, clears any session override, and reapplies settings to `engine`.
/// Returns false on NULL, missing/generic app ID, invalid action, or save failure. Either way,
/// render again if a preedit is shown: see `te_engine_apply_settings`.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_pin_code_app(engine: *mut TeEngine, action: u32) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let engine = unsafe { engine.as_mut() };
    with_engine(engine, false, |engine| {
        let Some(rule_action) = code_app_rule_action(action) else {
            return false;
        };
        let Some(app_id) = engine
            .app_cstr
            .as_ref()
            .and_then(|s| s.to_str().ok())
            .map(str::to_owned)
        else {
            return false;
        };
        let skip_disk = cfg!(test) && SETTINGS.lock().unwrap_or_else(|e| e.into_inner()).is_none();
        if !skip_disk {
            let (path, platform) =
                with_settings(|file| (file.path().map(Path::to_path_buf), file.platform()));
            let Some(path) = path else {
                return false;
            };
            if let Err(error) =
                settings::save_code_app_rule(&path, &app_id, rule_action, platform, |_| {})
            {
                log::warn!(target: log_target::CONFIG, "code app rule not saved: {}", error.kind());
                return false;
            }
            with_settings(|file| {
                file.reload();
            });
        }
        code_tracker().clear_manual_override(engine.app.as_deref(), engine.is_terminal);
        engine.apply_settings();
        true
    })
}

/// Whether developer Code mode is active on this engine. Returns false for NULL.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_code_mode(engine: *const TeEngine) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    unsafe { engine.as_ref() }.is_some_and(|engine| engine.engine.code_mode())
}

/// Sets developer Code mode on this engine (e.g. from a menu) and remembers the override for the
/// current application in this session. Returns false for NULL.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_set_code_mode(engine: *mut TeEngine, on: bool) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let engine = unsafe { engine.as_mut() };
    with_engine(engine, false, |engine| {
        engine.engine.set_code_mode(on);
        code_tracker().record_manual_toggle(engine.app.as_deref(), engine.is_terminal, on);
        engine.sync_if_composing();
        true
    })
}

/// Tells the engine whether the focused input widget is a terminal (e.g. IBus
/// `IBUS_INPUT_PURPOSE_TERMINAL`) so `code_mode_auto_ide` can treat it as a Code app. Returns
/// false for NULL.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_set_terminal(engine: *mut TeEngine, is_terminal: bool) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let engine = unsafe { engine.as_mut() };
    with_engine(engine, false, |engine| {
        engine.is_terminal = is_terminal;
        true
    })
}

/// Reads the user's settings file again if it appeared, disappeared or changed since the last
/// call (docs/adr/0023-user-settings.md), and likewise the files of the user's words, which
/// other processes may have added to (docs/adr/0025-user-dictionary-and-learning.md), and of
/// the data packs (docs/adr/0027-plugin-descriptor-and-data-packs.md); a few stats when nothing
/// changed. Call it when an input context gets focus, then `te_engine_apply_settings`. The
/// first call also starts the shared mode at the `default_mode` setting, and the shared width
/// of punctuation follows the `chinese_punctuation` setting whenever that changes from what was
/// read or saved last. Returns true when the settings changed.
#[unsafe(no_mangle)]
pub extern "C" fn te_settings_refresh() -> bool {
    catch_unwind(refresh_settings).unwrap_or(false)
}

fn refresh_settings() -> bool {
    let (changed, disabled) = with_settings(|file| {
        let changed = file.refresh();
        let settings = file.settings();
        SCOPE.store(
            match settings.mode_scope {
                ModeScope::Global => TE_MODE_SCOPE_GLOBAL,
                ModeScope::App => TE_MODE_SCOPE_APP,
            },
            Ordering::Relaxed,
        );
        let default_mode = mode_to_c(settings.default_mode);
        DEFAULT_MODE.store(default_mode, Ordering::Relaxed);
        if !SETTINGS_READ.swap(true, Ordering::Relaxed) {
            MODE.store(default_mode, Ordering::Relaxed);
        }
        let width = punctuation_to_c(settings.chinese_punctuation);
        if PUNCTUATION_SETTING.swap(width, Ordering::Relaxed) != width {
            PUNCTUATION.store(width, Ordering::Relaxed);
        }
        (changed, settings.disabled_plugins.clone())
    });
    let user = USER.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(user) = user {
        user.set_disabled_plugins(&disabled);
        user.refresh();
    }
    changed
}

/// Applies the settings read by `te_settings_refresh` that the engine handles (Shift, Caps
/// Lock, punctuation, learning) and the Code mode rule of the application. The mode is kept,
/// except that the rule may set it and that an engine keeping its own mode starts at
/// `default_mode` the first time. The composition is kept too, but another Zhuyin layout drops it
/// and other settings may convert it anew: render again if a preedit is shown. Returns false for
/// NULL.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_apply_settings(engine: *mut TeEngine) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let engine = unsafe { engine.as_mut() };
    with_engine(engine, false, |engine| {
        engine.apply_settings();
        true
    })
}

/// `mode_scope` of the settings (`TE_MODE_SCOPE_*`), for frontends that show a mode per
/// application.
#[unsafe(no_mangle)]
pub extern "C" fn te_settings_mode_scope() -> u32 {
    SCOPE.load(Ordering::Relaxed)
}

/// `default_mode` of the settings (`TE_MODE_*`).
#[unsafe(no_mangle)]
pub extern "C" fn te_settings_default_mode() -> u32 {
    DEFAULT_MODE.load(Ordering::Relaxed)
}

/// `font_scale` of the settings in percent (100 is the frontend's own size), for frontends
/// that draw their own popups.
#[unsafe(no_mangle)]
pub extern "C" fn te_settings_font_scale() -> u32 {
    with_settings(|file| file.settings().font_scale)
}

/// Path of the user's settings file (UTF-8), whether or not it exists, e.g. to open it in an
/// editor; NULL when no settings folder was found. The string is static.
#[unsafe(no_mangle)]
pub extern "C" fn te_settings_path() -> *const c_char {
    SETTINGS_PATH
        .get_or_init(|| {
            with_settings(|file| file.path().map(|path| to_c_string(&path.to_string_lossy())))
        })
        .as_ref()
        .map_or(std::ptr::null(), |path| path.as_ptr())
}

/// Chooses which lone Shift tap toggles the mode (`TE_SHIFT_TOGGLE_*`, user setting).
/// Returns false and changes nothing for an unknown value.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_set_shift_toggle(engine: *mut TeEngine, toggle: u32) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let engine = unsafe { engine.as_mut() };
    with_engine(engine, false, |engine| {
        let toggle = match toggle {
            TE_SHIFT_TOGGLE_BOTH => ShiftToggle::Both,
            TE_SHIFT_TOGGLE_LEFT => ShiftToggle::Left,
            TE_SHIFT_TOGGLE_RIGHT => ShiftToggle::Right,
            TE_SHIFT_TOGGLE_OFF => ShiftToggle::Off,
            _ => return false,
        };
        engine.engine.set_shift_toggle(toggle);
        true
    })
}

/// Longest Shift hold in milliseconds that still toggles the mode (user setting; default
/// 250, 0 means no limit). Returns false for NULL.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_set_shift_tap_timeout(engine: *mut TeEngine, ms: u32) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let engine = unsafe { engine.as_mut() };
    with_engine(engine, false, |engine| {
        engine.engine.set_shift_tap_timeout(ms);
        true
    })
}

/// What Caps Lock does (`TE_CAPS_LOCK_*`). `TE_CAPS_LOCK_UPPERCASE` (default) only changes the
/// letter case: Zhuyin keeps working in Smart mode, unfinished readings show their keys in
/// uppercase, and Shift+letter types lowercase English.
/// `TE_CAPS_LOCK_LOWERCASE`, the convention of Mac Zhuyin input methods, types plain English:
/// lowercase, or uppercase with Shift. Returns false and changes nothing for NULL or an unknown
/// value.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_set_caps_lock_case(
    engine: *mut TeEngine,
    letter_case: u32,
) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let engine = unsafe { engine.as_mut() };
    with_engine(engine, false, |engine| {
        let letter_case = match letter_case {
            TE_CAPS_LOCK_UPPERCASE => CapsLockCase::Upper,
            TE_CAPS_LOCK_LOWERCASE => CapsLockCase::Lower,
            _ => return false,
        };
        engine.engine.set_caps_lock_case(letter_case);
        true
    })
}

/// Commits the composition as shown before a Ctrl / Alt / Super (⌘) shortcut goes to the
/// application, instead of keeping it (the default; lone modifier keys never commit). macOS
/// turns it on, so that applications do not act on a shortcut while the input method still
/// holds a composition (docs/adr/0003-smart-and-english-modes.md). Returns false for NULL.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_set_commit_on_shortcut(
    engine: *mut TeEngine,
    commit: bool,
) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let engine = unsafe { engine.as_mut() };
    with_engine(engine, false, |engine| {
        engine.engine.set_commit_on_shortcut(commit);
        true
    })
}

/// Commits the composition as shown as soon as Super (⌘) goes down, before the shortcut key
/// arrives, instead of keeping it (the default). macOS turns it on: while there is marked text,
/// applications hand a shortcut such as ⌘A to the input method and do not run it once the input
/// method commits (docs/adr/0003-smart-and-english-modes.md). Returns false for NULL.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_set_commit_on_super_press(
    engine: *mut TeEngine,
    commit: bool,
) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let engine = unsafe { engine.as_mut() };
    with_engine(engine, false, |engine| {
        engine.engine.set_commit_on_super_press(commit);
        true
    })
}

/// Current preedit (composition) text; never NULL, "" when idle.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_preedit(engine: *const TeEngine) -> *const c_char {
    // SAFETY: guaranteed by the caller contract above.
    match unsafe { engine.as_ref() } {
        Some(engine) => engine.preedit.as_ptr(),
        None => c"".as_ptr(),
    }
}

/// Zhuyin reading of the unfinished keys at the cursor (e.g. "ㄓㄜ" while the preedit shows
/// "5k"); show it in a hint popup. Never NULL; "" when there is none.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_reading(engine: *const TeEngine) -> *const c_char {
    // SAFETY: guaranteed by the caller contract above.
    match unsafe { engine.as_ref() } {
        Some(engine) => engine.reading.as_ptr(),
        None => c"".as_ptr(),
    }
}

/// The word Tab would put in place of the English being typed (e.g. "apple" while the preedit
/// ends in "appl"); show it in the hint popup while `te_engine_reading` is empty
/// (docs/adr/0038-english-word-selection.md decision 3). Never NULL; "" when there is none.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_completion(engine: *const TeEngine) -> *const c_char {
    // SAFETY: guaranteed by the caller contract above.
    match unsafe { engine.as_ref() } {
        Some(engine) => engine.completion.as_ptr(),
        None => c"".as_ptr(),
    }
}

/// Text to commit after the last `te_engine_process_key` / `te_engine_flush`, or NULL.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_commit_text(engine: *const TeEngine) -> *const c_char {
    // SAFETY: guaranteed by the caller contract above.
    unsafe { engine.as_ref() }
        .and_then(|engine| engine.commit.as_ref())
        .map_or(std::ptr::null(), |text| text.as_ptr())
}

/// Caret position in `te_engine_preedit` as a UTF-8 byte offset: always on a character
/// boundary, at most the preedit's length in bytes, and after the unfinished keys at the
/// cursor. ←→ move it while composing, so draw the caret here rather than at the end.
/// Returns 0 for NULL.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_cursor(engine: *const TeEngine) -> usize {
    // SAFETY: guaranteed by the caller contract above.
    unsafe { engine.as_ref() }.map_or(0, |engine| engine.cursor)
}

/// The part of `te_engine_preedit` being marked as a phrase with Shift+←/→
/// (docs/adr/0033-context-override-and-decay-learning.md), which Enter adds to the user's
/// phrases. Fills `start` and `end` with its UTF-8 byte offsets, on character boundaries and
/// with `start` below `end`, and returns true; the caret is at one end of it. Draw it apart from
/// the rest of the preedit. Returns false, leaving both as they were, when no phrase is being
/// marked or for NULL.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`; `start` and `end` NULL or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_selection(
    engine: *const TeEngine,
    start: *mut usize,
    end: *mut usize,
) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let Some(engine) = (unsafe { engine.as_ref() }) else {
        return false;
    };
    let Some((from, to)) = engine.selection else {
        return false;
    };
    if start.is_null() || end.is_null() {
        return false;
    }
    // SAFETY: both pointers are non-NULL and writable by the caller contract above.
    unsafe {
        start.write(from);
        end.write(to);
    }
    true
}

/// Whether a candidate list is open (↓ opens it); show the candidate window while it is.
/// Returns false for NULL.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_candidates_open(engine: *const TeEngine) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    unsafe { engine.as_ref() }.is_some_and(|engine| engine.candidates.is_some())
}

/// Number of candidates on the open page, from 1 to `TE_CANDIDATES_PER_PAGE`; 0 when no
/// list is open or for NULL.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_candidate_count(engine: *const TeEngine) -> usize {
    // SAFETY: guaranteed by the caller contract above.
    unsafe { engine.as_ref() }
        .and_then(|engine| engine.candidates.as_ref())
        .map_or(0, |page| page.texts.len())
}

/// Candidate `index` (from 0) on the open page; label it with `te_engine_candidate_label`.
/// NULL when no list is open, `index` is not below `te_engine_candidate_count`, or for NULL.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_candidate(
    engine: *const TeEngine,
    index: usize,
) -> *const c_char {
    // SAFETY: guaranteed by the caller contract above.
    unsafe { engine.as_ref() }
        .and_then(|engine| engine.candidates.as_ref())
        .and_then(|page| page.texts.get(index))
        .map_or(std::ptr::null(), |text| text.as_ptr())
}

/// The key that chooses candidate `index` on the open page, as a Unicode code point (an ASCII
/// digit or lowercase letter, `1`–`9` by default), to show before the candidate. 0 when the
/// select keys still type, in an English list that opened by itself (`english_popup_auto`): show
/// the candidate without a key. Also 0 when no list is open, `index` is not below
/// `te_engine_candidate_count`, or for NULL.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_candidate_label(engine: *const TeEngine, index: usize) -> u32 {
    // SAFETY: guaranteed by the caller contract above.
    unsafe { engine.as_ref() }
        .and_then(|engine| engine.candidates.as_ref())
        .and_then(|page| page.labels.get(index).copied())
        .unwrap_or(0)
}

/// Index on the open page of the highlighted candidate, which Enter chooses; ↑↓←→ move it
/// across pages. `te_engine_candidate_count` when none is highlighted, in an English list that
/// opened by itself (`english_popup_auto`), where Enter still sends what was typed. 0 when no
/// list is open or for NULL.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_candidate_highlighted(engine: *const TeEngine) -> usize {
    // SAFETY: guaranteed by the caller contract above.
    unsafe { engine.as_ref() }
        .and_then(|engine| engine.candidates.as_ref())
        .map_or(0, |page| page.highlighted)
}

/// The open page, counted from 0; Space turns to the next one and wraps around to 0.
/// 0 when no list is open or for NULL.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_candidate_page(engine: *const TeEngine) -> usize {
    // SAFETY: guaranteed by the caller contract above.
    unsafe { engine.as_ref() }
        .and_then(|engine| engine.candidates.as_ref())
        .map_or(0, |page| page.page)
}

/// Number of pages in the open list, at least 1; 0 when no list is open or for NULL.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_candidate_page_count(engine: *const TeEngine) -> usize {
    // SAFETY: guaranteed by the caller contract above.
    unsafe { engine.as_ref() }
        .and_then(|engine| engine.candidates.as_ref())
        .map_or(0, |page| page.page_count)
}

/// Chooses candidate `index` on the open page exactly as its select key does, e.g. for a mouse
/// click: the word stays fixed and the list closes. Render the composition again afterwards;
/// there is no commit text. Returns false and leaves the list as it was when no list is open,
/// `index` is not below `te_engine_candidate_count`, or for NULL.
///
/// # Safety
/// `engine` must be NULL or a live pointer from `te_engine_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_engine_choose_candidate(engine: *mut TeEngine, index: usize) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let engine = unsafe { engine.as_mut() };
    with_engine(engine, false, |engine| {
        let chosen = engine.engine.choose_candidate(index);
        engine.sync();
        chosen
    })
}

/// What `te_settings_editor_export` writes out: every setting, or only keys and punctuation.
pub const TE_EXPORT_ALL: u32 = 0;
pub const TE_EXPORT_KEYS: u32 = 1;

/// Results of `te_settings_editor_preview_import`: the file holds the settings the editor has;
/// the user is to be asked before `te_settings_editor_import`; or the file cannot be read or
/// is not settings.
pub const TE_IMPORT_NOTHING: u32 = 0;
pub const TE_IMPORT_ASK: u32 = 1;
pub const TE_IMPORT_REFUSED: u32 = 2;

/// A copy of the user's settings being edited by a settings window, and the plugins installed
/// when it was made.
#[derive(Debug)]
pub struct TeSettingsEditor {
    path: Option<PathBuf>,
    platform: Platform,
    settings: Settings,
    /// The settings as read or last saved; only what differs from them is saved.
    base: Settings,
    plugins: Vec<EditorPlugin>,
    /// The lines the file had that were not used, as read or last saved.
    problems: Vec<EditorProblem>,
    /// What the last check found.
    findings: Vec<EditorFinding>,
    /// Resolved Smart-mode punctuation marks for the edited settings.
    marks: Vec<EditorMark>,
    /// Valid custom `.ini` layout names under `<dir>/keymaps/`.
    custom_layouts: Vec<CString>,
    /// Recently focused non-generic app identifiers seen in memory.
    recent_apps: Vec<CString>,
    /// Structured Code mode rules across `code_mode_apps` and `code_mode_exclude_apps`.
    code_apps: Vec<EditorCodeApp>,
    /// Last plugin inspected by `te_settings_editor_inspect_plugin_folder`.
    inspected_plugin: Option<EditorPlugin>,
    /// Traditional Chinese error from the last failed plugin inspect/install/remove call.
    plugin_error: CString,
    /// The recording of a shortcut, and the key it last read.
    recorder: Recorder,
    recorded: Option<CString>,
    /// The strings of the last `te_settings_editor_adding_key`.
    adding_message: Option<CString>,
    adding_detail: Option<CString>,
    /// Why the last key was not added or removed, if there is a reason.
    key_error: CString,
    /// The text of the last `te_settings_editor_export`.
    export_text: Option<CString>,
    /// The file text the last preview asked about, so that importing takes what was shown.
    import_text: Option<String>,
    /// The strings of the last `te_settings_editor_preview_import`.
    import_message: Option<CString>,
    import_detail: Option<CString>,
    value: CString,
}

#[derive(Debug)]
struct EditorCodeApp {
    pattern: CString,
    entry: CString,
    excluded: bool,
    builtin: bool,
}

#[derive(Debug)]
struct EditorMark {
    key: u32,
    full_width: CString,
    half_width: CString,
    typed: CString,
}

impl TeSettingsEditor {
    fn rebuild_marks(settings: &Settings) -> Vec<EditorMark> {
        settings
            .punctuation_map()
            .marks()
            .iter()
            .map(|mark| EditorMark {
                key: u32::from(mark.key),
                full_width: to_c_string(&mark.full_width),
                half_width: to_c_string(&mark.half_width),
                typed: to_c_string(&mark.typed),
            })
            .collect()
    }

    fn read_custom_layouts(path: Option<&Path>) -> Vec<CString> {
        path.and_then(Path::parent)
            .map(ZhuyinLayout::list_custom_layouts)
            .unwrap_or_default()
            .into_iter()
            .map(|name| to_c_string(&name))
            .collect()
    }

    fn rebuild_code_apps(settings: &Settings) -> Vec<EditorCodeApp> {
        let mut entries: Vec<EditorCodeApp> = settings
            .code_mode_apps
            .iter()
            .filter_map(|raw| parse_app_rule(raw))
            .map(|rule| EditorCodeApp {
                builtin: matches_builtin_ide(&rule.pattern),
                pattern: to_c_string(&rule.pattern),
                entry: to_c_string(rule.entry.map_or("", CodeModeEntry::name)),
                excluded: false,
            })
            .collect();
        for pat in &settings.code_mode_exclude_apps {
            entries.push(EditorCodeApp {
                builtin: matches_builtin_ide(pat),
                pattern: to_c_string(pat),
                entry: CString::default(),
                excluded: true,
            });
        }
        entries
    }

    fn sync_derived(&mut self) {
        if let Some(dir) = self.path.as_deref().and_then(Path::parent) {
            self.settings.resolve_custom_layout(dir);
        }
        self.marks = Self::rebuild_marks(&self.settings);
        self.custom_layouts = Self::read_custom_layouts(self.path.as_deref());
        self.code_apps = Self::rebuild_code_apps(&self.settings);
    }
}

#[derive(Debug)]
struct EditorProblem {
    line: usize,
    key: CString,
    kind: u32,
    description: CString,
}

impl EditorProblem {
    fn new(problem: &Problem) -> Self {
        Self {
            line: problem.line,
            key: to_c_string(&problem.key),
            kind: match problem.kind {
                ProblemKind::Malformed => TE_PROBLEM_MALFORMED,
                ProblemKind::UnknownKey => TE_PROBLEM_UNKNOWN_KEY,
                ProblemKind::InvalidValue => TE_PROBLEM_INVALID_VALUE,
                ProblemKind::RequiredKeys => TE_PROBLEM_REQUIRED_KEYS,
                ProblemKind::TooLarge => TE_PROBLEM_TOO_LARGE,
                ProblemKind::Unreadable => TE_PROBLEM_UNREADABLE,
                ProblemKind::InvalidKeymap => TE_PROBLEM_INVALID_KEYMAP,
                ProblemKind::PunctuationOnZhuyinKey => TE_PROBLEM_PUNCTUATION_ON_ZHUYIN_KEY,
            },
            description: to_c_string(problem.kind.describe()),
        }
    }

    /// The problems of the file at `path` as it is now.
    fn read(path: Option<&Path>, platform: Platform) -> Vec<Self> {
        let mut file = SettingsFile::new(path.map(Path::to_path_buf), platform);
        file.refresh();
        file.problems().iter().map(Self::new).collect()
    }
}

#[derive(Debug)]
struct EditorFinding {
    action: Action,
    key: Option<CString>,
    label: Option<CString>,
    level: u32,
    other: Option<Action>,
    description: CString,
}

impl EditorFinding {
    fn new(finding: &Finding, platform: Platform) -> Self {
        Self {
            action: finding.action,
            key: finding.key.map(|key| to_c_string(&key.to_text())),
            label: finding.key.map(|key| to_c_string(&key.label(platform))),
            level: match finding.level() {
                keycheck::Level::Forbidden => TE_FINDING_FORBIDDEN,
                keycheck::Level::Conflict => TE_FINDING_CONFLICT,
                keycheck::Level::Reserved => TE_FINDING_RESERVED,
                keycheck::Level::Shadowed => TE_FINDING_SHADOWED,
            },
            other: match finding.issue {
                Issue::SameKey(other) | Issue::Hides(other) | Issue::HiddenBy(other) => Some(other),
                _ => None,
            },
            description: to_c_string(&finding.describe()),
        }
    }
}

#[derive(Debug)]
struct EditorPlugin {
    id: String,
    c_id: CString,
    name: CString,
    version: CString,
    license: CString,
    author: Option<CString>,
    homepage: Option<CString>,
    description: Option<CString>,
    problem: Option<CString>,
    program_path: Option<CString>,
    kind: u32,
}

impl EditorPlugin {
    fn from_plugin(plugin: &Plugin) -> Self {
        let program_path = (plugin.kind == Kind::Program)
            .then(|| plugin.program_path())
            .flatten()
            .filter(|path| {
                std::fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_file())
            })
            .and_then(|path| path.to_str().map(to_c_string));
        Self {
            id: plugin.id.clone(),
            c_id: to_c_string(&plugin.id),
            name: to_c_string(&plugin.name),
            version: to_c_string(&plugin.version),
            license: to_c_string(&plugin.license),
            author: plugin.author.as_deref().map(to_c_string),
            homepage: plugin.homepage.as_deref().map(to_c_string),
            description: plugin.description.as_deref().map(to_c_string),
            problem: None,
            program_path,
            kind: match plugin.kind {
                Kind::Data => TE_PLUGIN_DATA,
                Kind::Program => TE_PLUGIN_PROGRAM,
            },
        }
    }

    fn new(listed: &Listed) -> Self {
        match &listed.plugin {
            Ok(plugin) => Self::from_plugin(plugin),
            Err(problem) => Self {
                id: listed.folder.clone(),
                c_id: to_c_string(&listed.folder),
                name: CString::default(),
                version: CString::default(),
                license: CString::default(),
                author: None,
                homepage: None,
                description: None,
                problem: Some(to_c_string(&problem.to_string())),
                program_path: None,
                kind: TE_PLUGIN_DATA,
            },
        }
    }

    fn to_info(&self, enabled: bool) -> TePluginInfo {
        TePluginInfo {
            id: self.c_id.as_ptr(),
            name: self.name.as_ptr(),
            version: self.version.as_ptr(),
            license: self.license.as_ptr(),
            author: self
                .author
                .as_ref()
                .map_or(std::ptr::null(), |s| s.as_ptr()),
            homepage: self
                .homepage
                .as_ref()
                .map_or(std::ptr::null(), |s| s.as_ptr()),
            description: self
                .description
                .as_ref()
                .map_or(std::ptr::null(), |s| s.as_ptr()),
            problem: self
                .problem
                .as_ref()
                .map_or(std::ptr::null(), |problem| problem.as_ptr()),
            kind: self.kind,
            enabled,
        }
    }
}

/// One plugin as `te_settings_editor_plugin` or `te_settings_editor_inspect_plugin_folder`
/// reports it. The strings are UTF-8 and valid until the next reload/inspect call or until
/// the editor is freed.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct TePluginInfo {
    /// The plugin's folder name, which is its ID.
    pub id: *const c_char,
    /// Empty when the plugin cannot be used.
    pub name: *const c_char,
    pub version: *const c_char,
    /// SPDX license identifier; empty when the plugin cannot be used.
    pub license: *const c_char,
    /// Author or maintainer; NULL when omitted or unusable.
    pub author: *const c_char,
    /// Validated `http(s)://` URL; NULL when omitted, invalid, or unusable.
    pub homepage: *const c_char,
    /// Short description; NULL when omitted or unusable.
    pub description: *const c_char,
    /// Why the plugin cannot be used, as a phrase to show (Traditional Chinese); NULL when it
    /// can be.
    pub problem: *const c_char,
    /// `TE_PLUGIN_*`; `TE_PLUGIN_DATA` when it cannot be used.
    pub kind: u32,
    /// Whether the edited settings use it; always false when it cannot be used.
    pub enabled: bool,
}

/// Reads `name` and `value` as UTF-8 text; `None` for NULL or other bytes.
///
/// # Safety
/// `text` must be NULL or point to a NUL-terminated string.
unsafe fn c_text<'a>(text: *const c_char) -> Option<&'a str> {
    if text.is_null() {
        return None;
    }
    // SAFETY: guaranteed by the caller contract above.
    unsafe { CStr::from_ptr(text) }.to_str().ok()
}

/// Starts editing the user's settings for a settings window: reads the settings file now
/// (defaults while there is none) and lists the plugins installed in the te.ime folder
/// (docs/adr/0027-plugin-descriptor-and-data-packs.md). Edits change nothing until
/// `te_settings_editor_save`. Free it with `te_settings_editor_free`; one thread at a time.
#[unsafe(no_mangle)]
pub extern "C" fn te_settings_editor_new() -> *mut TeSettingsEditor {
    let (path, platform) =
        with_settings(|file| (file.path().map(Path::to_path_buf), file.platform()));
    let mut file = SettingsFile::new(path.clone(), platform);
    file.refresh();
    let plugins = path
        .as_deref()
        .and_then(Path::parent)
        .map(plugins::list)
        .unwrap_or_default()
        .iter()
        .map(EditorPlugin::new)
        .collect();
    let settings = file.settings().clone();
    let marks = TeSettingsEditor::rebuild_marks(&settings);
    let custom_layouts = TeSettingsEditor::read_custom_layouts(path.as_deref());
    let recent_apps = code_tracker()
        .recent_apps()
        .iter()
        .map(|app| to_c_string(app))
        .collect();
    let code_apps = TeSettingsEditor::rebuild_code_apps(&settings);
    Box::into_raw(Box::new(TeSettingsEditor {
        path,
        platform,
        base: settings.clone(),
        settings,
        plugins,
        problems: file.problems().iter().map(EditorProblem::new).collect(),
        findings: Vec::new(),
        marks,
        custom_layouts,
        recent_apps,
        code_apps,
        inspected_plugin: None,
        plugin_error: CString::default(),
        recorder: Recorder::default(),
        recorded: None,
        adding_message: None,
        adding_detail: None,
        key_error: CString::default(),
        export_text: None,
        import_text: None,
        import_message: None,
        import_detail: None,
        value: CString::default(),
    }))
}

/// Frees an editor without saving. NULL is ignored.
///
/// # Safety
/// `editor` must be NULL or a pointer from `te_settings_editor_new` that has not been freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_free(editor: *mut TeSettingsEditor) {
    if !editor.is_null() {
        // SAFETY: guaranteed by the caller contract above.
        drop(unsafe { Box::from_raw(editor) });
    }
}

/// Setting `name`, a name of the settings file such as "shift_toggle", as the file writes it:
/// "both", "250", "on", or plugin IDs joined by commas (docs/settings.md). NULL for an unknown
/// name, text that is not UTF-8, or NULL. Valid until the next call with this editor.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`; `name` NULL or a
/// NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_get(
    editor: *mut TeSettingsEditor,
    name: *const c_char,
) -> *const c_char {
    // SAFETY: guaranteed by the caller contract above.
    let (Some(editor), Some(name)) = (unsafe { editor.as_mut() }, unsafe { c_text(name) }) else {
        return std::ptr::null();
    };
    match editor.settings.value(name) {
        Some(value) => {
            editor.value = to_c_string(&value);
            editor.value.as_ptr()
        }
        None => std::ptr::null(),
    }
}

/// Sets setting `name` from text as the settings file takes it ("right", "400", "off").
/// Returns false, changing nothing, for an unknown name, a value the setting does not take,
/// text that is not UTF-8, or NULL.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`; `name` and `value`
/// NULL or NUL-terminated strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_set(
    editor: *mut TeSettingsEditor,
    name: *const c_char,
    value: *const c_char,
) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let (Some(editor), Some(name), Some(value)) = (
        unsafe { editor.as_mut() },
        unsafe { c_text(name) },
        unsafe { c_text(value) },
    ) else {
        return false;
    };
    if editor.settings.set_value(name, value) {
        editor.sync_derived();
        true
    } else {
        false
    }
}

/// Whether setting `name` changes anything while the others are as the editor has them, e.g.
/// the smallest number of letters without completion or a list that opens by itself: settings
/// windows grey out one that does not. True for a name the file does not have, text that is not
/// UTF-8, or NULL.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`; `name` NULL or a
/// NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_applies(
    editor: *const TeSettingsEditor,
    name: *const c_char,
) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let (Some(editor), Some(name)) = (unsafe { editor.as_ref() }, unsafe { c_text(name) }) else {
        return true;
    };
    editor.settings.applies(name)
}

/// Writes the settings changed since the editor read or last saved the file into it, creating
/// it and its folder if needed; the other settings stay as the file has them now, e.g. the
/// width of punctuation the toggle key saved meanwhile (docs/adr/0034-punctuation-width.md).
/// The editor then holds what the file holds. Lines the user wrote (comments, names this
/// version does not know) stay, and the file is replaced whole, so no reader sees half of it.
/// Input contexts apply it at their next `te_settings_refresh`. Returns false when there is no
/// settings folder, the file could not be written (the reason goes to the log), or for NULL.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_save(editor: *mut TeSettingsEditor) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let Some(editor) = (unsafe { editor.as_mut() }) else {
        return false;
    };
    let Some(path) = &editor.path else {
        return false;
    };
    match settings::save_changes(
        path,
        &editor.settings,
        &editor.base,
        editor.platform,
        |_| {},
    ) {
        Ok(saved) => {
            editor.settings = saved.clone();
            editor.base = saved;
            editor.problems = EditorProblem::read(Some(path), editor.platform);
            editor.sync_derived();
            true
        }
        Err(error) => {
            log::warn!(target: log_target::CONFIG, "settings file not saved: {}", error.kind());
            false
        }
    }
}

/// Number of plugin folders in the te.ime folder when the editor was made; 0 for NULL.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_plugin_count(editor: *const TeSettingsEditor) -> usize {
    // SAFETY: guaranteed by the caller contract above.
    unsafe { editor.as_ref() }.map_or(0, |editor| editor.plugins.len())
}

/// Fills `info` with plugin `index` (from 0, sorted by ID). Returns false, leaving `info` as it
/// was, when `index` is not below `te_settings_editor_plugin_count` or for NULL.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`; `info` NULL or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_plugin(
    editor: *const TeSettingsEditor,
    index: usize,
    info: *mut TePluginInfo,
) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let (Some(editor), Some(info)) = (unsafe { editor.as_ref() }, unsafe { info.as_mut() }) else {
        return false;
    };
    let Some(plugin) = editor.plugins.get(index) else {
        return false;
    };
    let enabled =
        plugin.problem.is_none() && !editor.settings.disabled_plugins.contains(&plugin.id);
    *info = plugin.to_info(enabled);
    true
}

/// Re-reads the plugin folders under `<ime_dir>/plugins` without discarding unsaved setting
/// edits. Returns the new plugin count (0 for NULL).
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_reload_plugins(editor: *mut TeSettingsEditor) -> usize {
    // SAFETY: guaranteed by the caller contract above.
    let Some(editor) = (unsafe { editor.as_mut() }) else {
        return 0;
    };
    editor.plugins = editor
        .path
        .as_deref()
        .and_then(Path::parent)
        .map(plugins::list)
        .unwrap_or_default()
        .iter()
        .map(EditorPlugin::new)
        .collect();
    editor.plugins.len()
}

/// Validates an external plugin folder before installation (ADR-0043). When valid, fills `info`
/// (valid until the next inspect call or editor free) and sets `*already_installed` (if non-NULL)
/// to whether a plugin with the same ID already exists under `<ime_dir>/plugins`. On failure,
/// stores the reason in `te_settings_editor_plugin_error` and returns false.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`; `source_path` NULL or
/// a NUL-terminated UTF-8 path; `info` and `already_installed` NULL or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_inspect_plugin_folder(
    editor: *mut TeSettingsEditor,
    source_path: *const c_char,
    info: *mut TePluginInfo,
    already_installed: *mut bool,
) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let Some(editor) = (unsafe { editor.as_mut() }) else {
        return false;
    };
    // SAFETY: guaranteed by the caller contract above.
    let (Some(source_path), Some(info)) =
        (unsafe { c_text(source_path) }, unsafe { info.as_mut() })
    else {
        editor.plugin_error = to_c_string("路徑不正確");
        return false;
    };
    match plugins::inspect_folder(Path::new(source_path)) {
        Ok(plugin) => {
            let exists = editor
                .path
                .as_deref()
                .and_then(Path::parent)
                .is_some_and(|dir| dir.join(plugins::PLUGINS_DIR).join(&plugin.id).exists());
            // SAFETY: guaranteed by the caller contract above.
            if let Some(flag) = unsafe { already_installed.as_mut() } {
                *flag = exists;
            }
            let wrapped = EditorPlugin::from_plugin(&plugin);
            *info = wrapped.to_info(true);
            editor.inspected_plugin = Some(wrapped);
            editor.plugin_error = CString::default();
            true
        }
        Err(error) => {
            editor.inspected_plugin = None;
            editor.plugin_error = to_c_string(&error.to_string());
            false
        }
    }
}

/// Installs a validated plugin folder into `<ime_dir>/plugins/<id>/` (ADR-0043), refreshing the
/// editor's plugin list on success. Returns `TE_PLUGIN_INSTALL_OK`, `TE_PLUGIN_INSTALL_EXISTS`
/// (when already installed and `overwrite` is false), or `TE_PLUGIN_INSTALL_ERROR`. On non-OK,
/// stores the reason in `te_settings_editor_plugin_error`.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`; `source_path` NULL or
/// a NUL-terminated UTF-8 path.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_install_plugin_folder(
    editor: *mut TeSettingsEditor,
    source_path: *const c_char,
    overwrite: bool,
) -> u32 {
    // SAFETY: guaranteed by the caller contract above.
    let Some(editor) = (unsafe { editor.as_mut() }) else {
        return TE_PLUGIN_INSTALL_ERROR;
    };
    // SAFETY: guaranteed by the caller contract above.
    let Some(source_path) = (unsafe { c_text(source_path) }) else {
        editor.plugin_error = to_c_string("路徑不正確");
        return TE_PLUGIN_INSTALL_ERROR;
    };
    let Some(ime_dir) = editor.path.as_deref().and_then(Path::parent) else {
        editor.plugin_error = to_c_string("找不到設定資料夾");
        return TE_PLUGIN_INSTALL_ERROR;
    };
    match plugins::install_from_folder(ime_dir, Path::new(source_path), overwrite) {
        Ok(_) => {
            editor.plugin_error = CString::default();
            editor.plugins = plugins::list(ime_dir)
                .iter()
                .map(EditorPlugin::new)
                .collect();
            TE_PLUGIN_INSTALL_OK
        }
        Err(error @ InstallError::AlreadyInstalled(_)) => {
            editor.plugin_error = to_c_string(&error.to_string());
            TE_PLUGIN_INSTALL_EXISTS
        }
        Err(error) => {
            editor.plugin_error = to_c_string(&error.to_string());
            TE_PLUGIN_INSTALL_ERROR
        }
    }
}

/// Removes `<ime_dir>/plugins/<id>/`, clears `id` from `disabled_plugins` in the edited settings,
/// and refreshes the editor's plugin list. Caller should call `te_settings_editor_save` to persist
/// the `disabled_plugins` cleanup. Returns false and records the reason in
/// `te_settings_editor_plugin_error` on failure or when not found.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`; `id` NULL or a
/// NUL-terminated UTF-8 plugin ID.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_remove_plugin(
    editor: *mut TeSettingsEditor,
    id: *const c_char,
) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let Some(editor) = (unsafe { editor.as_mut() }) else {
        return false;
    };
    // SAFETY: guaranteed by the caller contract above.
    let Some(id) = (unsafe { c_text(id) }) else {
        editor.plugin_error = to_c_string("外掛 ID 不正確");
        return false;
    };
    let Some(ime_dir) = editor.path.as_deref().and_then(Path::parent) else {
        editor.plugin_error = to_c_string("找不到設定資料夾");
        return false;
    };
    match plugins::remove(ime_dir, id) {
        Ok(true) => {
            editor.settings.set_plugin_enabled(id, true);
            editor.plugin_error = CString::default();
            editor.plugins = plugins::list(ime_dir)
                .iter()
                .map(EditorPlugin::new)
                .collect();
            true
        }
        Ok(false) => {
            editor.plugin_error = to_c_string("找不到這個外掛");
            editor.plugins = plugins::list(ime_dir)
                .iter()
                .map(EditorPlugin::new)
                .collect();
            false
        }
        Err(error) => {
            editor.plugin_error = to_c_string(&error.to_string());
            false
        }
    }
}

/// Error message (Traditional Chinese UTF-8) from the last failed plugin inspect/install/remove
/// call, or `""` when the last call succeeded; NULL for NULL editor. Valid until the next call.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_plugin_error(
    editor: *const TeSettingsEditor,
) -> *const c_char {
    // SAFETY: guaranteed by the caller contract above.
    unsafe { editor.as_ref() }.map_or(std::ptr::null(), |editor| editor.plugin_error.as_ptr())
}

/// Returns the validated regular executable path of an installed `TE_PLUGIN_PROGRAM` plugin
/// with `id` (even when currently disabled in `disabled_plugins`), or NULL when `editor`/`id`
/// is NULL, unknown, a data pack, has a descriptor problem, or its executable is missing or a
/// symlink. Valid until the next plugin reload/install/remove call or until `editor` is freed.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`; `id` NULL or a
/// NUL-terminated UTF-8 plugin ID.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_plugin_program_path(
    editor: *const TeSettingsEditor,
    id: *const c_char,
) -> *const c_char {
    // SAFETY: guaranteed by the caller contract above.
    let (Some(editor), Some(id)) = (unsafe { editor.as_ref() }, unsafe { c_text(id) }) else {
        return std::ptr::null();
    };
    editor
        .plugins
        .iter()
        .find(|plugin| plugin.id == id && plugin.problem.is_none())
        .and_then(|plugin| plugin.program_path.as_ref())
        .map_or(std::ptr::null(), |path| path.as_ptr())
}

/// Turns plugin `id` on or off in the edited settings (`disabled_plugins`). A plugin that is
/// not installed keeps its place there. Returns false, changing nothing, for text that is not
/// a plugin ID or for NULL.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`; `id` NULL or a
/// NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_set_plugin_enabled(
    editor: *mut TeSettingsEditor,
    id: *const c_char,
    enabled: bool,
) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let (Some(editor), Some(id)) = (unsafe { editor.as_mut() }, unsafe { c_text(id) }) else {
        return false;
    };
    editor.settings.set_plugin_enabled(id, enabled)
}

/// One punctuation mark Smart mode types (docs/adr/0034-punctuation-width.md), as
/// `te_punctuation_mark` reports it. The strings are UTF-8 and static.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct TePunctuationMark {
    /// The character a US layout reports for the key, as `TeKeyEvent::codepoint` holds it
    /// (`<` for Shift+,); it names the mark to `te_settings_editor_*_punctuation_half_width`.
    pub key: u32,
    pub full_width: *const c_char,
    pub half_width: *const c_char,
    /// The keys pressed, as settings windows show them, e.g. "Shift＋,".
    pub typed: *const c_char,
}

/// `full_width`, `half_width` and `typed` of each mark, in `MARKS` order.
static MARK_TEXTS: OnceLock<Vec<[CString; 3]>> = OnceLock::new();

fn mark_texts() -> &'static [[CString; 3]] {
    MARK_TEXTS.get_or_init(|| {
        MARKS
            .iter()
            .map(|mark| {
                [
                    to_c_string(&mark.full_width.to_string()),
                    to_c_string(&mark.half_width.to_string()),
                    to_c_string(mark.typed),
                ]
            })
            .collect()
    })
}

/// Number of punctuation marks, for settings windows that list them.
#[unsafe(no_mangle)]
pub extern "C" fn te_punctuation_mark_count() -> usize {
    MARKS.len()
}

/// Fills `mark` with mark `index` (from 0, in the order settings windows list them). Returns
/// false, leaving `mark` as it was, when `index` is not below `te_punctuation_mark_count` or
/// for NULL.
///
/// # Safety
/// `mark` must be NULL or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_punctuation_mark(index: usize, mark: *mut TePunctuationMark) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let (Some(out), Some(found), Some(texts)) = (
        unsafe { mark.as_mut() },
        MARKS.get(index),
        mark_texts().get(index),
    ) else {
        return false;
    };
    *out = TePunctuationMark {
        key: u32::from(found.key),
        full_width: texts[0].as_ptr(),
        half_width: texts[1].as_ptr(),
        typed: texts[2].as_ptr(),
    };
    true
}

/// Whether the edited settings keep the mark of `key` (a `TePunctuationMark::key`) half-width
/// while punctuation is full-width (`half_width_punctuation`). False for any other value and
/// for NULL.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_punctuation_half_width(
    editor: *const TeSettingsEditor,
    key: u32,
) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let Some(editor) = (unsafe { editor.as_ref() }) else {
        return false;
    };
    char::from_u32(key).is_some_and(|key| editor.settings.half_width_punctuation.contains(key))
}

/// Number of punctuation marks active for the edited settings (`zhuyin_layout`,
/// `punctuation_preset`, and `punct.*`); 0 for NULL.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_punctuation_mark_count(
    editor: *const TeSettingsEditor,
) -> usize {
    // SAFETY: guaranteed by the caller contract above.
    unsafe { editor.as_ref() }.map_or(0, |editor| editor.marks.len())
}

/// Fills `mark` with active mark `index` of the edited settings (from 0). Returned strings are
/// valid until the next editor mutation or `te_settings_editor_free`. Returns false, leaving
/// `mark` as it was, when `index` is not below `te_settings_editor_punctuation_mark_count` or for
/// NULL.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`; `mark` NULL or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_punctuation_mark(
    editor: *const TeSettingsEditor,
    index: usize,
    mark: *mut TePunctuationMark,
) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let (Some(editor), Some(out)) = (unsafe { editor.as_ref() }, unsafe { mark.as_mut() }) else {
        return false;
    };
    let Some(found) = editor.marks.get(index) else {
        return false;
    };
    *out = TePunctuationMark {
        key: found.key,
        full_width: found.full_width.as_ptr(),
        half_width: found.half_width.as_ptr(),
        typed: found.typed.as_ptr(),
    };
    true
}

/// Keeps the mark of `key` (a `TePunctuationMark::key`) half-width, or not, in the edited
/// settings. Returns false, changing nothing, for a value that is not an active mark's key or
/// for NULL.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_set_punctuation_half_width(
    editor: *mut TeSettingsEditor,
    key: u32,
    half_width: bool,
) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let Some(editor) = (unsafe { editor.as_mut() }) else {
        return false;
    };
    let Some(key) =
        char::from_u32(key).filter(|&key| editor.settings.punctuation_map().mark(key).is_some())
    else {
        return false;
    };
    let marks = &mut editor.settings.half_width_punctuation;
    *marks = marks.with(key, half_width);
    true
}

/// One action keys can be bound to, as `te_action` reports it. The strings are UTF-8 and
/// static.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct TeAction {
    /// The setting's name, e.g. "key.cand.page_next": `te_settings_editor_get` and
    /// `te_settings_editor_set` read and write its keys as the settings file does.
    pub name: *const c_char,
    /// What it does, in the words of the settings windows (Traditional Chinese).
    pub label: *const c_char,
    /// `TE_CONTEXT_*`.
    pub context: u32,
    /// Whether it needs at least one key (docs/adr/0035-keymap-actions-and-presets.md
    /// decision 7).
    pub required: bool,
}

/// One built-in set of keys, a value of the `preset` setting. The strings are UTF-8 and static.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct TePreset {
    pub name: *const c_char,
    pub label: *const c_char,
}

/// One built-in 41-key Zhuyin layout, a value of the `zhuyin_layout` setting. The strings are
/// UTF-8 and static.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct TeZhuyinLayout {
    pub name: *const c_char,
    pub label: *const c_char,
}

/// One built-in Smart-mode punctuation preset, a value of the `punctuation_preset` setting. The
/// strings are UTF-8 and static.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct TePunctuationPreset {
    pub name: *const c_char,
    pub label: *const c_char,
}

/// `name` and `label` of each action, in table order.
static ACTION_TEXTS: OnceLock<Vec<[CString; 2]>> = OnceLock::new();
/// `name` and `label` of each preset.
static PRESET_TEXTS: OnceLock<Vec<[CString; 2]>> = OnceLock::new();
/// `name` and `label` of each built-in Zhuyin layout.
static ZHUYIN_LAYOUT_TEXTS: OnceLock<Vec<[CString; 2]>> = OnceLock::new();
/// `name` and `label` of each built-in punctuation preset.
static PUNCTUATION_PRESET_TEXTS: OnceLock<Vec<[CString; 2]>> = OnceLock::new();

fn action_texts() -> &'static [[CString; 2]] {
    ACTION_TEXTS.get_or_init(|| {
        Action::ALL
            .iter()
            .map(|action| [to_c_string(action.name()), to_c_string(action.label())])
            .collect()
    })
}

fn action_name(action: Action) -> *const c_char {
    action_texts()[action as usize][0].as_ptr()
}

/// Number of actions keys can be bound to.
#[unsafe(no_mangle)]
pub extern "C" fn te_action_count() -> usize {
    Action::ALL.len()
}

/// Fills `action` with action `index` (from 0, in the order settings windows list them).
/// Returns false, leaving `action` as it was, when `index` is not below `te_action_count` or
/// for NULL.
///
/// # Safety
/// `action` must be NULL or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_action(index: usize, action: *mut TeAction) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let (Some(out), Some(found), Some(texts)) = (
        unsafe { action.as_mut() },
        Action::ALL.get(index),
        action_texts().get(index),
    ) else {
        return false;
    };
    *out = TeAction {
        name: texts[0].as_ptr(),
        label: texts[1].as_ptr(),
        context: match found.context() {
            Context::Global => TE_CONTEXT_GLOBAL,
            Context::Composing => TE_CONTEXT_COMPOSING,
            Context::Candidates => TE_CONTEXT_CANDIDATES,
        },
        required: found.required(),
    };
    true
}

/// Number of built-in sets of keys.
#[unsafe(no_mangle)]
pub extern "C" fn te_preset_count() -> usize {
    Preset::ALL.len()
}

/// Fills `preset` with preset `index` (from 0). Returns false, leaving
/// `preset` as it was, when `index` is not below `te_preset_count` or for NULL.
///
/// # Safety
/// `preset` must be NULL or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_preset(index: usize, preset: *mut TePreset) -> bool {
    let texts = PRESET_TEXTS.get_or_init(|| {
        Preset::ALL
            .iter()
            .map(|preset| [to_c_string(preset.name()), to_c_string(preset.label())])
            .collect()
    });
    // SAFETY: guaranteed by the caller contract above.
    let (Some(out), Some(texts)) = (unsafe { preset.as_mut() }, texts.get(index)) else {
        return false;
    };
    *out = TePreset {
        name: texts[0].as_ptr(),
        label: texts[1].as_ptr(),
    };
    true
}

/// Number of built-in 41-key Zhuyin layouts.
#[unsafe(no_mangle)]
pub extern "C" fn te_zhuyin_layout_count() -> usize {
    BuiltInLayout::ALL.len()
}

/// Fills `layout` with built-in Zhuyin layout `index` (from 0). Returns false, leaving `layout`
/// as it was, when `index` is not below `te_zhuyin_layout_count` or for NULL.
///
/// # Safety
/// `layout` must be NULL or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_zhuyin_layout(index: usize, layout: *mut TeZhuyinLayout) -> bool {
    let texts = ZHUYIN_LAYOUT_TEXTS.get_or_init(|| {
        BuiltInLayout::ALL
            .iter()
            .map(|layout| [to_c_string(layout.name()), to_c_string(layout.label())])
            .collect()
    });
    // SAFETY: guaranteed by the caller contract above.
    let (Some(out), Some(texts)) = (unsafe { layout.as_mut() }, texts.get(index)) else {
        return false;
    };
    *out = TeZhuyinLayout {
        name: texts[0].as_ptr(),
        label: texts[1].as_ptr(),
    };
    true
}

/// Number of built-in Smart-mode punctuation presets.
#[unsafe(no_mangle)]
pub extern "C" fn te_punctuation_preset_count() -> usize {
    PunctuationPreset::ALL.len()
}

/// Fills `preset` with punctuation preset `index` (from 0). Returns false, leaving `preset`
/// as it was, when `index` is not below `te_punctuation_preset_count` or for NULL.
///
/// # Safety
/// `preset` must be NULL or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_punctuation_preset(
    index: usize,
    preset: *mut TePunctuationPreset,
) -> bool {
    let texts = PUNCTUATION_PRESET_TEXTS.get_or_init(|| {
        PunctuationPreset::ALL
            .iter()
            .map(|preset| [to_c_string(preset.name()), to_c_string(preset.label())])
            .collect()
    });
    // SAFETY: guaranteed by the caller contract above.
    let (Some(out), Some(texts)) = (unsafe { preset.as_mut() }, texts.get(index)) else {
        return false;
    };
    *out = TePunctuationPreset {
        name: texts[0].as_ptr(),
        label: texts[1].as_ptr(),
    };
    true
}

/// Number of valid custom `.ini` layouts in `<dir>/keymaps/`; 0 for NULL.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_custom_layout_count(
    editor: *const TeSettingsEditor,
) -> usize {
    // SAFETY: guaranteed by the caller contract above.
    unsafe { editor.as_ref() }.map_or(0, |editor| editor.custom_layouts.len())
}

/// Name (stem, without `.ini`) of custom layout `index`; prepend `custom:` for `zhuyin_layout`.
/// Valid until the next editor mutation or `te_settings_editor_free`. NULL if out of bounds or
/// for NULL.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_custom_layout(
    editor: *const TeSettingsEditor,
    index: usize,
) -> *const c_char {
    // SAFETY: guaranteed by the caller contract above.
    unsafe { editor.as_ref() }
        .and_then(|editor| editor.custom_layouts.get(index))
        .map_or(std::ptr::null(), |name| name.as_ptr())
}

/// Number of recently seen non-generic applications in memory; 0 for NULL.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_recent_app_count(
    editor: *const TeSettingsEditor,
) -> usize {
    // SAFETY: guaranteed by the caller contract above.
    unsafe { editor.as_ref() }.map_or(0, |editor| editor.recent_apps.len())
}

/// Identifier of recently seen application `index` (UTF-8, valid until `te_settings_editor_free`).
/// NULL if out of bounds or for NULL.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_recent_app(
    editor: *const TeSettingsEditor,
    index: usize,
) -> *const c_char {
    // SAFETY: guaranteed by the caller contract above.
    unsafe { editor.as_ref() }
        .and_then(|editor| editor.recent_apps.get(index))
        .map_or(std::ptr::null(), |app| app.as_ptr())
}

/// One Code mode rule returned by `te_settings_editor_code_app`. Strings are valid until the
/// next editor mutation or `te_settings_editor_free`.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct TeCodeAppEntry {
    pub pattern: *const c_char,
    /// `""`, `"smart"`, or `"english"` when `!excluded`.
    pub entry: *const c_char,
    pub excluded: bool,
    pub builtin: bool,
}

/// Number of Code mode include/exclude rules on `editor`; 0 for NULL.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_code_app_count(
    editor: *const TeSettingsEditor,
) -> usize {
    // SAFETY: guaranteed by the caller contract above.
    unsafe { editor.as_ref() }.map_or(0, |editor| editor.code_apps.len())
}

/// Fills `*out` with Code mode rule `index`; returns false for NULL or out of bounds.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`; `out` must be NULL or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_code_app(
    editor: *const TeSettingsEditor,
    index: usize,
    out: *mut TeCodeAppEntry,
) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let (Some(editor), Some(out)) = (unsafe { editor.as_ref() }, unsafe { out.as_mut() }) else {
        return false;
    };
    let Some(item) = editor.code_apps.get(index) else {
        return false;
    };
    *out = TeCodeAppEntry {
        pattern: item.pattern.as_ptr(),
        entry: item.entry.as_ptr(),
        excluded: item.excluded,
        builtin: item.builtin,
    };
    true
}

/// Adds, updates, excludes, or removes an application rule (`TE_CODE_APP_PIN_*`) on `editor`.
/// Does not write to disk until `te_settings_editor_save`.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`; `app` must be NULL or
/// a NUL-terminated UTF-8 string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_set_code_app_rule(
    editor: *mut TeSettingsEditor,
    app: *const c_char,
    action: u32,
) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let Some(editor) = (unsafe { editor.as_mut() }) else {
        return false;
    };
    let Some(rule_action) = code_app_rule_action(action) else {
        return false;
    };
    if app.is_null() {
        return false;
    }
    // SAFETY: non-NULL `app` is NUL-terminated per the contract above.
    let raw = unsafe { CStr::from_ptr(app) }.to_string_lossy();
    let changed = editor.settings.apply_code_app_rule(&raw, rule_action);
    if changed {
        editor.sync_derived();
    }
    changed
}

/// Number of built-in IDE/editor/terminal patterns matched when `code_mode_auto_ide = on`.
#[unsafe(no_mangle)]
pub extern "C" fn te_builtin_ide_app_count() -> usize {
    BUILTIN_IDE_APPS.len()
}

/// Built-in IDE/editor/terminal pattern `index` (static UTF-8); NULL if out of bounds.
#[unsafe(no_mangle)]
pub extern "C" fn te_builtin_ide_app(index: usize) -> *const c_char {
    BUILTIN_IDE_CSTRS
        .get_or_init(|| BUILTIN_IDE_APPS.iter().map(|s| to_c_string(s)).collect())
        .get(index)
        .map_or(std::ptr::null(), |s| s.as_ptr())
}

/// Whether `app` matches any built-in IDE/editor/terminal pattern. Returns false for NULL.
///
/// # Safety
/// `app` must be NULL or a NUL-terminated UTF-8 string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_code_app_is_builtin(app: *const c_char) -> bool {
    if app.is_null() {
        return false;
    }
    // SAFETY: non-NULL `app` is NUL-terminated per the contract above.
    let raw = unsafe { CStr::from_ptr(app) }.to_string_lossy();
    matches_builtin_ide(&raw)
}

/// One thing a check found about a key, as `te_settings_editor_finding` reports it. The
/// strings are UTF-8 and valid until the next check or until the editor is freed.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct TeKeyFinding {
    /// The action's setting name (`TeAction::name`).
    pub action: *const c_char,
    /// The key as the settings file writes it; NULL when the action has no key at all.
    pub key: *const c_char,
    /// The key as settings windows show it; NULL with `key`.
    pub key_label: *const c_char,
    /// `TE_FINDING_*`.
    pub level: u32,
    /// The setting name of the other action that has the key, e.g. the one to take it from on a
    /// conflict; NULL when there is none.
    pub other: *const c_char,
    /// What to show beside the key (Traditional Chinese).
    pub description: *const c_char,
}

/// What importing a file would do. The strings are UTF-8 and valid until the next
/// `te_settings_editor_preview_import` with the editor or until it is freed.
#[repr(C)]
#[derive(Debug)]
pub struct TeImportPreview {
    /// A `TE_IMPORT_*` value.
    pub result: u32,
    /// `TE_IMPORT_ASK`: the question to ask; `TE_IMPORT_NOTHING`: that the settings are the
    /// same; `TE_IMPORT_REFUSED`: the reason. Never NULL.
    pub message: *const c_char,
    /// `TE_IMPORT_ASK`: what the import changes and skips, paragraphs a blank line apart; else
    /// NULL.
    pub detail: *const c_char,
}

/// What adding a key to an action would do.
#[repr(C)]
#[derive(Debug)]
pub struct TeKeyAdding {
    /// A `TE_ADDING_*` value.
    pub result: u32,
    /// `TE_ADDING_ASK`: the question to ask; `TE_ADDING_REFUSED`: the reason; else NULL.
    pub message: *const c_char,
    /// `TE_ADDING_ASK`: the warnings, one per line, or NULL when there are none; else NULL.
    pub detail: *const c_char,
}

/// One line of the settings file that was not used, as `te_settings_editor_problem` reports
/// it. The strings are UTF-8 and valid until the next `te_settings_editor_save`,
/// `te_settings_editor_reset_all` or `te_settings_editor_import`, or until the editor is freed;
/// they never hold the line's value (docs/architecture/logging.md).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct TeSettingsProblem {
    /// From 1; 0 for the whole file.
    pub line: usize,
    /// The setting's name as written, cut to 32 characters; empty when the line has none.
    pub key: *const c_char,
    /// `TE_PROBLEM_*`.
    pub kind: u32,
    /// What to show for the line (Traditional Chinese).
    pub description: *const c_char,
}

/// Checks the keys of every action in the edited settings for conflicts, keys the system takes
/// first and keys taken from elsewhere (docs/adr/0035-keymap-actions-and-presets.md decision 6),
/// worst first; read them with `te_settings_editor_finding`. Returns how many there are; 0 for
/// NULL.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_check_all(editor: *mut TeSettingsEditor) -> usize {
    // SAFETY: guaranteed by the caller contract above.
    let Some(editor) = (unsafe { editor.as_mut() }) else {
        return 0;
    };
    let findings = editor.settings.key_findings(editor.platform);
    editor.findings = findings
        .iter()
        .map(|finding| EditorFinding::new(finding, editor.platform))
        .collect();
    editor.findings.len()
}

/// Checks what action `name` (a `TeAction::name`) would have with `keys` in place of its own,
/// written as the settings file writes them ("ctrl+m, f2"; "none" or "" for no key), as when
/// the user records or removes a key; nothing is changed. Read the findings with
/// `te_settings_editor_finding`. Returns how many there are, or -1, leaving the last findings,
/// for an unknown name, keys that cannot be read, text that is not UTF-8, or NULL.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`; `name` and `keys`
/// NULL or NUL-terminated strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_check_keys(
    editor: *mut TeSettingsEditor,
    name: *const c_char,
    keys: *const c_char,
) -> isize {
    // SAFETY: guaranteed by the caller contract above.
    let (Some(editor), Some(name), Some(keys)) = (
        unsafe { editor.as_mut() },
        unsafe { c_text(name) },
        unsafe { c_text(keys) },
    ) else {
        return -1;
    };
    let (Some(action), Some(keys)) = (Action::named(name), keymap::parse_list(keys)) else {
        return -1;
    };
    let findings = editor.settings.check_keys(action, &keys, editor.platform);
    editor.findings = findings
        .iter()
        .map(|finding| EditorFinding::new(finding, editor.platform))
        .collect();
    editor.findings.len() as isize
}

/// Fills `finding` with finding `index` of the last check. Returns false, leaving `finding` as
/// it was, when `index` is not below the count the check returned or for NULL.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`; `finding` NULL or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_finding(
    editor: *const TeSettingsEditor,
    index: usize,
    finding: *mut TeKeyFinding,
) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let (Some(editor), Some(out)) = (unsafe { editor.as_ref() }, unsafe { finding.as_mut() })
    else {
        return false;
    };
    let Some(found) = editor.findings.get(index) else {
        return false;
    };
    let text = |text: &Option<CString>| text.as_ref().map_or(std::ptr::null(), |t| t.as_ptr());
    *out = TeKeyFinding {
        action: action_name(found.action),
        key: text(&found.key),
        key_label: text(&found.label),
        level: found.level,
        other: found.other.map_or(std::ptr::null(), action_name),
        description: found.description.as_ptr(),
    };
    true
}

/// `keys`, written as the settings file writes them ("ctrl+shift+period, f2"), as this
/// platform's settings window shows them: "Ctrl＋Shift＋.、F2" on Windows, "⌃⇧.、F2" on
/// macOS, "無" for no key. NULL for keys that cannot be read, text that is not UTF-8, or
/// NULL. Valid until the next call with this editor.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`; `keys` NULL or a
/// NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_key_label(
    editor: *mut TeSettingsEditor,
    keys: *const c_char,
) -> *const c_char {
    // SAFETY: guaranteed by the caller contract above.
    let (Some(editor), Some(keys)) = (unsafe { editor.as_mut() }, unsafe { c_text(keys) }) else {
        return std::ptr::null();
    };
    let Some(keys) = keymap::parse_list(keys) else {
        return std::ptr::null();
    };
    editor.value = to_c_string(&keymap::list_label(&keys, editor.platform));
    editor.value.as_ptr()
}

/// Starts recording a shortcut: forgets the key last recorded and any modifier key held.
/// NULL is ignored.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_record_start(editor: *mut TeSettingsEditor) {
    // SAFETY: guaranteed by the caller contract above.
    if let Some(editor) = unsafe { editor.as_mut() } {
        editor.recorder = Recorder::default();
        editor.recorded = None;
    }
}

/// Feeds one key event to the recording, presses and releases alike, and returns a
/// `TE_RECORDED_*` value (docs/adr/0036-settings-tabs-and-shortcut-recording.md decision 3).
/// After `TE_RECORDED_KEY`, `te_settings_editor_recorded` gives the key. Returns
/// `TE_RECORDED_WAITING` for NULL.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_record_key(
    editor: *mut TeSettingsEditor,
    event: TeKeyEvent,
) -> u32 {
    // SAFETY: guaranteed by the caller contract above.
    let Some(editor) = (unsafe { editor.as_mut() }) else {
        return TE_RECORDED_WAITING;
    };
    editor.recorded = None;
    match editor.recorder.feed(event.to_core()) {
        Recorded::Waiting => TE_RECORDED_WAITING,
        Recorded::Key(key) => {
            editor.recorded = Some(to_c_string(&key.to_text()));
            TE_RECORDED_KEY
        }
        Recorded::Unnamed => TE_RECORDED_UNNAMED,
    }
}

/// The key of the last `te_settings_editor_record_key` when it returned `TE_RECORDED_KEY`, as
/// the settings file writes it ("ctrl+shift+period", "tap:shift_l"); else NULL. Valid until the
/// next `te_settings_editor_record_start` or `te_settings_editor_record_key` with this editor,
/// or until it is freed.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_recorded(
    editor: *const TeSettingsEditor,
) -> *const c_char {
    // SAFETY: guaranteed by the caller contract above.
    unsafe { editor.as_ref() }
        .and_then(|editor| editor.recorded.as_deref())
        .map_or(std::ptr::null(), CStr::as_ptr)
}

/// The action and the single key that `name` and `key` stand for.
///
/// # Safety
/// `name` and `key` must be NULL or NUL-terminated strings.
unsafe fn action_and_key(name: *const c_char, key: *const c_char) -> Option<(Action, KeyTrigger)> {
    // SAFETY: guaranteed by the caller contract above.
    let (name, key) = unsafe { (c_text(name)?, c_text(key)?) };
    Some((Action::named(name)?, KeyTrigger::parse(key)?))
}

/// Fills `adding` with what adding `key`, one key as the settings file writes it, to action
/// `name` would do, changing no setting. Returns false, leaving `adding` as it was, for an
/// unknown action, a key that cannot be read, text that is not UTF-8, or NULL. The strings of
/// `adding` are valid until the next `te_settings_editor_adding_key` with this editor, or until
/// it is freed.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`; `name` and `key` NULL
/// or NUL-terminated strings; `adding` NULL or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_adding_key(
    editor: *mut TeSettingsEditor,
    name: *const c_char,
    key: *const c_char,
    adding: *mut TeKeyAdding,
) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let (Some(editor), Some(out), Some((action, key))) = (
        unsafe { editor.as_mut() },
        unsafe { adding.as_mut() },
        unsafe { action_and_key(name, key) },
    ) else {
        return false;
    };
    let (result, message, detail) = match editor.settings.adding_key(action, key, editor.platform) {
        Adding::Nothing => (TE_ADDING_NOTHING, None, None),
        Adding::Add => (TE_ADDING_ADD, None, None),
        Adding::Ask {
            warnings, question, ..
        } => (
            TE_ADDING_ASK,
            Some(question),
            (!warnings.is_empty()).then(|| warnings.join("\n")),
        ),
        Adding::Refused(reason) => (TE_ADDING_REFUSED, Some(reason), None),
    };
    editor.adding_message = message.map(|text| to_c_string(&text));
    editor.adding_detail = detail.map(|text| to_c_string(&text));
    let pointer = |text: &Option<CString>| text.as_deref().map_or(std::ptr::null(), CStr::as_ptr);
    *out = TeKeyAdding {
        result,
        message: pointer(&editor.adding_message),
        detail: pointer(&editor.adding_detail),
    };
    true
}

/// Adds `key` to action `name` in the edited settings, taking it from the actions it has to
/// leave; the caller has asked the user when `te_settings_editor_adding_key` returned
/// `TE_ADDING_ASK`. Returns false, changing nothing, when the action already has the key, when
/// it cannot be added (`te_settings_editor_key_error` says why), for an unknown action or a key
/// that cannot be read, text that is not UTF-8, or NULL.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`; `name` and `key` NULL
/// or NUL-terminated strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_add_key(
    editor: *mut TeSettingsEditor,
    name: *const c_char,
    key: *const c_char,
) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let Some(editor) = (unsafe { editor.as_mut() }) else {
        return false;
    };
    editor.key_error = CString::default();
    // SAFETY: guaranteed by the caller contract above.
    let Some((action, key)) = (unsafe { action_and_key(name, key) }) else {
        return false;
    };
    let take_from = match editor.settings.adding_key(action, key, editor.platform) {
        Adding::Add => Vec::new(),
        Adding::Ask { take_from, .. } => take_from,
        Adding::Nothing => return false,
        Adding::Refused(reason) => {
            editor.key_error = to_c_string(&reason);
            return false;
        }
    };
    editor.settings.add_key(action, key, &take_from);
    editor.sync_derived();
    true
}

/// Removes `key` from action `name` in the edited settings, or every key of it when `key` is
/// NULL. Returns false, changing nothing, when the action does not have the key, when it may
/// not be removed (`te_settings_editor_key_error` says why), for an unknown action or a key
/// that cannot be read, text that is not UTF-8, or a NULL `editor` or `name`.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`; `name` and `key` NULL
/// or NUL-terminated strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_remove_key(
    editor: *mut TeSettingsEditor,
    name: *const c_char,
    key: *const c_char,
) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let Some(editor) = (unsafe { editor.as_mut() }) else {
        return false;
    };
    editor.key_error = CString::default();
    // SAFETY: guaranteed by the caller contract above.
    let Some(action) = (unsafe { c_text(name) }).and_then(Action::named) else {
        return false;
    };
    let key = if key.is_null() {
        None
    } else {
        // SAFETY: guaranteed by the caller contract above.
        let Some(key) = (unsafe { c_text(key) }).and_then(KeyTrigger::parse) else {
            return false;
        };
        // Removing a key the action lacks would write the preset's keys as the user's own.
        if !editor.settings.keymap().keys(action).contains(&key) {
            return false;
        }
        Some(key)
    };
    match editor.settings.remove_key(action, key) {
        Ok(()) => {
            editor.sync_derived();
            true
        }
        Err(reason) => {
            editor.key_error = to_c_string(&reason);
            false
        }
    }
}

/// Why the last `te_settings_editor_add_key` or `te_settings_editor_remove_key` returned false
/// (Traditional Chinese UTF-8), or `""` when there is no reason to show; NULL for NULL editor.
/// Valid until the next of those two calls, or until the editor is freed.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_key_error(
    editor: *const TeSettingsEditor,
) -> *const c_char {
    // SAFETY: guaranteed by the caller contract above.
    unsafe { editor.as_ref() }.map_or(std::ptr::null(), |editor| editor.key_error.as_ptr())
}

/// Key `index` (from 0) of action `name` in the edited settings, as the settings file writes
/// it; NULL past the last one, for an unknown action, text that is not UTF-8, or NULL. Valid
/// until the next call with this editor.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`; `name` NULL or a
/// NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_action_key(
    editor: *mut TeSettingsEditor,
    name: *const c_char,
    index: usize,
) -> *const c_char {
    // SAFETY: guaranteed by the caller contract above.
    let (Some(editor), Some(name)) = (unsafe { editor.as_mut() }, unsafe { c_text(name) }) else {
        return std::ptr::null();
    };
    let Some(key) = Action::named(name)
        .and_then(|action| editor.settings.keymap().keys(action).get(index).copied())
    else {
        return std::ptr::null();
    };
    editor.value = to_c_string(&key.to_text());
    editor.value.as_ptr()
}

/// Modifier tap `index` (from 0) that action `name` can be given, as the settings file writes
/// it, for a settings window to offer beside recording; NULL past the last one, for an action
/// that takes none or is unknown, text that is not UTF-8, or NULL. Valid until the next call
/// with this editor.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`; `name` NULL or a
/// NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_action_tap(
    editor: *mut TeSettingsEditor,
    name: *const c_char,
    index: usize,
) -> *const c_char {
    // SAFETY: guaranteed by the caller contract above.
    let (Some(editor), Some(name)) = (unsafe { editor.as_mut() }, unsafe { c_text(name) }) else {
        return std::ptr::null();
    };
    let Some(key) = Action::named(name).and_then(|action| action.taps().get(index).copied()) else {
        return std::ptr::null();
    };
    editor.value = to_c_string(&key.to_text());
    editor.value.as_ptr()
}

/// Whether the edited settings give action `name` keys of its own in place of the preset's,
/// so that `te_settings_editor_reset` would change them. False for an unknown action, text
/// that is not UTF-8, or NULL.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`; `name` NULL or a
/// NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_action_is_custom(
    editor: *const TeSettingsEditor,
    name: *const c_char,
) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let (Some(editor), Some(name)) = (unsafe { editor.as_ref() }, unsafe { c_text(name) }) else {
        return false;
    };
    Action::named(name).is_some_and(|action| editor.settings.keys.get(action).is_some())
}

/// Path of the file the user writes words of their own in: with readings, or English words with
/// `english`. Made with comments on how to write it when there is none, to be opened in an
/// editor. NULL when it cannot be made (the reason goes to the log) or for NULL. Valid until the
/// next call with this editor.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_custom_words_file(
    editor: *mut TeSettingsEditor,
    english: bool,
) -> *const c_char {
    // SAFETY: guaranteed by the caller contract above.
    let Some(editor) = (unsafe { editor.as_mut() }) else {
        return std::ptr::null();
    };
    let Some(dir) = editor.path.as_deref().and_then(Path::parent) else {
        return std::ptr::null();
    };
    let file = if english {
        CustomWordsFile::English
    } else {
        CustomWordsFile::Phrases
    };
    match file.made_in(dir) {
        Ok(path) => {
            editor.value = to_c_string(&path.to_string_lossy());
            editor.value.as_ptr()
        }
        Err(error) => {
            log::warn!(target: log_target::DICT, "custom words file not made: {}", error.kind());
            std::ptr::null()
        }
    }
}

/// What of the user's own words files is not read now, one line per file: which lines are not
/// written as they should be, or that a file is too large or not UTF-8. Empty when all is read.
/// NULL for NULL. Valid until the next call with this editor.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_custom_words_problems(
    editor: *mut TeSettingsEditor,
) -> *const c_char {
    // SAFETY: guaranteed by the caller contract above.
    let Some(editor) = (unsafe { editor.as_mut() }) else {
        return std::ptr::null();
    };
    let dir = editor.path.as_deref().and_then(Path::parent);
    let problems: Vec<String> = dir
        .map(|dir| {
            [CustomWordsFile::Phrases, CustomWordsFile::English]
                .into_iter()
                .filter_map(|file| file.problem(dir))
                .collect()
        })
        .unwrap_or_default();
    editor.value = to_c_string(&problems.join("\n"));
    editor.value.as_ptr()
}

/// Number of lines the settings file had that were not used, as the editor read it, last
/// saved it or reset it all; 0 for NULL.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_problem_count(
    editor: *const TeSettingsEditor,
) -> usize {
    // SAFETY: guaranteed by the caller contract above.
    unsafe { editor.as_ref() }.map_or(0, |editor| editor.problems.len())
}

/// Fills `problem` with problem `index` (from 0, in line order). Returns false, leaving
/// `problem` as it was, when `index` is not below `te_settings_editor_problem_count` or for
/// NULL.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`; `problem` NULL or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_problem(
    editor: *const TeSettingsEditor,
    index: usize,
    problem: *mut TeSettingsProblem,
) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let (Some(editor), Some(out)) = (unsafe { editor.as_ref() }, unsafe { problem.as_mut() })
    else {
        return false;
    };
    let Some(found) = editor.problems.get(index) else {
        return false;
    };
    *out = TeSettingsProblem {
        line: found.line,
        key: found.key.as_ptr(),
        kind: found.kind,
        description: found.description.as_ptr(),
    };
    true
}

/// Puts setting `name` back to its default in the edited settings, and the keys of an action
/// back to the preset's (docs/adr/0035-keymap-actions-and-presets.md decision 8); saving then
/// leaves the action's line as a comment. Returns false, changing nothing, for an unknown name,
/// text that is not UTF-8, or NULL.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`; `name` NULL or a
/// NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_reset(
    editor: *mut TeSettingsEditor,
    name: *const c_char,
) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let (Some(editor), Some(name)) = (unsafe { editor.as_mut() }, unsafe { c_text(name) }) else {
        return false;
    };
    if editor.settings.reset_value(name, editor.platform) {
        editor.sync_derived();
        true
    } else {
        false
    }
}

/// Puts the keys of every action and `candidate_select_keys` back to the preset's in the edited
/// settings; the other settings stay. Returns false for NULL.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_reset_keys(editor: *mut TeSettingsEditor) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let Some(editor) = (unsafe { editor.as_mut() }) else {
        return false;
    };
    editor.settings.reset_keys();
    true
}

/// Replaces the settings file at once with one of every default, after copying it to
/// `settings.ini.bak` beside it; custom and learned words stay. The editor then holds the
/// defaults, edits not saved included. Input contexts apply it at their next
/// `te_settings_refresh`. Returns false when there is no settings folder, the file could not be
/// written (the reason goes to the log), or for NULL.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_reset_all(editor: *mut TeSettingsEditor) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let Some(editor) = (unsafe { editor.as_mut() }) else {
        return false;
    };
    let Some(path) = &editor.path else {
        return false;
    };
    match settings::reset_all(path, editor.platform, |_| {}) {
        Ok(defaults) => {
            editor.settings = defaults.clone();
            editor.base = defaults;
            editor.problems.clear();
            editor.sync_derived();
            true
        }
        Err(error) => {
            log::warn!(target: log_target::CONFIG, "settings file not reset: {}", error.kind());
            false
        }
    }
}

/// The edited settings, edits not saved included, as the text of an export for the caller to
/// write to a file (docs/adr/0036-settings-tabs-and-shortcut-recording.md decision 7). `scope`
/// is a `TE_EXPORT_*` value; `with_plugins` adds which plugins are turned off. NULL for an
/// unknown scope or NULL. Valid until the next export with this editor or until it is freed.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_export(
    editor: *mut TeSettingsEditor,
    scope: u32,
    with_plugins: bool,
) -> *const c_char {
    // SAFETY: guaranteed by the caller contract above.
    let Some(editor) = (unsafe { editor.as_mut() }) else {
        return std::ptr::null();
    };
    let only_keys = match scope {
        TE_EXPORT_ALL => false,
        TE_EXPORT_KEYS => true,
        _ => return std::ptr::null(),
    };
    let sections = settings::export_sections(only_keys, with_plugins);
    let text = editor.settings.export(&sections, editor.platform);
    editor.export_text.insert(to_c_string(&text)).as_ptr()
}

/// Reads the file at `path` and fills `preview` with what importing it would do to the settings
/// as read or last saved: importing works on the file, so edits not saved are not part of it.
/// Changes no setting. Returns false, leaving `preview` as it was, for text that is not UTF-8
/// or NULL.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`; `path` NULL or a
/// NUL-terminated string; `preview` NULL or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_preview_import(
    editor: *mut TeSettingsEditor,
    path: *const c_char,
    preview: *mut TeImportPreview,
) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let (Some(editor), Some(path), Some(out)) = (
        unsafe { editor.as_mut() },
        unsafe { c_text(path) },
        unsafe { preview.as_mut() },
    ) else {
        return false;
    };
    let path = Path::new(path);
    editor.import_text = None;
    let read = settings::read_import(path)
        .map_err(|error| {
            match error
                .get_ref()
                .and_then(|inner| inner.downcast_ref::<settings::ImportError>())
            {
                Some(refused) => refused.describe(),
                None => {
                    log::warn!(target: log_target::CONFIG, "import file not read: {}", error.kind());
                    "無法讀取檔案"
                }
            }
        })
        .and_then(|text| {
            settings::preview_import(&editor.base, &text, editor.platform)
                .map(|found| (text, found))
                .map_err(settings::ImportError::describe)
        });
    let (result, message, detail) = match read {
        Ok((_, found)) if found.changed.is_empty() => {
            (TE_IMPORT_NOTHING, "和目前的設定相同".to_owned(), None)
        }
        Ok((text, found)) => {
            editor.import_text = Some(text);
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            (
                TE_IMPORT_ASK,
                settings::import_question(&name),
                Some(found.summary(editor.platform)),
            )
        }
        Err(reason) => (TE_IMPORT_REFUSED, reason.to_owned(), None),
    };
    let message = editor.import_message.insert(to_c_string(&message)).as_ptr();
    editor.import_detail = detail.map(|text| to_c_string(&text));
    *out = TeImportPreview {
        result,
        message,
        detail: editor
            .import_detail
            .as_deref()
            .map_or(std::ptr::null(), CStr::as_ptr),
    };
    true
}

/// Imports the file `te_settings_editor_preview_import` last asked about, as it was then, into
/// the settings file, after copying that to `settings.ini.bak` beside it; lines the import does
/// not change stay. The editor then holds what the file holds, edits not saved dropped. Input
/// contexts apply it at their next `te_settings_refresh`. Returns false when the last preview
/// was not `TE_IMPORT_ASK` or has been imported, there is no settings folder, the file could not
/// be written (the reason goes to the log; the call can be repeated), or for NULL.
///
/// # Safety
/// `editor` must be NULL or a live pointer from `te_settings_editor_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_settings_editor_import(editor: *mut TeSettingsEditor) -> bool {
    // SAFETY: guaranteed by the caller contract above.
    let Some(editor) = (unsafe { editor.as_mut() }) else {
        return false;
    };
    let (Some(path), Some(text)) = (&editor.path, &editor.import_text) else {
        return false;
    };
    match settings::import(path, text, editor.platform, |_| {}) {
        Ok(imported) => {
            editor.settings = imported.clone();
            editor.base = imported;
            editor.problems = EditorProblem::read(Some(path), editor.platform);
            editor.import_text = None;
            editor.sync_derived();
            true
        }
        Err(error) => {
            log::warn!(target: log_target::CONFIG, "settings not imported: {}", error.kind());
            false
        }
    }
}

/// Forgets every learned word in the te.ime folder; custom words and settings stay
/// (docs/adr/0026-forgetting-and-the-shared-folder.md). Other processes drop the words at
/// their next `te_settings_refresh`, this one at once. Returns how many words were forgotten,
/// or -1 when there is no settings folder or they could not be forgotten (the reason goes to
/// the log).
#[unsafe(no_mangle)]
pub extern "C" fn te_user_words_forget() -> i64 {
    let dir = with_settings(|file| file.path().and_then(Path::parent).map(Path::to_path_buf));
    let Some(dir) = dir else {
        return -1;
    };
    match user_dict::forget_learned(&dir, None) {
        Ok(forgotten) => {
            let user = USER.lock().unwrap_or_else(|e| e.into_inner()).clone();
            if let Some(user) = user {
                user.refresh();
            }
            i64::try_from(forgotten.words).unwrap_or(i64::MAX)
        }
        Err(error) => {
            log::warn!(target: log_target::DICT, "learned words not forgotten: {}", error.kind());
            -1
        }
    }
}

/// Receives core log records. `level` is a `TE_LOG_*` value, `target` a category such as
/// "te::engine". Messages never contain typed text. Strings are valid only during the call.
pub type TeLogCallback = Option<
    unsafe extern "C" fn(
        level: u32,
        target: *const c_char,
        message: *const c_char,
        user_data: *mut c_void,
    ),
>;

struct Sink {
    callback: unsafe extern "C" fn(u32, *const c_char, *const c_char, *mut c_void),
    user_data: usize,
}

static SINK: Mutex<Option<Sink>> = Mutex::new(None);

struct CallbackLogger;

static LOGGER: CallbackLogger = CallbackLogger;

impl Log for CallbackLogger {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.level() <= log::max_level()
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let Some((callback, user_data)) = SINK
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|sink| (sink.callback, sink.user_data))
        else {
            return;
        };
        let target = CString::new(record.target()).unwrap_or_default();
        let message = CString::new(record.args().to_string()).unwrap_or_default();
        let level = match record.level() {
            Level::Error => TE_LOG_ERROR,
            Level::Warn => TE_LOG_WARN,
            Level::Info => TE_LOG_INFO,
            Level::Debug => TE_LOG_DEBUG,
            Level::Trace => TE_LOG_TRACE,
        };
        // SAFETY: the frontend registered this callback with te_log_set_callback.
        unsafe {
            callback(
                level,
                target.as_ptr(),
                message.as_ptr(),
                user_data as *mut c_void,
            )
        };
    }

    fn flush(&self) {}
}

/// Routes core logs to `callback` up to `max_level` (a `TE_LOG_*` value). Pass a NULL
/// callback or `TE_LOG_OFF` to disable. Process-wide; call once at frontend start-up.
///
/// # Safety
/// `callback` must stay callable, and `user_data` valid for it, until replaced.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn te_log_set_callback(
    callback: TeLogCallback,
    user_data: *mut c_void,
    max_level: u32,
) {
    let _ = log::set_logger(&LOGGER);
    te_core::log_panics();
    let filter = match (callback.is_some(), max_level) {
        (false, _) | (_, TE_LOG_OFF) => LevelFilter::Off,
        (_, TE_LOG_ERROR) => LevelFilter::Error,
        (_, TE_LOG_WARN) => LevelFilter::Warn,
        (_, TE_LOG_INFO) => LevelFilter::Info,
        (_, TE_LOG_DEBUG) => LevelFilter::Debug,
        _ => LevelFilter::Trace,
    };
    *SINK.lock().unwrap_or_else(|e| e.into_inner()) = callback.map(|callback| Sink {
        callback,
        user_data: user_data as usize,
    });
    log::set_max_level(filter);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CStr;

    fn key(c: char) -> TeKeyEvent {
        TeKeyEvent {
            kind: TE_KEY_CHAR,
            codepoint: c as u32,
            modifiers: 0,
            released: false,
            time_ms: 0,
        }
    }

    fn shift(kind: u32, released: bool) -> TeKeyEvent {
        TeKeyEvent {
            kind,
            released,
            ..key('\0')
        }
    }

    fn shift_at(released: bool, time_ms: u32) -> TeKeyEvent {
        TeKeyEvent {
            time_ms,
            ..shift(TE_KEY_SHIFT_LEFT, released)
        }
    }

    fn special(kind: u32) -> TeKeyEvent {
        TeKeyEvent { kind, ..key('\0') }
    }

    /// Types `keys`, a space as the Space key.
    ///
    /// # Safety
    /// `engine` must be a live pointer from `te_engine_new`.
    unsafe fn type_keys(engine: *mut TeEngine, keys: &str) {
        for c in keys.chars() {
            let event = if c == ' ' {
                special(TE_KEY_SPACE)
            } else {
                key(c)
            };
            // SAFETY: guaranteed by the caller contract above.
            let handled = unsafe { te_engine_process_key(engine, event) };
            assert!(handled, "{c:?} of {keys:?}");
        }
    }

    fn read(ptr: *const c_char) -> Option<String> {
        if ptr.is_null() {
            return None;
        }
        // SAFETY: non-NULL pointers come from the engine and are read before the next mutating call.
        let text = unsafe { CStr::from_ptr(ptr) };
        Some(text.to_string_lossy().into_owned())
    }

    static SHARED_MODE: Mutex<()> = Mutex::new(());

    /// Tests that feed keys touch the process-wide mode and settings: run them one at a
    /// time, in Smart, with one mode for the process.
    fn exclusive_smart_mode() -> std::sync::MutexGuard<'static, ()> {
        let guard = SHARED_MODE.lock().unwrap_or_else(|e| e.into_inner());
        MODE.store(TE_MODE_SMART, Ordering::Relaxed);
        PUNCTUATION.store(TE_PUNCTUATION_FULL_WIDTH, Ordering::Relaxed);
        PUNCTUATION_SETTING.store(u32::MAX, Ordering::Relaxed);
        SCOPE.store(TE_MODE_SCOPE_GLOBAL, Ordering::Relaxed);
        DEFAULT_MODE.store(TE_MODE_SMART, Ordering::Relaxed);
        app_modes().clear();
        *code_tracker() = CodeModeTracker::new();
        guard
    }

    #[test]
    fn a_panic_drops_the_composition_and_lets_the_key_through() {
        let _mode = exclusive_smart_mode();
        let engine = te_engine_new();
        // SAFETY: `engine` is live until te_engine_free below.
        unsafe {
            type_keys(engine, "su3cl3");
            assert!(te_engine_process_key(engine, special(TE_KEY_DOWN)));
            assert!(te_engine_candidates_open(engine));

            (*engine).fail_next_sync = true;
            assert!(!te_engine_process_key(engine, special(TE_KEY_ENTER)));
            assert_eq!(read(te_engine_commit_text(engine)), None);
            assert_eq!(read(te_engine_preedit(engine)).as_deref(), Some(""));
            assert_eq!(te_engine_cursor(engine), 0);
            assert_eq!(read(te_engine_reading(engine)).as_deref(), Some(""));
            assert_eq!(read(te_engine_completion(engine)).as_deref(), Some(""));
            assert!(!te_engine_candidates_open(engine));
            assert!(!te_engine_flush(engine));

            type_keys(engine, "su3");
            assert_eq!(read(te_engine_preedit(engine)).as_deref(), Some("你"));
            assert!(te_engine_process_key(engine, special(TE_KEY_ENTER)));
            assert_eq!(read(te_engine_commit_text(engine)).as_deref(), Some("你"));

            // The mode is not part of the composition
            assert!(te_engine_set_mode(engine, TE_MODE_ENGLISH));
            (*engine).fail_next_sync = true;
            assert!(!te_engine_process_key(engine, key('a')));
            assert_eq!(te_engine_mode(engine), TE_MODE_ENGLISH);
            te_engine_free(engine);
        }
    }

    #[test]
    fn after_three_panics_every_key_belongs_to_the_application() {
        let _mode = exclusive_smart_mode();
        let engine = te_engine_new();
        let other = te_engine_new();
        // SAFETY: both engines are live until te_engine_free below.
        unsafe {
            for _ in 0..3 {
                type_keys(engine, "su3");
                (*engine).fail_next_sync = true;
                assert!(!te_engine_flush(engine));
                assert_eq!(read(te_engine_commit_text(engine)), None);
            }
            for c in "su3".chars() {
                assert!(!te_engine_process_key(engine, key(c)));
                assert_eq!(read(te_engine_preedit(engine)).as_deref(), Some(""));
            }
            type_keys(other, "su3");
            assert_eq!(read(te_engine_preedit(other)).as_deref(), Some("你"));
            te_engine_free(engine);
            te_engine_free(other);
        }
    }

    fn ctrl(c: char) -> TeKeyEvent {
        TeKeyEvent {
            modifiers: TE_MOD_CONTROL,
            ..key(c)
        }
    }

    /// Never the user's own file: the test points the shared settings at a file of its own.
    #[test]
    fn settings_file_applies_to_engines() {
        let _mode = exclusive_smart_mode();
        let dir = std::env::temp_dir().join(format!("te-capi-settings-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(settings::FILE_NAME);
        std::fs::write(
            &path,
            "ctrl_punctuation = on\nmode_scope = app\ndefault_mode = english\nfont_scale = 150\n",
        )
        .unwrap();
        *SETTINGS.lock().unwrap() = Some(SettingsFile::new(Some(path.clone()), Platform::Linux));
        assert!(te_settings_refresh());
        assert!(!te_settings_refresh());
        assert_eq!(te_settings_mode_scope(), TE_MODE_SCOPE_APP);
        assert_eq!(te_settings_default_mode(), TE_MODE_ENGLISH);
        assert_eq!(te_settings_font_scale(), 150);
        let engine = te_engine_new();
        // SAFETY: `engine` is live until te_engine_free below.
        unsafe {
            assert!(te_engine_apply_settings(engine));
            // Its own mode starts at the default, English
            assert_eq!(te_engine_mode(engine), TE_MODE_ENGLISH);
            assert!(te_engine_set_mode(engine, TE_MODE_SMART));
            assert!(te_engine_process_key(engine, ctrl(',')));
            assert_eq!(read(te_engine_commit_text(engine)).as_deref(), Some("，"));
            // Applying again keeps the mode
            assert!(te_engine_apply_settings(engine));
            assert_eq!(te_engine_mode(engine), TE_MODE_SMART);
            te_engine_free(engine);
            assert!(!te_engine_apply_settings(std::ptr::null_mut()));
        }
        *SETTINGS.lock().unwrap() = None;
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_dir(&dir).unwrap();
    }

    /// Never the user's own file: the test points the shared settings at a file of its own.
    #[test]
    fn candidate_labels_and_the_switch_notice_follow_the_settings() {
        let _mode = exclusive_smart_mode();
        let dir = std::env::temp_dir().join(format!("te-capi-labels-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(settings::FILE_NAME);
        std::fs::write(&path, "candidate_select_keys = asdf\nswitch_notice = off\n").unwrap();
        let engine = te_engine_new();
        // SAFETY: `engine` is live until te_engine_free below; NULL is allowed.
        unsafe {
            assert_eq!(te_engine_candidate_label(std::ptr::null(), 0), 0);
            assert!(te_engine_switch_notice(std::ptr::null()));
            assert!(te_engine_switch_notice(engine));
            type_keys(engine, "u4");
            assert!(te_engine_process_key(engine, special(TE_KEY_DOWN)));
            assert_eq!(te_engine_candidate_label(engine, 0), u32::from('1'));
            assert_eq!(te_engine_candidate_label(engine, 8), u32::from('9'));
            assert!(te_engine_process_key(engine, special(TE_KEY_ESCAPE)));
            assert_eq!(te_engine_candidate_label(engine, 0), 0);

            *SETTINGS.lock().unwrap() =
                Some(SettingsFile::new(Some(path.clone()), Platform::Linux));
            assert!(te_settings_refresh());
            assert!(te_engine_apply_settings(engine));
            assert!(!te_engine_switch_notice(engine));
            assert!(te_engine_process_key(engine, special(TE_KEY_DOWN)));
            assert_eq!(te_engine_candidate_count(engine), 4);
            let labels: Vec<u32> = (0..5)
                .map(|i| te_engine_candidate_label(engine, i))
                .collect();
            assert_eq!(labels, ['a', 's', 'd', 'f', '\0'].map(u32::from));
            let second = read(te_engine_candidate(engine, 1)).expect("a second candidate");
            assert!(te_engine_process_key(engine, key('s')));
            assert!(!te_engine_candidates_open(engine));
            assert_eq!(read(te_engine_preedit(engine)), Some(second));

            // A list that opened by itself shows no keys and no highlight until ↓
            std::fs::write(&path, "english_popup_auto = on\n").unwrap();
            *SETTINGS.lock().unwrap() =
                Some(SettingsFile::new(Some(path.clone()), Platform::Linux));
            assert!(te_settings_refresh());
            assert!(te_engine_apply_settings(engine));
            te_engine_reset(engine);
            type_keys(engine, "hello");
            let count = te_engine_candidate_count(engine);
            assert!(count > 0);
            assert_eq!(te_engine_candidate_label(engine, 0), 0);
            assert_eq!(te_engine_candidate_highlighted(engine), count);
            assert!(te_engine_process_key(engine, special(TE_KEY_DOWN)));
            assert_eq!(te_engine_candidate_label(engine, 0), u32::from('1'));
            assert_eq!(te_engine_candidate_highlighted(engine), 0);
            te_engine_free(engine);
        }
        *SETTINGS.lock().unwrap() = None;
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_dir(&dir).unwrap();
    }

    /// Never the user's own file: the test points the shared settings at a file of its own.
    #[test]
    fn the_punctuation_width_is_shared_and_saved_as_the_setting() {
        let _mode = exclusive_smart_mode();
        let dir = std::env::temp_dir().join(format!("te-capi-width-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(settings::FILE_NAME);
        std::fs::write(&path, "punctuation_toggle_key = ctrl+.\n").unwrap();
        *SETTINGS.lock().unwrap() = Some(SettingsFile::new(Some(path.clone()), Platform::Linux));
        let shifted = |c| TeKeyEvent {
            modifiers: TE_MOD_SHIFT,
            ..key(c)
        };
        let full_width_setting = || {
            let text = std::fs::read_to_string(&path).unwrap();
            Settings::parse(&text, Platform::Linux)
                .settings
                .chinese_punctuation
        };
        // SAFETY: both engines are live until te_engine_free below.
        unsafe {
            assert!(te_settings_refresh());
            let (one, two) = (te_engine_new(), te_engine_new());
            assert!(te_engine_apply_settings(one) && te_engine_apply_settings(two));
            assert_eq!(te_engine_punctuation(one), TE_PUNCTUATION_FULL_WIDTH);
            assert!(te_engine_process_key(one, ctrl('.')));
            assert_eq!(te_engine_punctuation(two), TE_PUNCTUATION_HALF_WIDTH);
            assert!(!full_width_setting());
            assert!(te_engine_process_key(two, shifted('<')));
            assert_eq!(read(te_engine_commit_text(two)).as_deref(), Some(","));
            // Focus elsewhere reads the file the key wrote
            assert!(te_settings_refresh());
            assert!(te_engine_apply_settings(two));
            assert_eq!(te_engine_punctuation(two), TE_PUNCTUATION_HALF_WIDTH);
            // A menu saves it too
            assert!(te_engine_set_punctuation(one, TE_PUNCTUATION_FULL_WIDTH));
            assert!(full_width_setting());
            assert!(te_engine_process_key(two, shifted('<')));
            assert_eq!(read(te_engine_commit_text(two)).as_deref(), Some("，"));
            // A setting changed elsewhere, e.g. in a settings window, sets the width
            std::fs::write(
                &path,
                "chinese_punctuation = off\npunctuation_toggle_key = ctrl+.\n",
            )
            .unwrap();
            te_settings_refresh();
            assert_eq!(te_engine_punctuation(one), TE_PUNCTUATION_HALF_WIDTH);
            // A file that cannot be written leaves the switch in memory only
            let blocked = dir.join("blocked");
            std::fs::write(&blocked, "").unwrap();
            *SETTINGS.lock().unwrap() = Some(SettingsFile::new(
                Some(blocked.join(settings::FILE_NAME)),
                Platform::Linux,
            ));
            te_settings_refresh();
            assert_eq!(te_engine_punctuation(one), TE_PUNCTUATION_FULL_WIDTH);
            assert!(te_engine_set_punctuation(one, TE_PUNCTUATION_HALF_WIDTH));
            te_settings_refresh();
            assert_eq!(te_engine_punctuation(two), TE_PUNCTUATION_HALF_WIDTH);
            assert!(!te_engine_set_punctuation(one, 7));
            assert!(!te_engine_set_punctuation(std::ptr::null_mut(), 0));
            assert_eq!(
                te_engine_punctuation(std::ptr::null()),
                TE_PUNCTUATION_FULL_WIDTH
            );
            te_engine_free(one);
            te_engine_free(two);
        }
        *SETTINGS.lock().unwrap() = None;
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A settings window open while the toggle key saves the width must not put the old width
    /// back (docs/adr/0034-punctuation-width.md).
    #[test]
    fn settings_windows_save_only_what_they_changed() {
        let _mode = exclusive_smart_mode();
        let dir = std::env::temp_dir().join(format!("te-capi-editor-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(settings::FILE_NAME);
        std::fs::write(&path, "font_scale = 125\n").unwrap();
        *SETTINGS.lock().unwrap() = Some(SettingsFile::new(Some(path.clone()), Platform::Linux));
        // SAFETY: the editor and the engine are live until they are freed below.
        unsafe {
            let editor = te_settings_editor_new();
            let engine = te_engine_new();
            assert!(te_engine_set_punctuation(engine, TE_PUNCTUATION_HALF_WIDTH));
            let width = c"chinese_punctuation".as_ptr();
            assert_eq!(
                read(te_settings_editor_get(editor, width)).as_deref(),
                Some("on")
            );
            assert!(te_settings_editor_set(
                editor,
                c"learning".as_ptr(),
                c"off".as_ptr()
            ));
            assert!(te_settings_editor_save(editor));
            let text = std::fs::read_to_string(&path).unwrap();
            let saved = Settings::parse(&text, Platform::Linux).settings;
            assert!(!saved.chinese_punctuation);
            assert!(!saved.learning);
            assert_eq!(saved.font_scale, 125);
            // The editor then holds what the file holds
            assert_eq!(
                read(te_settings_editor_get(editor, width)).as_deref(),
                Some("off")
            );
            te_engine_free(engine);
            te_settings_editor_free(editor);
        }
        *SETTINGS.lock().unwrap() = None;
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn settings_windows_list_marks_and_keep_them_half_width() {
        assert_eq!(te_punctuation_mark_count(), 14);
        let mut mark = TePunctuationMark {
            key: 0,
            full_width: std::ptr::null(),
            half_width: std::ptr::null(),
            typed: std::ptr::null(),
        };
        // SAFETY: `mark` is writable; the strings it gets are static.
        unsafe {
            assert!(te_punctuation_mark(0, &mut mark));
            assert_eq!(mark.key, u32::from('<'));
            assert_eq!(read(mark.full_width).as_deref(), Some("，"));
            assert_eq!(read(mark.half_width).as_deref(), Some(","));
            assert_eq!(read(mark.typed).as_deref(), Some("Shift＋,"));
            assert!(!te_punctuation_mark(14, &mut mark));
            assert!(!te_punctuation_mark(0, std::ptr::null_mut()));
            assert_eq!(mark.key, u32::from('<'));
        }
        let linux_defaults = Settings::defaults(Platform::Linux);
        let mut editor = TeSettingsEditor {
            path: None,
            platform: Platform::Linux,
            marks: TeSettingsEditor::rebuild_marks(&linux_defaults),
            custom_layouts: Vec::new(),
            recent_apps: Vec::new(),
            code_apps: Vec::new(),
            settings: linux_defaults.clone(),
            base: linux_defaults,
            plugins: Vec::new(),
            problems: Vec::new(),
            findings: Vec::new(),
            inspected_plugin: None,
            plugin_error: CString::default(),
            recorder: Recorder::default(),
            recorded: None,
            adding_message: None,
            adding_detail: None,
            key_error: CString::default(),
            export_text: None,
            import_text: None,
            import_message: None,
            import_detail: None,
            value: CString::default(),
        };
        let editor: *mut TeSettingsEditor = &mut editor;
        // SAFETY: `editor` points to a live editor for the whole block.
        unsafe {
            let paren = u32::from('(');
            assert!(!te_settings_editor_punctuation_half_width(editor, paren));
            assert!(te_settings_editor_set_punctuation_half_width(
                editor, paren, true
            ));
            assert!(te_settings_editor_set_punctuation_half_width(
                editor,
                u32::from('~'),
                true
            ));
            assert!(te_settings_editor_punctuation_half_width(editor, paren));
            let name = c"half_width_punctuation".as_ptr();
            assert_eq!(
                read(te_settings_editor_get(editor, name)).as_deref(),
                Some("（ ～")
            );
            assert!(te_settings_editor_set_punctuation_half_width(
                editor, paren, false
            ));
            assert_eq!(
                read(te_settings_editor_get(editor, name)).as_deref(),
                Some("～")
            );
            assert!(!te_settings_editor_set_punctuation_half_width(
                editor,
                u32::from('@'),
                true
            ));
            assert!(!te_settings_editor_set_punctuation_half_width(
                editor, 0xD800, true
            ));
            assert!(!te_settings_editor_punctuation_half_width(
                std::ptr::null(),
                paren
            ));
            let key = c"punctuation_toggle_key".as_ptr();
            assert_eq!(
                read(te_settings_editor_get(editor, key)).as_deref(),
                Some("")
            );
            assert!(te_settings_editor_set(editor, key, c"Ctrl+>".as_ptr()));
            assert_eq!(
                read(te_settings_editor_get(editor, key)).as_deref(),
                Some("ctrl+shift+.")
            );
            assert!(!te_settings_editor_set(editor, key, c".".as_ptr()));
        }
    }

    /// Never the user's own folder: the test points the settings and the user's words at a
    /// folder of its own.
    #[test]
    fn engines_learn_into_the_shared_user_words() {
        let _mode = exclusive_smart_mode();
        let dir = std::env::temp_dir().join(format!("te-capi-user-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let settings_path = dir.join(settings::FILE_NAME);
        struct ResetGlobals;
        impl Drop for ResetGlobals {
            fn drop(&mut self) {
                *USER.lock().unwrap_or_else(|e| e.into_inner()) = None;
                *SETTINGS.lock().unwrap_or_else(|e| e.into_inner()) = None;
            }
        }
        let _cleanup = ResetGlobals;
        *SETTINGS.lock().unwrap() = Some(SettingsFile::new(
            Some(settings_path.clone()),
            Platform::Linux,
        ));
        *USER.lock().unwrap() = Some(Arc::new(UserDictionary::open(&dir, true)));
        // SAFETY: every engine is live until its te_engine_free.
        unsafe {
            let engine = te_engine_new();
            type_keys(engine, "su3");
            assert_eq!(read(te_engine_preedit(engine)).as_deref(), Some("你"));
            assert!(te_engine_process_key(engine, special(TE_KEY_DOWN)));
            let chosen = read(te_engine_candidate(engine, 1)).expect("a second candidate");
            assert!(te_engine_choose_candidate(engine, 1));
            assert!(te_engine_process_key(engine, special(TE_KEY_ENTER)));
            assert_eq!(read(te_engine_commit_text(engine)), Some(chosen.clone()));
            te_engine_free(engine);

            let other = te_engine_new();
            type_keys(other, "su3");
            assert_eq!(read(te_engine_preedit(other)), Some(chosen.clone()));
            te_engine_reset(other);

            // Custom words and the learning setting are read again on focus
            std::fs::write(dir.join("user-phrases.txt"), "伊班\tㄧ ㄅㄢ\n").unwrap();
            std::fs::write(&settings_path, "learning = off\n").unwrap();
            assert!(te_settings_refresh());
            assert!(te_engine_apply_settings(other));
            type_keys(other, "u 10 ");
            assert_eq!(read(te_engine_preedit(other)).as_deref(), Some("伊班"));
            te_engine_reset(other);
            type_keys(other, "su3");
            assert!(te_engine_process_key(other, special(TE_KEY_DOWN)));
            // The learned word comes first; the dictionary's first follows it
            assert_eq!(read(te_engine_candidate(other, 1)).as_deref(), Some("你"));
            assert!(te_engine_choose_candidate(other, 1));
            assert!(te_engine_process_key(other, special(TE_KEY_ENTER)));
            type_keys(other, "su3");
            assert_eq!(read(te_engine_preedit(other)), Some(chosen));
            te_engine_reset(other);

            // A data pack fills in a reading the dictionary has no word for, until turned off
            let pack = dir.join("plugins").join("doubles");
            std::fs::create_dir_all(&pack).unwrap();
            std::fs::write(
                pack.join("plugin.ini"),
                "id = doubles\nname = d\nversion = 1\nkind = data\nlicense = CC0-1.0\n\
                 phrases = phrases.txt\n",
            )
            .unwrap();
            std::fs::write(pack.join("phrases.txt"), "塔塔\tㄊㄚ ㄊㄚ\n").unwrap();
            assert!(!te_settings_refresh());
            type_keys(other, "w8 w8 ");
            assert_eq!(read(te_engine_preedit(other)).as_deref(), Some("塔塔"));
            te_engine_reset(other);
            std::fs::write(
                &settings_path,
                "learning = off\ndisabled_plugins = doubles\n",
            )
            .unwrap();
            assert!(te_settings_refresh());
            type_keys(other, "w8 w8 ");
            assert_ne!(read(te_engine_preedit(other)).as_deref(), Some("塔塔"));
            te_engine_free(other);
        }
        let journals = std::fs::read_dir(dir.join("learned"))
            .unwrap()
            .filter(|e| {
                let name = e.as_ref().unwrap().file_name();
                name.to_string_lossy().starts_with("journal-")
            })
            .count();
        assert_eq!(journals, 1);
        *USER.lock().unwrap() = None;
        *SETTINGS.lock().unwrap() = None;
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn no_plugin() -> TePluginInfo {
        TePluginInfo {
            id: std::ptr::null(),
            name: std::ptr::null(),
            version: std::ptr::null(),
            license: std::ptr::null(),
            author: std::ptr::null(),
            homepage: std::ptr::null(),
            description: std::ptr::null(),
            problem: std::ptr::null(),
            kind: TE_PLUGIN_PROGRAM,
            enabled: true,
        }
    }

    #[test]
    fn the_settings_editor_changes_and_saves_the_file() {
        let _mode = exclusive_smart_mode();
        let dir = std::env::temp_dir().join(format!("te-capi-editor-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let pack = dir.join("plugins").join("places");
        std::fs::create_dir_all(&pack).unwrap();
        std::fs::write(
            pack.join("plugin.ini"),
            "id = places\nname = 地名\nversion = 1.2\nkind = data\nlicense = CC0-1.0\n\
             author = 測試作者\nhomepage = https://example.com/places\n\
             description = 台灣常見地名\nphrases = phrases.txt\n",
        )
        .unwrap();
        std::fs::create_dir_all(dir.join("plugins").join("broken")).unwrap();
        let path = dir.join(settings::FILE_NAME);
        std::fs::write(&path, "# mine\nshift_toggle = left # only left\nzoom = 2\n").unwrap();
        *SETTINGS.lock().unwrap() = Some(SettingsFile::new(Some(path.clone()), Platform::MacOs));
        // SAFETY: the editor is live until te_settings_editor_free; names are C strings.
        unsafe {
            let editor = te_settings_editor_new();
            let get = |name: &CStr| read(te_settings_editor_get(editor, name.as_ptr()));
            assert_eq!(get(c"shift_toggle").as_deref(), Some("left"));
            assert_eq!(get(c"caps_lock").as_deref(), Some("lower"));
            assert_eq!(get(c"zoom"), None);
            for (english, name) in [(false, "user-phrases.txt"), (true, "user-english.txt")] {
                let made = read(te_settings_editor_custom_words_file(editor, english));
                assert_eq!(made.as_deref(), dir.join(name).to_str());
            }
            let problems = || read(te_settings_editor_custom_words_problems(editor));
            assert_eq!(problems().as_deref(), Some(""));
            std::fs::write(dir.join("user-phrases.txt"), "伊班 ㄧ ㄅㄢ\n").unwrap();
            std::fs::write(dir.join("user-english.txt"), "ok\na b\n").unwrap();
            assert_eq!(
                problems().as_deref(),
                Some("user-phrases.txt 第 1 行格式不正確\nuser-english.txt 第 2 行格式不正確")
            );
            let applies = |name: &CStr| te_settings_editor_applies(editor, name.as_ptr());
            assert!(applies(c"bare_initial"));
            assert!(applies(c"zoom"));
            assert!(te_settings_editor_applies(editor, std::ptr::null()));
            for (value, expected) in [(c"off", false), (c"on", true)] {
                assert!(te_settings_editor_set(
                    editor,
                    c"smart_english".as_ptr(),
                    value.as_ptr()
                ));
                assert_eq!(applies(c"bare_initial"), expected);
            }
            assert!(te_settings_editor_set(
                editor,
                c"font_scale".as_ptr(),
                c"150".as_ptr()
            ));
            assert!(!te_settings_editor_set(
                editor,
                c"font_scale".as_ptr(),
                c"999".as_ptr()
            ));
            assert!(!te_settings_editor_set(
                editor,
                c"zoom".as_ptr(),
                c"1".as_ptr()
            ));
            assert!(!te_settings_editor_set(
                editor,
                std::ptr::null(),
                c"1".as_ptr()
            ));
            assert_eq!(get(c"font_scale").as_deref(), Some("150"));

            assert_eq!(te_settings_editor_plugin_count(editor), 2);
            let mut info = no_plugin();
            assert!(te_settings_editor_plugin(editor, 0, &mut info));
            assert_eq!(read(info.id).as_deref(), Some("broken"));
            assert_eq!(read(info.name).as_deref(), Some(""));
            assert!(read(info.problem).is_some_and(|p| p.contains("plugin.ini")));
            assert!(!info.enabled);
            assert!(te_settings_editor_plugin(editor, 1, &mut info));
            assert_eq!(read(info.id).as_deref(), Some("places"));
            assert_eq!(read(info.name).as_deref(), Some("地名"));
            assert_eq!(read(info.version).as_deref(), Some("1.2"));
            assert_eq!(read(info.license).as_deref(), Some("CC0-1.0"));
            assert_eq!(read(info.author).as_deref(), Some("測試作者"));
            assert_eq!(
                read(info.homepage).as_deref(),
                Some("https://example.com/places")
            );
            assert_eq!(read(info.description).as_deref(), Some("台灣常見地名"));
            assert!(info.problem.is_null());
            assert_eq!(info.kind, TE_PLUGIN_DATA);
            assert!(info.enabled);
            assert!(!te_settings_editor_plugin(editor, 2, &mut info));
            assert_eq!(read(info.id).as_deref(), Some("places"));
            assert!(te_settings_editor_set_plugin_enabled(
                editor,
                c"places".as_ptr(),
                false
            ));
            assert!(!te_settings_editor_set_plugin_enabled(
                editor,
                c"a,b".as_ptr(),
                false
            ));
            assert!(te_settings_editor_plugin(editor, 1, &mut info));
            assert!(!info.enabled);

            // Nothing is written before saving
            te_settings_refresh();
            assert_eq!(te_settings_font_scale(), 100);
            assert!(te_settings_editor_save(editor));
            te_settings_editor_free(editor);
        }
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# mine\nshift_toggle = left # only left\nzoom = 2\n"));
        assert!(text.contains("\nfont_scale = 150\n"));
        assert!(text.contains("\ndisabled_plugins = places\n"));
        assert!(te_settings_refresh());
        assert_eq!(te_settings_font_scale(), 150);

        // SAFETY: NULL is allowed everywhere.
        unsafe {
            let null = std::ptr::null_mut();
            assert!(te_settings_editor_get(null, c"font_scale".as_ptr()).is_null());
            assert!(te_settings_editor_applies(null, c"font_scale".as_ptr()));
            assert!(te_settings_editor_custom_words_file(null, false).is_null());
            assert!(te_settings_editor_custom_words_problems(null).is_null());
            assert!(!te_settings_editor_set(
                null,
                c"font_scale".as_ptr(),
                c"150".as_ptr()
            ));
            assert!(!te_settings_editor_save(null));
            assert_eq!(te_settings_editor_plugin_count(null), 0);
            assert!(!te_settings_editor_plugin(null, 0, std::ptr::null_mut()));
            assert!(!te_settings_editor_set_plugin_enabled(
                null,
                c"places".as_ptr(),
                true
            ));
            te_settings_editor_free(null);
        }
        // Without a settings folder there is nothing to save to
        *SETTINGS.lock().unwrap() = Some(SettingsFile::new(None, Platform::MacOs));
        // SAFETY: the editor is live until te_settings_editor_free.
        unsafe {
            let editor = te_settings_editor_new();
            assert_eq!(te_settings_editor_plugin_count(editor), 0);
            assert!(!te_settings_editor_save(editor));
            te_settings_editor_free(editor);
        }
        assert_eq!(te_user_words_forget(), -1);
        *SETTINGS.lock().unwrap() = None;
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_settings_editor_inspects_installs_and_removes_plugins() {
        let _mode = exclusive_smart_mode();
        let dir = std::env::temp_dir().join(format!("te-capi-plugin-mgr-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let ime_dir = dir.join("ime");
        let src = dir.join("source-pack");
        std::fs::create_dir_all(&ime_dir).unwrap();
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(
            src.join("plugin.ini"),
            "format = 1\nid = tech\nname = 科技詞表\nversion = 1.0.0\nkind = data\n\
             license = CC0-1.0\nauthor = 維護者\ndescription = 科技英文詞\n\
             english_phrases = en.txt\n",
        )
        .unwrap();
        std::fs::write(src.join("en.txt"), "Kubernetes\nkubectl\n").unwrap();

        let path = ime_dir.join(settings::FILE_NAME);
        *SETTINGS.lock().unwrap() = Some(SettingsFile::new(Some(path.clone()), Platform::Linux));
        let src_c = CString::new(src.to_str().unwrap()).unwrap();
        // SAFETY: editor is live until te_settings_editor_free; pointers are valid C strings.
        unsafe {
            let editor = te_settings_editor_new();
            assert_eq!(te_settings_editor_plugin_count(editor), 0);

            let mut info = no_plugin();
            let mut exists = true;
            assert!(te_settings_editor_inspect_plugin_folder(
                editor,
                src_c.as_ptr(),
                &mut info,
                &mut exists
            ));
            assert!(!exists);
            assert_eq!(read(info.id).as_deref(), Some("tech"));
            assert_eq!(read(info.license).as_deref(), Some("CC0-1.0"));
            assert_eq!(read(info.author).as_deref(), Some("維護者"));
            assert_eq!(read(info.description).as_deref(), Some("科技英文詞"));

            assert_eq!(
                te_settings_editor_install_plugin_folder(editor, src_c.as_ptr(), false),
                TE_PLUGIN_INSTALL_OK
            );
            assert_eq!(te_settings_editor_plugin_count(editor), 1);

            // Inspect now reports already_installed = true; install without overwrite returns EXISTS.
            assert!(te_settings_editor_inspect_plugin_folder(
                editor,
                src_c.as_ptr(),
                &mut info,
                &mut exists
            ));
            assert!(exists);
            assert_eq!(
                te_settings_editor_install_plugin_folder(editor, src_c.as_ptr(), false),
                TE_PLUGIN_INSTALL_EXISTS
            );
            assert!(
                read(te_settings_editor_plugin_error(editor)).is_some_and(|e| e.contains("tech"))
            );
            assert_eq!(
                te_settings_editor_install_plugin_folder(editor, src_c.as_ptr(), true),
                TE_PLUGIN_INSTALL_OK
            );
            assert_eq!(
                read(te_settings_editor_plugin_error(editor)).as_deref(),
                Some("")
            );

            // Disable, then remove: remove clears disabled_plugins and refreshes list.
            assert!(te_settings_editor_set_plugin_enabled(
                editor,
                c"tech".as_ptr(),
                false
            ));
            assert!(te_settings_editor_remove_plugin(editor, c"tech".as_ptr()));
            assert_eq!(te_settings_editor_plugin_count(editor), 0);
            assert_eq!(
                read(te_settings_editor_get(editor, c"disabled_plugins".as_ptr())).as_deref(),
                Some("")
            );
            assert_eq!(te_settings_editor_reload_plugins(editor), 0);

            // Program plugin executable path check (NULL for missing executable or data packs).
            let prog_dir = ime_dir.join("plugins").join("sync");
            std::fs::create_dir_all(&prog_dir).unwrap();
            std::fs::write(
                prog_dir.join("plugin.ini"),
                "format = 1\nid = sync\nname = 同步\nversion = 1.0\nkind = program\n\
                 license = Apache-2.0\nprogram = te-sync\n",
            )
            .unwrap();
            assert_eq!(te_settings_editor_reload_plugins(editor), 1);
            assert!(te_settings_editor_plugin_program_path(editor, c"sync".as_ptr()).is_null());
            let bin_path = prog_dir.join("te-sync");
            std::fs::write(&bin_path, b"bin").unwrap();
            assert_eq!(te_settings_editor_reload_plugins(editor), 1);
            assert_eq!(
                read(te_settings_editor_plugin_program_path(
                    editor,
                    c"sync".as_ptr()
                ))
                .as_deref(),
                bin_path.to_str()
            );
            assert!(te_settings_editor_plugin_program_path(editor, c"tech".as_ptr()).is_null());
            assert!(te_settings_editor_remove_plugin(editor, c"sync".as_ptr()));

            // NULL safety
            let null = std::ptr::null_mut();
            assert!(te_settings_editor_plugin_program_path(null, c"sync".as_ptr()).is_null());
            assert!(te_settings_editor_plugin_program_path(editor, std::ptr::null()).is_null());
            assert_eq!(te_settings_editor_reload_plugins(null), 0);
            assert!(!te_settings_editor_inspect_plugin_folder(
                null,
                src_c.as_ptr(),
                &mut info,
                &mut exists
            ));
            assert_eq!(
                te_settings_editor_install_plugin_folder(null, src_c.as_ptr(), false),
                TE_PLUGIN_INSTALL_ERROR
            );
            assert!(!te_settings_editor_remove_plugin(null, c"tech".as_ptr()));
            assert!(te_settings_editor_plugin_error(null).is_null());

            te_settings_editor_free(editor);
        }
        *SETTINGS.lock().unwrap() = None;
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_settings_editor_records_adds_and_removes_keys() {
        let _mode = exclusive_smart_mode();
        let dir = std::env::temp_dir().join(format!("te-capi-keyedit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(settings::FILE_NAME);
        *SETTINGS.lock().unwrap() = Some(SettingsFile::new(Some(path.clone()), Platform::Windows));
        let held = |kind: u32, modifiers: u32, released: bool| TeKeyEvent {
            modifiers,
            released,
            ..special(kind)
        };
        // SAFETY: the editor is live until te_settings_editor_free; names are C strings and
        // `adding` is writable.
        unsafe {
            let editor = te_settings_editor_new();
            let recorded = || read(te_settings_editor_recorded(editor));
            let record = |event| te_settings_editor_record_key(editor, event);

            te_settings_editor_record_start(editor);
            assert_eq!(recorded(), None);
            let control = TE_MOD_CONTROL | TE_MOD_SHIFT;
            assert_eq!(
                record(held(TE_KEY_CONTROL_LEFT, TE_MOD_CONTROL, false)),
                TE_RECORDED_WAITING
            );
            assert_eq!(
                record(TeKeyEvent {
                    modifiers: control,
                    ..key('.')
                }),
                TE_RECORDED_KEY
            );
            let kept = te_settings_editor_recorded(editor);
            assert!(!te_settings_editor_get(editor, c"font_scale".as_ptr()).is_null());
            assert_eq!(read(kept).as_deref(), Some("ctrl+shift+period"));

            te_settings_editor_record_start(editor);
            assert_eq!(recorded(), None);
            assert_eq!(
                record(held(TE_KEY_SHIFT_LEFT, TE_MOD_SHIFT, false)),
                TE_RECORDED_WAITING
            );
            assert_eq!(record(held(TE_KEY_SHIFT_LEFT, 0, true)), TE_RECORDED_KEY);
            assert_eq!(recorded().as_deref(), Some("tap:shift_l"));

            te_settings_editor_record_start(editor);
            assert_eq!(record(special(TE_KEY_CAPS_LOCK)), TE_RECORDED_UNNAMED);
            assert_eq!(recorded(), None);

            let keys = |name: &CStr| {
                (0..)
                    .map_while(|index| {
                        read(te_settings_editor_action_key(editor, name.as_ptr(), index))
                    })
                    .collect::<Vec<_>>()
            };
            let custom = |name: &CStr| te_settings_editor_action_is_custom(editor, name.as_ptr());
            let adding = |name: &CStr, key: &CStr| {
                let mut adding = TeKeyAdding {
                    result: 99,
                    message: std::ptr::null(),
                    detail: std::ptr::null(),
                };
                assert!(te_settings_editor_adding_key(
                    editor,
                    name.as_ptr(),
                    key.as_ptr(),
                    &mut adding
                ));
                (adding.result, read(adding.message), read(adding.detail))
            };
            let add = |name: &CStr, key: &CStr| {
                te_settings_editor_add_key(editor, name.as_ptr(), key.as_ptr())
            };
            let remove = |name: &CStr, key: Option<&CStr>| {
                te_settings_editor_remove_key(
                    editor,
                    name.as_ptr(),
                    key.map_or(std::ptr::null(), CStr::as_ptr),
                )
            };
            let error = || read(te_settings_editor_key_error(editor)).unwrap();

            // Added at once
            assert_eq!(keys(c"key.comp.commit"), ["enter"]);
            assert!(!custom(c"key.comp.commit"));
            assert_eq!(
                adding(c"key.comp.commit", c"ctrl+m"),
                (TE_ADDING_ADD, None, None)
            );
            assert!(!custom(c"key.comp.commit"));
            assert!(add(c"key.comp.commit", c"ctrl+m"));
            assert_eq!(keys(c"key.comp.commit"), ["enter", "ctrl+m"]);
            assert!(custom(c"key.comp.commit"));
            assert!(te_settings_editor_reset(
                editor,
                c"key.comp.commit".as_ptr()
            ));
            assert!(!custom(c"key.comp.commit"));
            assert_eq!(keys(c"key.comp.commit"), ["enter"]);

            // Already there
            assert_eq!(
                adding(c"key.comp.commit", c"enter"),
                (TE_ADDING_NOTHING, None, None)
            );
            assert!(!add(c"key.comp.commit", c"enter"));
            assert_eq!(error(), "");
            assert!(!custom(c"key.comp.commit"));

            // Refused: a letter types while composing
            let (result, message, detail) = adding(c"key.comp.commit", c"a");
            assert_eq!(result, TE_ADDING_REFUSED);
            let reason = message.unwrap();
            assert!(!reason.is_empty());
            assert_eq!(detail, None);
            assert!(!add(c"key.comp.commit", c"a"));
            assert_eq!(error(), reason);
            assert!(!custom(c"key.comp.commit"));

            // Another action has the key: asked first, then taken from it
            let (result, message, _) = adding(c"key.cand.next", c"pagedown");
            assert_eq!(result, TE_ADDING_ASK);
            assert!(!message.unwrap().is_empty());
            assert_eq!(keys(c"key.cand.page_next"), ["space", "pagedown"]);
            assert!(add(c"key.cand.next", c"pagedown"));
            assert_eq!(error(), "");
            assert_eq!(keys(c"key.cand.next"), ["down", "right", "pagedown"]);
            assert_eq!(keys(c"key.cand.page_next"), ["space"]);

            // One key, then every key
            assert!(remove(c"key.cand.next", Some(c"right")));
            assert_eq!(keys(c"key.cand.next"), ["down", "pagedown"]);
            assert!(remove(c"key.comp.home", None));
            assert!(keys(c"key.comp.home").is_empty());
            assert!(custom(c"key.comp.home"));

            // A required action keeps a key
            assert!(!remove(c"key.comp.commit", Some(c"enter")));
            assert!(!error().is_empty());
            assert!(!remove(c"key.comp.commit", None));
            assert!(!error().is_empty());
            assert_eq!(keys(c"key.comp.commit"), ["enter"]);
            assert!(!custom(c"key.comp.commit"));

            // A key the action does not have
            assert!(!remove(c"key.comp.end", Some(c"f9")));
            assert_eq!(error(), "");
            assert!(!custom(c"key.comp.end"));

            let tap = |name: &CStr, index| {
                read(te_settings_editor_action_tap(editor, name.as_ptr(), index))
            };
            assert!(
                tap(c"key.global.toggle_mode", 0)
                    .unwrap()
                    .starts_with("tap:")
            );
            assert_eq!(tap(c"key.global.toggle_mode", usize::MAX), None);
            assert_eq!(tap(c"key.comp.commit", 0), None);

            // Names and keys nobody knows
            let mut untouched = TeKeyAdding {
                result: 99,
                message: std::ptr::null(),
                detail: std::ptr::null(),
            };
            for (name, key) in [
                (c"nope", c"f2"),
                (c"key.comp.commit", c"ctrl+nope"),
                (c"key.comp.commit", c"f2, f3"),
                (c"key.comp.commit", c"\xff"),
            ] {
                assert!(!te_settings_editor_adding_key(
                    editor,
                    name.as_ptr(),
                    key.as_ptr(),
                    &mut untouched
                ));
                assert!(!add(name, key));
                assert_eq!(error(), "");
                assert!(!remove(name, Some(key)));
                assert_eq!(error(), "");
            }
            assert_eq!(untouched.result, 99);
            assert!(!custom(c"nope"));
            assert!(keys(c"nope").is_empty());
            assert_eq!(tap(c"nope", 0), None);
            let null = std::ptr::null();
            assert!(!te_settings_editor_adding_key(
                editor,
                null,
                null,
                &mut untouched
            ));
            assert!(!te_settings_editor_adding_key(
                editor,
                c"key.comp.commit".as_ptr(),
                c"f2".as_ptr(),
                std::ptr::null_mut()
            ));
            assert!(!te_settings_editor_add_key(editor, null, null));
            assert!(!te_settings_editor_remove_key(editor, null, null));
            assert!(te_settings_editor_action_key(editor, null, 0).is_null());
            assert!(te_settings_editor_action_tap(editor, null, 0).is_null());
            assert!(!te_settings_editor_action_is_custom(editor, null));

            // The added key stays in the file
            assert!(add(c"key.comp.commit", c"ctrl+m"));
            assert!(te_settings_editor_save(editor));
            te_settings_editor_free(editor);
            let editor = te_settings_editor_new();
            assert_eq!(
                read(te_settings_editor_action_key(
                    editor,
                    c"key.comp.commit".as_ptr(),
                    1
                ))
                .as_deref(),
                Some("ctrl+m")
            );
            assert!(te_settings_editor_action_is_custom(
                editor,
                c"key.comp.commit".as_ptr()
            ));
            te_settings_editor_free(editor);
        }

        // SAFETY: NULL is allowed everywhere.
        unsafe {
            let editor = std::ptr::null_mut();
            let name = c"key.comp.commit".as_ptr();
            let mut adding = TeKeyAdding {
                result: 99,
                message: std::ptr::null(),
                detail: std::ptr::null(),
            };
            te_settings_editor_record_start(editor);
            assert_eq!(
                te_settings_editor_record_key(editor, key('a')),
                TE_RECORDED_WAITING
            );
            assert!(te_settings_editor_recorded(editor).is_null());
            assert!(!te_settings_editor_adding_key(
                editor,
                name,
                c"f2".as_ptr(),
                &mut adding
            ));
            assert!(!te_settings_editor_add_key(editor, name, c"f2".as_ptr()));
            assert!(!te_settings_editor_remove_key(
                editor,
                name,
                std::ptr::null()
            ));
            assert!(te_settings_editor_key_error(editor).is_null());
            assert!(te_settings_editor_action_key(editor, name, 0).is_null());
            assert!(te_settings_editor_action_tap(editor, name, 0).is_null());
            assert!(!te_settings_editor_action_is_custom(editor, name));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_settings_editor_lists_checks_labels_and_resets_keys() {
        let null = std::ptr::null();
        let mut action = TeAction {
            name: null,
            label: null,
            context: 99,
            required: false,
        };
        // SAFETY: `action` and `preset` are writable; NULL is allowed.
        unsafe {
            assert_eq!(te_action_count(), Action::ALL.len());
            assert!(te_action(0, &mut action));
            assert_eq!(read(action.name).as_deref(), Some("key.global.toggle_mode"));
            assert_eq!(action.context, TE_CONTEXT_GLOBAL);
            assert!(!action.required);
            let last = te_action_count() - 1;
            assert!(te_action(last, &mut action));
            assert_eq!(read(action.name).as_deref(), Some("key.cand.forget"));
            assert_eq!(read(action.label).as_deref(), Some("忘掉反白的詞"));
            assert_eq!(action.context, TE_CONTEXT_CANDIDATES);
            assert!(!te_action(last + 1, &mut action));
            assert!(!te_action(0, std::ptr::null_mut()));
            let mut preset = TePreset {
                name: null,
                label: null,
            };
            assert_eq!(te_preset_count(), 2);
            assert!(te_preset(0, &mut preset));
            assert_eq!(read(preset.name).as_deref(), Some("pc"));
            assert_eq!(read(preset.label).as_deref(), Some("PC"));
            assert!(te_preset(1, &mut preset));
            assert_eq!(read(preset.name).as_deref(), Some("mac"));
            assert_eq!(read(preset.label).as_deref(), Some("Mac"));
            assert!(!te_preset(2, &mut preset));
        }

        let _mode = exclusive_smart_mode();
        let dir = std::env::temp_dir().join(format!("te-capi-keys-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(settings::FILE_NAME);
        let original = "key.cand.page_next = minus\nfont_scale = 1000\nkey.comp.cancel = none\n";
        std::fs::write(&path, original).unwrap();
        *SETTINGS.lock().unwrap() = Some(SettingsFile::new(Some(path.clone()), Platform::Windows));
        let mut finding = TeKeyFinding {
            action: null,
            key: null,
            key_label: null,
            level: 99,
            other: null,
            description: null,
        };
        let mut problem = TeSettingsProblem {
            line: 99,
            key: null,
            kind: 99,
            description: null,
        };
        // SAFETY: the editor is live until te_settings_editor_free; names are C strings.
        unsafe {
            let editor = te_settings_editor_new();
            assert_eq!(te_settings_editor_problem_count(editor), 2);
            assert!(te_settings_editor_problem(editor, 0, &mut problem));
            assert_eq!(problem.line, 2);
            assert_eq!(read(problem.key).as_deref(), Some("font_scale"));
            assert_eq!(problem.kind, TE_PROBLEM_INVALID_VALUE);
            assert!(te_settings_editor_problem(editor, 1, &mut problem));
            assert_eq!(problem.line, 3);
            assert_eq!(problem.kind, TE_PROBLEM_REQUIRED_KEYS);
            assert_eq!(
                read(problem.description).as_deref(),
                Some("至少要有一個按鍵，已用預設")
            );
            assert!(!te_settings_editor_problem(editor, 2, &mut problem));

            let label = |keys: &CStr| read(te_settings_editor_key_label(editor, keys.as_ptr()));
            assert_eq!(
                label(c"ctrl+shift+period, f2").as_deref(),
                Some("Ctrl＋Shift＋.、F2")
            );
            assert_eq!(label(c"none").as_deref(), Some("無"));
            assert_eq!(label(c"ctrl+nope"), None);

            assert_eq!(te_settings_editor_check_all(editor), 1);
            assert!(te_settings_editor_finding(editor, 0, &mut finding));
            assert_eq!(read(finding.action).as_deref(), Some("key.cand.page_next"));
            assert_eq!(read(finding.key).as_deref(), Some("minus"));
            assert_eq!(read(finding.key_label).as_deref(), Some("-"));
            assert_eq!(finding.level, TE_FINDING_SHADOWED);
            assert!(finding.other.is_null());
            assert!(!te_settings_editor_finding(editor, 1, &mut finding));
            let check = |name: &CStr, keys: &CStr| {
                te_settings_editor_check_keys(editor, name.as_ptr(), keys.as_ptr())
            };
            assert_eq!(check(c"key.cand.cancel", c"escape, minus"), 2);
            assert!(te_settings_editor_finding(editor, 0, &mut finding));
            assert_eq!(read(finding.key).as_deref(), Some("minus"));
            assert_eq!(finding.level, TE_FINDING_CONFLICT);
            assert_eq!(read(finding.other).as_deref(), Some("key.cand.page_next"));
            assert_eq!(check(c"key.comp.commit", c"none"), 1);
            assert!(te_settings_editor_finding(editor, 0, &mut finding));
            assert!(finding.key.is_null() && finding.key_label.is_null());
            assert_eq!(finding.level, TE_FINDING_FORBIDDEN);
            assert_eq!(check(c"nope", c"f2"), -1);
            assert_eq!(check(c"key.comp.commit", c"ctrl+nope"), -1);
            assert_eq!(te_settings_editor_check_all(editor), 1);

            let get = |name: &CStr| read(te_settings_editor_get(editor, name.as_ptr()));
            assert!(te_settings_editor_reset(
                editor,
                c"key.cand.page_next".as_ptr()
            ));
            assert!(!te_settings_editor_reset(editor, c"nope".as_ptr()));
            assert_eq!(
                get(c"key.cand.page_next").as_deref(),
                Some("space, pagedown")
            );
            assert!(te_settings_editor_set(
                editor,
                c"candidate_select_keys".as_ptr(),
                c"asdf".as_ptr()
            ));
            assert!(te_settings_editor_reset_keys(editor));
            assert_eq!(get(c"candidate_select_keys").as_deref(), Some("123456789"));
            assert!(te_settings_editor_save(editor));
            // The lines nobody changed are still not used
            assert_eq!(te_settings_editor_problem_count(editor), 2);
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(text.starts_with("# key.cand.page_next = space, pagedown\n"));

            assert!(te_settings_editor_reset_all(editor));
            assert_eq!(te_settings_editor_problem_count(editor), 0);
            assert_eq!(get(c"font_scale").as_deref(), Some("100"));
            te_settings_editor_free(editor);
            let backup = path.with_extension(settings::BACKUP_EXTENSION);
            assert_eq!(std::fs::read_to_string(backup).unwrap(), text);
        }
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .starts_with("# te.ime 設定")
        );

        // SAFETY: NULL is allowed everywhere.
        unsafe {
            let editor = std::ptr::null_mut();
            assert_eq!(te_settings_editor_check_all(editor), 0);
            assert_eq!(
                te_settings_editor_check_keys(editor, c"key.comp.commit".as_ptr(), c"f2".as_ptr()),
                -1
            );
            assert!(!te_settings_editor_finding(editor, 0, &mut finding));
            assert!(te_settings_editor_key_label(editor, c"f2".as_ptr()).is_null());
            assert_eq!(te_settings_editor_problem_count(editor), 0);
            assert!(!te_settings_editor_problem(editor, 0, &mut problem));
            assert!(!te_settings_editor_reset(editor, c"font_scale".as_ptr()));
            assert!(!te_settings_editor_reset_keys(editor));
            assert!(!te_settings_editor_reset_all(editor));
        }
        *SETTINGS.lock().unwrap() = None;
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn settings_are_exported_and_imported() {
        let _mode = exclusive_smart_mode();
        let dir = std::env::temp_dir().join(format!("te-capi-transfer-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(settings::FILE_NAME);
        let original = "# my notes\nfont_scale = 200 # big\nnew_option = on\nlearning = on\n";
        std::fs::write(&path, original).unwrap();
        *SETTINGS.lock().unwrap() = Some(SettingsFile::new(Some(path.clone()), Platform::Windows));
        let file = |name: &str, text: &[u8]| {
            let file = dir.join(name);
            std::fs::write(&file, text).unwrap();
            CString::new(file.to_str().unwrap()).unwrap()
        };
        let other = file("backup.ini", b"learning = off\nfoo = 1\n");
        let same = file("same.ini", b"font_scale = 200\n");
        let wrong = file("wrong.ini", b"hello\n");
        let large = file("large.ini", &[b'#'; 70_000]);
        let missing = CString::new(dir.join("missing.ini").to_str().unwrap()).unwrap();
        let null = std::ptr::null::<c_char>();
        let mut preview = TeImportPreview {
            result: 99,
            message: null,
            detail: null,
        };
        // SAFETY: the editor is live until te_settings_editor_free; names are C strings.
        unsafe {
            let editor = te_settings_editor_new();
            let export = |scope, plugins| read(te_settings_editor_export(editor, scope, plugins));
            let all = export(TE_EXPORT_ALL, false).unwrap();
            assert!(all.contains("# sections: general, keys, punctuation, dictionary\n"));
            assert!(all.contains("font_scale = 200\n"));
            let keys = export(TE_EXPORT_KEYS, false).unwrap();
            assert!(keys.contains("# sections: keys, punctuation\n"));
            assert!(!keys.contains("font_scale"));
            assert!(
                export(TE_EXPORT_KEYS, true)
                    .unwrap()
                    .contains("# sections: keys, punctuation, plugins\n")
            );
            assert_eq!(export(2, false), None);
            assert!(te_settings_editor_set(
                editor,
                c"font_scale".as_ptr(),
                c"150".as_ptr()
            ));
            assert!(
                export(TE_EXPORT_ALL, false)
                    .unwrap()
                    .contains("font_scale = 150\n")
            );

            assert!(!te_settings_editor_import(editor));
            let mut ask = |file: &CStr| {
                assert!(te_settings_editor_preview_import(
                    editor,
                    file.as_ptr(),
                    &mut preview
                ));
                (
                    preview.result,
                    read(preview.message).unwrap(),
                    read(preview.detail),
                )
            };
            // The unsaved font_scale is no part of it.
            assert_eq!(
                ask(&same),
                (TE_IMPORT_NOTHING, "和目前的設定相同".to_owned(), None)
            );
            for (file, reason) in [
                (&missing, "無法讀取檔案"),
                (&wrong, "不是 te.ime 設定檔"),
                (&large, "檔案超過 64 KiB，不是 te.ime 設定檔"),
            ] {
                assert_eq!(ask(file), (TE_IMPORT_REFUSED, reason.to_owned(), None));
            }
            let asked = (
                TE_IMPORT_ASK,
                "匯入「backup.ini」？".to_owned(),
                Some(
                    "會改變 1 項設定：\nlearning\n\n略過 1 行：\n第 2 行 foo：不認得的設定\n\n\
                     會先備份成 settings.ini.bak。"
                        .to_owned(),
                ),
            );
            assert_eq!(ask(&other), asked);
            assert_eq!(ask(&wrong).0, TE_IMPORT_REFUSED);
            assert!(!te_settings_editor_import(editor));
            assert_eq!(std::fs::read_to_string(&path).unwrap(), original);

            assert_eq!(ask(&other), asked);
            file("backup.ini", b"font_scale = 300\n");
            assert!(te_settings_editor_import(editor));
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(text.starts_with("# my notes\nfont_scale = 200 # big\nnew_option = on\n"));
            assert!(text.contains("learning = off"));
            let backup = path.with_extension(settings::BACKUP_EXTENSION);
            assert_eq!(std::fs::read_to_string(backup).unwrap(), original);
            let get = |name: &CStr| read(te_settings_editor_get(editor, name.as_ptr()));
            assert_eq!(get(c"learning").as_deref(), Some("off"));
            assert_eq!(get(c"font_scale").as_deref(), Some("200"));
            assert_eq!(te_settings_editor_problem_count(editor), 1);
            assert!(!te_settings_editor_import(editor));

            assert!(!te_settings_editor_preview_import(
                editor,
                null,
                &mut preview
            ));
            assert!(!te_settings_editor_preview_import(
                editor,
                c"\xff".as_ptr(),
                &mut preview
            ));
            assert!(!te_settings_editor_preview_import(
                editor,
                other.as_ptr(),
                std::ptr::null_mut()
            ));
            te_settings_editor_free(editor);

            let editor = std::ptr::null_mut();
            assert!(te_settings_editor_export(editor, TE_EXPORT_ALL, false).is_null());
            assert!(!te_settings_editor_preview_import(
                editor,
                other.as_ptr(),
                &mut preview
            ));
            assert!(!te_settings_editor_import(editor));
        }
        *SETTINGS.lock().unwrap() = None;
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn forgetting_drops_the_learned_words_at_once() {
        let _mode = exclusive_smart_mode();
        let dir = std::env::temp_dir().join(format!("te-capi-forget-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        *SETTINGS.lock().unwrap() = Some(SettingsFile::new(
            Some(dir.join(settings::FILE_NAME)),
            Platform::Linux,
        ));
        *USER.lock().unwrap() = Some(Arc::new(UserDictionary::open(&dir, true)));
        struct ResetGlobals;
        impl Drop for ResetGlobals {
            fn drop(&mut self) {
                *USER.lock().unwrap_or_else(|e| e.into_inner()) = None;
                *SETTINGS.lock().unwrap_or_else(|e| e.into_inner()) = None;
            }
        }
        let _cleanup = ResetGlobals;
        // SAFETY: the engine is live until te_engine_free.
        unsafe {
            let engine = te_engine_new();
            type_keys(engine, "su3");
            let first = read(te_engine_preedit(engine)).expect("a conversion");
            assert!(te_engine_process_key(engine, special(TE_KEY_DOWN)));
            assert!(te_engine_choose_candidate(engine, 1));
            assert!(te_engine_process_key(engine, special(TE_KEY_ENTER)));
            type_keys(engine, "su3");
            assert_ne!(read(te_engine_preedit(engine)), Some(first.clone()));
            te_engine_reset(engine);

            // Forgetting clears both the unigram and `(<s>, reading)` context entries.
            assert_eq!(te_user_words_forget(), 2);
            type_keys(engine, "su3");
            assert_eq!(read(te_engine_preedit(engine)), Some(first));
            te_engine_free(engine);
        }
        assert_eq!(te_user_words_forget(), 0);
        *USER.lock().unwrap() = None;
        *SETTINGS.lock().unwrap() = None;
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn app_scope_keeps_a_mode_per_app() {
        let _mode = exclusive_smart_mode();
        SCOPE.store(TE_MODE_SCOPE_APP, Ordering::Relaxed);
        DEFAULT_MODE.store(TE_MODE_SMART, Ordering::Relaxed);
        let engines = [
            te_engine_new(),
            te_engine_new(),
            te_engine_new(),
            te_engine_new(),
        ];
        let [editor, editor_too, browser, unnamed] = engines;
        // SAFETY: the engines are live until te_engine_free below; the names are C strings.
        unsafe {
            assert!(te_engine_set_app(editor, c"editor".as_ptr()));
            assert!(te_engine_set_app(editor_too, c"editor".as_ptr()));
            assert!(te_engine_set_app(browser, c"browser".as_ptr()));
            assert!(te_engine_set_app(unnamed, c"".as_ptr()));
            te_engine_process_key(editor, shift(TE_KEY_SHIFT_LEFT, false));
            te_engine_process_key(editor, shift(TE_KEY_SHIFT_LEFT, true));
            assert_eq!(te_engine_mode(editor_too), TE_MODE_ENGLISH);
            assert_eq!(te_engine_mode(browser), TE_MODE_SMART);
            assert_eq!(te_engine_mode(unnamed), TE_MODE_SMART);
            assert!(te_engine_process_key(browser, key('s')));
            assert!(!te_engine_process_key(editor_too, key('s')));
            // The process-wide mode is untouched
            assert_eq!(MODE.load(Ordering::Relaxed), TE_MODE_SMART);
            assert!(!te_engine_set_app(std::ptr::null_mut(), c"x".as_ptr()));
            for engine in engines {
                te_engine_free(engine);
            }
        }
        SCOPE.store(TE_MODE_SCOPE_GLOBAL, Ordering::Relaxed);
    }

    #[test]
    fn settings_path_is_stable() {
        assert_eq!(te_settings_path(), te_settings_path());
    }

    /// Engines come with the built-in English words attached.
    #[test]
    fn english_completion_through_c_abi() {
        let _mode = exclusive_smart_mode();
        let engine = te_engine_new();
        // SAFETY: `engine` is live until te_engine_free below.
        unsafe {
            type_keys(engine, "appl");
            assert_eq!(read(te_engine_preedit(engine)).as_deref(), Some("appl"));
            assert_eq!(read(te_engine_reading(engine)).as_deref(), Some(""));
            assert_eq!(read(te_engine_completion(engine)).as_deref(), Some("apple"));
            assert!(te_engine_process_key(engine, special(TE_KEY_TAB)));
            assert_eq!(read(te_engine_preedit(engine)).as_deref(), Some("apple"));
            assert_eq!(read(te_engine_completion(engine)).as_deref(), Some(""));
            te_engine_free(engine);
        }
    }

    /// Also shows that engines come with the built-in dictionary attached.
    #[test]
    fn round_trip_through_c_abi() {
        let _mode = exclusive_smart_mode();
        let engine = te_engine_new();
        // SAFETY: `engine` is live until te_engine_free below.
        unsafe {
            for c in "su".chars() {
                assert!(te_engine_process_key(engine, key(c)));
            }
            assert_eq!(read(te_engine_preedit(engine)).as_deref(), Some("su"));
            assert_eq!(read(te_engine_reading(engine)).as_deref(), Some("ㄋㄧ"));
            assert!(te_engine_process_key(engine, key('3')));
            assert_eq!(read(te_engine_preedit(engine)).as_deref(), Some("你"));
            assert_eq!(read(te_engine_reading(engine)).as_deref(), Some(""));
            assert_eq!(read(te_engine_commit_text(engine)), None);

            let enter = TeKeyEvent {
                kind: TE_KEY_ENTER,
                ..key('\0')
            };
            assert!(te_engine_process_key(engine, enter));
            assert_eq!(read(te_engine_commit_text(engine)).as_deref(), Some("你"));
            assert_eq!(read(te_engine_preedit(engine)).as_deref(), Some(""));
            te_engine_free(engine);
        }
    }

    #[test]
    fn null_engine_is_tolerated() {
        // SAFETY: NULL is explicitly allowed by every function's contract.
        unsafe {
            assert!(!te_engine_process_key(std::ptr::null_mut(), key('s')));
            assert!(!te_engine_flush(std::ptr::null_mut()));
            assert!(!te_engine_set_shift_toggle(
                std::ptr::null_mut(),
                TE_SHIFT_TOGGLE_BOTH
            ));
            assert!(!te_engine_set_mode(std::ptr::null_mut(), TE_MODE_ENGLISH));
            assert!(!te_engine_set_shift_tap_timeout(std::ptr::null_mut(), 0));
            assert!(!te_engine_set_caps_lock_case(
                std::ptr::null_mut(),
                TE_CAPS_LOCK_LOWERCASE
            ));
            assert!(!te_engine_set_commit_on_shortcut(
                std::ptr::null_mut(),
                true
            ));
            assert!(!te_engine_set_commit_on_super_press(
                std::ptr::null_mut(),
                true
            ));
            assert_eq!(te_engine_mode(std::ptr::null()), TE_MODE_SMART);
            te_engine_reset(std::ptr::null_mut());
            assert_eq!(
                read(te_engine_preedit(std::ptr::null())).as_deref(),
                Some("")
            );
            assert_eq!(
                read(te_engine_reading(std::ptr::null())).as_deref(),
                Some("")
            );
            assert_eq!(
                read(te_engine_completion(std::ptr::null())).as_deref(),
                Some("")
            );
            assert_eq!(read(te_engine_commit_text(std::ptr::null())), None);
            assert_eq!(te_engine_cursor(std::ptr::null()), 0);
            let (mut start, mut end) = (7, 8);
            assert!(!te_engine_selection(std::ptr::null(), &mut start, &mut end));
            assert_eq!((start, end), (7, 8));
            assert!(!te_engine_candidates_open(std::ptr::null()));
            assert_eq!(te_engine_candidate_count(std::ptr::null()), 0);
            assert!(te_engine_candidate(std::ptr::null(), 0).is_null());
            assert_eq!(te_engine_candidate_highlighted(std::ptr::null()), 0);
            assert_eq!(te_engine_candidate_page(std::ptr::null()), 0);
            assert_eq!(te_engine_candidate_page_count(std::ptr::null()), 0);
            assert!(!te_engine_choose_candidate(std::ptr::null_mut(), 0));
            te_engine_free(std::ptr::null_mut());
        }
    }

    #[test]
    fn closed_list_and_out_of_range_index() {
        let _mode = exclusive_smart_mode();
        let engine = te_engine_new();
        // SAFETY: `engine` is live until te_engine_free below.
        unsafe {
            assert!(!te_engine_candidates_open(engine));
            assert_eq!(te_engine_candidate_count(engine), 0);
            assert!(te_engine_candidate(engine, 0).is_null());
            assert_eq!(te_engine_candidate_page_count(engine), 0);
            assert!(!te_engine_choose_candidate(engine, 0));

            type_keys(engine, "su3");
            assert!(!te_engine_candidates_open(engine));
            assert!(te_engine_process_key(engine, special(TE_KEY_DOWN)));
            assert!(te_engine_candidates_open(engine));
            let count = te_engine_candidate_count(engine);
            assert!(te_engine_candidate(engine, count).is_null());
            assert!(te_engine_candidate(engine, usize::MAX).is_null());
            assert!(!te_engine_choose_candidate(engine, count));
            assert!(!te_engine_choose_candidate(engine, usize::MAX));
            assert!(te_engine_candidates_open(engine));
            assert_eq!(te_engine_candidate_count(engine), count);
            assert_eq!(read(te_engine_preedit(engine)).as_deref(), Some("你"));
            te_engine_free(engine);
        }
    }

    #[test]
    fn candidates_of_the_builtin_dictionary() {
        let _mode = exclusive_smart_mode();
        let engine = te_engine_new();
        // SAFETY: `engine` is live until te_engine_free below.
        unsafe {
            type_keys(engine, "su3");
            assert!(te_engine_process_key(engine, special(TE_KEY_DOWN)));
            let count = te_engine_candidate_count(engine);
            assert!((2..=TE_CANDIDATES_PER_PAGE).contains(&count));
            assert_eq!(te_engine_candidate_page(engine), 0);
            assert!(te_engine_candidate_page_count(engine) >= 1);
            let highlighted = te_engine_candidate_highlighted(engine);
            assert_eq!(
                read(te_engine_candidate(engine, highlighted)).as_deref(),
                Some("你"),
                "the current conversion is highlighted"
            );

            let other = (highlighted + 1) % count;
            if other > highlighted {
                assert!(te_engine_process_key(engine, special(TE_KEY_DOWN)));
                assert_eq!(te_engine_candidate_highlighted(engine), other);
            }
            let chosen = read(te_engine_candidate(engine, other)).expect("candidate on the page");
            assert_ne!(chosen, "你");
            assert!(te_engine_choose_candidate(engine, other));
            assert!(!te_engine_candidates_open(engine));
            assert_eq!(te_engine_candidate_count(engine), 0);
            assert_eq!(read(te_engine_preedit(engine)), Some(chosen));
            assert_eq!(read(te_engine_commit_text(engine)), None);

            assert!(te_engine_process_key(engine, special(TE_KEY_DOWN)));
            assert!(te_engine_candidates_open(engine));
            te_engine_reset(engine);
            assert!(!te_engine_candidates_open(engine));
            assert!(te_engine_candidate(engine, 0).is_null());
            te_engine_free(engine);
        }
    }

    #[test]
    fn space_turns_candidate_pages() {
        let _mode = exclusive_smart_mode();
        let engine = te_engine_new();
        // SAFETY: `engine` is live until te_engine_free below.
        unsafe {
            type_keys(engine, "u4");
            assert!(te_engine_process_key(engine, special(TE_KEY_DOWN)));
            let pages = te_engine_candidate_page_count(engine);
            assert!(pages >= 2, "ㄧˋ fills more than one page");
            assert_eq!(te_engine_candidate_count(engine), TE_CANDIDATES_PER_PAGE);

            assert!(te_engine_process_key(engine, special(TE_KEY_SPACE)));
            assert_eq!(te_engine_candidate_page(engine), 1);
            assert_eq!(te_engine_candidate_highlighted(engine), 0);
            for _ in 1..pages {
                assert!(te_engine_process_key(engine, special(TE_KEY_SPACE)));
            }
            assert_eq!(te_engine_candidate_page(engine), 0);
            assert_eq!(te_engine_candidate_page_count(engine), pages);
            assert!(te_engine_process_key(engine, special(TE_KEY_PAGE_DOWN)));
            assert_eq!(te_engine_candidate_page(engine), 1);
            assert!(te_engine_process_key(engine, special(TE_KEY_PAGE_UP)));
            assert_eq!(te_engine_candidate_page(engine), 0);
            assert!(te_engine_process_key(engine, special(TE_KEY_END)));
            assert_eq!(te_engine_candidate_page(engine), pages - 1);
            assert!(te_engine_process_key(engine, special(TE_KEY_HOME)));
            assert_eq!(te_engine_candidate_page(engine), 0);
            assert_eq!(te_engine_candidate_highlighted(engine), 0);
            assert!(te_engine_process_key(engine, special(TE_KEY_DELETE)));
            assert!(!te_engine_candidates_open(engine));
            te_engine_free(engine);
        }
    }

    #[test]
    fn cursor_is_a_byte_offset_that_follows_the_arrows() {
        let _mode = exclusive_smart_mode();
        let engine = te_engine_new();
        let (left, right) = (special(TE_KEY_LEFT), special(TE_KEY_RIGHT));
        // SAFETY: `engine` is live until te_engine_free below.
        unsafe {
            assert_eq!(te_engine_cursor(engine), 0);
            type_keys(engine, "su3cl3");
            assert_eq!(read(te_engine_preedit(engine)).as_deref(), Some("你好"));
            assert_eq!(te_engine_cursor(engine), 6);
            assert!(te_engine_process_key(engine, left));
            assert_eq!(te_engine_cursor(engine), 3);
            assert!(te_engine_process_key(engine, left));
            assert_eq!(te_engine_cursor(engine), 0);
            assert!(te_engine_process_key(engine, left));
            assert_eq!(te_engine_cursor(engine), 0);
            assert!(te_engine_process_key(engine, right));
            assert_eq!(te_engine_cursor(engine), 3);

            assert!(te_engine_process_key(engine, special(TE_KEY_HOME)));
            assert_eq!(te_engine_cursor(engine), 0);
            assert!(te_engine_process_key(engine, special(TE_KEY_DELETE)));
            assert_eq!(read(te_engine_preedit(engine)).as_deref(), Some("好"));
            assert!(te_engine_process_key(engine, special(TE_KEY_END)));
            assert_eq!(te_engine_cursor(engine), 3);

            type_keys(engine, "s");
            assert_eq!(read(te_engine_preedit(engine)).as_deref(), Some("好s"));
            assert_eq!(te_engine_cursor(engine), 4);
            assert!(te_engine_process_key(engine, left));
            assert_eq!(te_engine_cursor(engine), 4);

            te_engine_reset(engine);
            assert_eq!(te_engine_cursor(engine), 0);
            te_engine_free(engine);
        }
    }

    /// Enter is never pressed while a phrase is marked: that would write it to the user's
    /// phrases.
    #[test]
    fn selection_is_the_marked_phrase_as_a_byte_range() {
        let _mode = exclusive_smart_mode();
        let engine = te_engine_new();
        let shifted = |kind| TeKeyEvent {
            modifiers: TE_MOD_SHIFT,
            ..special(kind)
        };
        let (left, right) = (shifted(TE_KEY_LEFT), shifted(TE_KEY_RIGHT));
        let (mut start, mut end) = (7, 8);
        // SAFETY: `engine` is live until te_engine_free below.
        unsafe {
            type_keys(engine, "su3cl3");
            assert_eq!(read(te_engine_preedit(engine)).as_deref(), Some("你好"));
            assert!(!te_engine_selection(engine, &mut start, &mut end));
            assert_eq!((start, end), (7, 8));

            assert!(te_engine_process_key(engine, left));
            assert!(te_engine_selection(engine, &mut start, &mut end));
            assert_eq!((start, end), (3, 6));
            assert!(te_engine_process_key(engine, left));
            assert!(te_engine_selection(engine, &mut start, &mut end));
            assert_eq!((start, end), (0, 6));
            assert!(te_engine_process_key(engine, right));
            assert!(te_engine_selection(engine, &mut start, &mut end));
            assert_eq!((start, end), (3, 6));

            // Escape only clears the mark.
            assert!(te_engine_process_key(engine, special(TE_KEY_ESCAPE)));
            assert_eq!(read(te_engine_preedit(engine)).as_deref(), Some("你好"));
            (start, end) = (7, 8);
            assert!(!te_engine_selection(engine, &mut start, &mut end));
            assert_eq!((start, end), (7, 8));

            assert!(te_engine_process_key(engine, special(TE_KEY_HOME)));
            assert!(te_engine_process_key(engine, right));
            assert!(te_engine_selection(engine, &mut start, &mut end));
            assert_eq!((start, end), (0, 3));
            assert_eq!(te_engine_cursor(engine), 3);

            // A phrase is marked, but one output cannot be written.
            (start, end) = (7, 8);
            assert!(!te_engine_selection(engine, std::ptr::null_mut(), &mut end));
            assert!(!te_engine_selection(
                engine,
                &mut start,
                std::ptr::null_mut()
            ));
            assert_eq!((start, end), (7, 8));

            te_engine_reset(engine);
            assert!(!te_engine_selection(engine, &mut start, &mut end));
            te_engine_free(engine);
        }
    }

    #[test]
    fn invalid_key_values_do_not_crash() {
        let _mode = exclusive_smart_mode();
        let engine = te_engine_new();
        let bogus = TeKeyEvent {
            kind: 9999,
            codepoint: 0xD800,
            modifiers: u32::MAX,
            released: false,
            time_ms: u32::MAX,
        };
        // SAFETY: `engine` is live until te_engine_free below.
        unsafe {
            te_engine_process_key(engine, bogus);
            te_engine_process_key(
                engine,
                TeKeyEvent {
                    kind: TE_KEY_CHAR,
                    ..bogus
                },
            );
            te_engine_free(engine);
        }
    }

    #[test]
    fn lone_shift_toggles_mode_and_setting_applies() {
        let _mode = exclusive_smart_mode();
        let engine = te_engine_new();
        // SAFETY: `engine` is live until te_engine_free below.
        unsafe {
            assert_eq!(te_engine_mode(engine), TE_MODE_SMART);
            assert!(!te_engine_process_key(
                engine,
                shift(TE_KEY_SHIFT_RIGHT, false)
            ));
            assert!(!te_engine_process_key(
                engine,
                shift(TE_KEY_SHIFT_RIGHT, true)
            ));
            assert_eq!(te_engine_mode(engine), TE_MODE_ENGLISH);

            assert!(te_engine_set_shift_toggle(engine, TE_SHIFT_TOGGLE_LEFT));
            assert!(!te_engine_set_shift_toggle(engine, 42));
            te_engine_process_key(engine, shift(TE_KEY_SHIFT_RIGHT, false));
            te_engine_process_key(engine, shift(TE_KEY_SHIFT_RIGHT, true));
            assert_eq!(te_engine_mode(engine), TE_MODE_ENGLISH);
            te_engine_free(engine);
        }
    }

    #[test]
    fn shift_tap_timeout_applies() {
        let _mode = exclusive_smart_mode();
        let engine = te_engine_new();
        // SAFETY: `engine` is live until te_engine_free below.
        unsafe {
            te_engine_process_key(engine, shift_at(false, 1_000));
            te_engine_process_key(engine, shift_at(true, 2_000));
            assert_eq!(te_engine_mode(engine), TE_MODE_SMART);

            assert!(te_engine_set_shift_tap_timeout(engine, 0));
            te_engine_process_key(engine, shift_at(false, 3_000));
            te_engine_process_key(engine, shift_at(true, 4_000));
            assert_eq!(te_engine_mode(engine), TE_MODE_ENGLISH);
            te_engine_free(engine);
        }
    }

    #[test]
    fn caps_lock_case_setting() {
        let _mode = exclusive_smart_mode();
        let engine = te_engine_new();
        let caps_a = TeKeyEvent {
            modifiers: TE_MOD_CAPS_LOCK,
            ..key('A')
        };
        // SAFETY: `engine` is live until te_engine_free below.
        unsafe {
            assert!(te_engine_process_key(engine, caps_a));
            assert_eq!(read(te_engine_preedit(engine)).as_deref(), Some("A"));
            assert_eq!(read(te_engine_reading(engine)).as_deref(), Some("ㄇ"));
            te_engine_reset(engine);

            assert!(!te_engine_set_caps_lock_case(engine, 9));
            assert!(te_engine_set_caps_lock_case(engine, TE_CAPS_LOCK_LOWERCASE));
            assert!(te_engine_process_key(engine, caps_a));
            assert_eq!(read(te_engine_commit_text(engine)).as_deref(), Some("a"));
            assert_eq!(read(te_engine_preedit(engine)).as_deref(), Some(""));
            te_engine_free(engine);
        }
    }

    #[test]
    fn commit_on_shortcut_setting() {
        let _mode = exclusive_smart_mode();
        let engine = te_engine_new();
        let super_a = TeKeyEvent {
            modifiers: TE_MOD_SUPER,
            ..key('a')
        };
        let super_down = TeKeyEvent {
            modifiers: TE_MOD_SUPER,
            ..special(TE_KEY_MODIFIER)
        };
        // SAFETY: `engine` is live until te_engine_free below.
        unsafe {
            type_keys(engine, "su3");
            assert!(!te_engine_process_key(engine, super_a));
            assert_eq!(read(te_engine_commit_text(engine)), None);
            assert_eq!(read(te_engine_preedit(engine)).as_deref(), Some("你"));

            assert!(te_engine_set_commit_on_shortcut(engine, true));
            assert!(!te_engine_process_key(engine, super_down));
            assert_eq!(read(te_engine_commit_text(engine)), None);
            assert_eq!(read(te_engine_preedit(engine)).as_deref(), Some("你"));
            assert!(!te_engine_process_key(engine, super_a));
            assert_eq!(read(te_engine_commit_text(engine)).as_deref(), Some("你"));
            assert_eq!(read(te_engine_preedit(engine)).as_deref(), Some(""));
            te_engine_free(engine);
        }
    }

    #[test]
    fn commit_on_super_press_setting() {
        let _mode = exclusive_smart_mode();
        let engine = te_engine_new();
        let super_down = TeKeyEvent {
            modifiers: TE_MOD_SUPER,
            ..special(TE_KEY_MODIFIER)
        };
        let control_down = TeKeyEvent {
            modifiers: TE_MOD_CONTROL,
            ..special(TE_KEY_MODIFIER)
        };
        // SAFETY: `engine` is live until te_engine_free below.
        unsafe {
            assert!(te_engine_set_commit_on_super_press(engine, true));
            type_keys(engine, "su3");
            assert!(!te_engine_process_key(engine, control_down));
            assert_eq!(read(te_engine_commit_text(engine)), None);
            assert_eq!(read(te_engine_preedit(engine)).as_deref(), Some("你"));
            assert!(!te_engine_process_key(engine, super_down));
            assert_eq!(read(te_engine_commit_text(engine)).as_deref(), Some("你"));
            assert_eq!(read(te_engine_preedit(engine)).as_deref(), Some(""));
            te_engine_free(engine);
        }
    }

    #[test]
    fn function_insert_and_modifier_keys_reach_the_engine() {
        let function = |n| TeKeyEvent {
            codepoint: n,
            ..special(TE_KEY_FUNCTION)
        };
        assert_eq!(function(1).to_core().key, Key::Function(1));
        assert_eq!(function(24).to_core().key, Key::Function(24));
        for n in [0, 25, 256 + 5, u32::MAX] {
            assert_eq!(function(n).to_core().key, Key::Other, "{n}");
        }
        for (kind, key) in [
            (TE_KEY_INSERT, Key::Insert),
            (TE_KEY_CONTROL_LEFT, Key::Control(Side::Left)),
            (TE_KEY_CONTROL_RIGHT, Key::Control(Side::Right)),
            (TE_KEY_ALT_LEFT, Key::Alt(Side::Left)),
            (TE_KEY_ALT_RIGHT, Key::Alt(Side::Right)),
            (TE_KEY_SUPER_LEFT, Key::Super(Side::Left)),
            (TE_KEY_SUPER_RIGHT, Key::Super(Side::Right)),
            (TE_KEY_CAPS_LOCK, Key::CapsLock),
            (27, Key::Other),
        ] {
            assert_eq!(special(kind).to_core().key, key, "{kind}");
        }
        let _mode = exclusive_smart_mode();
        let engine = te_engine_new();
        let control = |released| TeKeyEvent {
            modifiers: if released { 0 } else { TE_MOD_CONTROL },
            ..shift(TE_KEY_CONTROL_LEFT, released)
        };
        // SAFETY: `engine` is live until te_engine_free below.
        unsafe {
            type_keys(engine, "su3");
            // Never consumed, and no tap of it is bound by default
            assert!(!te_engine_process_key(engine, control(false)));
            assert!(!te_engine_process_key(engine, control(true)));
            assert_eq!(te_engine_mode(engine), TE_MODE_SMART);
            // Pressed while Shift is held, Shift is no longer a lone tap
            te_engine_process_key(engine, shift(TE_KEY_SHIFT_LEFT, false));
            te_engine_process_key(engine, control(false));
            te_engine_process_key(engine, control(true));
            te_engine_process_key(engine, shift(TE_KEY_SHIFT_LEFT, true));
            assert_eq!(te_engine_mode(engine), TE_MODE_SMART);
            assert_eq!(read(te_engine_preedit(engine)).as_deref(), Some("你"));
            te_engine_free(engine);
        }
    }

    #[test]
    fn mode_is_shared_between_engines() {
        let _mode = exclusive_smart_mode();
        let (first, second) = (te_engine_new(), te_engine_new());
        // SAFETY: both engines are live until te_engine_free below.
        unsafe {
            te_engine_process_key(first, shift(TE_KEY_SHIFT_LEFT, false));
            te_engine_process_key(first, shift(TE_KEY_SHIFT_LEFT, true));
            assert_eq!(te_engine_mode(second), TE_MODE_ENGLISH);
            assert!(!te_engine_process_key(second, key('s')));

            assert!(!te_engine_set_mode(second, 7));
            assert!(te_engine_set_mode(second, TE_MODE_SMART));
            assert_eq!(te_engine_mode(first), TE_MODE_SMART);
            assert!(te_engine_process_key(first, key('s')));
            te_engine_free(first);
            te_engine_free(second);
        }
    }

    #[test]
    fn modifier_bits_match_core() {
        assert_eq!(TE_MOD_SHIFT, Modifiers::SHIFT.bits());
        assert_eq!(TE_MOD_CONTROL, Modifiers::CONTROL.bits());
        assert_eq!(TE_MOD_ALT, Modifiers::ALT.bits());
        assert_eq!(TE_MOD_SUPER, Modifiers::SUPER.bits());
        assert_eq!(TE_MOD_CAPS_LOCK, Modifiers::CAPS_LOCK.bits());
        assert_eq!(TE_MOD_KEYPAD, Modifiers::KEYPAD.bits());
    }

    #[test]
    fn candidates_per_page_matches_core() {
        assert_eq!(TE_CANDIDATES_PER_PAGE, te_core::CANDIDATES_PER_PAGE);
    }

    #[test]
    fn version_is_crate_version() {
        assert_eq!(read(te_version()).as_deref(), Some(te_core::VERSION));
    }

    #[test]
    fn zhuyin_layouts_punctuation_presets_and_editor_marks_follow_settings() {
        assert_eq!(te_zhuyin_layout_count(), 3);
        let mut layout = TeZhuyinLayout {
            name: std::ptr::null(),
            label: std::ptr::null(),
        };
        // SAFETY: `layout` is writable.
        unsafe {
            assert!(te_zhuyin_layout(0, &mut layout));
            assert_eq!(read(layout.name).as_deref(), Some("standard"));
            assert!(te_zhuyin_layout(1, &mut layout));
            assert_eq!(read(layout.name).as_deref(), Some("eten41"));
            assert!(te_zhuyin_layout(2, &mut layout));
            assert_eq!(read(layout.name).as_deref(), Some("ibm"));
            assert!(!te_zhuyin_layout(3, &mut layout));
        }

        assert_eq!(te_punctuation_preset_count(), 2);
        let mut preset = TePunctuationPreset {
            name: std::ptr::null(),
            label: std::ptr::null(),
        };
        // SAFETY: `preset` is writable.
        unsafe {
            assert!(te_punctuation_preset(0, &mut preset));
            assert_eq!(read(preset.name).as_deref(), Some("standard"));
            assert!(te_punctuation_preset(1, &mut preset));
            assert_eq!(read(preset.name).as_deref(), Some("mac"));
            assert!(!te_punctuation_preset(2, &mut preset));
        }

        let dir = std::env::temp_dir().join(format!("te-capi-layouts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("keymaps")).unwrap();
        let valid_custom = "# te.ime keymap 1\n\
            b = ㄅ\np = ㄆ\nm = ㄇ\nf = ㄈ\nd = ㄉ\nt = ㄊ\nn = ㄋ\nl = ㄌ\n\
            v = ㄍ\nk = ㄎ\nh = ㄏ\ng = ㄐ\n7 = ㄑ\nc = ㄒ\ncomma = ㄓ\n\
            period = ㄔ\nslash = ㄕ\nj = ㄖ\nsemicolon = ㄗ\nquote = ㄘ\ns = ㄙ\n\
            e = ㄧ\nx = ㄨ\nu = ㄩ\na = ㄚ\no = ㄛ\nr = ㄜ\nw = ㄝ\ni = ㄞ\n\
            q = ㄟ\nz = ㄠ\ny = ㄡ\n8 = ㄢ\n9 = ㄣ\n0 = ㄤ\nminus = ㄥ\n\
            equal = ㄦ\n2 = ˊ\n3 = ˇ\n4 = ˋ\n1 = ˙\n";
        std::fs::write(dir.join("keymaps/my-eten.ini"), valid_custom).unwrap();
        std::fs::write(dir.join("keymaps/broken.ini"), "not a keymap\n").unwrap();
        let path = dir.join(settings::FILE_NAME);
        std::fs::write(&path, "").unwrap();
        let _mode = exclusive_smart_mode();
        *SETTINGS.lock().unwrap() = Some(SettingsFile::new(Some(path), Platform::MacOs));

        // SAFETY: `editor` is live until freed; all pointers checked for NULL.
        unsafe {
            let editor = te_settings_editor_new();
            assert_eq!(te_settings_editor_custom_layout_count(editor), 2);
            assert_eq!(
                read(te_settings_editor_custom_layout(editor, 0)).as_deref(),
                Some("broken")
            );
            assert_eq!(
                read(te_settings_editor_custom_layout(editor, 1)).as_deref(),
                Some("my-eten")
            );
            assert!(te_settings_editor_custom_layout(editor, 2).is_null());

            assert!(te_settings_editor_set(
                editor,
                c"zhuyin_layout".as_ptr(),
                c"custom:broken".as_ptr()
            ));
            assert!(te_settings_editor_save(editor));
            assert!(te_settings_editor_problem_count(editor) >= 1);
            let mut problem = TeSettingsProblem {
                line: 0,
                key: std::ptr::null(),
                kind: 0,
                description: std::ptr::null(),
            };
            assert!(te_settings_editor_problem(editor, 0, &mut problem));
            assert_eq!(problem.kind, TE_PROBLEM_INVALID_KEYMAP);
            assert!(te_settings_editor_set(
                editor,
                c"zhuyin_layout".as_ptr(),
                c"standard".as_ptr()
            ));
            assert!(te_settings_editor_save(editor));

            // macOS defaults to `punctuation_preset = mac` (13 marks, includes `\`)
            let mac_count = te_settings_editor_punctuation_mark_count(editor);
            assert_eq!(mac_count, 13);
            assert!(te_settings_editor_set_punctuation_half_width(
                editor,
                u32::from('\\'),
                true
            ));
            assert!(te_settings_editor_punctuation_half_width(
                editor,
                u32::from('\\')
            ));

            // Switching to `standard` + `eten41` hides `'` (leaving 13 marks in Standard)
            assert!(te_settings_editor_set(
                editor,
                c"punctuation_preset".as_ptr(),
                c"standard".as_ptr()
            ));
            assert_eq!(te_settings_editor_punctuation_mark_count(editor), 14);
            assert!(te_settings_editor_set(
                editor,
                c"zhuyin_layout".as_ptr(),
                c"eten41".as_ptr()
            ));
            assert_eq!(te_settings_editor_punctuation_mark_count(editor), 13);
            let mut mark = TePunctuationMark {
                key: 0,
                full_width: std::ptr::null(),
                half_width: std::ptr::null(),
                typed: std::ptr::null(),
            };
            assert!(te_settings_editor_punctuation_mark(editor, 2, &mut mark));
            assert_ne!(mark.key, u32::from('\''));
            te_settings_editor_free(editor);
        }
        *SETTINGS.lock().unwrap() = None;
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn code_mode_auto_switches_and_reports_recent_apps() {
        let dir = std::env::temp_dir().join(format!("te-capi-code-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(settings::FILE_NAME);
        std::fs::write(&path, "code_mode_entry = english\n").unwrap();
        let _mode = exclusive_smart_mode();
        *SETTINGS.lock().unwrap() = Some(SettingsFile::new(Some(path), Platform::MacOs));

        // SAFETY: engines and editor are live until freed; NULL calls check NULL contracts.
        unsafe {
            assert!(!te_engine_code_mode(std::ptr::null()));
            assert!(!te_engine_set_code_mode(std::ptr::null_mut(), true));
            assert!(!te_engine_set_terminal(std::ptr::null_mut(), true));
            assert_eq!(te_settings_editor_recent_app_count(std::ptr::null()), 0);
            assert!(te_settings_editor_recent_app(std::ptr::null(), 0).is_null());

            let ide = te_engine_new();
            let browser = te_engine_new();
            let term = te_engine_new();
            assert!(te_settings_refresh());

            assert!(te_engine_set_app(ide, c"com.microsoft.VSCode".as_ptr()));
            assert!(te_engine_apply_settings(ide));
            assert!(te_engine_code_mode(ide));
            assert_eq!(te_engine_mode(ide), TE_MODE_ENGLISH);

            // Leaving IDE for a browser disables Code mode and restores Smart mode.
            assert!(te_engine_set_app(browser, c"com.apple.Safari".as_ptr()));
            assert!(te_engine_apply_settings(browser));
            assert!(!te_engine_code_mode(browser));
            assert_eq!(te_engine_mode(browser), TE_MODE_SMART);

            // Manual toggle in browser sticks when applied again.
            assert!(te_engine_set_code_mode(browser, true));
            assert!(te_engine_code_mode(browser));
            assert!(te_engine_apply_settings(browser));
            assert!(te_engine_code_mode(browser));

            // Terminal flag triggers Code mode even with a generic client name.
            assert!(te_engine_set_app(term, c"gtk3-im:xim".as_ptr()));
            assert!(te_engine_set_terminal(term, true));
            assert!(te_engine_apply_settings(term));
            assert!(te_engine_code_mode(term));

            let editor = te_settings_editor_new();
            assert_eq!(te_settings_editor_recent_app_count(editor), 2);
            assert_eq!(
                read(te_settings_editor_recent_app(editor, 0)).as_deref(),
                Some("com.apple.Safari")
            );
            assert_eq!(
                read(te_settings_editor_recent_app(editor, 1)).as_deref(),
                Some("com.microsoft.VSCode")
            );
            assert!(te_settings_editor_recent_app(editor, 2).is_null());

            te_settings_editor_free(editor);
            te_engine_free(ide);
            te_engine_free(browser);
            te_engine_free(term);
        }
        *SETTINGS.lock().unwrap() = None;
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Another program may change the settings after the engine got focus; pinning an application
    /// from the menu then reads the file again while something is composed.
    #[test]
    fn settings_changed_meanwhile_reach_what_is_shown() {
        let dir = std::env::temp_dir().join(format!("te-capi-stale-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(settings::FILE_NAME);
        std::fs::write(&path, "").unwrap();
        let _mode = exclusive_smart_mode();
        *SETTINGS.lock().unwrap() = Some(SettingsFile::new(Some(path.clone()), Platform::Linux));

        // SAFETY: `engine` is live until te_engine_free below; the strings are static.
        unsafe {
            let engine = te_engine_new();
            assert!(te_engine_set_app(engine, c"obsidian".as_ptr()));
            assert!(te_engine_apply_settings(engine));

            // Without a change the composition is kept
            type_keys(engine, "su3cl3");
            assert!(te_engine_process_key(engine, special(TE_KEY_DOWN)));
            assert!(te_engine_pin_code_app(engine, TE_CODE_APP_PIN_EXCLUDE));
            assert_eq!(read(te_engine_preedit(engine)).as_deref(), Some("你好"));
            assert!(te_engine_candidates_open(engine));

            // Another layout drops it
            std::fs::write(&path, "zhuyin_layout = eten41\n").unwrap();
            assert!(te_engine_pin_code_app(engine, TE_CODE_APP_PIN_CLEAR));
            assert_eq!(read(te_engine_preedit(engine)).as_deref(), Some(""));
            assert_eq!(te_engine_cursor(engine), 0);
            assert_eq!(read(te_engine_commit_text(engine)), None);
            assert!(!te_engine_candidates_open(engine));

            // `smart_english` decides whether typed digits stay digits: what is shown is what Enter
            // commits
            std::fs::write(&path, "").unwrap();
            assert!(te_engine_pin_code_app(engine, TE_CODE_APP_PIN_CLEAR));
            type_keys(engine, "su3cl3 10 ");
            let before = read(te_engine_preedit(engine));
            std::fs::write(&path, "smart_english = off\n").unwrap();
            assert!(te_engine_pin_code_app(engine, TE_CODE_APP_PIN_CLEAR));
            let shown = read(te_engine_preedit(engine));
            assert_ne!(shown, before);
            assert!(te_engine_process_key(engine, special(TE_KEY_ENTER)));
            assert_eq!(read(te_engine_commit_text(engine)), shown);
            te_engine_free(engine);
        }
        *SETTINGS.lock().unwrap() = None;
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_mode_and_code_mode_update_the_hints_shown() {
        let _mode = exclusive_smart_mode();
        // SAFETY: `engine` is live until te_engine_free below.
        unsafe {
            for set in [
                (|engine| te_engine_set_code_mode(engine, true))
                    as unsafe fn(*mut TeEngine) -> bool,
                |engine| te_engine_set_mode(engine, TE_MODE_ENGLISH),
            ] {
                let engine = te_engine_new();
                type_keys(engine, "iph");
                assert_eq!(
                    read(te_engine_completion(engine)).as_deref(),
                    Some("iPhone")
                );
                assert!(set(engine));
                // Tab would not accept it any more
                assert_eq!(read(te_engine_completion(engine)).as_deref(), Some(""));
                assert_eq!(read(te_engine_preedit(engine)).as_deref(), Some("iph"));
                assert_eq!(read(te_engine_commit_text(engine)), None);
                te_engine_free(engine);
                MODE.store(TE_MODE_SMART, Ordering::Relaxed);
            }
        }
    }

    #[test]
    fn code_app_pinning_and_editor_rule_apis_work() {
        let dir = std::env::temp_dir().join(format!("te-capi-pin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(settings::FILE_NAME);
        std::fs::write(&path, "# keep\n").unwrap();
        let _mode = exclusive_smart_mode();
        *SETTINGS.lock().unwrap() = Some(SettingsFile::new(Some(path), Platform::Linux));

        // SAFETY: live pointers and static NUL-terminated strings throughout.
        unsafe {
            assert!(te_builtin_ide_app_count() > 50);
            assert!(!te_builtin_ide_app(0).is_null());
            assert!(te_builtin_ide_app(te_builtin_ide_app_count()).is_null());
            assert!(te_code_app_is_builtin(
                c"com.google.android.studio".as_ptr()
            ));
            assert!(!te_code_app_is_builtin(c"com.apple.Safari".as_ptr()));

            let term = te_engine_new();
            assert!(te_engine_set_app(term, c"gtk3-im:xim".as_ptr()));
            assert!(te_engine_app_id(term).is_null());
            assert!(!te_engine_pin_code_app(term, TE_CODE_APP_PIN_INCLUDE));

            assert!(te_engine_set_app(
                term,
                c"gtk3-im:gnome-terminal-server".as_ptr()
            ));
            assert_eq!(
                read(te_engine_app_id(term)).as_deref(),
                Some("gnome-terminal-server")
            );
            assert!(te_engine_apply_settings(term));
            assert_eq!(te_engine_code_app_rule(term), TE_CODE_APP_RULE_BUILTIN);

            // Pinning to English switches mode to English immediately and persists to disk.
            assert!(te_engine_pin_code_app(
                term,
                TE_CODE_APP_PIN_INCLUDE_ENGLISH
            ));
            assert_eq!(te_engine_code_app_rule(term), TE_CODE_APP_RULE_INCLUDED);
            assert_eq!(
                read(te_engine_code_app_entry(term)).as_deref(),
                Some("english")
            );
            assert_eq!(te_engine_mode(term), TE_MODE_ENGLISH);

            // Excluding disables Code mode and restores Smart mode.
            assert!(te_engine_pin_code_app(term, TE_CODE_APP_PIN_EXCLUDE));
            assert_eq!(te_engine_code_app_rule(term), TE_CODE_APP_RULE_EXCLUDED);
            assert!(!te_engine_code_mode(term));
            assert_eq!(te_engine_mode(term), TE_MODE_SMART);

            // Editor reflects saved exclude rule and allows adding a per-app Smart rule.
            let editor = te_settings_editor_new();
            assert_eq!(te_settings_editor_code_app_count(editor), 1);
            let mut item = TeCodeAppEntry {
                pattern: std::ptr::null(),
                entry: std::ptr::null(),
                excluded: false,
                builtin: false,
            };
            assert!(te_settings_editor_code_app(editor, 0, &mut item));
            assert!(item.excluded && item.builtin);
            assert_eq!(read(item.pattern).as_deref(), Some("gnome-terminal-server"));

            assert!(te_settings_editor_set_code_app_rule(
                editor,
                c"obsidian".as_ptr(),
                TE_CODE_APP_PIN_INCLUDE_SMART
            ));
            assert_eq!(te_settings_editor_code_app_count(editor), 2);
            assert!(te_settings_editor_save(editor));

            te_settings_editor_free(editor);
            te_engine_free(term);
        }
        *SETTINGS.lock().unwrap() = None;
        let _ = std::fs::remove_dir_all(&dir);
    }
}
