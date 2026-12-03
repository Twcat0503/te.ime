//! Log categories shared by every platform (`log` targets → os_log category / journald field /
//! Fcitx5 log message prefix). See docs/architecture/logging.md.
//!
//! Privacy rule: never log typed keys, Zhuyin readings, candidates or committed text —
//! only counts, lengths, timings and state names.

pub const ENGINE: &str = "te::engine";
pub const INPUT: &str = "te::input";
pub const DICT: &str = "te::dict";
pub const CONFIG: &str = "te::config";
pub const FFI: &str = "te::ffi";

pub const ALL: [&str; 5] = [ENGINE, INPUT, DICT, CONFIG, FFI];
