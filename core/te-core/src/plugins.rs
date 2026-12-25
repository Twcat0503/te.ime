//! Plugins the user installed in the te.ime folder (docs/adr/0024-extensions-and-sync.md,
//! docs/adr/0027-plugin-descriptor-and-data-packs.md): one folder per plugin under
//! [`PLUGINS_DIR`], described by its [`DESCRIPTOR`]. Data packs are read by the user dictionary;
//! program plugins run on their own and are only listed here.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::log_target;

pub const PLUGINS_DIR: &str = "plugins";
/// Before the ID, the process and a number, in the name of a replaced version's folder.
const BACKUP_PREFIX: &str = ".backup-";
pub const DESCRIPTOR: &str = "plugin.ini";
/// Descriptor format this version reads; a plugin asking for a later one is skipped.
pub const FORMAT: u32 = 1;
/// A larger descriptor is not one anyone wrote: the plugin is skipped.
pub const MAX_DESCRIPTOR_BYTES: u64 = 64 * 1024;
/// Size limit for a single data pack payload file (phrases or English word list).
pub const MAX_DATA_FILE_BYTES: u64 = 4 * 1024 * 1024;
/// Size limit for an independent program plugin executable copied during offline install.
pub const MAX_PROGRAM_FILE_BYTES: u64 = 64 * 1024 * 1024;
/// Size limit for optional plain-text license/readme files copied alongside a plugin.
const MAX_DOC_FILE_BYTES: u64 = 256 * 1024;
/// Plugin IDs are folder names, kept to a set every file system and the settings file accept.
pub const MAX_ID_CHARS: usize = 64;
const MAX_HOMEPAGE_BYTES: usize = 512;
const OPTIONAL_DOC_FILES: &[&str] = &[
    "LICENSE",
    "LICENSE.txt",
    "LICENSE.md",
    "NOTICE",
    "NOTICE.txt",
    "COPYING",
    "README.md",
    "README.txt",
];
static STAGING_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Files te.ime reads; no program.
    Data,
    /// A program the user runs; te.ime never starts or loads it.
    Program,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plugin {
    pub id: String,
    pub name: String,
    pub version: String,
    pub kind: Kind,
    pub license: String,
    pub author: Option<String>,
    /// Validated `https://` or `http://` URL, when declared.
    pub homepage: Option<String>,
    pub description: Option<String>,
    /// Oldest te.ime version the plugin works with.
    pub min_te_ime: Option<String>,
    /// Data packs: the phrases file, relative to the plugin's folder.
    pub phrases: Option<String>,
    /// Data packs: the English word list file, relative to the plugin's folder.
    pub english_phrases: Option<String>,
    /// Program plugins: the program, relative to the plugin's folder.
    pub program: Option<String>,
    pub dir: PathBuf,
}

impl Plugin {
    /// The phrases file of a data pack, if it names one inside its own folder.
    pub fn phrases_path(&self) -> Option<PathBuf> {
        self.phrases.as_deref().map(|name| self.dir.join(name))
    }

    /// The English word list file of a data pack, if it names one inside its own folder.
    pub fn english_phrases_path(&self) -> Option<PathBuf> {
        self.english_phrases
            .as_deref()
            .map(|name| self.dir.join(name))
    }

    pub fn program_path(&self) -> Option<PathBuf> {
        self.program.as_deref().map(|name| self.dir.join(name))
    }
}

/// Why a plugin folder cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    NoDescriptor,
    Unreadable,
    TooLarge,
    /// The descriptor's `format` is later than [`FORMAT`].
    UnknownFormat(u32),
    MissingKey(&'static str),
    InvalidValue(&'static str),
    /// The descriptor's `id` is not the folder's name.
    IdMismatch,
    /// The plugin needs at least this te.ime version.
    NeedsNewer(String),
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Problem::NoDescriptor => write!(f, "沒有 {DESCRIPTOR}"),
            Problem::Unreadable => write!(f, "讀不到 {DESCRIPTOR}"),
            Problem::TooLarge => write!(f, "{DESCRIPTOR} 太大"),
            Problem::UnknownFormat(format) => write!(f, "需要較新的 te.ime（格式 {format}）"),
            Problem::MissingKey(key) => write!(f, "{DESCRIPTOR} 缺少 {key}"),
            Problem::InvalidValue(key) => write!(f, "{DESCRIPTOR} 的 {key} 不正確"),
            Problem::IdMismatch => write!(f, "id 和資料夾名稱不同"),
            Problem::NeedsNewer(version) => write!(f, "需要 te.ime {version} 以上"),
        }
    }
}

