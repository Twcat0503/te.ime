//! Platform-neutral JSON models, confirmation builders, and (on Windows) background-safe
//! `te-plugin` subprocess runner for browsing and installing official/verified and third-party
//! plugins (ADR-0043 Phase 2–3).

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::choices::PROGRAM_WARNING;

pub const OFFICIAL_CATALOG_URL: &str =
    "https://raw.githubusercontent.com/Twcat0503/te.ime-plugins/main/catalog.ini";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogPlugin {
    pub id: String,
    pub name: String,
    pub version: String,
    pub kind: String,
    pub trust: String,
    pub license: String,
    pub author: Option<String>,
    pub homepage: Option<String>,
    pub description: Option<String>,
    pub supported: bool,
    pub installed: bool,
    pub update_available: bool,
    pub installed_version: Option<String>,
    pub size: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogResponse {
    pub official: bool,
    pub catalog_url: String,
    pub plugins: Vec<CatalogPlugin>,
}

/// The address to pass as `--catalog`: `None` for an empty one or the official catalog, which
/// te-plugin reads by default.
pub fn catalog_argument(url: &str) -> Option<String> {
    let url = url.trim();
    (!url.is_empty() && url != OFFICIAL_CATALOG_URL).then(|| url.to_owned())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallResult {
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InspectSourceResult {
    pub name: String,
    pub kind: String,
    pub license: String,
    pub archive_url: String,
    pub sha256: String,
    pub installed: bool,
}

/// Which index of updates te-plugin reads (docs/adr/0051-automatic-updates.md).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Channel {
    #[default]
    Release,
    Dev,
}

impl Channel {
    pub const ALL: [Self; 2] = [Self::Release, Self::Dev];

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|channel| channel.as_str() == text)
    }

    /// As te-plugin takes it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Release => "release",
            Self::Dev => "dev",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Release => "發行版",
            Self::Dev => "開發版",
        }
    }
}

/// What happens in the background (docs/adr/0051-automatic-updates.md decision 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Auto {
    Off,
    Notify,
    Download,
}

impl Auto {
    pub const ALL: [Self; 3] = [Self::Off, Self::Notify, Self::Download];

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|auto| auto.as_str() == text)
    }

    /// As te-plugin takes it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Notify => "notify",
            Self::Download => "download",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "關閉（預設）",
            Self::Notify => "通知",
            Self::Download => "自動下載",
        }
    }
}

/// What `te-plugin download-update` left to install.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Download {
    pub version: String,
    pub folder: String,
}

/// The only pages the window opens for a new version, whatever the reply says.
const RELEASE_PAGES: &str = "https://github.com/Twcat0503/te.ime/releases/";

/// What `te-plugin check-update` found (docs/adr/0051-automatic-updates.md). te.ime and the
/// plugins are checked apart: one can fail while the other answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateCheck {
    /// The source that was asked.
    pub channel: Option<Channel>,
    /// The version of te-plugin on disk, which an install replaces before the window restarts.
    pub current: Option<String>,
    /// The newer version, if there is one.
    pub release: Result<Option<NewRelease>, String>,
    pub plugins: Result<Vec<PluginUpdate>, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewRelease {
    pub version: String,
    pub page: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginUpdate {
    pub id: String,
    pub name: String,
    pub version: String,
}

impl UpdateCheck {
    pub fn failed(error: String) -> Self {
        Self {
            channel: None,
            current: None,
            release: Err(error),
            plugins: Ok(Vec::new()),
        }
    }

    /// The answer about te.ime itself. `running` is the version of this process.
    pub fn release_text(&self, running: &str) -> String {
        match &self.release {
            Ok(None) => match &self.current {
                Some(current) if current != running => installed_text(current),
                _ => "已是最新版本".to_owned(),
            },
            Ok(Some(release)) => format!("有新版 {}", release.version),
            Err(error) => format!("無法檢查更新：{error}"),
        }
    }

    pub fn has_release(&self) -> bool {
        matches!(self.release, Ok(Some(_)))
    }

    pub fn page(&self) -> Option<&str> {
        self.release.as_ref().ok()?.as_ref()?.page.as_deref()
    }

    /// Nothing when no plugin has a new version.
    pub fn plugins_text(&self) -> Option<String> {
        match &self.plugins {
            Ok(plugins) if plugins.is_empty() => None,
            Ok(plugins) => {
                let names: Vec<&str> = plugins.iter().map(|plugin| plugin.name.as_str()).collect();
                Some(format!("外掛有新版：{}", names.join("、")))
            }
            Err(error) => Some(format!("無法檢查外掛：{error}")),
        }
    }

    /// Drops the plugins that `installed` (ID and version) now has at the version found.
    pub fn forget_updated_plugins(&mut self, installed: &[(String, String)]) {
        if let Ok(plugins) = &mut self.plugins {
            plugins.retain(|plugin| {
                !installed
                    .iter()
                    .any(|(id, version)| *id == plugin.id && *version == plugin.version)
            });
        }
    }
}

pub fn installed_text(version: &str) -> String {
    format!("已安裝 {version}，重新開啟應用程式後生效")
}

/// Said beside every plugin that is not from te.ime's own catalog.
const UNREVIEWED: &str = "未經 te.ime 審核，請確認你信任發布者。";

pub fn trust_label(trust: &str) -> &'static str {
    match trust {
        "official" => "官方",
        "verified" => "已驗證",
        _ => "第三方",
    }
}

