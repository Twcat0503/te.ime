//! Downloads te.ime's installer and checks it against the signed index
//! (docs/adr/0051-automatic-updates.md).
//!
//! The folder handed to the installing step holds the index exactly as received and the
//! package, so the step that runs elevated can check both again from its own copy.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use ed25519_compact::PublicKey;

use crate::catalog::Asset;
use crate::fetch::{self, FetchPolicy};
use crate::sha256::sha256_hex;
use crate::state;
use crate::temp::{self, PrivateDir};
use crate::update::{self, Channel, Source};

const INDEX_NAME: &str = "update.ini";
const SERIALS_NAME: &str = "update-serials.ini";
const READY: &str = "ready";
const WORK_PREFIX: &str = "te-update";
const NO_PACKAGE: &str = "這個平台請從下載頁更新";

#[derive(Debug)]
pub struct Verified {
    pub version: String,
    pub serial: u64,
    pub package: PathBuf,
}

/// This account's folder for downloaded updates. Linux never gets as far as using it.
pub fn updates_dir() -> Result<PathBuf, String> {
    let (variable, below) = if cfg!(windows) {
        ("LOCALAPPDATA", "te.ime/updates")
    } else {
        ("HOME", "Library/Caches/te.ime/updates")
    };
    std::env::var_os(variable)
        .map(PathBuf::from)
        .filter(|base| base.is_absolute())
        .map(|base| below.split('/').fold(base, |path, part| path.join(part)))
        .ok_or_else(|| "找不到下載資料夾".to_owned())
}

/// Never a name from the index.
fn package_name(target: &str) -> Result<&'static str, String> {
    if target.starts_with("macos-") {
        Ok("te.ime.pkg")
    } else if target.starts_with("windows-") {
        Ok("te.ime.zip")
    } else {
        Err(NO_PACKAGE.to_owned())
    }
}

/// Whether te.ime can be installed from here at all; Linux leaves that to the system.
pub fn has_package(target: &str) -> bool {
    package_name(target).is_ok()
}

/// Puts the newest release of `source` into `parent/ready`, which replaces what was there
/// only after the new content has been verified.
pub fn download(
    ime_dir: &Path,
    parent: &Path,
    source: &Source,
    policy: &FetchPolicy,
    target: &str,
    current: &str,
) -> Result<Verified, String> {
    let (bytes, index) = update::fetch_index(source, policy)?;
    state::accept_serial(ime_dir, source.channel, index.serial)?;
    let release = update::newer_release(&index.releases, source.channel, current, target)
        .ok_or("已是最新版本")?;
    let asset = release.assets.get(target).ok_or(NO_PACKAGE)?;
    let name = package_name(target)?;

    let cannot_store = |err: std::io::Error| format!("無法儲存安裝檔：{err}");
    temp::create_private_all(parent).map_err(cannot_store)?;
    remove_leftovers(parent);
    let ready = parent.join(READY);
    let package = match read_package(&ready.join(name), asset) {
        Ok(package) => package,
        Err(_) => fetch::download_installer(&asset.url, asset.size.unwrap_or_default(), policy)?,
    };
    let work = PrivateDir::new_in(parent, WORK_PREFIX).map_err(cannot_store)?;
    fs::write(work.path().join(INDEX_NAME), &bytes).map_err(cannot_store)?;
    fs::write(work.path().join(name), &package).map_err(cannot_store)?;
    let verified = verify(
        work.path(),
        source.channel,
        &source.keys,
        policy,
        target,
        current,
    )?;
    if fs::symlink_metadata(&ready).is_ok() {
        fs::remove_dir_all(&ready)
            .or_else(|_| fs::remove_file(&ready))
            .map_err(cannot_store)?;
    }
    fs::rename(work.path(), &ready).map_err(cannot_store)?;
    Ok(Verified {
        version: verified.version,
        serial: verified.serial,
        package: ready.join(name),
    })
}

/// What an interrupted run left behind.
fn remove_leftovers(parent: &Path) {
    let prefix = format!("{WORK_PREFIX}-");
    for entry in fs::read_dir(parent).into_iter().flatten().flatten() {
        if entry.file_name().to_string_lossy().starts_with(&prefix) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// Checks a downloaded folder without the network. It reads nothing outside `folder`: the
/// installing step runs elevated, where the user's folders may be another account's.
pub fn verify(
    folder: &Path,
    channel: Channel,
    keys: &[PublicKey],
    policy: &FetchPolicy,
    target: &str,
    current: &str,
) -> Result<Verified, String> {
    let path = folder.join(INDEX_NAME);
    let limit = update::MAX_INDEX_BYTES as u64;
    if file_len(&path)? > limit {
        return Err("更新資訊超過 64 KiB".to_owned());
    }
    let index = update::read_index(&read_at_most(&path, limit)?, channel, keys, policy)?;
    let release = update::newer_release(&index.releases, channel, current, target)
        .ok_or("沒有可以安裝的新版本")?;
    let asset = release.assets.get(target).ok_or(NO_PACKAGE)?;
    let package = folder.join(package_name(target)?);
    read_package(&package, asset)?;
    Ok(Verified {
        version: release.version.clone(),
        serial: index.serial,
        package,
    })
}

/// For the installing step, which keeps the serials it installed from in `installed`, where
/// the user cannot write: an older index, which may offer a release paused since, is refused.
/// What `installed` has to hold afterwards is left in `folder`, to be moved there only when
/// the install is done.
pub fn check_serial(
    folder: &Path,
    installed: &Path,
    channel: Channel,
    serial: u64,
) -> Result<(), String> {
    let text = state::serials_after_install(installed, channel, serial)?;
    fs::write(folder.join(SERIALS_NAME), text).map_err(|err| format!("無法寫入更新紀錄：{err}"))
}

fn read_package(path: &Path, asset: &Asset) -> Result<Vec<u8>, String> {
    let size = asset.size.unwrap_or_default();
    if file_len(path)? != size {
        return Err("安裝檔的大小不符".to_owned());
    }
    let bytes = read_at_most(path, size)?;
    if sha256_hex(&bytes) != asset.sha256 {
        return Err("安裝檔的 SHA-256 不符".to_owned());
    }
    Ok(bytes)
}

/// The size of a regular file; a link could point anywhere, so it is refused.
fn file_len(path: &Path) -> Result<u64, String> {
    let meta = fs::symlink_metadata(path).map_err(|err| cannot_read(path, &err))?;
    if !meta.is_file() {
        return Err(format!("{} 不是一般檔案", path.display()));
    }
    Ok(meta.len())
}

fn read_at_most(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|file| file.take(limit).read_to_end(&mut bytes))
        .map_err(|err| cannot_read(path, &err))?;
    Ok(bytes)
}

fn cannot_read(path: &Path, err: &std::io::Error) -> String {
    format!("無法讀取 {}：{err}", path.display())
}
