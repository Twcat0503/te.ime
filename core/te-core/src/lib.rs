//! te.ime shared core.
//!
//! Frontends (macOS InputMethodKit, IBus, Fcitx5, Windows TSF) translate native key events
//! into [`KeyEvent`], feed them to an [`Engine`], then render [`Engine::preedit`] and commit
//! [`Engine::commit_text`]. All input behaviour lives here so every platform behaves the same.
//! With a [`Dictionary`] attached, completed Zhuyin readings convert to text ([`convert`]).

mod code_line;
pub mod code_mode;
pub mod convert;
pub mod dict;
mod engine;
pub mod english;
pub mod game_mode;
mod key;
pub mod keycheck;
pub mod keyedit;
pub mod keymap;
pub mod log_target;
mod panics;
pub mod plugins;
pub mod punctuation;
pub mod settings;
pub mod user_dict;
mod user_files;
pub mod wordlist;
pub mod zhuyin;

pub use code_mode::{CodeAppRule, CodeAppRuleAction, CodeAppRuleStatus, CodeModeEntry};
pub use dict::Dictionary;
pub use english::{CaseVariants, EnglishWords};
pub use game_mode::{GameAppRuleAction, GameAppRuleStatus};
pub use panics::log_panics;
pub use user_dict::UserDictionary;
pub use wordlist::WordList;
pub use zhuyin::{BuiltInLayout, CustomLayoutError, ZhuyinLayout, ZhuyinLayoutSpec};

pub use engine::{
    BareInitial, CANDIDATES_PER_PAGE, CandidateAnchor, CandidatePage, CapsLockCase,
    CursorAfterChoose, DEFAULT_ENGLISH_MIN_CHARS, DEFAULT_SHIFT_TAP_TIMEOUT_MS, Engine,
    EnglishAppendSpace, Mode, ModeSwitchComposition, ShiftToggle,
};
pub use key::{Hotkey, Key, KeyEvent, Modifiers, Side};
pub use punctuation::{
    MarkSet, ModPunctKey, ModPunctOverride, PunctMark, PunctOverride, PunctuationMap,
    PunctuationPreset,
};
pub use settings::{ModeScope, Platform, Settings, SettingsFile};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
