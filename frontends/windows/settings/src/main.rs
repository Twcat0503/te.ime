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
mod catalog_client;
#[cfg(windows)]
mod catalog_dialog;
mod choices;
#[cfg(windows)]
mod code_apps;
#[cfg(windows)]
mod controls;
#[cfg(test)]
#[path = "../../../../core/te-core/tests/damage/mod.rs"]
mod damage;
#[cfg(windows)]
mod dialogs;
#[cfg(windows)]
mod file;
#[cfg(windows)]
mod focus;
/// Keys turn into events as the text service reads them, so a recorded key is the one typing
/// gets (docs/adr/0036-settings-tabs-and-shortcut-recording.md decision 4).
#[cfg(windows)]
#[path = "../../src/keymap.rs"]
mod keymap;
#[cfg(windows)]
mod modal;
#[cfg(windows)]
mod record;
mod sync_client;
#[cfg(windows)]
mod sync_dialog;
#[cfg(windows)]
mod window;

fn main() {
    #[cfg(windows)]
    window::run();
}
