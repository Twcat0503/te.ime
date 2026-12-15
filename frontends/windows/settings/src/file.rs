//! Saving the settings file so that text services running in app containers can read it.

use std::io;
use std::path::{Path, PathBuf};

use te_core::settings;
use te_core::{Platform, Settings};

use crate::acl::allow_app_containers;

/// The file the text services read: the same path they compute, since this program runs
/// outside any package.
pub fn path() -> Option<PathBuf> {
    settings::default_path()
}

/// Writes `settings` into the file at `path` whole, keeping the user's own lines.
pub fn save(path: &Path, settings: &Settings) -> io::Result<()> {
    settings::save(path, settings, Platform::Windows, share)
}

/// Writes only the settings that differ between `edited` and `base` into the file at `path`,
/// leaving the other lines as they are; returns the settings the file then holds.
pub fn save_changes(path: &Path, edited: &Settings, base: &Settings) -> io::Result<Settings> {
    settings::save_changes(path, edited, base, Platform::Windows, share)
}

/// Replaces the file at `path` with the defaults after copying it to `settings.ini.bak`.
pub fn reset_all(path: &Path) -> io::Result<Settings> {
    settings::reset_all(path, Platform::Windows, share)
}

/// Imports the settings of `text` into the file at `path` after copying it to
/// `settings.ini.bak`.
pub fn import(path: &Path, text: &str) -> io::Result<Settings> {
    settings::import(path, text, Platform::Windows, share)
}

/// Applications outside app containers read the file either way, so a failure here still
/// saves the settings for them.
fn share(new: &Path) {
    let _ = allow_app_containers(new, false);
}
