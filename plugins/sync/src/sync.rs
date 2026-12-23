//! Joining a sync group and one round of sync (docs/adr/0028-sync-plugin.md): read every other
//! device's snapshot, take what is newer, then upload this device's own.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use te_core::Platform;
use te_core::settings::{self, FILE_NAME as SETTINGS_FILE};
use te_core::user_dict::{
    forget_learned, import_learned, import_learned_english, read_learned_state,
};
use te_core::zhuyin::{KEYMAPS_DIR, ZhuyinLayout};

use crate::crypto::{GroupKey, Kdf, SALT_LEN, hex, random, unhex, unhex_vec};
use crate::snapshot::{
    FileEntry, MAX_KEYMAPS, SYNCED_FILES, Snapshot, file_size_limit, is_keymap_file,
};
use crate::state::{Backend, State, SyncOptions, Tracked};
use crate::store::{GROUP, SNAPSHOT_EXTENSION, Store};

/// Sealed into the group file, so a joining device knows a wrong password before it syncs.
const CHECK: &[u8] = b"te-sync group check 1";
const GROUP_HEADER: &str = "# te-sync 同步群組：金鑰的鹽與成本，不是祕密";

#[derive(Debug, Clone)]
pub struct Paths {
    /// The te.ime folder: settings, custom words, learned words.
    pub ime: PathBuf,
    /// This device's private sync folder.
    pub state: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Group {
    salt: [u8; SALT_LEN],
    kdf: Kdf,
    check: Vec<u8>,
}

impl Group {
    fn to_text(&self) -> String {
        format!(
            "{GROUP_HEADER}\nformat = 1\nsalt = {}\nmemory_kib = {}\npasses = {}\nlanes = {}\ncheck = {}\n",
            hex(&self.salt),
            self.kdf.memory_kib,
            self.kdf.passes,
            self.kdf.lanes,
            hex(&self.check)
        )
    }

    fn parse(bytes: &[u8]) -> Option<Group> {
        let text = std::str::from_utf8(bytes).ok()?;
        let value = |key: &str| {
            text.lines()
                .filter_map(|line| line.split_once(" = "))
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v.trim())
        };
        if value("format")? != "1" {
            return None;
        }
        let number = |key| value(key)?.parse::<u32>().ok();
        let check = unhex_vec(value("check")?)?;
        let kdf = Kdf {
            memory_kib: number("memory_kib")?,
            passes: number("passes")?,
            lanes: number("lanes")?,
        };
        kdf.valid().then_some(Group {
            salt: unhex(value("salt")?)?,
            kdf,
            check,
        })
    }
}

/// Whether `backend` holds a sync group already, which a device joins with its password.
pub fn group_exists(paths: &Paths, backend: &Backend) -> Result<bool, String> {
    let store = Store::open(backend, &paths.state)?;
    let group = store
        .check()
        .and_then(|()| store.get(GROUP))
        .map_err(|e| store.failure("無法讀取同步群組", &e))?;
    Ok(group.is_some())
}

/// Sets this device up for the group kept in `backend`: makes the group when there is none,
/// otherwise checks the password against it. Returns the state, saved, and whether the group
/// was made now.
pub fn setup(
    paths: &Paths,
    backend: Backend,
    password: &str,
    kdf: Kdf,
) -> Result<(State, bool), String> {
    let store = Store::open(&backend, &paths.state)?;
    let existing = store
        .get(GROUP)
        .map_err(|e| store.failure("無法讀取同步群組", &e))?;
    let (key, made) = match existing {
        Some(bytes) => {
            let group = Group::parse(&bytes).ok_or("同步群組檔格式不正確")?;
            let key = derive(password, group.salt, group.kdf)?;
            if key.open(&group.check).as_deref() != Ok(CHECK) {
                return Err("同步密碼不正確".to_owned());
            }
            (key, false)
        }
        None => {
            let salt = random().map_err(|e| e.to_string())?;
            let key = derive(password, salt, kdf)?;
            let check = key.seal(CHECK).map_err(|e| e.to_string())?;
            let group = Group { salt, kdf, check };
            store
                .put(GROUP, group.to_text().as_bytes())
                .map_err(|e| store.failure("無法建立同步群組", &e))?;
            (key, true)
        }
    };
    // Setting up again, after a new hub address or password, keeps what the user chose to sync.
    let (device, options) = match State::load(&paths.state) {
        Ok(Some(state)) => (state.device, state.options),
        _ => (
            hex(&random::<8>().map_err(|e| e.to_string())?),
            SyncOptions::default(),
        ),
    };
    let mut state = State {
        device,
        backend,
        key,
        secret_storage: crate::secret::StorageKind::File,
        options,
        founder: made,
        files: Default::default(),
        last_sync: 0,
        uploaded: None,
    };
    state
        .save(&paths.state)
        .map_err(|e| format!("無法儲存同步設定：{e}"))?;
    Ok((state, made))
}

fn derive(password: &str, salt: [u8; SALT_LEN], kdf: Kdf) -> Result<GroupKey, String> {
    GroupKey::derive(password, salt, kdf).map_err(|e| e.to_string())
}

/// What one round did.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Report {
    /// Other devices whose snapshots were read.
    pub devices: usize,
    /// Snapshots that could not be opened or read.
    pub skipped: usize,
    /// Learned words taken from other devices.
    pub words: usize,
    /// Synced files replaced with another device's copy.
    pub files: Vec<String>,
    /// Learned words were forgotten because another device forgot them.
    pub forgot: bool,
    /// This device's snapshot was uploaded: it changed, or was missing.
    pub uploaded: bool,
}

pub fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