/// One folder under [`PLUGINS_DIR`] and what it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub folder: String,
    pub plugin: Result<Plugin, Problem>,
}

/// Every plugin folder in the te.ime folder `dir`, sorted by folder name. Folders whose names
/// cannot be plugin IDs are left out.
pub fn list(dir: &Path) -> Vec<Listed> {
    let Ok(entries) = fs::read_dir(dir.join(PLUGINS_DIR)) else {
        return Vec::new();
    };
    let mut listed: Vec<Listed> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| {
            let folder = entry.file_name().to_str()?.to_owned();
            valid_id(&folder).then(|| Listed {
                plugin: read(&entry.path(), &folder),
                folder,
            })
        })
        .collect();
    listed.sort_by(|a, b| a.folder.cmp(&b.folder));
    listed
}

fn read(folder: &Path, name: &str) -> Result<Plugin, Problem> {
    let path = folder.join(DESCRIPTOR);
    let metadata = fs::metadata(&path).map_err(|_| Problem::NoDescriptor)?;
    if metadata.len() > MAX_DESCRIPTOR_BYTES {
        return Err(Problem::TooLarge);
    }
    let bytes = fs::read(&path).map_err(|_| Problem::Unreadable)?;
    let plugin = parse(&String::from_utf8_lossy(&bytes), folder, name);
    if let Err(problem) = &plugin {
        log::warn!(target: log_target::DICT, "plugin skipped: {problem:?}");
    }
    plugin
}

/// Why an offline install or removal could not complete (ADR-0043).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallError {
    NotAFolder,
    InvalidPlugin(Problem),
    MissingPayload(String),
    PayloadNotRegularFile(String),
    PayloadTooLarge { file: String, max_bytes: u64 },
    SameAsInstalled,
    AlreadyInstalled(String),
    InvalidId,
    UnsafeTarget,
    Io(String),
}

impl fmt::Display for InstallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InstallError::NotAFolder => write!(f, "不是資料夾"),
            InstallError::InvalidPlugin(problem) => write!(f, "{problem}"),
            InstallError::MissingPayload(name) => write!(f, "缺少檔案：{name}"),
            InstallError::PayloadNotRegularFile(name) => {
                write!(f, "不支援符號連結或特殊檔案：{name}")
            }
            InstallError::PayloadTooLarge { file, max_bytes } => {
                let mib = (*max_bytes / (1024 * 1024)).max(1);
                write!(f, "{file} 超過 {mib} MiB")
            }
            InstallError::SameAsInstalled => write!(f, "這個資料夾已經在外掛資料夾裡"),
            InstallError::AlreadyInstalled(id) => write!(f, "已安裝「{id}」"),
            InstallError::InvalidId => write!(f, "外掛 ID 不正確"),
            InstallError::UnsafeTarget => write!(f, "不是外掛資料夾"),
            InstallError::Io(kind) => write!(f, "無法讀寫外掛資料夾（{kind}）"),
        }
    }
}

impl std::error::Error for InstallError {}

impl From<io::Error> for InstallError {
    fn from(error: io::Error) -> Self {
        InstallError::Io(error.kind().to_string())
    }
}

