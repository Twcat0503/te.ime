//! te.ime as a Windows Text Services Framework text input processor (TIP).
//!
//! The DLL is loaded into every application that takes text input. It only translates
//! keystrokes for `te-core` and shows the result as a TSF composition; all input behaviour
//! stays in the core.

// Only the key mapping is platform independent; it is compiled everywhere so its tests run
// on every CI platform.
#![cfg_attr(not(windows), allow(dead_code))]

mod keymap;

#[cfg(windows)]
mod com;
#[cfg(windows)]
mod edit;
#[cfg(windows)]
mod guids;
#[cfg(windows)]
mod register;
#[cfg(windows)]
mod tip;