pub fn sync_once(paths: &Paths, state: &mut State) -> Result<Report, String> {
    let store = Store::open(&state.backend, &paths.state)?;
    let fail = |what: &str, error: io::Error| format!("{what}：{error}");
    let group = store
        .get(GROUP)
        .map_err(|e| store.failure("無法讀取同步群組", &e))?
        .and_then(|bytes| Group::parse(&bytes));
    if !group.is_some_and(|g| g.salt == state.key.salt && g.kdf == state.key.kdf) {
        return Err("同步群組不見了或已重新建立：請重新設定同步".to_owned());
    }
    note_tracked_local_changes(&paths.ime, state);

    let mut report = Report::default();
    let own = format!("{}{SNAPSHOT_EXTENSION}", state.device);
    let mut remotes = Vec::new();
    let names = store
        .list()
        .map_err(|e| store.failure("無法列出同步資料", &e))?;
    let published = names.contains(&own);
    for name in names {
        if !name.ends_with(SNAPSHOT_EXTENSION) || name == own {
            continue;
        }
        let Some(bytes) = store
            .get(&name)
            .map_err(|e| store.failure("無法讀取同步資料", &e))?
        else {
            continue;
        };
        let snapshot = state
            .key
            .open(&bytes)
            .ok()
            .and_then(|plain| Snapshot::parse(&plain))
            .filter(|s| format!("{}{SNAPSHOT_EXTENSION}", s.device) == name);
        match snapshot {
            Some(snapshot) => remotes.push(snapshot),
            None => report.skipped += 1,
        }
    }
    report.devices = remotes.len();

    // Forgetting first, so that words forgotten elsewhere are not taken back in.
    if state.options.learned {
        let local = read_learned_state(&paths.ime);
        let cleared = remotes.iter().map(|s| s.cleared).max().unwrap_or(0);
        if cleared > local.forgotten_through {
            forget_learned(&paths.ime, Some(cleared)).map_err(|e| fail("無法清除記住的詞", e))?;
            report.forgot = true;
        }
        for remote in &remotes {
            if !remote.learned.is_empty() {
                report.words += import_learned(&paths.ime, &remote.learned)
                    .map_err(|e| fail("無法加入其他裝置記住的詞", e))?;
            }
            if !remote.learned_english.is_empty() {
                report.words += import_learned_english(&paths.ime, &remote.learned_english)
                    .map_err(|e| fail("無法加入其他裝置記住的英文詞", e))?;
            }
        }
    }
    let candidate_files = collect_sync_targets(&paths.ime, state, &remotes);
    for (name, max) in &candidate_files {
        if !file_enabled(name, &state.options) {
            continue;
        }
        let best = remotes
            .iter()
            .flat_map(|s| &s.files)
            .filter(|f| f.name == *name && f.content.as_ref().is_none_or(|c| c.len() <= *max))
            .max_by(|a, b| (a.version, &a.author).cmp(&(b.version, &b.author)));
        let Some(best) = best else {
            continue;
        };
        let wins = state
            .files
            .get(name)
            .is_none_or(|t| best.beats(t.version, &t.author));
        if wins {
            // Written before the group's file first came here, or at the same time as it.
            let own_words = is_custom_words(name)
                && state.files.get(name).is_none_or(|tracked| {
                    tracked.author == state.device && tracked.version == best.version
                });
            let merged = if own_words {
                keep_own_words(&paths.ime.join(name), best.content.as_deref(), *max)
                    .map_err(|e| fail(&format!("無法備份 {name}"), e))?
            } else {
                None
            };
            let (version, author) = match &merged {
                Some(_) => (best.version + 1, state.device.clone()),
                None => (best.version, best.author.clone()),
            };
            // Under the lock te.ime's saves take, so a settings window or a shortcut saving at
            // the same moment is neither undone halfway nor read half written
            // (docs/adr/0034-punctuation-width.md decision 5).
            let _lock = match name.as_str() {
                SETTINGS_FILE => Some(
                    settings::hold_lock(&paths.ime.join(name))
                        .map_err(|e| fail(&format!("無法更新 {name}"), e))?,
                ),
                _ => None,
            };
            let content = match name.as_str() {
                SETTINGS_FILE => keep_local_settings(
                    &paths.ime,
                    best.content.as_deref(),
                    &state.options.local_settings,
                ),
                _ => merged.or_else(|| best.content.clone()),
            };
            apply_file(&paths.ime, name, content.as_deref())
                .map_err(|e| fail(&format!("無法更新 {name}"), e))?;
            state.files.insert(
                name.clone(),
                Tracked {
                    version,
                    author,
                    hash: content
                        .as_deref()
                        .map(|bytes| file_change_hash(name, bytes, &state.options)),
                },
            );
            report.files.push(name.clone());
        }
    }
    if (!report.files.is_empty() || report.words > 0 || report.forgot) && paths.ime.is_dir() {
        let _ = crate::acl::allow_app_containers(&paths.ime);
    }

    note_untracked_local_files(&paths.ime, state);

    let mut keymap_count = 0usize;
    let mut files = Vec::new();
    for (name, tracked) in &state.files {
        if !file_enabled(name, &state.options) {
            continue;
        }
        let Some(max) = file_size_limit(name) else {
            continue;
        };
        if is_keymap_file(name) {
            if keymap_count >= MAX_KEYMAPS {
                continue;
            }
            keymap_count += 1;
        }
        let Ok(content) = read_file(&paths.ime.join(name), max) else {
            continue;
        };
        files.push(FileEntry {
            name: name.clone(),
            version: tracked.version,
            author: tracked.author.clone(),
            content,
        });
    }
    let (cleared, learned, learned_english) = if state.options.learned {
        let learned = read_learned_state(&paths.ime);
        let learned_english = if learned.english_text.lines().count() > 1 {
            learned.english_text
        } else {
            String::new()
        };
        (learned.forgotten_through, learned.text, learned_english)
    } else {
        (0, String::new(), String::new())
    };
    let mut snapshot = Snapshot {
        device: state.device.clone(),
        time: 0,
        cleared,
        files,
        learned,
        learned_english,
    };
    // Every round would otherwise upload: a cloud drive syncing the file each time, a hub on a
    // free plan running out of writes. Hash settings after normalizing local-only keys so
    // changing e.g. `font_scale` or `disabled_plugins` neither bumps versions nor re-uploads.
    let content = snapshot_digest(&snapshot, &state.options);
    snapshot.time = now_seconds();
    if !published || state.uploaded != Some(content) {
        let sealed = state
            .key
            .seal(&snapshot.to_bytes())
            .map_err(|e| fail("無法加密", e))?;
        store
            .put(&own, &sealed)
            .map_err(|e| store.failure("無法上傳", &e))?;
        state.uploaded = Some(content);
        report.uploaded = true;
    }
    state.last_sync = snapshot.time;
    state
        .save(&paths.state)
        .map_err(|e| fail("無法儲存同步設定", e))?;
    Ok(report)
}