/// Validates an external plugin folder before installation (ADR-0043). Unlike [`list`], the
/// source folder's own name does not have to match `id` in `plugin.ini`, so a downloaded and
/// extracted folder such as `my-pack-1.0` can be installed cleanly into `plugins/<id>/`.
pub fn inspect_folder(source: &Path) -> Result<Plugin, InstallError> {
    let dir_meta = fs::metadata(source).map_err(|_| InstallError::NotAFolder)?;
    if !dir_meta.is_dir() {
        return Err(InstallError::NotAFolder);
    }
    let descriptor = source.join(DESCRIPTOR);
    let desc_meta = fs::symlink_metadata(&descriptor)
        .map_err(|_| InstallError::InvalidPlugin(Problem::NoDescriptor))?;
    if !desc_meta.file_type().is_file() {
        return Err(InstallError::PayloadNotRegularFile(DESCRIPTOR.to_owned()));
    }
    if desc_meta.len() > MAX_DESCRIPTOR_BYTES {
        return Err(InstallError::InvalidPlugin(Problem::TooLarge));
    }
    let bytes =
        fs::read(&descriptor).map_err(|_| InstallError::InvalidPlugin(Problem::Unreadable))?;
    let plugin = parse_descriptor(&String::from_utf8_lossy(&bytes), source, None)
        .map_err(InstallError::InvalidPlugin)?;
    for (file, limit) in declared_files(&plugin) {
        validate_source_file(source, file, limit)?;
    }
    Ok(plugin)
}

/// Copies a validated plugin folder into `<ime_dir>/plugins/<id>/` via a staging directory and
/// atomic rename (ADR-0043). Only `plugin.ini`, the declared payload files, and standard
/// top-level license/readme files are copied.
pub fn install_from_folder(
    ime_dir: &Path,
    source: &Path,
    overwrite: bool,
) -> Result<Plugin, InstallError> {
    let plugin = inspect_folder(source)?;
    let plugins_dir = ime_dir.join(PLUGINS_DIR);
    fs::create_dir_all(&plugins_dir)?;
    let target = plugins_dir.join(&plugin.id);

    let target_meta = match fs::symlink_metadata(&target) {
        Ok(meta) => {
            if !meta.file_type().is_dir() {
                return Err(InstallError::UnsafeTarget);
            }
            if let (Ok(src_canon), Ok(dst_canon)) =
                (fs::canonicalize(source), fs::canonicalize(&target))
                && src_canon == dst_canon
            {
                return Err(InstallError::SameAsInstalled);
            }
            if !overwrite {
                return Err(InstallError::AlreadyInstalled(plugin.id));
            }
            Some(meta)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };

    let seq = STAGING_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let staging = plugins_dir.join(format!(".staging-{}-{pid}-{seq}", plugin.id));
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging)?;

    let copy_result = copy_whitelisted_files(source, &staging, &plugin)
        .and_then(|()| read(&staging, &plugin.id).map_err(InstallError::InvalidPlugin));
    if let Err(error) = copy_result {
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }

    if target_meta.is_some() {
        let backup = plugins_dir.join(format!("{BACKUP_PREFIX}{}-{pid}-{seq}", plugin.id));
        let _ = fs::remove_dir_all(&backup);
        if let Err(error) = fs::rename(&target, &backup) {
            let _ = fs::remove_dir_all(&staging);
            return Err(error.into());
        }
        if let Err(error) = fs::rename(&staging, &target) {
            let _ = fs::rename(&backup, &target);
            let _ = fs::remove_dir_all(&staging);
            return Err(error.into());
        }
    } else if let Err(error) = fs::rename(&staging, &target) {
        let _ = fs::remove_dir_all(&staging);
        return Err(error.into());
    }

    let installed = read(&target, &plugin.id).map_err(InstallError::InvalidPlugin)?;
    remove_leftovers(ime_dir);
    log::info!(target: log_target::DICT, "plugin installed id={}", installed.id);
    Ok(installed)
}

/// Deletes the replaced versions of plugins. Windows lets the folder of a running program be
/// renamed but not deleted, so one stays until a later call finds the program ended. A crash
/// while installing can make a backup the only copy of its plugin, which is left alone.
pub fn remove_leftovers(ime_dir: &Path) {
    let plugins_dir = ime_dir.join(PLUGINS_DIR);
    let Ok(entries) = fs::read_dir(&plugins_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(id) = name.to_str().and_then(backup_of) else {
            continue;
        };
        let backup = entry.path();
        let only_copy = !plugins_dir.join(id).is_dir() && backup.join(DESCRIPTOR).exists();
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) && !only_copy {
            // The descriptor goes first: without it, what stays is known to be no plugin.
            let _ = fs::remove_file(backup.join(DESCRIPTOR));
            let _ = fs::remove_dir_all(&backup);
        }
    }
}

