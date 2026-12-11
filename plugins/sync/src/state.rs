//! This device's sync settings and memory, kept outside the te.ime folder because they hold the
//! group key: text services in app containers may read the te.ime folder, and it is the folder
//! being synced (docs/adr/0028-sync-plugin.md).

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::crypto::{GroupKey, KEY_LEN, Kdf, SALT_LEN, hex, unhex};
use crate::snapshot::valid_device;

const FILE: &str = "sync.ini";
const HEADER: &str = "# te-sync：這台裝置的同步設定，含有同步金鑰，請勿分享或放進同步資料夾";
const MAX_FILE_BYTES: u64 = 64 * 1024;

/// Where snapshots are kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Backend {
    /// A folder another program syncs: a cloud drive, a network share.
    Folder(PathBuf),
    /// A hub: `te-sync hub serve` or the Cloudflare Worker, reached with a secret.
    Hub { url: String, secret: String },
}

/// A synced file as this device last saw it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tracked {
    pub version: u64,
    pub author: String,
    /// Of the content then; `None` while the file was missing.
    pub hash: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    pub device: String,
    pub backend: Backend,
    pub key: GroupKey,
    /// This device made the sync group: its files win over joining devices' at first.
    pub founder: bool,
    pub files: BTreeMap<String, Tracked>,
    /// Seconds since 1970; 0 before the first sync.
    pub last_sync: u64,
    /// Of the snapshot last uploaded, but for its time: an unchanged one is not uploaded again.
    pub uploaded: Option<u64>,
}

impl State {
    pub fn path(dir: &Path) -> PathBuf {
        dir.join(FILE)
    }

    pub fn load(dir: &Path) -> io::Result<Option<State>> {
        let path = Self::path(dir);
        let metadata = match fs::metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        if metadata.len() > MAX_FILE_BYTES {
            return Err(invalid());
        }
        Self::parse(&fs::read_to_string(&path)?)
            .map(Some)
            .ok_or_else(invalid)
    }

    fn parse(text: &str) -> Option<State> {
        let mut values: BTreeMap<&str, &str> = BTreeMap::new();
        let mut files = BTreeMap::new();
        for line in text.lines() {
            let line = line.trim_end_matches('\r');
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (key, value) = line.split_once(" = ")?;
            if let Some(name) = key.strip_prefix("file.") {
                let mut fields = value.split(' ');
                let tracked = Tracked {
                    version: fields.next()?.parse().ok()?,
                    author: fields.next().filter(|a| valid_device(a))?.to_owned(),
                    hash: match fields.next()? {
                        "-" => None,
                        hash => Some(u64::from_str_radix(hash, 16).ok()?),
                    },
                };
                files.insert(name.to_owned(), tracked);
            } else {
                values.insert(key, value);
            }
        }
        if values.get("format") != Some(&"1") {
            return None;
        }
        let number = |key| values.get(key)?.parse::<u32>().ok();
        let kdf = Kdf {
            memory_kib: number("memory_kib")?,
            passes: number("passes")?,
            lanes: number("lanes")?,
        };
        let key = GroupKey::from_parts(
            unhex::<SALT_LEN>(values.get("salt")?)?,
            kdf,
            unhex::<KEY_LEN>(values.get("key")?)?,
        );
        let backend = match *values.get("backend")? {
            "folder" => Backend::Folder(PathBuf::from(values.get("folder")?)),
            "hub" => Backend::Hub {
                url: (*values.get("hub")?).to_owned(),
                secret: (*values.get("secret")?).to_owned(),
            },
            _ => return None,
        };
        Some(State {
            device: values
                .get("device")
                .filter(|d| valid_device(d))?
                .to_string(),
            backend,
            key,
            founder: values.get("founder") == Some(&"yes"),
            files,
            last_sync: values
                .get("last_sync")
                .and_then(|t| t.parse().ok())
                .unwrap_or(0),
            uploaded: values
                .get("uploaded")
                .and_then(|h| u64::from_str_radix(h, 16).ok()),
        })
    }

