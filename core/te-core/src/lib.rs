//! te.ime shared core.
//!
//! Frontends (macOS InputMethodKit, IBus, Fcitx5) translate native key events into
//! [`KeyEvent`], feed them to an [`Engine`], then render [`Engine::preedit`] and commit
//! [`Engine::commit_text`]. All input behaviour lives here so every platform behaves the same.

mod engine;
mod key;
pub mod log_target;
pub mod zhuyin;

pub use engine::{CapsLockCase, DEFAULT_SHIFT_TAP_TIMEOUT_MS, Engine, Mode, ShiftToggle};
pub use key::{Key, KeyEvent, Modifiers, ShiftSide};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