/// The plugin a folder named by [`install_from_folder`] is a backup of.
fn backup_of(folder: &str) -> Option<&str> {
    let mut parts = folder.strip_prefix(BACKUP_PREFIX)?.rsplitn(3, '-');
    let number = |part: Option<&str>| part.is_some_and(|part| part.parse::<u64>().is_ok());
    if !number(parts.next()) || !number(parts.next()) {
        return None;
    }
    parts.next().filter(|id| valid_id(id))
}

/// Removes `<ime_dir>/plugins/<id>/` after verifying `id` and ensuring the target is a real
/// directory (never a symlink). Returns `Ok(false)` when no such folder exists.
pub fn remove(ime_dir: &Path, id: &str) -> Result<bool, InstallError> {
    if !valid_id(id) {
        return Err(InstallError::InvalidId);
    }
    let target = ime_dir.join(PLUGINS_DIR).join(id);
    let meta = match fs::symlink_metadata(&target) {
        Ok(meta) => meta,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error.into()),
    };
    if !meta.file_type().is_dir() {
        return Err(InstallError::UnsafeTarget);
    }
    fs::remove_dir_all(&target)?;
    remove_leftovers(ime_dir);
    log::info!(target: log_target::DICT, "plugin removed id={id}");
    Ok(true)
}

fn declared_files(plugin: &Plugin) -> Vec<(&str, u64)> {
    let mut files = Vec::new();
    match plugin.kind {
        Kind::Data => {
            if let Some(phrases) = plugin.phrases.as_deref() {
                files.push((phrases, MAX_DATA_FILE_BYTES));
            }
            if let Some(en) = plugin.english_phrases.as_deref()
                && !files.iter().any(|(existing, _)| *existing == en)
            {
                files.push((en, MAX_DATA_FILE_BYTES));
            }
        }
        Kind::Program => {
            if let Some(program) = plugin.program.as_deref() {
                files.push((program, MAX_PROGRAM_FILE_BYTES));
            }
        }
    }
    files
}

fn validate_source_file(source: &Path, name: &str, max_bytes: u64) -> Result<(), InstallError> {
    let path = source.join(name);
    let meta = match fs::symlink_metadata(&path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(InstallError::MissingPayload(name.to_owned()));
        }
        Err(error) => return Err(error.into()),
    };
    if !meta.file_type().is_file() {
        return Err(InstallError::PayloadNotRegularFile(name.to_owned()));
    }
    if meta.len() > max_bytes {
        return Err(InstallError::PayloadTooLarge {
            file: name.to_owned(),
            max_bytes,
        });
    }
    Ok(())
}

