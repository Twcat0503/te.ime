//! Replaces plugins without asking (docs/adr/0051-automatic-updates.md): only what came from the
//! official catalog and is still exactly as it was installed. A plugin from anywhere else may
//! have the same ID, and whoever changed a file would lose the change.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use te_core::plugins::{self, Plugin};

use crate::catalog::CatalogEntry;
use crate::fetch::FetchPolicy;
use crate::install_from_catalog;
use crate::sha256::sha256_hex;
use crate::state::State;

const POLL: Duration = Duration::from_millis(500);
/// Finder leaves this in every folder it shows.
const FINDER_FILE: &str = ".DS_Store";

fn folder(ime_dir: &Path, id: &str) -> PathBuf {
    ime_dir.join(plugins::PLUGINS_DIR).join(id)
}

/// Notes that the plugin `id` has just been installed from the official catalog.
pub fn remember(ime_dir: &Path, id: &str) -> Result<(), String> {
    let contents = contents(&folder(ime_dir, id)).ok_or("無法讀取外掛的檔案")?;
    State::change(ime_dir, |state| {
        state.catalog_plugins.insert(id.to_owned(), contents);
        Ok(())
    })
}

/// One value for the names and contents of every file in `folder`; `None` when it holds
/// anything an installed plugin does not.
fn contents(folder: &Path) -> Option<String> {
    let mut files = Vec::new();
    for entry in fs::read_dir(folder).ok()? {
        let entry = entry.ok()?;
        let name = entry.file_name().into_string().ok()?;
        if name == FINDER_FILE {
            continue;
        }
        if !entry.file_type().ok()?.is_file() {
            return None;
        }
        files.push((name, sha256_hex(&fs::read(entry.path()).ok()?)));
    }
    files.sort();
    let mut list = String::new();
    for (name, hash) in files {
        let _ = writeln!(list, "{hash} {name}");
    }
    Some(sha256_hex(list.as_bytes()))
}

/// The installed plugin that `entry` may replace without asking. A data pack that became a
/// program is not one: installing a program needs the user's consent.
pub fn replaceable(ime_dir: &Path, entry: &CatalogEntry) -> Option<Plugin> {
    let known = State::load(ime_dir).catalog_plugins;
    let installed = plugins::list(ime_dir)
        .into_iter()
        .filter_map(|item| item.plugin.ok())
        .find(|plugin| plugin.id == entry.id && plugin.kind == entry.kind)?;
    let contents = contents(&folder(ime_dir, &entry.id))?;
    (known.get(&entry.id) == Some(&contents)).then_some(installed)
}

/// Puts `entry` in the place of `installed`, waiting up to `patience` for its program to end.
pub fn replace(
    ime_dir: &Path,
    installed: &Plugin,
    entry: &CatalogEntry,
    policy: &FetchPolicy,
    target: &str,
    patience: Duration,
) -> Result<(), String> {
    if let Some(program) = &installed.program {
        let program = folder(ime_dir, &installed.id).join(program);
        let started = Instant::now();
        while is_running(&program) {
            if started.elapsed() >= patience {
                return Err("外掛正在執行".to_owned());
            }
            std::thread::sleep(POLL.min(patience));
        }
    }
    install_from_catalog(ime_dir, entry, true, policy, target, true).map(|_| ())
}

/// Windows and Linux refuse to open a running program for writing. macOS does not, but there
/// the old file stays with whoever runs it, so nothing is left behind by replacing it.
fn is_running(program: &Path) -> bool {
    fs::OpenOptions::new().write(true).open(program).is_err()
}
