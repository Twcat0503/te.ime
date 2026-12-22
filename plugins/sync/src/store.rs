//! Where snapshots are kept: a folder another program syncs, or a hub. Both hold the same named
//! items: [`GROUP`] and one `<device>.tesync` per device.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::http::{Client, status_error};
use crate::state::Backend;

/// The salt and cost of the group key, and a check of the password; not secret.
pub const GROUP: &str = "group.txt";
pub const SNAPSHOT_EXTENSION: &str = ".tesync";

/// Item names: lowercase letters, digits, `.` and `-`, not starting with `.`.
pub fn valid_item(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-')
        && name
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_alphanumeric())
        && !name.contains("..")
}

#[derive(Debug)]
pub enum Store {
    Folder(PathBuf),
    Hub(Client),
}

impl Store {
    /// `temp`: this device's private folder, for curl's bodies.
    pub fn open(backend: &Backend, temp: &Path) -> Result<Store, String> {
        match backend {
            Backend::Folder(folder) => Ok(Store::Folder(folder.clone())),
            Backend::Hub { url, secret } => Ok(Store::Hub(Client::new(url, secret, temp)?)),
        }
    }

    /// Before anything is read: whether the address given is a hub at all.
    pub fn check(&self) -> io::Result<()> {
        match self {
            Store::Folder(_) => Ok(()),
            Store::Hub(client) => client.check_hub(),
        }
    }

    /// What went wrong, for the user. The hub's errors say it whole; the system's about a
    /// folder need to be told what was being done.
    pub fn failure(&self, what: &str, error: &io::Error) -> String {
        match self {
            Store::Folder(_) => format!("{what}：{error}"),
            Store::Hub(_) => error.to_string(),
        }
    }

    pub fn list(&self) -> io::Result<Vec<String>> {
        let mut names: Vec<String> = match self {
            Store::Folder(folder) => fs::read_dir(folder)?
                .filter_map(Result::ok)
                .filter_map(|e| e.file_name().into_string().ok())
                .collect(),
            Store::Hub(client) => {
                let response = client.request("GET", "/v1/items", None)?;
                check(response.status)?;
                String::from_utf8_lossy(&response.body)
                    .lines()
                    .map(str::to_owned)
                    .collect()
            }
        };
        names.retain(|name| valid_item(name));
        names.sort();
        Ok(names)
    }

    pub fn get(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        debug_assert!(valid_item(name));
        match self {
            Store::Folder(folder) => match fs::read(folder.join(name)) {
                Ok(bytes) => Ok(Some(bytes)),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
                Err(error) => Err(error),
            },
            Store::Hub(client) => {
                let response = client.request("GET", &format!("/v1/items/{name}"), None)?;
                if response.status == 404 {
                    return Ok(None);
                }
                check(response.status)?;
                Ok(Some(response.body))
            }
        }
    }

    /// Whole or not at all: a reader never sees half an item.
    pub fn put(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
        debug_assert!(valid_item(name));
        match self {
            Store::Folder(folder) => {
                if !folder.is_dir() {
                    return Err(io::Error::new(io::ErrorKind::NotFound, "同步資料夾不存在"));
                }
                let temporary = folder.join(format!(".{name}.{}.tmp", std::process::id()));
                fs::write(&temporary, bytes)?;
                fs::rename(&temporary, folder.join(name)).inspect_err(|_| {
                    let _ = fs::remove_file(&temporary);
                })
            }
            Store::Hub(client) => {
                let response = client.request("PUT", &format!("/v1/items/{name}"), Some(bytes))?;
                check(response.status)
            }
        }
    }
}

fn check(status: u16) -> io::Result<()> {
    match status {
        200..=299 => Ok(()),
        status => Err(status_error(status)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_names_stay_inside_the_store() {
        for name in ["group.txt", "0123456789abcdef.tesync", "a-b"] {
            assert!(valid_item(name), "{name}");
        }
        for name in [
            "",
            ".hidden",
            "../x",
            "a..b",
            "A.txt",
            "a/b",
            "a\\b",
            &"x".repeat(65),
        ] {
            assert!(!valid_item(name), "{name}");
        }
    }

    #[test]
    fn a_folder_keeps_items_whole() {
        let folder = std::env::temp_dir().join(format!("te-sync-store-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let store = Store::Folder(folder.clone());
        assert!(store.put("group.txt", b"x").is_err());
        fs::create_dir_all(&folder).unwrap();
        store.put("group.txt", b"salt").unwrap();
        store.put("0123456789abcdef.tesync", b"sealed").unwrap();
        fs::write(folder.join("Desktop.ini"), "").unwrap();
        fs::write(folder.join(".group.txt.1.tmp"), "").unwrap();
        assert_eq!(
            store.list().unwrap(),
            ["0123456789abcdef.tesync", "group.txt"]
        );
        assert_eq!(store.get("group.txt").unwrap(), Some(b"salt".to_vec()));
        assert_eq!(store.get("missing.txt").unwrap(), None);
        fs::remove_dir_all(&folder).unwrap();
    }
}