pub fn kind_label(kind: &str) -> &'static str {
    match kind {
        "program" => "程式",
        _ => "資料包",
    }
}

/// Nothing for a plugin that can simply be installed.
pub fn status_label(plugin: &CatalogPlugin) -> Option<&'static str> {
    if !plugin.supported {
        Some("不支援")
    } else if plugin.update_available {
        Some("可更新")
    } else if plugin.installed {
        Some("已安裝")
    } else {
        None
    }
}

/// The word on the install button and in the question it asks.
pub fn install_label(plugin: &CatalogPlugin) -> &'static str {
    if plugin.update_available {
        "更新"
    } else if plugin.installed {
        "重新安裝"
    } else {
        "安裝"
    }
}

pub fn format_catalog_row(plugin: &CatalogPlugin) -> String {
    let mut row = format!(
        "{}　{}　[{}] [{}]",
        plugin.name,
        plugin.version,
        trust_label(&plugin.trust),
        kind_label(&plugin.kind)
    );
    if let Some(status) = status_label(plugin) {
        row.push('　');
        row.push_str(status);
    }
    row
}

/// One line each, only what the catalog says.
pub fn format_plugin_detail(plugin: &CatalogPlugin) -> String {
    let mut lines = Vec::new();
    if let Some(description) = &plugin.description {
        lines.push(description.clone());
    }
    let byline: Vec<&str> = [
        Some(plugin.license.as_str()).filter(|license| !license.is_empty()),
        plugin.author.as_deref(),
    ]
    .into_iter()
    .flatten()
    .collect();
    if !byline.is_empty() {
        lines.push(byline.join("・"));
    }
    if let Some(homepage) = &plugin.homepage {
        lines.push(homepage.clone());
    }
    if let Some(version) = &plugin.installed_version {
        lines.push(format!("已安裝 {version}"));
    }
    lines.join("\n")
}

pub fn confirm_install_message(plugin: &CatalogPlugin) -> String {
    let mut lines = vec![
        format!("{}「{}」？", install_label(plugin), plugin.name),
        String::new(),
        format!(
            "{}・{}・{}",
            kind_label(&plugin.kind),
            trust_label(&plugin.trust),
            plugin.license
        ),
    ];
    if plugin.kind == "program" {
        lines.push(PROGRAM_WARNING.to_owned());
    }
    if plugin.trust == "third-party" {
        lines.push(UNREVIEWED.to_owned());
    }
    lines.join("\n")
}

/// The hash of a third-party source usually comes from the same release as the file, so it
/// shows the download is intact, not that the publisher can be trusted: the question only
/// lists it and never calls the source verified.
pub fn confirm_source_message(info: &InspectSourceResult) -> String {
    let verb = if info.installed {
        "覆蓋安裝"
    } else {
        "安裝"
    };
    let mut lines = vec![
        format!("{verb}第三方外掛「{}」？", info.name),
        String::new(),
        format!("{}・{}", kind_label(&info.kind), info.license),
        info.archive_url.clone(),
        format!("SHA-256：{}", info.sha256),
    ];
    if info.kind == "program" {
        lines.push(PROGRAM_WARNING.to_owned());
    }
    lines.push(UNREVIEWED.to_owned());
    lines.join("\n")
}

