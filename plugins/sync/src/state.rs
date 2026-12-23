//! This device's sync settings and memory, kept outside the te.ime folder because they hold the
//! group key: text services in app containers may read the te.ime folder, and it is the folder
//! being synced (docs/adr/0028-sync-plugin.md).

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use te_core::settings::is_valid_key;

use crate::crypto::{GroupKey, KEY_LEN, Kdf, SALT_LEN, hex, unhex};
use crate::secret::{self, Purpose, StorageKind, StoredSecret};
use crate::snapshot::{file_size_limit, valid_device};

const FILE: &str = "sync.ini";
const HEADER: &str = "# te-sync：這台裝置的同步設定，含有同步金鑰，請勿分享或放進同步資料夾";
const MAX_FILE_BYTES: u64 = 64 * 1024;

/// Settings keys kept device-local by default when syncing `settings.ini` across machines
/// (`disabled_plugins` is always kept device-local in addition to this list).
pub const DEFAULT_LOCAL_SETTINGS: [&str; 3] = ["font_scale", "preset", "punctuation_preset"];

/// Per-device selective sync options stored in `sync.ini`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncOptions {
    pub settings: bool,
    pub keymaps: bool,
    pub custom_words: bool,
    pub learned: bool,
    pub local_settings: Vec<String>,
}

impl Default for SyncOptions {
    fn default() -> Self {
        Self {
            settings: true,
            keymaps: true,
            custom_words: true,
            learned: true,
            local_settings: DEFAULT_LOCAL_SETTINGS
                .into_iter()
                .map(str::to_owned)
                .collect(),
        }
    }
}

/// Normalizes a list of setting key names: trims, lowercases, drops unknown keys and
/// `disabled_plugins` (always local), and deduplicates while preserving order.
pub fn normalize_local_settings(keys: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut out = Vec::new();
    for raw in keys {
        let key = raw.trim().to_ascii_lowercase();
        if key.is_empty() || key == "disabled_plugins" || !is_valid_key(&key) {
            continue;
        }
        if !out.contains(&key) {
            out.push(key);
        }
    }
    out
}

/// Parses `--local-settings` specs (`default`, `none`, or comma-separated valid setting keys).
pub fn parse_local_settings_spec(spec: &str) -> Result<Vec<String>, String> {
    let trimmed = spec.trim();
    if trimmed.eq_ignore_ascii_case("default") {
        return Ok(SyncOptions::default().local_settings);
    }
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for part in trimmed.split(',') {
        let key = part.trim().to_ascii_lowercase();
        if key.is_empty() || key == "disabled_plugins" {
            continue;
        }
        if !is_valid_key(&key) {
            return Err(format!("不認得的設定名稱：{}", part.trim()));
        }
        if !out.contains(&key) {
            out.push(key);
        }
    }
    Ok(out)
}

