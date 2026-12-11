//! te-settings.exe, the settings window of te.ime on Windows (docs/adr/0023-user-settings.md).
//! It edits the user's settings file; the text service in each application reads the file
//! again when it gets focus.

#![cfg_attr(windows, windows_subsystem = "windows")]
// Only the window's contents are platform independent; they are compiled everywhere so their
// tests run on every CI platform.
#![cfg_attr(not(windows), allow(dead_code))]

#[cfg(windows)]
#[path = "../../src/acl.rs"]
mod acl;
mod choices;
#[cfg(windows)]
mod file;
#[cfg(windows)]
mod window;

fn main() {
    #[cfg(windows)]
    window::run();
}