/// Released builds run only the `te-plugin` installed beside the settings program; the
/// environment override is for debug builds.
pub fn find_te_plugin() -> Result<PathBuf, String> {
    if cfg!(debug_assertions)
        && let Some(custom) = std::env::var_os("TE_PLUGIN_BIN")
    {
        let p = PathBuf::from(custom);
        if p.is_file() {
            return Ok(p);
        }
    }
    let exe_name = if cfg!(windows) {
        "te-plugin.exe"
    } else {
        "te-plugin"
    };
    if let Ok(self_exe) = std::env::current_exe()
        && let Some(dir) = self_exe.parent()
    {
        let sibling = dir.join(exe_name);
        if sibling.is_file() {
            return Ok(sibling);
        }
    }
    Err("找不到 te-plugin".to_owned())
}

#[cfg(windows)]
pub fn run_te_plugin(
    exe: &std::path::Path,
    ime_dir: &std::path::Path,
    args: &[&str],
) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let output = Command::new(exe)
        .creation_flags(CREATE_NO_WINDOW)
        .arg("--ime-dir")
        .arg(ime_dir)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|err| format!("無法執行 te-plugin：{err}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    if !stdout.trim().is_empty() {
        return Ok(stdout);
    }
    if !stderr.is_empty() {
        return Err(stderr);
    }
    Err(format!(
        "te-plugin 沒有回應（結束碼 {}）",
        output.status.code().unwrap_or(-1)
    ))
}

pub fn parse_catalog_json(text: &str) -> Result<CatalogResponse, String> {
    let root = parse_root_object(text)?;
    let official = get_bool(&root, "official").unwrap_or(false);
    let catalog_url = get_str(&root, "catalog_url").unwrap_or_default();
    let mut plugins = Vec::new();
    if let Some(Json::Array(arr)) = root.get("plugins") {
        for item in arr {
            let Json::Object(map) = item else {
                continue;
            };
            plugins.push(CatalogPlugin {
                id: get_str(map, "id").unwrap_or_default(),
                name: get_str(map, "name").unwrap_or_default(),
                version: get_str(map, "version").unwrap_or_default(),
                kind: get_str(map, "kind").unwrap_or_else(|| "data".to_owned()),
                trust: get_str(map, "trust").unwrap_or_else(|| "third-party".to_owned()),
                license: get_str(map, "license").unwrap_or_default(),
                author: get_opt_str(map, "author"),
                homepage: get_opt_str(map, "homepage"),
                description: get_opt_str(map, "description"),
                supported: get_bool(map, "supported").unwrap_or(false),
                installed: get_bool(map, "installed").unwrap_or(false),
                update_available: get_bool(map, "update_available").unwrap_or(false),
                installed_version: get_opt_str(map, "installed_version"),
                size: get_u64(map, "size"),
            });
        }
    }
    Ok(CatalogResponse {
        official,
        catalog_url,
        plugins,
    })
}

pub fn parse_install_json(text: &str) -> Result<InstallResult, String> {
    let root = parse_root_object(text)?;
    Ok(InstallResult {
        name: get_str(&root, "name").unwrap_or_default(),
    })
}

pub fn parse_inspect_source_json(text: &str) -> Result<InspectSourceResult, String> {
    let root = parse_root_object(text)?;
    Ok(InspectSourceResult {
        name: get_str(&root, "name").unwrap_or_default(),
        kind: get_str(&root, "kind").unwrap_or_else(|| "data".to_owned()),
        license: get_str(&root, "license").unwrap_or_default(),
        archive_url: get_str(&root, "archive_url").unwrap_or_default(),
        sha256: get_str(&root, "sha256").unwrap_or_default(),
        installed: get_bool(&root, "installed").unwrap_or(false),
    })
}

const UNREADABLE: &str = "te-plugin 的回應無法解析";

pub fn parse_channel_json(text: &str) -> Result<Channel, String> {
    get_opt_str(&parse_root_object(text)?, "channel")
        .and_then(|channel| Channel::parse(&channel))
        .ok_or_else(|| UNREADABLE.to_owned())
}

/// `None` as long as the user has not chosen.
pub fn parse_auto_json(text: &str) -> Result<Option<Auto>, String> {
    let root = parse_root_object(text)?;
    match root.get("auto") {
        Some(Json::Null) => Ok(None),
        Some(Json::Str(auto)) => Auto::parse(auto).map(Some).ok_or(UNREADABLE.to_owned()),
        _ => Err(UNREADABLE.to_owned()),
    }
}

/// What `te-plugin background-update` found that the user has not been told of; `None` when
/// there is nothing to say.
pub fn parse_background_json(text: &str) -> Result<Option<UpdateCheck>, String> {
    let root = parse_root_object(text)?;
    if get_bool(&root, "announce") != Some(true) {
        return Ok(None);
    }
    match root.get("updates") {
        Some(Json::Object(updates)) => update_check(updates).map(Some),
        _ => Err(UNREADABLE.to_owned()),
    }
}

