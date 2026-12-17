//! Joining a sync group and one round of sync (docs/adr/0028-sync-plugin.md): read every other
//! device's snapshot, take what is newer, then upload this device's own.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use te_core::settings::{self, FILE_NAME as SETTINGS_FILE};
use te_core::user_dict::{
    forget_learned, import_learned, import_learned_english, read_learned_state,
};
use te_core::{Platform, Settings};

use crate::crypto::{GroupKey, Kdf, SALT_LEN, hex, random, unhex};
use crate::snapshot::{FileEntry, SYNCED_FILES, Snapshot};
use crate::state::{Backend, State, Tracked};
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
        let check = value("check")?;
        let check = (0..check.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(check.get(i..i + 2)?, 16).ok())
            .collect::<Option<Vec<u8>>>()?;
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
        .get(GROUP)
        .map_err(|e| format!("無法讀取同步群組：{e}"))?;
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
        .map_err(|e| format!("無法讀取同步群組：{e}"))?;
    let (key, made) = match existing {
        Some(bytes) => {
            let group = Group::parse(&bytes).ok_or("同步群組檔格式不正確")?;
            let key = derive(password, group.salt, group.kdf)?;
            if key.open(&group.check).as_deref() != Ok(CHECK) {
                return Err("密碼和這個同步群組的不同".to_owned());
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
                .map_err(|e| format!("無法建立同步群組：{e}"))?;
            (key, true)
        }
    };
    let device = match State::load(&paths.state) {
        Ok(Some(state)) => state.device,
        _ => hex(&random::<8>().map_err(|e| e.to_string())?),
    };
    let state = State {
        device,
        backend,
        key,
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
        .map_err(|e| fail("無法讀取同步群組", e))?
        .and_then(|bytes| Group::parse(&bytes));
    if !group.is_some_and(|g| g.salt == state.key.salt && g.kdf == state.key.kdf) {
        return Err("同步群組不見了或已重新建立：請重新執行 te-sync setup".to_owned());
    }
    note_local_changes(&paths.ime, state);

    let mut report = Report::default();
    let own = format!("{}{SNAPSHOT_EXTENSION}", state.device);
    let mut remotes = Vec::new();
    let names = store.list().map_err(|e| fail("無法列出同步資料", e))?;
    let published = names.contains(&own);
    for name in names {
        if !name.ends_with(SNAPSHOT_EXTENSION) || name == own {
            continue;
        }
        let Some(bytes) = store.get(&name).map_err(|e| fail("無法讀取同步資料", e))? else {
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
    let local = read_learned_state(&paths.ime);
    let cleared = remotes.iter().map(|s| s.cleared).max().unwrap_or(0);
    if cleared > local.forgotten_through {
        forget_learned(&paths.ime, Some(cleared)).map_err(|e| fail("無法清除記住的詞", e))?;
        report.forgot = true;
    }
    for remote in &remotes {
        report.words += import_learned(&paths.ime, &remote.learned)
            .map_err(|e| fail("無法加入其他裝置記住的詞", e))?;
        if !remote.learned_english.is_empty() {
            report.words += import_learned_english(&paths.ime, &remote.learned_english)
                .map_err(|e| fail("無法加入其他裝置記住的英文詞", e))?;
        }
    }
    for (name, max) in SYNCED_FILES {
        let best = remotes
            .iter()
            .flat_map(|s| &s.files)
            .filter(|f| f.name == name && f.content.as_ref().is_none_or(|c| c.len() <= max))
            .max_by(|a, b| (a.version, &a.author).cmp(&(b.version, &b.author)));
        let Some(best) = best else {
            continue;
        };
        let wins = state
            .files
            .get(name)
            .is_none_or(|t| best.beats(t.version, &t.author));
        if wins {
            // Under the lock te.ime's saves take, so a settings window or a shortcut saving at
            // the same moment is neither undone halfway nor read half written
            // (docs/adr/0034-punctuation-width.md decision 5).
            let _lock = match name {
                SETTINGS_FILE => Some(
                    settings::hold_lock(&paths.ime.join(name))
                        .map_err(|e| fail(&format!("無法更新 {name}"), e))?,
                ),
                _ => None,
            };
            let content = match name {
                SETTINGS_FILE => keep_local_plugins(&paths.ime, best.content.as_deref()),
                _ => best.content.clone(),
            };
            apply_file(&paths.ime, name, content.as_deref())
                .map_err(|e| fail(&format!("無法更新 {name}"), e))?;
            state.files.insert(
                name.to_owned(),
                Tracked {
                    version: best.version,
                    author: best.author.clone(),
                    hash: content.as_deref().map(fnv1a),
                },
            );
            report.files.push(name.to_owned());
        }
    }

    let learned = read_learned_state(&paths.ime);
    let files = SYNCED_FILES
        .iter()
        .filter_map(|&(name, max)| {
            let tracked = state.files.get(name)?;
            let content = read_file(&paths.ime.join(name), max).ok()?;
            Some(FileEntry {
                name: name.to_owned(),
                version: tracked.version,
                author: tracked.author.clone(),
                content,
            })
        })
        .collect();
    let learned_english = if learned.english_text.lines().count() > 1 {
        learned.english_text
    } else {
        String::new()
    };
    let mut snapshot = Snapshot {
        device: state.device.clone(),
        time: 0,
        cleared: learned.forgotten_through,
        files,
        learned: learned.text,
        learned_english,
    };
    // Every round would otherwise upload: a cloud drive syncing the file each time, a hub on a
    // free plan running out of writes.
    let content = fnv1a(&snapshot.to_bytes());
    snapshot.time = now_seconds();
    if !published || state.uploaded != Some(content) {
        let sealed = state
            .key
            .seal(&snapshot.to_bytes())
            .map_err(|e| fail("無法加密", e))?;
        store.put(&own, &sealed).map_err(|e| fail("無法上傳", e))?;
        state.uploaded = Some(content);
        report.uploaded = true;
    }
    state.last_sync = snapshot.time;
    state
        .save(&paths.state)
        .map_err(|e| fail("無法儲存同步設定", e))?;
    Ok(report)
}

/// Files changed here since the last round get a new version authored by this device. A device
/// joining a group takes the group's copies first: its own count for nothing until then.
fn note_local_changes(ime: &Path, state: &mut State) {
    let first_version = u64::from(state.founder || state.last_sync > 0);
    for (name, max) in SYNCED_FILES {
        // Too large or unreadable: left out of this round, neither changed nor deleted.
        let Ok(content) = read_file(&ime.join(name), max) else {
            continue;
        };
        let hash = content.as_deref().map(fnv1a);
        match state.files.get_mut(name) {
            Some(tracked) if tracked.hash == hash => {}
            Some(tracked) => {
                tracked.version += 1;
                tracked.author.clone_from(&state.device);
                tracked.hash = hash;
            }
            None if hash.is_none() => {}
            None => {
                state.files.insert(
                    name.to_owned(),
                    Tracked {
                        version: first_version,
                        author: state.device.clone(),
                        hash,
                    },
                );
            }
        }
    }
}

/// Another device's settings with this device's `disabled_plugins`: plugins are installed per
/// device, and a device whose sync was turned off elsewhere could never hear it turned on.
fn keep_local_plugins(ime: &Path, remote: Option<&[u8]>) -> Option<Vec<u8>> {
    let platform = Platform::current();
    let local = fs::read(ime.join(SETTINGS_FILE))
        .map(|bytes| {
            Settings::parse(&String::from_utf8_lossy(&bytes), platform)
                .settings
                .disabled_plugins
        })
        .unwrap_or_default();
    let text = remote.map(String::from_utf8_lossy).unwrap_or_default();
    let mut settings = Settings::parse(&text, platform).settings;
    if settings.disabled_plugins == local {
        return remote.map(<[u8]>::to_vec);
    }
    settings.disabled_plugins = local;
    Some(settings.write_into(&text, platform).into_bytes())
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
    let path = ime.join(name);
    match content {
        Some(content) => {
            fs::create_dir_all(ime)?;
            let temporary = ime.join(format!("{name}.sync"));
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
    use te_core::UserDictionary;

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
            Err("密碼和這個同步群組的不同".to_owned())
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
        a.write("settings.ini", "font_scale = 150\n");
        a.write("user-phrases.txt", "伊班\tㄧ ㄅㄢ\n");
        a.learn("ㄊㄚ", "她");
        a.setup(&backend).unwrap();
        a.sync();
        // A joining device takes the group's files over its own
        b.write("settings.ini", "font_scale = 90\n");
        b.learn("ㄋㄧˇ", "妳");
        b.setup(&backend).unwrap();
        let report = b.sync();
        assert_eq!((report.devices, report.words, report.skipped), (1, 1, 0));
        assert_eq!(report.files, ["settings.ini", "user-phrases.txt"]);
        assert_eq!(
            b.read("settings.ini").as_deref(),
            Some("font_scale = 150\n")
        );
        assert_eq!(b.words(), 2);
        // And the other way round
        let report = a.sync();
        assert_eq!((report.words, report.files.len()), (1, 0));
        assert_eq!(a.words(), 2);
        // The latest edit wins, wherever it was made; deleting a file is an edit too
        b.write("settings.ini", "font_scale = 200\n");
        b.sync();
        assert_eq!(a.sync().files, ["settings.ini"]);
        assert_eq!(
            a.read("settings.ini").as_deref(),
            Some("font_scale = 200\n")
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
        a.write("settings.ini", "font_scale = 150\n");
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
            Some("font_scale = 150\n")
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
            "font_scale = 150\ndisabled_plugins = sync\n",
        );
        b.write("settings.ini", "disabled_plugins = places\n");
        a.setup(&backend).unwrap();
        a.sync();
        b.setup(&backend).unwrap();
        assert_eq!(b.sync().files, ["settings.ini"]);
        let settings = |device: &Device| {
            Settings::parse(&device.read("settings.ini").unwrap(), Platform::current()).settings
        };
        assert_eq!(settings(&b).font_scale, 150);
        assert_eq!(settings(&b).disabled_plugins, ["places"]);
        // What was written is not an edit of its own: nothing goes back and forth
        assert!(b.sync().files.is_empty());
        assert!(a.sync().files.is_empty());
        assert_eq!(settings(&a).disabled_plugins, ["sync"]);
        fs::remove_dir_all(&root).unwrap();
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
    fn group_files_read_back() {
        let group = Group {
            salt: [5; SALT_LEN],
            kdf: TEST_KDF,
            check: vec![1, 2, 0xff],
        };
        assert_eq!(Group::parse(group.to_text().as_bytes()), Some(group));
        assert_eq!(Group::parse(b"format = 2\n"), None);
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
