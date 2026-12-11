//! Plugins the user installed in the te.ime folder (docs/adr/0024-extensions-and-sync.md,
//! docs/adr/0027-plugin-descriptor-and-data-packs.md): one folder per plugin under
//! [`PLUGINS_DIR`], described by its [`DESCRIPTOR`]. Data packs are read by the user dictionary;
//! program plugins run on their own and are only listed here.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::log_target;

pub const PLUGINS_DIR: &str = "plugins";
pub const DESCRIPTOR: &str = "plugin.ini";
/// Descriptor format this version reads; a plugin asking for a later one is skipped.
pub const FORMAT: u32 = 1;
/// A larger descriptor is not one anyone wrote: the plugin is skipped.
pub const MAX_DESCRIPTOR_BYTES: u64 = 64 * 1024;
/// Plugin IDs are folder names, kept to a set every file system and the settings file accept.
pub const MAX_ID_CHARS: usize = 64;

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
    pub description: Option<String>,
    /// Oldest te.ime version the plugin works with.
    pub min_te_ime: Option<String>,
    /// Data packs: the phrases file, relative to the plugin's folder.
    pub phrases: Option<String>,
    /// Program plugins: the program, relative to the plugin's folder.
    pub program: Option<String>,
    pub dir: PathBuf,
}

impl Plugin {
    /// The phrases file of a data pack, if it names one inside its own folder.
    pub fn phrases_path(&self) -> Option<PathBuf> {
        self.phrases.as_deref().map(|name| self.dir.join(name))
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
            Problem::Unreadable => write!(f, "{DESCRIPTOR} 無法讀取"),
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

/// Reads a descriptor of the plugin in `folder`, whose name is `name`: `key = value` lines as
/// in the settings file. Unknown keys are ignored, so later versions can add some.
pub fn parse(text: &str, folder: &Path, name: &str) -> Result<Plugin, Problem> {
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
    if id != name {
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
    let program = file("program")?;
    match kind {
        Kind::Data if phrases.is_none() => return Err(Problem::MissingKey("phrases")),
        Kind::Program if program.is_none() => return Err(Problem::MissingKey("program")),
        _ => {}
    }
    Ok(Plugin {
        id,
        name: required("name")?,
        version: required("version")?,
        kind,
        license: required("license")?,
        description: get("description"),
        min_te_ime,
        phrases,
        program,
        dir: folder.to_path_buf(),
    })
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
        assert_eq!(ids, ["example-pack", "sync"]);
        let pack = listed[0].plugin.as_ref().unwrap();
        assert_eq!(pack.kind, Kind::Data);
        let text = fs::read_to_string(pack.phrases_path().unwrap()).unwrap();
        let loaded = crate::UserDictionary::new().load_pack(&text).unwrap();
        assert!(loaded.words > 0 && loaded.skipped.is_empty());
        assert_eq!(listed[1].plugin.as_ref().unwrap().kind, Kind::Program);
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
}