pub fn parse_download_json(text: &str) -> Result<Download, String> {
    let root = parse_root_object(text)?;
    let filled = |key| get_opt_str(&root, key).filter(|text| !text.is_empty());
    filled("version")
        .zip(filled("folder"))
        .map(|(version, folder)| Download { version, folder })
        .ok_or_else(|| UNREADABLE.to_owned())
}

/// The version `te-plugin verify-update` found good.
pub fn parse_verified_json(text: &str) -> Result<String, String> {
    get_opt_str(&parse_root_object(text)?, "version").ok_or_else(|| UNREADABLE.to_owned())
}

pub fn parse_update_json(text: &str) -> Result<UpdateCheck, String> {
    update_check(&parse_root_object(text)?)
}

fn update_check(root: &BTreeMap<String, Json>) -> Result<UpdateCheck, String> {
    let release = match get_opt_str(root, "update_error") {
        Some(error) => Err(error),
        None if get_bool(root, "update_available").unwrap_or(false) => {
            let version = get_opt_str(root, "version").ok_or(UNREADABLE)?;
            Ok(Some(NewRelease {
                version,
                page: get_opt_str(root, "page_url").filter(|url| url.starts_with(RELEASE_PAGES)),
            }))
        }
        None => Ok(None),
    };
    let plugins = match (get_opt_str(root, "plugins_error"), root.get("plugins")) {
        (Some(error), _) => Err(error),
        (None, Some(Json::Array(list))) => Ok(list
            .iter()
            .filter_map(|item| {
                let Json::Object(map) = item else {
                    return None;
                };
                Some(PluginUpdate {
                    id: get_opt_str(map, "id")?,
                    name: get_opt_str(map, "name")?,
                    version: get_opt_str(map, "version")?,
                })
            })
            .collect()),
        (None, _) => Ok(Vec::new()),
    };
    Ok(UpdateCheck {
        channel: get_opt_str(root, "channel").and_then(|channel| Channel::parse(&channel)),
        current: get_opt_str(root, "current_version"),
        release,
        plugins,
    })
}

// --- Minimal zero-dependency JSON parser matching te-plugin CLI outputs ---

#[derive(Debug, Clone)]
enum Json {
    Null,
    Bool(bool),
    Num(u64),
    Str(String),
    Array(Vec<Json>),
    Object(BTreeMap<String, Json>),
}

fn parse_root_object(text: &str) -> Result<BTreeMap<String, Json>, String> {
    let mut parser = Parser {
        bytes: text.as_bytes(),
        pos: 0,
        depth: 0,
    };
    // Whichever way the reply is malformed, the window says one thing.
    let Ok(Json::Object(map)) = parser.parse_value() else {
        return Err(UNREADABLE.to_owned());
    };
    if !get_bool(&map, "ok").unwrap_or(false) {
        return Err(get_str(&map, "error").unwrap_or_else(|| "te-plugin 執行失敗".to_owned()));
    }
    Ok(map)
}

fn get_bool(map: &BTreeMap<String, Json>, key: &str) -> Option<bool> {
    match map.get(key) {
        Some(Json::Bool(b)) => Some(*b),
        _ => None,
    }
}

fn get_u64(map: &BTreeMap<String, Json>, key: &str) -> Option<u64> {
    match map.get(key) {
        Some(Json::Num(n)) => Some(*n),
        _ => None,
    }
}

fn get_str(map: &BTreeMap<String, Json>, key: &str) -> Option<String> {
    match map.get(key) {
        Some(Json::Str(s)) => Some(s.clone()),
        _ => None,
    }
}

fn get_opt_str(map: &BTreeMap<String, Json>, key: &str) -> Option<String> {
    match map.get(key) {
        Some(Json::Str(s)) if !s.is_empty() => Some(s.clone()),
        _ => None,
    }
}