/// Collects the fixed synced files plus any custom keymap files (`keymaps/<name>.ini`) known
/// locally, tracked previously, or present in remote snapshots.
fn collect_sync_targets(ime: &Path, state: &State, remotes: &[Snapshot]) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = SYNCED_FILES
        .iter()
        .map(|&(name, max)| (name.to_owned(), max))
        .collect();
    let mut keymaps = BTreeSet::new();
    for stem in ZhuyinLayout::list_custom_layouts(ime) {
        keymaps.insert(format!("{KEYMAPS_DIR}/{stem}.ini"));
    }
    for name in state.files.keys() {
        if is_keymap_file(name) {
            keymaps.insert(name.clone());
        }
    }
    for remote in remotes {
        for entry in &remote.files {
            if is_keymap_file(&entry.name) {
                keymaps.insert(entry.name.clone());
            }
        }
    }
    for name in keymaps.into_iter().take(MAX_KEYMAPS) {
        if let Some(max) = file_size_limit(&name) {
            out.push((name, max));
        }
    }
    out
}

fn is_custom_words(name: &str) -> bool {
    matches!(name, "user-phrases.txt" | "user-english.txt")
}

/// The group's custom words with this device's own at `path` after them, when it has any the
/// group does not: unlike settings, they would be gone for good
/// (docs/adr/0028-sync-plugin.md decision 6). A file that cannot be merged is kept beside it,
/// since the group's is about to replace it.
fn keep_own_words(path: &Path, group: Option<&[u8]>, max: usize) -> io::Result<Option<Vec<u8>>> {
    let own = match read_file(path, max) {
        Ok(None) => return Ok(None),
        own => own.ok().flatten(),
    };
    let group = group.unwrap_or_default();
    match own.and_then(|own| with_own_words(group, &own, max)) {
        Some(merged) => Ok((merged != group).then_some(merged)),
        None => {
            fs::copy(path, path.with_extension("txt.bak"))?;
            Ok(None)
        }
    }
}

/// `None` when either is not UTF-8, or both together are larger than `max`.
fn with_own_words(group: &[u8], own: &[u8], max: usize) -> Option<Vec<u8>> {
    let group = str::from_utf8(group).ok()?;
    let own = str::from_utf8(own).ok()?;
    let mut known: BTreeSet<&str> = group.lines().map(str::trim).collect();
    let mut merged = group.to_owned();
    for line in own.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') || !known.insert(line) {
            continue;
        }
        if !merged.is_empty() && !merged.ends_with('\n') {
            merged.push('\n');
        }
        merged.push_str(line);
        merged.push('\n');
    }
    (merged.len() <= max).then(|| merged.into_bytes())
}

fn file_enabled(name: &str, options: &SyncOptions) -> bool {
    match name {
        SETTINGS_FILE => options.settings,
        name if is_custom_words(name) => options.custom_words,
        other if is_keymap_file(other) => options.keymaps,
        _ => false,
    }
}

