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
    settings::save(path, settings, Platform::Windows, |new| {
        // Applications outside app containers read the file either way, so a failure here
        // still saves the settings for them.
        let _ = allow_app_containers(new, false);
    })
}
