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
mod acl;
#[cfg(windows)]
mod com;
#[cfg(windows)]
mod compartment;
#[cfg(windows)]
mod display;
#[cfg(windows)]
mod edit;
#[cfg(windows)]
mod guids;
#[cfg(windows)]
mod hint;
#[cfg(windows)]
mod icon;
#[cfg(windows)]
mod langbar;
#[cfg(windows)]
mod launch;
#[cfg(windows)]
mod logger;
#[cfg(windows)]
mod register;
#[cfg(windows)]
mod replay;
#[cfg(windows)]
mod sdl;
#[cfg(windows)]
mod settings;
#[cfg(windows)]
mod tip;
#[cfg(windows)]
mod variant;