    fn to_text(&self) -> String {
        let mut lines = vec![
            HEADER.to_owned(),
            "format = 1".to_owned(),
            format!("device = {}", self.device),
        ];
        match &self.backend {
            Backend::Folder(folder) => {
                lines.push("backend = folder".to_owned());
                lines.push(format!("folder = {}", folder.display()));
            }
            Backend::Hub { url, secret } => {
                lines.push("backend = hub".to_owned());
                lines.push(format!("hub = {url}"));
                lines.push(format!("secret = {secret}"));
            }
        }
        let kdf = self.key.kdf;
        lines.extend([
            format!("salt = {}", hex(&self.key.salt)),
            format!("memory_kib = {}", kdf.memory_kib),
            format!("passes = {}", kdf.passes),
            format!("lanes = {}", kdf.lanes),
            format!("key = {}", hex(self.key.key())),
            format!("founder = {}", if self.founder { "yes" } else { "no" }),
            format!("last_sync = {}", self.last_sync),
        ]);
        if let Some(uploaded) = self.uploaded {
            lines.push(format!("uploaded = {uploaded:016x}"));
        }
        for (name, tracked) in &self.files {
            let hash = tracked.hash.map_or("-".to_owned(), |h| format!("{h:016x}"));
            lines.push(format!(
                "file.{name} = {} {} {hash}",
                tracked.version, tracked.author
            ));
        }
        let mut text = lines.join("\n");
        text.push('\n');
        text
    }

    /// Written whole, readable by this user only.
    pub fn save(&self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let path = Self::path(dir);
        let temporary = path.with_extension("new");
        write_private(&temporary, self.to_text().as_bytes())?;
        fs::rename(&temporary, &path).inspect_err(|_| {
            let _ = fs::remove_file(&temporary);
        })
    }
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "同步設定檔格式不正確")
}

#[cfg(unix)]
pub fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(bytes)
}

/// The per-user local application data folder is the user's own already.
#[cfg(not(unix))]
pub fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    fs::write(path, bytes)
}

/// `%LOCALAPPDATA%\te.ime\sync`, `~/Library/Application Support/te.ime-sync`, or
/// `$XDG_STATE_HOME/te.ime/sync` (`~/.local/state/te.ime/sync`).
pub fn default_dir() -> Option<PathBuf> {
    let absolute = |name: &str| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    if cfg!(windows) {
        Some(absolute("LOCALAPPDATA")?.join("te.ime").join("sync"))
    } else if cfg!(target_os = "macos") {
        Some(
            absolute("HOME")?
                .join("Library")
                .join("Application Support")
                .join("te.ime-sync"),
        )
    } else {
        let state = absolute("XDG_STATE_HOME")
            .or_else(|| Some(absolute("HOME")?.join(".local").join("state")))?;
        Some(state.join("te.ime").join("sync"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::TEST_KDF;

    fn sample(backend: Backend) -> State {
        let mut files = BTreeMap::new();
        files.insert(
            "settings.ini".to_owned(),
            Tracked {
                version: 4,
                author: "0123456789abcdef".to_owned(),
                hash: Some(0xdead_beef),
            },
        );
        files.insert(
            "user-phrases.txt".to_owned(),
            Tracked {
                version: 0,
                author: "0123456789abcdef".to_owned(),
                hash: None,
            },
        );
        State {
            device: "0123456789abcdef".to_owned(),
            backend,
            key: GroupKey::from_parts([3; SALT_LEN], TEST_KDF, [9; KEY_LEN]),
            founder: true,
            files,
            last_sync: 1_800_000_000,
            uploaded: Some(0x0123_4567_89ab_cdef),
        }
    }

    #[test]
    fn states_read_back() {
        let dir = std::env::temp_dir().join(format!("te-sync-state-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(State::load(&dir).unwrap(), None);
        for backend in [
            Backend::Folder(PathBuf::from("drive").join("te.ime sync")),
            Backend::Hub {
                url: "https://hub.example/te".to_owned(),
                secret: "s3cret".to_owned(),
            },
        ] {
            let state = sample(backend);
            state.save(&dir).unwrap();
            assert_eq!(State::load(&dir).unwrap(), Some(state));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(State::path(&dir))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        fs::write(State::path(&dir), "format = 2\n").unwrap();
        assert!(State::load(&dir).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }
}