fn snapshot_digest(snapshot: &Snapshot, options: &SyncOptions) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let feed = |h: &mut u64, bytes: &[u8]| {
        for &b in bytes {
            *h = (*h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
        *h = (*h ^ 0xff).wrapping_mul(0x0100_0000_01b3);
    };
    feed(&mut hash, snapshot.device.as_bytes());
    feed(&mut hash, &snapshot.cleared.to_le_bytes());
    feed(&mut hash, snapshot.learned.as_bytes());
    feed(&mut hash, snapshot.learned_english.as_bytes());
    for file in &snapshot.files {
        feed(&mut hash, file.name.as_bytes());
        feed(&mut hash, &file.version.to_le_bytes());
        feed(&mut hash, file.author.as_bytes());
        match &file.content {
            Some(bytes) => {
                let fh = file_change_hash(&file.name, bytes, options);
                feed(&mut hash, &fh.to_le_bytes());
            }
            None => feed(&mut hash, &[0]),
        }
    }
    hash
}

fn file_change_hash(name: &str, bytes: &[u8], options: &SyncOptions) -> u64 {
    if name == SETTINGS_FILE {
        let normalized = settings::normalize_for_sync_hash(
            &String::from_utf8_lossy(bytes),
            &options.local_settings,
            Platform::current(),
        );
        fnv1a(normalized.as_bytes())
    } else {
        fnv1a(bytes)
    }
}

/// Already-tracked files changed here since the last round get a bumped version authored by
/// this device before reading remotes so intentional edits still propagate.
fn note_tracked_local_changes(ime: &Path, state: &mut State) {
    let targets = collect_sync_targets(ime, state, &[]);
    for (name, max) in targets {
        if !file_enabled(&name, &state.options) {
            continue;
        }
        let Some(tracked) = state.files.get_mut(&name) else {
            continue;
        };
        // Too large or unreadable: left out of this round, neither changed nor deleted.
        let Ok(content) = read_file(&ime.join(&name), max) else {
            continue;
        };
        let hash = content
            .as_deref()
            .map(|bytes| file_change_hash(&name, bytes, &state.options));
        if tracked.hash != hash {
            tracked.version += 1;
            tracked.author.clone_from(&state.device);
            tracked.hash = hash;
        }
    }
}

/// Untracked local files are recorded after pulling remotes so remote group copies always win on
/// first join or when re-enabling a category, avoiding version-1 device-ID tie races.
fn note_untracked_local_files(ime: &Path, state: &mut State) {
    let targets = collect_sync_targets(ime, state, &[]);
    for (name, max) in targets {
        if !file_enabled(&name, &state.options) || state.files.contains_key(&name) {
            continue;
        }
        let Ok(Some(content)) = read_file(&ime.join(&name), max) else {
            continue;
        };
        let hash = file_change_hash(&name, &content, &state.options);
        state.files.insert(
            name,
            Tracked {
                version: 1,
                author: state.device.clone(),
                hash: Some(hash),
            },
        );
    }
}

/// Another device's settings with this device's `disabled_plugins` and `local_keys` kept intact.
fn keep_local_settings(
    ime: &Path,
    remote: Option<&[u8]>,
    local_keys: &[String],
) -> Option<Vec<u8>> {
    let remote = remote?;
    let local_bytes = fs::read(ime.join(SETTINGS_FILE)).unwrap_or_default();
    let local_text = String::from_utf8_lossy(&local_bytes);
    let remote_text = String::from_utf8_lossy(remote);
    Some(
        settings::merge_local_keys(&remote_text, &local_text, local_keys, Platform::current())
            .into_bytes(),
    )
}

/// `None` for a missing file.
fn read_file(path: &Path, max: usize) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) if bytes.len() > max => Err(io::ErrorKind::InvalidData.into()),
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Written beside the file, then moved over it, so te.ime never reads half of it.
fn apply_file(ime: &Path, name: &str, content: Option<&[u8]>) -> io::Result<()> {
    if file_size_limit(name).is_none() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "不支援同步此檔案路徑",
        ));
    }
    let path = ime.join(name);
    match content {
        Some(content) => {
            let parent = path.parent().unwrap_or(ime);
            fs::create_dir_all(parent)?;
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "檔名無效"))?;
            let temporary = parent.join(format!("{file_name}.sync"));
            fs::write(&temporary, content)?;
            fs::rename(&temporary, &path).inspect_err(|_| {
                let _ = fs::remove_file(&temporary);
            })
        }
        None => match fs::remove_file(&path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        },
    }
}