/// Far deeper than any reply, and nowhere near the end of the stack.
const MAX_JSON_DEPTH: usize = 64;

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self) -> Result<Json, String> {
        match self.peek() {
            Some(b'n') if self.bytes[self.pos..].starts_with(b"null") => {
                self.pos += 4;
                Ok(Json::Null)
            }
            Some(b't') if self.bytes[self.pos..].starts_with(b"true") => {
                self.pos += 4;
                Ok(Json::Bool(true))
            }
            Some(b'f') if self.bytes[self.pos..].starts_with(b"false") => {
                self.pos += 5;
                Ok(Json::Bool(false))
            }
            Some(b'"') => self.parse_string().map(Json::Str),
            Some(b'[') => self.nested(Self::parse_array),
            Some(b'{') => self.nested(Self::parse_object),
            Some(b'0'..=b'9') => self.parse_u64().map(Json::Num),
            _ => Err("JSON 語法無效".to_owned()),
        }
    }

    fn parse_u64(&mut self) -> Result<u64, String> {
        self.skip_ws();
        let start = self.pos;
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
            self.pos += 1;
        }
        std::str::from_utf8(&self.bytes[start..self.pos])
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .ok_or_else(|| "JSON 數字格式無效".to_owned())
    }

    fn nested(&mut self, parse: fn(&mut Self) -> Result<Json, String>) -> Result<Json, String> {
        if self.depth == MAX_JSON_DEPTH {
            return Err("JSON 巢狀過深".to_owned());
        }
        self.depth += 1;
        let value = parse(self);
        self.depth -= 1;
        value
    }

    fn parse_array(&mut self) -> Result<Json, String> {
        self.pos += 1;
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Json::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Json::Array(items));
                }
                _ => return Err("JSON 陣列格式錯誤".to_owned()),
            }
        }
    }

    fn parse_object(&mut self) -> Result<Json, String> {
        self.pos += 1;
        let mut map = BTreeMap::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Json::Object(map));
        }
        loop {
            if self.peek() != Some(b'"') {
                return Err("JSON 物件缺少鍵名".to_owned());
            }
            let key = self.parse_string()?;
            if self.peek() != Some(b':') {
                return Err("JSON 物件缺少冒號".to_owned());
            }
            self.pos += 1;
            let val = self.parse_value()?;
            map.insert(key, val);
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Json::Object(map));
                }
                _ => return Err("JSON 物件格式錯誤".to_owned()),
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.skip_ws();
        if self.bytes.get(self.pos) != Some(&b'"') {
            return Err("預期 JSON 字串".to_owned());
        }
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let esc = *self
                    .bytes
                    .get(self.pos)
                    .ok_or_else(|| "JSON 字串跳脫未結束".to_owned())?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000C}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_u16_hex()?;
                        if (0xD800..=0xDBFF).contains(&code)
                            && self.bytes.get(self.pos..self.pos + 2) == Some(b"\\u")
                        {
                            self.pos += 2;
                            let lo = self.parse_u16_hex()?;
                            if (0xDC00..=0xDFFF).contains(&lo) {
                                let cp = 0x10000
                                    + (((u32::from(code) - 0xD800) << 10)
                                        | (u32::from(lo) - 0xDC00));
                                if let Some(ch) = char::from_u32(cp) {
                                    out.push(ch);
                                }
                                continue;
                            }
                        }
                        if let Some(ch) = char::from_u32(u32::from(code)) {
                            out.push(ch);
                        }
                    }
                    _ => return Err("不支援的 JSON 字串跳脫".to_owned()),
                }
                continue;
            }
            let ch_len = if b < 0x80 {
                1
            } else if b & 0xE0 == 0xC0 {
                2
            } else if b & 0xF0 == 0xE0 {
                3
            } else {
                4
            };
            let slice = self
                .bytes
                .get(self.pos..self.pos + ch_len)
                .ok_or_else(|| "JSON 字串截斷".to_owned())?;
            let ch = std::str::from_utf8(slice)
                .map_err(|_| "JSON UTF-8 無效".to_owned())?
                .chars()
                .next()
                .unwrap();
            out.push(ch);
            self.pos += ch_len;
        }
        Err("JSON 字串未閉合".to_owned())
    }

    fn parse_u16_hex(&mut self) -> Result<u16, String> {
        let hex = self
            .bytes
            .get(self.pos..self.pos + 4)
            .ok_or_else(|| "JSON \\u 跳脫不足".to_owned())?;
        let s = std::str::from_utf8(hex).map_err(|_| "JSON \\u 無效".to_owned())?;
        self.pos += 4;
        u16::from_str_radix(s, 16).map_err(|_| "JSON \\u 十六進位無效".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_catalog_install_inspect_and_error_json() {
        let cat_json = r#"{"ok":true,"official":true,"catalog_url":"https://example.com/catalog.ini","target":"windows-x64","updated":"2026-12-17","plugins":[{"id":"sync","name":"跨裝置同步","version":"0.1.0-beta.6","kind":"program","trust":"official","license":"Apache-2.0","supported":true,"installed":false,"update_available":false,"sha256":"abcd","installed_version":null,"author":"Authors","homepage":"https://github.com/Twcat0503/te.ime","description":"Sync","size":1024}]}"#;
        let cat = parse_catalog_json(cat_json).unwrap();
        assert!(cat.official);
        assert_eq!(
            catalog_argument(&cat.catalog_url).as_deref(),
            Some("https://example.com/catalog.ini")
        );
        assert_eq!(catalog_argument(&format!(" {OFFICIAL_CATALOG_URL} ")), None);
        assert_eq!(catalog_argument(" "), None);
        assert_eq!(cat.plugins.len(), 1);
        assert_eq!(cat.plugins[0].id, "sync");
        assert_eq!(
            format_catalog_row(&cat.plugins[0]),
            "跨裝置同步　0.1.0-beta.6　[官方] [程式]"
        );
        assert_eq!(
            format_plugin_detail(&cat.plugins[0]),
            "Sync\nApache-2.0・Authors\nhttps://github.com/Twcat0503/te.ime"
        );
        let install = confirm_install_message(&cat.plugins[0]);
        assert_eq!(
            install,
            "安裝「跨裝置同步」？\n\n程式・官方・Apache-2.0\n這是程式外掛，會以你的權限執行。"
        );
        assert!(!install.contains("未經 te.ime 審核"));

        let inspect_json = r#"{"ok":true,"id":"demo","name":"Demo","version":"1.0","kind":"data","trust":"third-party","license":"MIT","author":null,"homepage":null,"description":null,"archive_url":"https://example.com/demo.zip","sha256":"0123","installed":true,"installed_version":"0.9"}"#;
        let inspected = parse_inspect_source_json(inspect_json).unwrap();
        assert!(inspected.installed);
        let confirm = confirm_source_message(&inspected);
        assert_eq!(
            confirm,
            "覆蓋安裝第三方外掛「Demo」？\n\n資料包・MIT\nhttps://example.com/demo.zip\nSHA-256：0123\n未經 te.ime 審核，請確認你信任發布者。"
        );
        assert!(confirm.contains("未經 te.ime 審核"));
        assert!(confirm.contains("SHA-256："));
        assert!(!confirm.contains("已驗證"));
        let program = InspectSourceResult {
            kind: "program".to_owned(),
            installed: false,
            ..inspected
        };
        let confirm = confirm_source_message(&program);
        assert!(confirm.starts_with("安裝第三方外掛「Demo」？\n\n程式・MIT\n"));
        assert!(
            confirm.ends_with(
                "這是程式外掛，會以你的權限執行。\n未經 te.ime 審核，請確認你信任發布者。"
            )
        );

        let installed = r#"{"ok":true,"id":"sync","name":"跨裝置同步","version":"0.1.0","kind":"program","trust":"official","license":"Apache-2.0"}"#;
        assert_eq!(parse_install_json(installed).unwrap().name, "跨裝置同步");

        let err = parse_catalog_json(r#"{"ok":false,"error":"無法連線"}"#).unwrap_err();
        assert_eq!(err, "無法連線");
    }

    #[test]
    fn damaged_replies_are_read_or_refused() {
        let catalog = r#"{"ok":true,"official":true,"catalog_url":"https://example.com/c.ini","plugins":[{"id":"sync","name":"\ud83d\ude00同步","version":"0.1.0","kind":"program","trust":"official","license":"MIT","supported":true,"installed":false,"update_available":false,"installed_version":null,"description":"S","size":1024}]}"#;
        let update = r#"{"ok":true,"current_version":"0.1.0","update_available":true,"version":"0.2.0","prerelease":false,"date":null,"page_url":"https://github.com/Twcat0503/te.ime/releases/tag/v0.2.0","update_error":null,"plugins":[],"plugins_error":null}"#;
        crate::damage::over_damaged_text(&[catalog, update], |text| {
            let _ = parse_catalog_json(text);
            let _ = parse_install_json(text);
            let _ = parse_inspect_source_json(text);
            let _ = parse_update_json(text);
        });
    }

    #[test]
    fn a_reply_nested_without_end_is_refused() {
        for open in ["[", "{\"a\":"] {
            assert!(parse_catalog_json(&open.repeat(1_000_000)).is_err());
        }
    }

    #[test]
    fn every_unreadable_reply_gets_one_message() {
        let unreadable = UNREADABLE;
        assert_eq!(parse_catalog_json("oops").unwrap_err(), unreadable);
        assert_eq!(parse_install_json("[]").unwrap_err(), unreadable);
        assert_eq!(
            parse_inspect_source_json("{\"ok\":true,\"name\":").unwrap_err(),
            unreadable
        );
        assert_eq!(
            parse_catalog_json("{\"ok\":false}").unwrap_err(),
            "te-plugin 執行失敗"
        );
    }

    fn update_reply(release: &str, plugins: &str) -> UpdateCheck {
        parse_update_json(&format!(
            r#"{{"ok":true,"current_version":"0.1.0-beta.12",{release},{plugins}}}"#
        ))
        .unwrap()
    }

    const NO_RELEASE: &str = r#""update_available":false,"version":null,"prerelease":false,"date":null,"page_url":null,"update_error":null"#;
    const NO_PLUGIN: &str = r#""plugins":[],"plugins_error":null"#;

    #[test]
    fn a_new_version_shows_its_number_and_only_its_own_page() {
        let release = |page: &str| {
            format!(
                r#""update_available":true,"version":"0.1.0-beta.13","prerelease":true,"date":"2026-12-24","page_url":"{page}","update_error":null"#
            )
        };
        let page = "https://github.com/Twcat0503/te.ime/releases/tag/v0.1.0-beta.13";
        let check = update_reply(&release(page), NO_PLUGIN);
        assert_eq!(check.release_text("0.1.0-beta.12"), "有新版 0.1.0-beta.13");
        assert_eq!(check.page(), Some(page));
        assert_eq!(check.plugins_text(), None);

        for page in ["https://example.com/", "file:///c:/windows/notepad.exe"] {
            let check = update_reply(&release(page), NO_PLUGIN);
            assert_eq!(check.release_text("0.1.0-beta.12"), "有新版 0.1.0-beta.13");
            assert_eq!(check.page(), None);
        }
    }

    #[test]
    fn te_ime_and_the_plugins_report_apart() {
        let check = update_reply(NO_RELEASE, NO_PLUGIN);
        assert_eq!(check.channel, None);
        assert_eq!(check.release_text("0.1.0-beta.12"), "已是最新版本");
        // Installed since this window started, which is still the version before.
        assert_eq!(
            check.release_text("0.1.0-beta.11"),
            "已安裝 0.1.0-beta.12，重新開啟應用程式後生效"
        );
        assert_eq!((check.page(), check.plugins_text()), (None, None));

        let failed = NO_RELEASE.replace(
            r#""update_error":null"#,
            r#""update_error":"這個版本還不能檢查更新""#,
        );
        let plugins = r#""plugins":[{"id":"sync","name":"設定同步","installed_version":"0.1.0-beta.10","version":"0.1.0-beta.12"},{"id":"dev","name":"縮寫","installed_version":"1.0","version":"1.1"}],"plugins_error":null"#;
        let mut check = update_reply(&failed, plugins);
        assert_eq!(
            check.release_text("0.1.0-beta.12"),
            "無法檢查更新：這個版本還不能檢查更新"
        );
        assert_eq!(
            check.plugins_text().as_deref(),
            Some("外掛有新版：設定同步、縮寫")
        );
        let installed = |version: &str| [("sync".to_owned(), version.to_owned())];
        check.forget_updated_plugins(&installed("0.1.0-beta.10"));
        assert_eq!(
            check.plugins_text().as_deref(),
            Some("外掛有新版：設定同步、縮寫")
        );
        check.forget_updated_plugins(&installed("0.1.0-beta.12"));
        assert_eq!(check.plugins_text().as_deref(), Some("外掛有新版：縮寫"));

        let check = update_reply(NO_RELEASE, r#""plugins":[],"plugins_error":"無法連線""#);
        assert_eq!(check.release_text("0.1.0-beta.12"), "已是最新版本");
        assert_eq!(
            check.plugins_text().as_deref(),
            Some("無法檢查外掛：無法連線")
        );

        let error = parse_update_json(r#"{"ok":false,"error":"無法連線"}"#).unwrap_err();
        let check = UpdateCheck::failed(error);
        assert_eq!(
            check.release_text("0.1.0-beta.12"),
            "無法檢查更新：無法連線"
        );
        assert_eq!(check.plugins_text(), None);
    }

    #[test]
    fn the_automatic_update_choice_is_read() {
        assert_eq!(parse_auto_json(r#"{"ok":true,"auto":null}"#), Ok(None));
        for auto in Auto::ALL {
            let reply = format!(r#"{{"ok":true,"auto":"{}"}}"#, auto.as_str());
            assert_eq!(parse_auto_json(&reply), Ok(Some(auto)));
        }
        for reply in [r#"{"ok":true,"auto":"always"}"#, r#"{"ok":true}"#, ""] {
            assert!(parse_auto_json(reply).is_err(), "{reply}");
        }
    }

    #[test]
    fn a_background_check_tells_only_what_is_new() {
        let reply = |announce| {
            format!(
                r#"{{"ok":true,"checked":true,"announce":{announce},"downloaded":null,"download_error":null,"plugin_updates":[],"updates":{{"ok":true,"channel":"dev","current_version":"0.1.0-beta.12","update_available":true,"version":"0.1.0-beta.13","page_url":null,"update_error":null,"plugins":[{{"id":"sync","name":"設定同步","version":"2"}}],"plugins_error":null}}}}"#
            )
        };
        let found = parse_background_json(&reply(true)).unwrap().unwrap();
        assert_eq!(found.release_text(""), "有新版 0.1.0-beta.13");
        assert_eq!(
            found.plugins_text().as_deref(),
            Some("外掛有新版：設定同步")
        );
        assert_eq!(parse_background_json(&reply(false)), Ok(None));
        let not_now = r#"{"ok":true,"checked":false}"#;
        assert_eq!(parse_background_json(not_now), Ok(None));
        assert!(parse_background_json(r#"{"ok":true,"announce":true}"#).is_err());
    }

    #[test]
    fn the_replies_of_the_update_commands() {
        let dev = r#"{"ok":true,"channel":"dev"}"#;
        assert_eq!(parse_channel_json(dev), Ok(Channel::Dev));
        let other = parse_channel_json(r#"{"ok":true,"channel":"beta"}"#);
        assert_eq!(other.unwrap_err(), UNREADABLE);
        for channel in Channel::ALL {
            assert_eq!(Channel::parse(channel.as_str()), Some(channel));
        }

        let ready = r#"{"ok":true,"version":"0.1.0-beta.13","folder":"C:\\a","package":"C:\\a\\te.ime.zip"}"#;
        let download = parse_download_json(ready).unwrap();
        assert_eq!(download.version, "0.1.0-beta.13");
        assert_eq!(download.folder, "C:\\a");
        let empty = parse_download_json(r#"{"ok":true,"version":"1","folder":""}"#);
        assert_eq!(empty.unwrap_err(), UNREADABLE);
        let full = parse_download_json(r#"{"ok":false,"error":"空間不足"}"#);
        assert_eq!(full.unwrap_err(), "空間不足");

        assert_eq!(parse_verified_json(ready).as_deref(), Ok("0.1.0-beta.13"));
        assert_eq!(parse_verified_json("").unwrap_err(), UNREADABLE);
        let refused = parse_verified_json(r#"{"ok":false,"error":"簽章不符"}"#);
        assert_eq!(refused.unwrap_err(), "簽章不符");
    }

    #[test]
    fn rows_details_and_buttons_follow_the_state_of_the_plugin() {
        let mut plugin = CatalogPlugin {
            id: "demo".to_owned(),
            name: "Demo".to_owned(),
            version: "1.0".to_owned(),
            kind: "data".to_owned(),
            trust: "third-party".to_owned(),
            license: "MIT".to_owned(),
            author: None,
            homepage: None,
            description: None,
            supported: true,
            installed: false,
            update_available: false,
            installed_version: None,
            size: None,
        };
        assert_eq!(format_catalog_row(&plugin), "Demo　1.0　[第三方] [資料包]");
        assert_eq!(format_plugin_detail(&plugin), "MIT");
        assert_eq!(install_label(&plugin), "安裝");
        assert_eq!(
            confirm_install_message(&plugin),
            "安裝「Demo」？\n\n資料包・第三方・MIT\n未經 te.ime 審核，請確認你信任發布者。"
        );

        plugin.installed = true;
        plugin.installed_version = Some("1.0".to_owned());
        assert_eq!(
            format_catalog_row(&plugin),
            "Demo　1.0　[第三方] [資料包]　已安裝"
        );
        assert_eq!(format_plugin_detail(&plugin), "MIT\n已安裝 1.0");
        assert_eq!(install_label(&plugin), "重新安裝");
        assert!(confirm_install_message(&plugin).starts_with("重新安裝「Demo」？\n\n"));

        plugin.update_available = true;
        assert_eq!(
            format_catalog_row(&plugin),
            "Demo　1.0　[第三方] [資料包]　可更新"
        );
        assert_eq!(install_label(&plugin), "更新");
        assert!(confirm_install_message(&plugin).starts_with("更新「Demo」？\n\n"));

        plugin.supported = false;
        assert_eq!(
            format_catalog_row(&plugin),
            "Demo　1.0　[第三方] [資料包]　不支援"
        );
    }
}