fn copy_whitelisted_files(source: &Path, dest: &Path, plugin: &Plugin) -> Result<(), InstallError> {
    let mut copied: Vec<String> = Vec::new();
    let mut copy_one = |name: &str, keep_exec: bool| -> Result<(), InstallError> {
        if copied.iter().any(|done| done == name) {
            return Ok(());
        }
        let from = source.join(name);
        let to = dest.join(name);
        fs::copy(&from, &to)?;
        set_installed_permissions(&from, &to, keep_exec)?;
        copied.push(name.to_owned());
        Ok(())
    };

    copy_one(DESCRIPTOR, false)?;
    for (file, _) in declared_files(plugin) {
        let is_program = plugin.kind == Kind::Program && plugin.program.as_deref() == Some(file);
        copy_one(file, is_program)?;
    }
    for &doc in OPTIONAL_DOC_FILES {
        let path = source.join(doc);
        if let Ok(meta) = fs::symlink_metadata(&path)
            && meta.file_type().is_file()
            && meta.len() <= MAX_DOC_FILE_BYTES
        {
            copy_one(doc, false)?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn set_installed_permissions(from: &Path, to: &Path, keep_exec: bool) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mode = if keep_exec {
        let src_mode = fs::symlink_metadata(from)?.permissions().mode();
        if src_mode & 0o111 != 0 { 0o755 } else { 0o644 }
    } else {
        0o644
    };
    fs::set_permissions(to, fs::Permissions::from_mode(mode))
}

#[cfg(not(unix))]
fn set_installed_permissions(_from: &Path, _to: &Path, _keep_exec: bool) -> io::Result<()> {
    Ok(())
}

/// Reads a descriptor of the plugin in `folder`, whose name is `name`: `key = value` lines as
/// in the settings file. Unknown keys are ignored, so later versions can add some.
pub fn parse(text: &str, folder: &Path, name: &str) -> Result<Plugin, Problem> {
    parse_descriptor(text, folder, Some(name))
}

fn parse_descriptor(
    text: &str,
    folder: &Path,
    expected_folder_name: Option<&str>,
) -> Result<Plugin, Problem> {
    let mut values: Vec<(String, String)> = Vec::new();
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            values.push((key.trim().to_ascii_lowercase(), value.trim().to_owned()));
        }
    }
    let get = |key: &str| {
        values
            .iter()
            .rev()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
            .filter(|v| !v.is_empty())
    };
    let required = |key: &'static str| get(key).ok_or(Problem::MissingKey(key));
    if let Some(format) = get("format") {
        let format: u32 = format
            .parse()
            .map_err(|_| Problem::InvalidValue("format"))?;
        if format > FORMAT {
            return Err(Problem::UnknownFormat(format));
        }
    }
    let id = required("id")?;
    if !valid_id(&id) {
        return Err(Problem::InvalidValue("id"));
    }
    if let Some(name) = expected_folder_name
        && id != name
    {
        return Err(Problem::IdMismatch);
    }
    let kind = match required("kind")?.to_ascii_lowercase().as_str() {
        "data" => Kind::Data,
        "program" => Kind::Program,
        _ => return Err(Problem::InvalidValue("kind")),
    };
    let min_te_ime = get("min_te_ime");
    if let Some(min) = &min_te_ime {
        let needed = version_number(min).ok_or(Problem::InvalidValue("min_te_ime"))?;
        if needed > current_version() {
            return Err(Problem::NeedsNewer(min.clone()));
        }
    }
    let file = |key: &'static str| -> Result<Option<String>, Problem> {
        match get(key) {
            Some(name) if valid_file_name(&name) => Ok(Some(name)),
            Some(_) => Err(Problem::InvalidValue(key)),
            None => Ok(None),
        }
    };
    let phrases = file("phrases")?;
    let english_phrases = file("english_phrases")?;
    let program = file("program")?;
    match kind {
        Kind::Data if phrases.is_none() && english_phrases.is_none() => {
            return Err(Problem::MissingKey("phrases"));
        }
        Kind::Program if program.is_none() => return Err(Problem::MissingKey("program")),
        _ => {}
    }
    let homepage = get("homepage").filter(|url| valid_homepage(url));
    Ok(Plugin {
        id,
        name: required("name")?,
        version: required("version")?,
        kind,
        license: required("license")?,
        author: get("author"),
        homepage,
        description: get("description"),
        min_te_ime,
        phrases,
        english_phrases,
        program,
        dir: folder.to_path_buf(),
    })
}

fn valid_homepage(url: &str) -> bool {
    (url.starts_with("https://") || url.starts_with("http://"))
        && url.len() <= MAX_HOMEPAGE_BYTES
        && !url
            .bytes()
            .any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
}

/// Lowercase ASCII letters, digits, `-` and `_`, starting with a letter or digit.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_CHARS
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
        && id.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric())
}

/// A plain file name inside the plugin's own folder: no folders, no way out of it.
fn valid_file_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', ':'])
        && Path::new(name).file_name().and_then(|n| n.to_str()) == Some(name)
}

/// `major.minor.patch` of a version such as `0.1.0-beta.2`; missing parts are 0.
fn version_number(text: &str) -> Option<(u32, u32, u32)> {
    let core = text.split(['-', '+']).next()?;
    let mut parts = core.split('.').map(|p| p.parse::<u32>());
    let major = parts.next()?.ok()?;
    let minor = parts.next().unwrap_or(Ok(0)).ok()?;
    let patch = parts.next().unwrap_or(Ok(0)).ok()?;
    parts.next().is_none().then_some((major, minor, patch))
}