/// Tells changed content apart; not a security measure, as only this device sees it.
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &b| {
        (hash ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::TEST_KDF;
    use te_core::{Settings, UserDictionary, keymap::Preset};

    const PASSWORD: &str = "a long password";

    struct Device {
        paths: Paths,
    }

    impl Device {
        fn new(root: &Path, name: &str) -> Device {
            let paths = Paths {
                ime: root.join(name).join("te.ime"),
                state: root.join(name).join("sync"),
            };
            fs::create_dir_all(&paths.ime).unwrap();
            Device { paths }
        }

        fn setup(&self, backend: &Backend) -> Result<bool, String> {
            setup(&self.paths, backend.clone(), PASSWORD, TEST_KDF).map(|(_, made)| made)
        }

        fn sync(&self) -> Report {
            let mut state = State::load(&self.paths.state).unwrap().unwrap();
            sync_once(&self.paths, &mut state).unwrap()
        }

        fn learn(&self, reading: &str, text: &str) {
            let user = UserDictionary::open(&self.paths.ime, true);
            let codes: Vec<u16> = reading
                .split(' ')
                .map(|s| {
                    s.parse::<te_core::zhuyin::Syllable>()
                        .unwrap()
                        .code()
                        .unwrap()
                })
                .collect();
            user.learn(&codes, text);
        }

        fn words(&self) -> usize {
            read_learned_state(&self.paths.ime).words
        }

        fn write(&self, name: &str, text: &str) {
            fs::write(self.paths.ime.join(name), text).unwrap();
        }

        fn read(&self, name: &str) -> Option<String> {
            fs::read_to_string(self.paths.ime.join(name)).ok()
        }
    }

    fn root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("te-sync-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("drive")).unwrap();
        root
    }

    #[test]
    fn groups_are_made_once_and_need_their_password() {
        let root = root("group");
        let backend = Backend::Folder(root.join("drive"));
        let a = Device::new(&root, "a");
        assert_eq!(a.setup(&backend), Ok(true));
        let b = Device::new(&root, "b");
        assert_eq!(
            setup(&b.paths, backend.clone(), "another password", TEST_KDF).map(|_| ()),
            Err("同步密碼不正確".to_owned())
        );
        assert_eq!(b.setup(&backend), Ok(false));
        let state = State::load(&b.paths.state).unwrap().unwrap();
        // Setting up again keeps the device
        b.setup(&backend).unwrap();
        assert_eq!(
            State::load(&b.paths.state).unwrap().unwrap().device,
            state.device
        );
        // A group made again with another password stops the old devices
        fs::remove_file(root.join("drive").join(GROUP)).unwrap();
        let c = Device::new(&root, "c");
        setup(&c.paths, backend, "a third password", TEST_KDF).unwrap();
        let mut state = State::load(&a.paths.state).unwrap().unwrap();
        assert!(sync_once(&a.paths, &mut state).is_err());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn devices_share_files_and_learned_words_through_a_folder() {
        let root = root("folder");
        let backend = Backend::Folder(root.join("drive"));
        let a = Device::new(&root, "a");
        let b = Device::new(&root, "b");
        a.write("settings.ini", "shift_tap_timeout_ms = 350\n");
        a.write("user-phrases.txt", "伊班\tㄧ ㄅㄢ\n");
        a.learn("ㄊㄚ", "她");
        a.setup(&backend).unwrap();
        a.sync();
        // A joining device takes the group's files over its own
        b.write("settings.ini", "shift_tap_timeout_ms = 150\n");
        b.learn("ㄋㄧˇ", "妳");
        b.setup(&backend).unwrap();
        let report = b.sync();
        assert_eq!((report.devices, report.words, report.skipped), (1, 1, 0));
        assert_eq!(report.files, ["settings.ini", "user-phrases.txt"]);
        assert_eq!(
            b.read("settings.ini").as_deref(),
            Some("shift_tap_timeout_ms = 350\n")
        );
        assert_eq!(b.words(), 2);
        // And the other way round
        let report = a.sync();
        assert_eq!((report.words, report.files.len()), (1, 0));
        assert_eq!(a.words(), 2);
        // The latest edit wins, wherever it was made; deleting a file is an edit too
        b.write("settings.ini", "shift_tap_timeout_ms = 400\n");
        b.sync();
        assert_eq!(a.sync().files, ["settings.ini"]);
        assert_eq!(
            a.read("settings.ini").as_deref(),
            Some("shift_tap_timeout_ms = 400\n")
        );
        fs::remove_file(a.paths.ime.join("user-phrases.txt")).unwrap();
        a.sync();
        assert_eq!(b.sync().files, ["user-phrases.txt"]);
        assert_eq!(b.read("user-phrases.txt"), None);
        // Nothing new: nothing changes, nothing is uploaded
        let report = a.sync();
        assert_eq!(
            (report.words, report.files.len(), report.uploaded),
            (0, 0, false)
        );
        // Unless the snapshot went missing
        let own = format!(
            "{}{SNAPSHOT_EXTENSION}",
            State::load(&a.paths.state).unwrap().unwrap().device
        );
        fs::remove_file(root.join("drive").join(own)).unwrap();
        assert!(a.sync().uploaded);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn settings_wait_for_te_ime_to_finish_saving() {
        let root = root("lock");
        let backend = Backend::Folder(root.join("drive"));
        let a = Device::new(&root, "a");
        let b = Device::new(&root, "b");
        a.write("settings.ini", "shift_tap_timeout_ms = 350\n");
        a.setup(&backend).unwrap();
        a.sync();
        b.setup(&backend).unwrap();
        let saving = settings::hold_lock(&b.paths.ime.join(SETTINGS_FILE)).unwrap();
        let mut state = State::load(&b.paths.state).unwrap().unwrap();
        assert!(sync_once(&b.paths, &mut state).is_err());
        assert_eq!(b.read("settings.ini"), None);
        drop(saving);
        assert_eq!(b.sync().files, ["settings.ini"]);
        assert_eq!(
            b.read("settings.ini").as_deref(),
            Some("shift_tap_timeout_ms = 350\n")
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn plugins_stay_on_or_off_per_device() {
        let root = root("plugins");
        let backend = Backend::Folder(root.join("drive"));
        let a = Device::new(&root, "a");
        let b = Device::new(&root, "b");
        a.write(
            "settings.ini",
            "shift_tap_timeout_ms = 350\ndisabled_plugins = sync\n",
        );
        b.write("settings.ini", "disabled_plugins = places\n");
        a.setup(&backend).unwrap();
        a.sync();
        b.setup(&backend).unwrap();
        assert_eq!(b.sync().files, ["settings.ini"]);
        let settings = |device: &Device| {
            Settings::parse(&device.read("settings.ini").unwrap(), Platform::current()).settings
        };
        assert_eq!(settings(&b).shift_tap_timeout_ms, 350);
        assert_eq!(settings(&b).disabled_plugins, ["places"]);
        // What was written is not an edit of its own: nothing goes back and forth
        assert!(b.sync().files.is_empty());
        assert!(a.sync().files.is_empty());
        assert_eq!(settings(&a).disabled_plugins, ["sync"]);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn default_local_settings_preserve_font_scale_and_presets_without_uploading() {
        let root = root("local-defaults");
        let backend = Backend::Folder(root.join("drive"));
        let a = Device::new(&root, "a");
        let b = Device::new(&root, "b");
        a.write(
            "settings.ini",
            "shift_tap_timeout_ms = 350\nfont_scale = 150\npreset = mac\npunctuation_preset = mac\n",
        );
        b.write(
            "settings.ini",
            "font_scale = 100\npreset = pc\npunctuation_preset = standard\n",
        );
        a.setup(&backend).unwrap();
        a.sync();
        b.setup(&backend).unwrap();
        assert_eq!(b.sync().files, ["settings.ini"]);
        let parsed = |device: &Device| {
            Settings::parse(&device.read("settings.ini").unwrap(), Platform::current()).settings
        };
        assert_eq!(parsed(&b).shift_tap_timeout_ms, 350);
        assert_eq!(parsed(&b).font_scale, 100);
        assert_eq!(parsed(&b).preset, Preset::Pc);
        assert_eq!(
            parsed(&b).punctuation_preset,
            te_core::PunctuationPreset::Standard
        );
        // Editing a local-only setting on B must not bump version or upload.
        b.write(
            "settings.ini",
            "shift_tap_timeout_ms = 350\nfont_scale = 200\npreset = pc\npunctuation_preset = standard\n",
        );
        let report = b.sync();
        assert!(!report.uploaded);
        assert!(a.sync().files.is_empty());
        assert_eq!(parsed(&a).font_scale, 150);

        // Clearing local_settings lets font_scale sync once synced to a higher version.
        {
            let mut st = State::load(&a.paths.state).unwrap().unwrap();
            st.options.local_settings.clear();
            st.save(&a.paths.state).unwrap();
        }
        assert!(a.sync().uploaded);
        b.sync();
        {
            let mut st = State::load(&b.paths.state).unwrap().unwrap();
            st.options.local_settings.clear();
            st.save(&b.paths.state).unwrap();
        }
        b.write(
            "settings.ini",
            "shift_tap_timeout_ms = 350\nfont_scale = 200\n",
        );
        assert!(b.sync().uploaded);
        assert_eq!(a.sync().files, ["settings.ini"]);
        assert_eq!(parsed(&a).font_scale, 200);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn selective_sync_toggles_skip_pull_and_never_delete_remote() {
        let root = root("selective");
        let backend = Backend::Folder(root.join("drive"));
        let a = Device::new(&root, "a");
        let b = Device::new(&root, "b");
        fs::create_dir_all(a.paths.ime.join(KEYMAPS_DIR)).unwrap();
        a.write("settings.ini", "shift_tap_timeout_ms = 350\n");
        a.write("keymaps/custom.ini", "# te.ime keymap 1\n1 = ㄅ\n");
        a.write("user-phrases.txt", "伊班\tㄧ ㄅㄢ\n");
        a.learn("ㄊㄚ", "她");
        a.setup(&backend).unwrap();
        a.sync();

        b.setup(&backend).unwrap();
        {
            let mut st = State::load(&b.paths.state).unwrap().unwrap();
            st.options.settings = false;
            st.options.keymaps = false;
            st.options.custom_words = false;
            st.options.learned = false;
            st.save(&b.paths.state).unwrap();
        }
        b.write("settings.ini", "shift_tap_timeout_ms = 180\n");
        b.write("user-phrases.txt", "自己\tㄗˋ ㄐㄧˇ\n");
        b.learn("ㄋㄧˇ", "妳");
        let report = b.sync();
        assert!(report.files.is_empty());
        assert_eq!(report.words, 0);
        assert_eq!(
            b.read("settings.ini").as_deref(),
            Some("shift_tap_timeout_ms = 180\n")
        );
        assert_eq!(b.read("keymaps/custom.ini"), None);
        assert_eq!(b.words(), 1);

        // Device A's data must not be overwritten or deleted by B having toggles off.
        let report_a = a.sync();
        assert!(report_a.files.is_empty());
        assert_eq!(report_a.words, 0);
        assert_eq!(
            a.read("user-phrases.txt").as_deref(),
            Some("伊班\tㄧ ㄅㄢ\n")
        );
        assert!(a.read("keymaps/custom.ini").is_some());

        // Re-enabling custom_words on B pulls A's copy and keeps what B wrote meanwhile.
        {
            let mut st = State::load(&b.paths.state).unwrap().unwrap();
            st.options.custom_words = true;
            st.save(&b.paths.state).unwrap();
        }
        let report_b2 = b.sync();
        assert_eq!(report_b2.files, ["user-phrases.txt"]);
        assert_eq!(
            b.read("user-phrases.txt").as_deref(),
            Some("伊班\tㄧ ㄅㄢ\n自己\tㄗˋ ㄐㄧˇ\n")
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn forgetting_on_one_device_reaches_the_others() {
        let root = root("forget");
        let backend = Backend::Folder(root.join("drive"));
        let a = Device::new(&root, "a");
        let b = Device::new(&root, "b");
        a.setup(&backend).unwrap();
        b.setup(&backend).unwrap();
        a.learn("ㄊㄚ", "她");
        a.sync();
        b.sync();
        assert_eq!(b.words(), 1);
        forget_learned(&b.paths.ime, None).unwrap();
        b.sync();
        let report = a.sync();
        assert!(report.forgot);
        assert_eq!(a.words(), 0);
        // Words learned afterwards still travel
        a.learn("ㄊㄚ", "它");
        a.sync();
        assert_eq!(b.sync().words, 1);
        assert_eq!(b.words(), 1);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn devices_share_through_a_hub() {
        let root = root("through-hub");
        let (url, secret) = crate::hub::tests::start(&root.join("hub"));
        let backend = Backend::Hub { url, secret };
        let a = Device::new(&root, "a");
        let b = Device::new(&root, "b");
        a.write("user-phrases.txt", "伊班\tㄧ ㄅㄢ\n");
        assert_eq!(a.setup(&backend), Ok(true));
        a.sync();
        assert_eq!(b.setup(&backend), Ok(false));
        assert_eq!(b.sync().files, ["user-phrases.txt"]);
        // The hub only ever holds ciphertext
        let stored = fs::read(root.join("hub").join("items").join(format!(
            "{}.tesync",
            State::load(&a.paths.state).unwrap().unwrap().device
        )))
        .unwrap();
        assert!(crate::http::find(&stored, "伊班".as_bytes()).is_none());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn setting_up_again_keeps_the_device_and_its_choices() {
        let root = root("again");
        let folder = root.join("cloud");
        fs::create_dir_all(&folder).unwrap();
        let backend = Backend::Folder(folder);
        let a = Device::new(&root, "a");
        assert_eq!(a.setup(&backend), Ok(true));
        let mut state = State::load(&a.paths.state).unwrap().unwrap();
        state.options.learned = false;
        state.options.local_settings = vec!["caps_lock".to_owned()];
        state.save(&a.paths.state).unwrap();
        assert_eq!(a.setup(&backend), Ok(false));
        let again = State::load(&a.paths.state).unwrap().unwrap();
        assert_eq!(again.device, state.device);
        assert_eq!(again.options, state.options);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn group_files_read_back() {
        let group = Group {
            salt: [5; SALT_LEN],
            kdf: TEST_KDF,
            check: vec![1, 2, 0xff],
        };
        let text = group.to_text();
        assert_eq!(Group::parse(text.as_bytes()), Some(group));
        assert_eq!(Group::parse(b"format = 2\n"), None);
        crate::damage::over_damaged(&[text.as_bytes()], |bytes| {
            if let Some(group) = Group::parse(bytes) {
                assert_eq!(Group::parse(group.to_text().as_bytes()), Some(group));
            }
        });
        assert_ne!(fnv1a(b"a"), fnv1a(b"b"));
    }

    #[test]
    fn context_overrides_and_single_word_deletions_sync_between_devices() {
        let root = root("context-tombstone");
        let backend = Backend::Folder(root.join("drive"));
        let a = Device::new(&root, "a");
        let b = Device::new(&root, "b");
        a.setup(&backend).unwrap();
        b.setup(&backend).unwrap();

        let ta = vec![
            "ㄊㄚ"
                .parse::<te_core::zhuyin::Syllable>()
                .unwrap()
                .code()
                .unwrap(),
        ];
        {
            let user_a = UserDictionary::open(&a.paths.ime, true);
            user_a.learn_in_context(Some("<s>"), &ta, "她");
            user_a.learn_in_context(Some("你"), &ta, "他");
        }
        a.sync();
        b.sync();
        {
            let user_b = UserDictionary::open(&b.paths.ime, true);
            let words = user_b.words();
            assert_eq!(words.lookup_in_context("<s>", &ta)[0].text, "她");
            assert_eq!(words.lookup_in_context("你", &ta)[0].text, "他");
        }

        // Single-word deletion tombstone on A removes both context override and unigram on B
        {
            let user_a = UserDictionary::open(&a.paths.ime, true);
            assert!(user_a.forget_word(Some("<s>"), &ta, "她"));
        }
        a.sync();
        b.sync();
        {
            let user_b = UserDictionary::open(&b.paths.ime, true);
            let words = user_b.words();
            assert!(words.lookup_in_context("<s>", &ta).is_empty());
            assert!(words.lookup(&ta).iter().all(|w| w.text != "她"));
            assert_eq!(words.lookup_in_context("你", &ta)[0].text, "他");
        }
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn custom_keymaps_sync_and_delete_between_devices() {
        let root = root("keymaps");
        let backend = Backend::Folder(root.join("drive"));
        let a = Device::new(&root, "a");
        let b = Device::new(&root, "b");
        fs::create_dir_all(a.paths.ime.join(KEYMAPS_DIR)).unwrap();
        a.write("settings.ini", "zhuyin_layout = custom:my-layout\n");
        a.write("keymaps/my-layout.ini", "# te.ime keymap 1\n1 = ㄅ\n");
        a.setup(&backend).unwrap();
        a.sync();

        b.setup(&backend).unwrap();
        let report = b.sync();
        assert_eq!(report.files, ["settings.ini", "keymaps/my-layout.ini"]);
        assert_eq!(
            b.read("keymaps/my-layout.ini").as_deref(),
            Some("# te.ime keymap 1\n1 = ㄅ\n")
        );

        // Editing on B propagates back to A.
        b.write(
            "keymaps/my-layout.ini",
            "# te.ime keymap 1\n1 = ㄅ\nq = ㄆ\n",
        );
        b.sync();
        assert_eq!(a.sync().files, ["keymaps/my-layout.ini"]);
        assert_eq!(
            a.read("keymaps/my-layout.ini").as_deref(),
            Some("# te.ime keymap 1\n1 = ㄅ\nq = ㄆ\n")
        );

        // Deleting on A removes the custom keymap on B too.
        fs::remove_file(a.paths.ime.join("keymaps/my-layout.ini")).unwrap();
        a.sync();
        assert_eq!(b.sync().files, ["keymaps/my-layout.ini"]);
        assert_eq!(b.read("keymaps/my-layout.ini"), None);

        // Steady state does not re-upload.
        assert!(!a.sync().uploaded);
        assert!(!b.sync().uploaded);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_joining_device_keeps_its_own_custom_words() {
        let root = root("own-words");
        let backend = Backend::Folder(root.join("drive"));
        let a = Device::new(&root, "a");
        let b = Device::new(&root, "b");
        // A settings window made the first file, which has no words yet.
        a.write("user-phrases.txt", "# how to write it\n");
        a.write("user-english.txt", "OpenAI\nGPT4");
        b.write(
            "user-phrases.txt",
            "\u{feff}# mine\r\n伊班\tㄧ ㄅㄢ\r\n\r\n伊犁\tㄧ ㄌㄧˊ\r\n",
        );
        b.write("user-english.txt", "GPT4\nk8s\n");
        a.setup(&backend).unwrap();
        a.sync();
        b.setup(&backend).unwrap();
        assert_eq!(b.sync().files, ["user-phrases.txt", "user-english.txt"]);
        let phrases = "# how to write it\n伊班\tㄧ ㄅㄢ\n伊犁\tㄧ ㄌㄧˊ\n";
        let english = "OpenAI\nGPT4\nk8s\n";
        for device in [&b, &a] {
            device.sync();
            assert_eq!(device.read("user-phrases.txt").as_deref(), Some(phrases));
            assert_eq!(device.read("user-english.txt").as_deref(), Some(english));
        }
        // From then on the latest edit wins, so a word can be taken out.
        a.write("user-phrases.txt", "伊班\tㄧ ㄅㄢ\n");
        a.sync();
        b.sync();
        assert_eq!(
            b.read("user-phrases.txt").as_deref(),
            Some("伊班\tㄧ ㄅㄢ\n")
        );
        assert!(!a.sync().uploaded);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn devices_that_join_at_once_keep_the_words_of_both() {
        let root = root("join-at-once");
        let backend = Backend::Folder(root.join("drive"));
        let a = Device::new(&root, "a");
        let b = Device::new(&root, "b");
        a.setup(&backend).unwrap();
        b.setup(&backend).unwrap();
        // Neither has seen the other's file when it writes its first.
        a.write("user-english.txt", "k8s\n");
        b.write("user-english.txt", "GPT4\n");
        a.sync();
        let hidden = root.join("a-not-there-yet");
        let snapshot = format!(
            "{}{SNAPSHOT_EXTENSION}",
            State::load(&a.paths.state).unwrap().unwrap().device
        );
        fs::rename(root.join("drive").join(&snapshot), &hidden).unwrap();
        b.sync();
        fs::rename(&hidden, root.join("drive").join(&snapshot)).unwrap();
        for device in [&a, &b, &a, &b] {
            device.sync();
        }
        let words = a.read("user-english.txt").unwrap();
        assert_eq!(b.read("user-english.txt").as_deref(), Some(words.as_str()));
        let mut lines: Vec<&str> = words.lines().collect();
        lines.sort_unstable();
        assert_eq!(lines, ["GPT4", "k8s"]);
        assert!(!a.sync().uploaded && !b.sync().uploaded);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn custom_words_that_cannot_be_merged_are_kept_beside_the_groups() {
        let root = root("unmerged-words");
        let backend = Backend::Folder(root.join("drive"));
        let a = Device::new(&root, "a");
        let b = Device::new(&root, "b");
        a.write("user-phrases.txt", "伊班\tㄧ ㄅㄢ\n");
        a.write("user-english.txt", "k8s\n");
        a.setup(&backend).unwrap();
        a.sync();
        let not_utf8 = [0xff, 0xfe, 0x0a, 0x4f];
        fs::write(b.paths.ime.join("user-phrases.txt"), not_utf8).unwrap();
        let too_large = "word\n".repeat(file_size_limit("user-english.txt").unwrap() / 5 + 1);
        b.write("user-english.txt", &too_large);
        b.setup(&backend).unwrap();
        b.sync();
        assert_eq!(
            b.read("user-phrases.txt").as_deref(),
            Some("伊班\tㄧ ㄅㄢ\n")
        );
        assert_eq!(b.read("user-english.txt").as_deref(), Some("k8s\n"));
        assert_eq!(
            fs::read(b.paths.ime.join("user-phrases.txt.bak")).unwrap(),
            not_utf8
        );
        assert_eq!(
            b.read("user-english.txt.bak").as_deref(),
            Some(too_large.as_str())
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn english_words_and_custom_english_sync_between_devices() {
        let root = root("english-sync");
        let backend = Backend::Folder(root.join("drive"));
        let a = Device::new(&root, "a");
        let b = Device::new(&root, "b");
        a.write("user-english.txt", "myCustomTerm\n");
        a.setup(&backend).unwrap();
        b.setup(&backend).unwrap();

        {
            let user_a = UserDictionary::open(&a.paths.ime, true);
            user_a.learn_english("iPhone");
            user_a.learn_english("apple");
        }
        a.sync();
        let report = b.sync();
        assert_eq!(report.files, ["user-english.txt"]);
        assert_eq!(report.words, 2);
        assert_eq!(
            b.read("user-english.txt").as_deref(),
            Some("myCustomTerm\n")
        );
        {
            let user_b = UserDictionary::open(&b.paths.ime, true);
            assert_eq!(user_b.words().english_matches("iph", false), ["iPhone"]);
            assert_eq!(user_b.words().english_matches("app", false), ["apple"]);
            assert_eq!(
                user_b.words().english_matches("mycu", false),
                ["myCustomTerm"]
            );
        }

        // Single-word tombstone on A removes `apple` on B while keeping `iPhone` and custom.
        {
            let user_a = UserDictionary::open(&a.paths.ime, true);
            assert!(user_a.forget_english_word("apple"));
        }
        a.sync();
        b.sync();
        {
            let user_b = UserDictionary::open(&b.paths.ime, true);
            assert!(user_b.words().english_matches("app", false).is_empty());
            assert_eq!(user_b.words().english_matches("iph", false), ["iPhone"]);
        }

        // Global forget on B clears English learned words on A too, keeping custom words.
        forget_learned(&b.paths.ime, None).unwrap();
        b.sync();
        let report = a.sync();
        assert!(report.forgot);
        assert_eq!(read_learned_state(&a.paths.ime).english_words, 0);
        {
            let user_a = UserDictionary::open(&a.paths.ime, true);
            assert!(user_a.words().english_matches("iph", false).is_empty());
            assert_eq!(
                user_a.words().english_matches("mycu", false),
                ["myCustomTerm"]
            );
        }
        let _ = fs::remove_dir_all(&root);
    }
}