fn parse_bool_option(raw: Option<&&str>) -> Option<bool> {
    let value = raw?.trim();
    if value.eq_ignore_ascii_case("on")
        || value.eq_ignore_ascii_case("true")
        || value.eq_ignore_ascii_case("yes")
        || value == "1"
    {
        Some(true)
    } else if value.eq_ignore_ascii_case("off")
        || value.eq_ignore_ascii_case("false")
        || value.eq_ignore_ascii_case("no")
        || value == "0"
    {
        Some(false)
    } else {
        None
    }
}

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
    /// Where this device's secrets were loaded from or last saved to.
    pub secret_storage: StorageKind,
    /// Selective sync & local-settings exclusion options.
    pub options: SyncOptions,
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

    /// Reads the `device` ID from `sync.ini` without decrypting secrets, so `te-sync forget` can
    /// still clear OS keyring entries if the file's secret blob can no longer be opened.
    pub fn peek_device(dir: &Path) -> Option<String> {
        let text = fs::read_to_string(Self::path(dir)).ok()?;
        text.lines()
            .filter_map(|line| line.trim_end_matches('\r').split_once(" = "))
            .find(|(k, _)| *k == "device")
            .map(|(_, v)| v.trim())
            .filter(|id| valid_device(id))
            .map(str::to_owned)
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
        Self::parse(&fs::read_to_string(&path)?).map(Some)
    }

    fn parse(text: &str) -> io::Result<State> {
        let mut values: BTreeMap<&str, &str> = BTreeMap::new();
        let mut files = BTreeMap::new();
        for line in text.lines() {
            let line = line.trim_end_matches('\r');
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (key, value) = line.split_once(" = ").ok_or_else(invalid)?;
            if let Some(name) = key.strip_prefix("file.") {
                if file_size_limit(name).is_none() {
                    continue;
                }
                let mut fields = value.split(' ');
                let tracked = Tracked {
                    version: fields
                        .next()
                        .and_then(|v| v.parse().ok())
                        .ok_or_else(invalid)?,
                    author: fields
                        .next()
                        .filter(|a| valid_device(a))
                        .ok_or_else(invalid)?
                        .to_owned(),
                    hash: match fields.next().ok_or_else(invalid)? {
                        "-" => None,
                        hash => Some(u64::from_str_radix(hash, 16).map_err(|_| invalid())?),
                    },
                };
                files.insert(name.to_owned(), tracked);
            } else {
                values.insert(key, value);
            }
        }
        if values.get("format") != Some(&"1") {
            return Err(invalid());
        }
        let number = |key| values.get(key).and_then(|v| v.parse::<u32>().ok());
        let kdf = Kdf {
            memory_kib: number("memory_kib").ok_or_else(invalid)?,
            passes: number("passes").ok_or_else(invalid)?,
            lanes: number("lanes").ok_or_else(invalid)?,
        };
        let stored_key = read_stored_secret(&values, "key").ok_or_else(invalid)?;
        let secret_storage = stored_key.kind();
        let key_hex = secret::load(Purpose::GroupKey, &stored_key)?;
        let key = GroupKey::from_parts(
            values
                .get("salt")
                .and_then(|s| unhex::<SALT_LEN>(s))
                .ok_or_else(invalid)?,
            kdf,
            unhex::<KEY_LEN>(&key_hex).ok_or_else(invalid)?,
        );
        let backend = match *values.get("backend").ok_or_else(invalid)? {
            "folder" => Backend::Folder(PathBuf::from(*values.get("folder").ok_or_else(invalid)?)),
            "hub" => {
                let stored_secret = read_stored_secret(&values, "secret").ok_or_else(invalid)?;
                let hub_secret = secret::load(Purpose::HubSecret, &stored_secret)?;
                Backend::Hub {
                    url: (*values.get("hub").ok_or_else(invalid)?).to_owned(),
                    secret: hub_secret,
                }
            }
            _ => return Err(invalid()),
        };
        let mut options = SyncOptions::default();
        if let Some(v) = parse_bool_option(values.get("sync_settings")) {
            options.settings = v;
        }
        if let Some(v) = parse_bool_option(values.get("sync_keymaps")) {
            options.keymaps = v;
        }
        if let Some(v) = parse_bool_option(values.get("sync_custom_words")) {
            options.custom_words = v;
        }
        if let Some(v) = parse_bool_option(values.get("sync_learned")) {
            options.learned = v;
        }
        if let Some(&raw_local) = values.get("local_settings") {
            let trimmed = raw_local.trim();
            if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
                options.local_settings = Vec::new();
            } else {
                options.local_settings =
                    normalize_local_settings(trimmed.split(',').map(str::to_owned));
            }
        }
        Ok(State {
            device: values
                .get("device")
                .filter(|d| valid_device(d))
                .ok_or_else(invalid)?
                .to_string(),
            backend,
            key,
            secret_storage,
            options,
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

    fn to_text(&self, stored_key: &StoredSecret, stored_secret: Option<&StoredSecret>) -> String {
        let on_off = |b: bool| if b { "on" } else { "off" };
        let local_value = if self.options.local_settings.is_empty() {
            "none".to_owned()
        } else {
            self.options.local_settings.join(", ")
        };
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
            Backend::Hub { url, .. } => {
                lines.push("backend = hub".to_owned());
                lines.push(format!("hub = {url}"));
                if let Some(secret) = stored_secret {
                    lines.push(format_stored_secret("secret", secret));
                }
            }
        }
        let kdf = self.key.kdf;
        lines.extend([
            format!("salt = {}", hex(&self.key.salt)),
            format!("memory_kib = {}", kdf.memory_kib),
            format!("passes = {}", kdf.passes),
            format!("lanes = {}", kdf.lanes),
            format_stored_secret("key", stored_key),
            format!("founder = {}", if self.founder { "yes" } else { "no" }),
            format!("last_sync = {}", self.last_sync),
            format!("sync_settings = {}", on_off(self.options.settings)),
            format!("sync_keymaps = {}", on_off(self.options.keymaps)),
            format!("sync_custom_words = {}", on_off(self.options.custom_words)),
            format!("sync_learned = {}", on_off(self.options.learned)),
            format!("local_settings = {local_value}"),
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

    /// Written whole, readable by this user only, storing secrets in the OS credential store when
    /// available (and migrating legacy plaintext `sync.ini` automatically).
    pub fn save(&mut self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let stored_key = secret::store(Purpose::GroupKey, &self.device, &hex(self.key.key()));
        let stored_secret = match &self.backend {
            Backend::Hub { secret, .. } => {
                Some(secret::store(Purpose::HubSecret, &self.device, secret))
            }
            Backend::Folder(_) => {
                secret::delete(Purpose::HubSecret, &self.device);
                None
            }
        };
        self.secret_storage = stored_key.kind();
        let path = Self::path(dir);
        let temporary = path.with_extension("new");
        write_private(
            &temporary,
            self.to_text(&stored_key, stored_secret.as_ref()).as_bytes(),
        )?;
        fs::rename(&temporary, &path).inspect_err(|_| {
            let _ = fs::remove_file(&temporary);
        })
    }
}

fn read_stored_secret(values: &BTreeMap<&str, &str>, prefix: &str) -> Option<StoredSecret> {
    let dpapi = format!("{prefix}_dpapi");
    if let Some(v) = values.get(dpapi.as_str()) {
        return Some(StoredSecret::Dpapi((*v).to_owned()));
    }
    let keychain = format!("{prefix}_keychain");
    if let Some(v) = values.get(keychain.as_str()) {
        return Some(StoredSecret::Keychain((*v).to_owned()));
    }
    let ss = format!("{prefix}_secret_service");
    if let Some(v) = values.get(ss.as_str()) {
        return Some(StoredSecret::SecretService((*v).to_owned()));
    }
    values
        .get(prefix)
        .map(|v| StoredSecret::Plain((*v).to_owned()))
}

fn format_stored_secret(prefix: &str, stored: &StoredSecret) -> String {
    match stored {
        StoredSecret::Dpapi(v) => format!("{prefix}_dpapi = {v}"),
        StoredSecret::Keychain(v) => format!("{prefix}_keychain = {v}"),
        StoredSecret::SecretService(v) => format!("{prefix}_secret_service = {v}"),
        StoredSecret::Plain(v) => format!("{prefix} = {v}"),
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
            secret_storage: StorageKind::File,
            options: SyncOptions::default(),
            founder: true,
            files,
            last_sync: 1_800_000_000,
            uploaded: Some(0x0123_4567_89ab_cdef),
        }
    }

    #[test]
    fn damaged_states_are_refused_or_read_back() {
        let hub = Backend::Hub {
            url: "https://hub.example/te".to_owned(),
            secret: "s3cret0123456789".to_owned(),
        };
        let folder = Backend::Folder(PathBuf::from("drive").join("te.ime sync"));
        let text = |state: &State| {
            let secret = match &state.backend {
                Backend::Hub { secret, .. } => Some(StoredSecret::Plain(secret.clone())),
                Backend::Folder(_) => None,
            };
            let key = StoredSecret::Plain(hex(state.key.key()));
            state.to_text(&key, secret.as_ref())
        };
        let samples = [text(&sample(hub)), text(&sample(folder))];
        crate::damage::over_damaged_text(&[&samples[0], &samples[1]], |damaged| {
            if let Ok(state) = State::parse(damaged) {
                assert_eq!(State::parse(&text(&state)).unwrap(), state);
            }
        });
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
                secret: "s3cret0123456789".to_owned(),
            },
        ] {
            let mut state = sample(backend);
            state.save(&dir).unwrap();
            let loaded = State::load(&dir).unwrap().unwrap();
            assert_eq!(loaded, state);
            #[cfg(windows)]
            {
                assert_eq!(loaded.secret_storage, StorageKind::Dpapi);
                let raw = fs::read_to_string(State::path(&dir)).unwrap();
                assert!(raw.contains("key_dpapi = "));
                assert!(!raw.contains("\nkey = "));
                assert!(!raw.contains("s3cret0123456789"));
            }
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
        // Legacy plaintext format without selective sync keys loads with defaults and upgrades.
        let legacy = format!(
            "format = 1\ndevice = 0123456789abcdef\nbackend = hub\nhub = https://hub.example/te\n\
             secret = legacysecret0123456\nsalt = {}\nmemory_kib = 64\npasses = 1\nlanes = 1\n\
             key = {}\nfounder = yes\nlast_sync = 42\n",
            hex(&[3; SALT_LEN]),
            hex(&[9; KEY_LEN])
        );
        fs::write(State::path(&dir), legacy).unwrap();
        let mut migrated = State::load(&dir).unwrap().unwrap();
        assert_eq!(migrated.secret_storage, StorageKind::File);
        assert_eq!(migrated.options, SyncOptions::default());
        migrated.options.keymaps = false;
        migrated.options.local_settings = parse_local_settings_spec("none").unwrap();
        migrated.save(&dir).unwrap();
        assert_eq!(State::load(&dir).unwrap(), Some(migrated));
        assert!(parse_local_settings_spec("font_scale, invalid_setting").is_err());
        assert_eq!(
            parse_local_settings_spec("FONT_SCALE, disabled_plugins, font_scale, preset").unwrap(),
            vec!["font_scale", "preset"]
        );
        secret::delete(Purpose::GroupKey, "0123456789abcdef");
        secret::delete(Purpose::HubSecret, "0123456789abcdef");

        fs::write(State::path(&dir), "format = 2\n").unwrap();
        assert!(State::load(&dir).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }
}