fn current_version() -> (u32, u32, u32) {
    version_number(env!("CARGO_PKG_VERSION")).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PACK: &str = "\u{feff}# A data pack\r\nformat = 1\r\nid = places\r\nname = 地名\r\n\
                        version = 1.2.0\r\nkind = data\r\nlicense = CC0-1.0\r\nphrases = words.txt\r\n\
                        future_key = kept out\r\n";

    fn folder() -> PathBuf {
        PathBuf::from("plugins").join("places")
    }

    #[test]
    fn reads_a_data_pack() {
        let plugin = parse(PACK, &folder(), "places").unwrap();
        assert_eq!(plugin.kind, Kind::Data);
        assert_eq!(
            (
                plugin.name.as_str(),
                plugin.version.as_str(),
                plugin.license.as_str()
            ),
            ("地名", "1.2.0", "CC0-1.0")
        );
        assert_eq!(plugin.phrases_path(), Some(folder().join("words.txt")));
        assert_eq!(plugin.program, None);
    }

    #[test]
    fn reads_a_program_plugin() {
        let text = "id = sync\nname = 同步\nversion = 0.1.0\nkind = program\nlicense = Apache-2.0\n\
                    program = te-sync.exe\nmin_te_ime = 0.1.0\n";
        let plugin = parse(text, Path::new("sync"), "sync").unwrap();
        assert_eq!(plugin.kind, Kind::Program);
        assert_eq!(
            plugin.program_path(),
            Some(Path::new("sync").join("te-sync.exe"))
        );
    }

    #[test]
    fn rejects_what_it_cannot_use() {
        let cases: &[(&str, Problem)] = &[
            ("format = 2\n", Problem::UnknownFormat(2)),
            ("name = x\n", Problem::MissingKey("id")),
            ("id = Places\n", Problem::InvalidValue("id")),
            ("id = other\n", Problem::IdMismatch),
            (
                "id = places\nkind = script\n",
                Problem::InvalidValue("kind"),
            ),
            (
                "id = places\nkind = data\nmin_te_ime = 99.0\n",
                Problem::NeedsNewer("99.0".to_owned()),
            ),
            (
                "id = places\nkind = data\nphrases = ../settings.ini\n",
                Problem::InvalidValue("phrases"),
            ),
            (
                "id = places\nkind = data\nphrases = sub\\words.txt\n",
                Problem::InvalidValue("phrases"),
            ),
            ("id = places\nkind = data\n", Problem::MissingKey("phrases")),
            (
                "id = places\nkind = program\nphrases = a.txt\n",
                Problem::MissingKey("program"),
            ),
            (
                "id = places\nkind = data\nphrases = a.txt\nname = x\nversion = 1\n",
                Problem::MissingKey("license"),
            ),
        ];
        for (text, problem) in cases {
            assert_eq!(
                parse(text, &folder(), "places").as_ref(),
                Err(problem),
                "{text}"
            );
        }
    }

    #[test]
    fn ids_are_folder_names_every_system_accepts() {
        for id in ["places", "zh-tw_2", "9lives"] {
            assert!(valid_id(id), "{id}");
        }
        for id in ["", "-x", "Places", "地名", "a b", "a.b", &"x".repeat(65)] {
            assert!(!valid_id(id), "{id}");
        }
    }

    #[test]
    fn versions_compare_by_their_numbers() {
        assert_eq!(version_number("0.1.0-beta.2"), Some((0, 1, 0)));
        assert_eq!(version_number("1.2"), Some((1, 2, 0)));
        assert_eq!(version_number("2"), Some((2, 0, 0)));
        assert_eq!(version_number("1.x"), None);
        assert_eq!(version_number("1.2.3.4"), None);
        assert!(current_version() >= (0, 1, 0));
    }

    #[test]
    fn the_plugins_in_the_repository_are_valid() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
        let listed = list(&root);
        let ids: Vec<&str> = listed.iter().map(|l| l.folder.as_str()).collect();
        assert_eq!(ids, ["dev-terms", "example-pack", "sync"]);
        for listed in &listed[..2] {
            let pack = listed.plugin.as_ref().unwrap();
            assert_eq!(pack.kind, Kind::Data);
            assert_eq!(pack.author.as_deref(), Some("The te.ime Authors"));
            assert_eq!(
                pack.homepage.as_deref(),
                Some("https://github.com/Twcat0503/te.ime")
            );
        }
        let terms = listed[0].plugin.as_ref().unwrap();
        let text = fs::read_to_string(terms.english_phrases_path().unwrap()).unwrap();
        let loaded = crate::UserDictionary::new()
            .load_custom_english(&text)
            .unwrap();
        assert!(loaded.words > 0 && loaded.skipped.is_empty());
        let pack = listed[1].plugin.as_ref().unwrap();
        let text = fs::read_to_string(pack.phrases_path().unwrap()).unwrap();
        let loaded = crate::UserDictionary::new().load_pack(&text).unwrap();
        assert!(loaded.words > 0 && loaded.skipped.is_empty());
        let sync = listed[2].plugin.as_ref().unwrap();
        assert_eq!(sync.kind, Kind::Program);
        assert_eq!(sync.author.as_deref(), Some("The te.ime Authors"));
        assert_eq!(
            sync.homepage.as_deref(),
            Some("https://github.com/Twcat0503/te.ime")
        );
    }

    #[test]
    fn lists_plugin_folders_in_order() {
        let dir = std::env::temp_dir().join(format!("te-ime-plugins-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let plugins = dir.join(PLUGINS_DIR);
        for name in ["places", "broken", "Not An Id"] {
            fs::create_dir_all(plugins.join(name)).unwrap();
        }
        fs::write(plugins.join("places").join(DESCRIPTOR), PACK).unwrap();
        fs::write(plugins.join("stray.txt"), "").unwrap();
        let listed = list(&dir);
        assert_eq!(
            listed.iter().map(|l| l.folder.as_str()).collect::<Vec<_>>(),
            ["broken", "places"]
        );
        assert_eq!(listed[0].plugin, Err(Problem::NoDescriptor));
        assert!(listed[1].plugin.is_ok());
        fs::remove_dir_all(&dir).unwrap();
        assert!(list(&dir).is_empty());
    }

    #[test]
    fn reads_english_only_data_pack_and_optional_metadata() {
        let text = "format = 1\nid = tech\nname = 科技\nversion = 1.0.0\nkind = data\n\
                    license = CC0-1.0\nauthor = 維護者\nhomepage = https://example.com/tech\n\
                    english_phrases = en.txt\n";
        let plugin = parse(text, Path::new("tech"), "tech").unwrap();
        assert_eq!(plugin.phrases, None);
        assert_eq!(
            plugin.english_phrases_path(),
            Some(PathBuf::from("tech").join("en.txt"))
        );
        assert_eq!(plugin.author.as_deref(), Some("維護者"));
        assert_eq!(plugin.homepage.as_deref(), Some("https://example.com/tech"));

        // Non-http(s) homepage URLs are ignored rather than failing the plugin.
        let unsafe_url = "id = tech\nname = 科技\nversion = 1.0\nkind = data\nlicense = CC0-1.0\n\
                          homepage = javascript:alert(1)\nenglish_phrases = en.txt\n";
        assert_eq!(
            parse(unsafe_url, Path::new("tech"), "tech")
                .unwrap()
                .homepage,
            None
        );
    }

    #[test]
    fn offline_install_overwrite_and_remove_from_folder() {
        let root =
            std::env::temp_dir().join(format!("te-ime-plugin-install-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let ime_dir = root.join("ime");
        let src = root.join("downloaded-pack-v1");
        fs::create_dir_all(src.join("extra-subdir")).unwrap();
        fs::write(src.join("extra-subdir").join("ignored.txt"), "skip").unwrap();
        fs::write(src.join("evil.sh"), "#!/bin/sh\n").unwrap();
        fs::write(src.join("LICENSE.txt"), "CC0").unwrap();
        fs::write(
            src.join(DESCRIPTOR),
            "format = 1\nid = my-pack\nname = 測試包\nversion = 1.0.0\nkind = data\n\
             license = CC0-1.0\nphrases = phrases.txt\n",
        )
        .unwrap();
        fs::write(src.join("phrases.txt"), "測試\tㄘㄜˋ ㄕˋ\n").unwrap();

        let inspected = inspect_folder(&src).unwrap();
        assert_eq!(inspected.id, "my-pack");

        let installed = install_from_folder(&ime_dir, &src, false).unwrap();
        assert_eq!(installed.version, "1.0.0");
        let target = ime_dir.join(PLUGINS_DIR).join("my-pack");
        assert!(target.join(DESCRIPTOR).is_file());
        assert!(target.join("phrases.txt").is_file());
        assert!(target.join("LICENSE.txt").is_file());
        // Unrelated scripts and subdirectories are never copied into plugins/<id>/.
        assert!(!target.join("evil.sh").exists());
        assert!(!target.join("extra-subdir").exists());

        // Self-install and non-overwrite collisions are rejected.
        assert_eq!(
            install_from_folder(&ime_dir, &target, true),
            Err(InstallError::SameAsInstalled)
        );
        assert_eq!(
            install_from_folder(&ime_dir, &src, false),
            Err(InstallError::AlreadyInstalled("my-pack".to_owned()))
        );

        // Overwrite upgrades cleanly.
        fs::write(
            src.join(DESCRIPTOR),
            "format = 1\nid = my-pack\nname = 測試包\nversion = 2.0.0\nkind = data\n\
             license = CC0-1.0\nphrases = phrases.txt\n",
        )
        .unwrap();
        let upgraded = install_from_folder(&ime_dir, &src, true).unwrap();
        assert_eq!(upgraded.version, "2.0.0");

        // Removal rejects invalid IDs and cleanly deletes valid installed plugins.
        assert_eq!(remove(&ime_dir, "../ime"), Err(InstallError::InvalidId));
        assert!(remove(&ime_dir, "my-pack").unwrap());
        assert!(!remove(&ime_dir, "my-pack").unwrap());
        assert!(list(&ime_dir).is_empty());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn replaced_versions_are_deleted_later_when_they_could_not_be_at_once() {
        let root =
            std::env::temp_dir().join(format!("te-ime-plugin-leftovers-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (ime_dir, src) = (root.join("ime"), root.join("pack"));
        fs::create_dir_all(&src).unwrap();
        fs::write(
            src.join(DESCRIPTOR),
            "format = 1\nid = my-pack\nname = 測試包\nversion = 1.0.0\nkind = data\n\
             license = CC0-1.0\nphrases = phrases.txt\n",
        )
        .unwrap();
        fs::write(src.join("phrases.txt"), "測試\tㄘㄜˋ ㄕˋ\n").unwrap();
        let plugins_dir = ime_dir.join(PLUGINS_DIR);
        let left = |name: &str, file: &str| {
            fs::create_dir_all(plugins_dir.join(name)).unwrap();
            fs::write(plugins_dir.join(name).join(file), "x").unwrap();
        };
        let names = || {
            let mut names: Vec<_> = fs::read_dir(&plugins_dir)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        };

        left(".backup-my-pack-12-0", DESCRIPTOR);
        // The only copy of its plugin, one whose descriptor is gone, and names of others
        left(".backup-lost-34-0", DESCRIPTOR);
        left(".backup-gone-56-1", "gone.exe");
        for other in [
            ".backup-my-pack",
            ".backup-My-12-0",
            ".backup-my-pack-old-0",
            "backup",
        ] {
            left(other, DESCRIPTOR);
        }
        let kept = [
            ".backup-My-12-0",
            ".backup-lost-34-0",
            ".backup-my-pack",
            ".backup-my-pack-old-0",
            "backup",
        ];
        install_from_folder(&ime_dir, &src, false).unwrap();
        assert_eq!(names(), [&kept[..], &["my-pack"]].concat());

        // Nothing is left of a version replaced while it was not in use
        install_from_folder(&ime_dir, &src, true).unwrap();
        assert_eq!(names(), [&kept[..], &["my-pack"]].concat());

        left(".backup-my-pack-78-2", "my-pack.exe");
        assert!(remove(&ime_dir, "my-pack").unwrap());
        assert_eq!(names(), kept);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn inspect_rejects_missing_payload_and_invalid_folder() {
        let root =
            std::env::temp_dir().join(format!("te-ime-plugin-invalid-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join(DESCRIPTOR),
            "id = missing\nname = 缺檔\nversion = 1\nkind = data\nlicense = MIT\n\
             phrases = absent.txt\n",
        )
        .unwrap();
        assert_eq!(
            inspect_folder(&root),
            Err(InstallError::MissingPayload("absent.txt".to_owned()))
        );
        assert_eq!(
            inspect_folder(&root.join(DESCRIPTOR)),
            Err(InstallError::NotAFolder)
        );
        let _ = fs::remove_dir_all(&root);
    }
}
