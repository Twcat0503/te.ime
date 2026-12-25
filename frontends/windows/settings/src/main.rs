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
mod notice;
#[cfg(windows)]
mod record;
mod schedule;
mod sync_client;
#[cfg(windows)]
mod sync_dialog;
#[cfg(windows)]
mod update_install;
mod update_row;
#[cfg(windows)]
mod window;

fn main() -> std::process::ExitCode {
    #[cfg(windows)]
    {
        let arguments: Vec<_> = std::env::args_os().skip(1).collect();
        // Before anything of the window: this process runs elevated.
        if arguments
            .first()
            .is_some_and(|first| first == update_install::FLAG)
        {
            return update_install::run(&arguments[1..]);
        }
        if arguments
            .first()
            .is_some_and(|first| first == schedule::FLAG)
        {
            notice::run();
            return std::process::ExitCode::SUCCESS;
        }
        // install.ps1 finds out with it whether Windows runs this program. Nothing is printed:
        // a program with windows may have no valid output, and must not fail for that.
        if arguments.first().is_some_and(|first| first == "--version") {
            return std::process::ExitCode::SUCCESS;
        }
        window::run();
    }
    std::process::ExitCode::SUCCESS
}
