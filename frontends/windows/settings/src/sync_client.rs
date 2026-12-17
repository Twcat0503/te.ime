//! Platform-neutral JSON models, `local_settings` helpers, and (on Windows) background-safe
//! `te-sync` subprocess runner for the settings window's sync dialog.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use te_core::settings::is_valid_key;

/// Quick-toggle groups shown in the "保留本機、不同步的設定欄位" section across platforms.
pub const QUICK_LOCAL_KEYS: [(&str, &str); 6] = [
    ("font_scale", "提示框與候選窗字級 (font_scale)"),
    ("preset", "按鍵風格 PC／Mac (preset)"),
    (
        "punctuation_preset",
        "標點風格 標準／Mac (punctuation_preset)",
    ),
    ("caps_lock", "Caps Lock 行為 (caps_lock)"),
    ("mode_scope", "中英模式範圍 (mode_scope)"),
    ("code_mode_apps", "Code 模式 App 清單 (code_mode_*apps)"),
];

/// Background sync interval choices in seconds.
pub const INTERVAL_CHOICES: [(u64, &str); 5] = [
    (60, "每 1 分鐘"),
    (300, "每 5 分鐘（預設）"),
    (900, "每 15 分鐘"),
    (1800, "每 30 分鐘"),
    (3600, "每 60 分鐘"),
];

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
            local_settings: vec![
                "font_scale".to_owned(),
                "preset".to_owned(),
                "punctuation_preset".to_owned(),
            ],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutostartStatus {
    pub enabled: bool,
    pub every: Option<u64>,
    pub mechanism: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncStatus {
    pub configured: bool,
    pub disabled: bool,
    pub device: String,
    pub backend: String,
    pub target: String,
    pub ime_dir: String,
    pub last_sync: u64,
    pub secret_storage: String,
    pub options: SyncOptions,
    pub autostart: AutostartStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncReport {
    pub devices: u64,
    pub skipped: u64,
    pub words: u64,
    pub files: Vec<String>,
    pub forgot: bool,
    pub uploaded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetupResult {
    pub made: bool,
    pub secret_storage: String,
    pub report: SyncReport,
}

/// Splits `local_settings` keys into the 6 quick-checkbox states and the comma-separated
/// advanced extra keys string.
pub fn split_local_settings(keys: &[String]) -> ([bool; 6], String) {
    let mut checks = [false; 6];
    let mut extra = Vec::new();
    for raw in keys {
        let key = raw.trim().to_ascii_lowercase();
        if key.is_empty() || key == "disabled_plugins" {
            continue;
        }
        match key.as_str() {
            "font_scale" => checks[0] = true,
            "preset" => checks[1] = true,
            "punctuation_preset" => checks[2] = true,
            "caps_lock" => checks[3] = true,
            "mode_scope" => checks[4] = true,
            "code_mode_apps" | "code_mode_exclude_apps" => checks[5] = true,
            _ => {
                if !extra.contains(&key) {
                    extra.push(key);
                }
            }
        }
    }
    (checks, extra.join(", "))
}

/// Merges the 6 quick checkboxes and extra key names into a validated `--local-settings` spec
/// (`"none"` or comma-separated valid keys).
pub fn merge_local_settings(checks: [bool; 6], extra_text: &str) -> Result<String, String> {
    let mut out = Vec::new();
    let mut push = |key: &str| {
        if !out.iter().any(|existing| existing == key) {
            out.push(key.to_owned());
        }
    };
    if checks[0] {
        push("font_scale");
    }
    if checks[1] {
        push("preset");
    }
    if checks[2] {
        push("punctuation_preset");
    }
    if checks[3] {
        push("caps_lock");
    }
    if checks[4] {
        push("mode_scope");
    }
    if checks[5] {
        push("code_mode_apps");
        push("code_mode_exclude_apps");
    }
    for part in extra_text.split(',') {
        let key = part.trim().to_ascii_lowercase();
        if key.is_empty() || key == "disabled_plugins" {
            continue;
        }
        if !is_valid_key(&key) {
            return Err(format!("不認得的設定欄位名稱：{}", part.trim()));
        }
        push(&key);
    }
    if out.is_empty() {
        Ok("none".to_owned())
    } else {
        Ok(out.join(","))
    }
}

pub fn describe_report(report: &SyncReport) -> String {
    let mut parts = vec![format!("已同步：讀到 {} 台其他裝置", report.devices)];
    if report.words > 0 {
        parts.push(format!("加入 {} 個記住的詞", report.words));
    }
    if !report.files.is_empty() {
        parts.push(format!("更新 {}", report.files.join("、")));
    }
    if report.forgot {
        parts.push("依其他裝置清除了記住的詞".to_owned());
    }
    if report.skipped > 0 {
        parts.push(format!("{} 份資料無法讀取", report.skipped));
    }
    parts.join("，")
}

pub fn secret_storage_label(id: &str) -> &str {
    match id {
        "windows-dpapi" => "Windows DPAPI",
        "macos-keychain" => "macOS Keychain",
        "linux-secret-service" => "Linux Secret Service",
        "file" => "本機設定檔（僅限本人讀取）",
        other => other,
    }
}

pub fn parse_status_json(text: &str) -> Result<SyncStatus, String> {
    let root = parse_root_object(text)?;
    let autostart = parse_autostart_val(root.get("autostart"))?;
    let configured = get_bool(&root, "configured").unwrap_or(false);
    let disabled = get_bool(&root, "disabled").unwrap_or(false);
    let ime_dir = get_str(&root, "ime_dir").unwrap_or_default();
    if !configured {
        return Ok(SyncStatus {
            configured: false,
            disabled,
            device: String::new(),
            backend: String::new(),
            target: String::new(),
            ime_dir,
            last_sync: 0,
            secret_storage: String::new(),
            options: SyncOptions::default(),
            autostart,
        });
    }
    let options = match root.get("options") {
        Some(Json::Object(map)) => parse_options_map(map),
        _ => SyncOptions::default(),
    };
    Ok(SyncStatus {
        configured: true,
        disabled,
        device: get_str(&root, "device").unwrap_or_default(),
        backend: get_str(&root, "backend").unwrap_or_default(),
        target: get_str(&root, "target").unwrap_or_default(),
        ime_dir,
        last_sync: get_u64(&root, "last_sync").unwrap_or(0),
        secret_storage: get_str(&root, "secret_storage").unwrap_or_default(),
        options,
        autostart,
    })
}

pub fn parse_report_json(text: &str) -> Result<SyncReport, String> {
    let root = parse_root_object(text)?;
    Ok(report_from_map(&root))
}

pub fn parse_setup_json(text: &str) -> Result<SetupResult, String> {
    let root = parse_root_object(text)?;
    let made = get_bool(&root, "made").unwrap_or(false);
    let secret_storage = get_str(&root, "secret_storage").unwrap_or_default();
    let report = match root.get("report") {
        Some(Json::Object(map)) => report_from_map(map),
        _ => return Err("同步回應缺少 report 欄位".to_owned()),
    };
    Ok(SetupResult {
        made,
        secret_storage,
        report,
    })
}

pub fn parse_group_exists_json(text: &str) -> Result<bool, String> {
    let root = parse_root_object(text)?;
    get_bool(&root, "exists").ok_or_else(|| "同步回應缺少 exists 欄位".to_owned())
}

pub fn parse_options_json(text: &str) -> Result<SyncOptions, String> {
    let root = parse_root_object(text)?;
    match root.get("options") {
        Some(Json::Object(map)) => Ok(parse_options_map(map)),
        _ => Err("同步回應缺少 options 欄位".to_owned()),
    }
}

pub fn parse_message_json(text: &str) -> Result<(String, Option<AutostartStatus>), String> {
    let root = parse_root_object(text)?;
    let message = get_str(&root, "message").unwrap_or_default();
    let autostart = match root.get("autostart") {
        Some(val) => Some(parse_autostart_val(Some(val))?),
        None => None,
    };
    Ok((message, autostart))
}

#[cfg(windows)]
pub fn run_te_sync(
    exe: &std::path::Path,
    ime_dir: &std::path::Path,
    args: &[&str],
    stdin_lines: Option<&str>,
) -> Result<String, String> {
    use std::io::Write;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut cmd = Command::new(exe);
    cmd.creation_flags(CREATE_NO_WINDOW)
        .arg("--ime-dir")
        .arg(ime_dir)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if stdin_lines.is_some() {
        cmd.stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }
    let mut child = cmd.spawn().map_err(|e| format!("無法執行 te-sync：{e}"))?;
    if let Some(secret_text) = stdin_lines
        && let Some(mut stdin) = child.stdin.take()
    {
        stdin
            .write_all(secret_text.as_bytes())
            .map_err(|e| format!("無法傳送密碼到 te-sync：{e}"))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|e| format!("等待 te-sync 完成失敗：{e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    if output.status.success() {
        return Ok(stdout);
    }
    if let Ok(Json::Object(map)) = JsonParser::new(&stdout).parse()
        && let Some(err) = get_str(&map, "error")
    {
        return Err(err);
    }
    if !stderr.is_empty() {
        return Err(stderr);
    }
    if !stdout.is_empty() {
        return Err(stdout);
    }
    Err(format!("te-sync 失敗（結束碼 {:?}）", output.status.code()))
}

fn parse_root_object(text: &str) -> Result<BTreeMap<String, Json>, String> {
    let Json::Object(map) = JsonParser::new(text)
        .parse()
        .map_err(|e| format!("無法讀取 te-sync 回應：{e}"))?
    else {
        return Err("te-sync 回應格式不是 JSON 物件".to_owned());
    };
    if get_bool(&map, "ok") == Some(false) {
        let msg = get_str(&map, "error").unwrap_or_else(|| "te-sync 執行失敗".to_owned());
        return Err(msg);
    }
    Ok(map)
}

fn parse_options_map(map: &BTreeMap<String, Json>) -> SyncOptions {
    let mut local_settings = Vec::new();
    if let Some(Json::Array(items)) = map.get("local_settings") {
        for item in items {
            if let Json::String(s) = item {
                local_settings.push(s.clone());
            }
        }
    }
    SyncOptions {
        settings: get_bool(map, "settings").unwrap_or(true),
        keymaps: get_bool(map, "keymaps").unwrap_or(true),
        custom_words: get_bool(map, "custom_words").unwrap_or(true),
        learned: get_bool(map, "learned").unwrap_or(true),
        local_settings,
    }
}

fn parse_autostart_val(val: Option<&Json>) -> Result<AutostartStatus, String> {
    let Some(Json::Object(map)) = val else {
        return Ok(AutostartStatus {
            enabled: false,
            every: None,
            mechanism: String::new(),
            detail: String::new(),
        });
    };
    Ok(AutostartStatus {
        enabled: get_bool(map, "enabled").unwrap_or(false),
        every: get_u64(map, "every"),
        mechanism: get_str(map, "mechanism").unwrap_or_default(),
        detail: get_str(map, "detail").unwrap_or_default(),
    })
}

fn report_from_map(map: &BTreeMap<String, Json>) -> SyncReport {
    let mut files = Vec::new();
    if let Some(Json::Array(items)) = map.get("files") {
        for item in items {
            if let Json::String(s) = item {
                files.push(s.clone());
            }
        }
    }
    SyncReport {
        devices: get_u64(map, "devices").unwrap_or(0),
        skipped: get_u64(map, "skipped").unwrap_or(0),
        words: get_u64(map, "words").unwrap_or(0),
        files,
        forgot: get_bool(map, "forgot").unwrap_or(false),
        uploaded: get_bool(map, "uploaded").unwrap_or(false),
    }
}

fn get_bool(map: &BTreeMap<String, Json>, key: &str) -> Option<bool> {
    match map.get(key)? {
        Json::Bool(b) => Some(*b),
        _ => None,
    }
}

fn get_u64(map: &BTreeMap<String, Json>, key: &str) -> Option<u64> {
    match map.get(key)? {
        Json::Number(n) => Some(*n),
        _ => None,
    }
}

fn get_str(map: &BTreeMap<String, Json>, key: &str) -> Option<String> {
    match map.get(key)? {
        Json::String(s) => Some(s.clone()),
        _ => None,
    }
}

#[derive(Debug)]
enum Json {
    Null,
    Bool(bool),
    Number(u64),
    String(String),
    Array(Vec<Json>),
    Object(BTreeMap<String, Json>),
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            bytes: text.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while let Some(&b) = self.bytes.get(self.pos) {
            if b.is_ascii_whitespace() {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.bytes.get(self.pos).copied()
    }

    fn parse(mut self) -> Result<Json, String> {
        let val = self.parse_value()?;
        self.skip_ws();
        if self.pos != self.bytes.len() {
            return Err("unexpected trailing data".to_owned());
        }
        Ok(val)
    }

    fn parse_value(&mut self) -> Result<Json, String> {
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => self.parse_string().map(Json::String),
            Some(b't') => self.expect_bytes(b"true").map(|()| Json::Bool(true)),
            Some(b'f') => self.expect_bytes(b"false").map(|()| Json::Bool(false)),
            Some(b'n') => self.expect_bytes(b"null").map(|()| Json::Null),
            Some(b) if b.is_ascii_digit() => self.parse_number().map(Json::Number),
            other => Err(format!("unexpected token {other:?}")),
        }
    }

    fn expect_bytes(&mut self, lit: &[u8]) -> Result<(), String> {
        if self.bytes.get(self.pos..self.pos + lit.len()) == Some(lit) {
            self.pos += lit.len();
            Ok(())
        } else {
            Err("invalid literal".to_owned())
        }
    }

    fn parse_number(&mut self) -> Result<u64, String> {
        let start = self.pos;
        while let Some(&b) = self.bytes.get(self.pos) {
            if b.is_ascii_digit() {
                self.pos += 1;
            } else {
                break;
            }
        }
        std::str::from_utf8(&self.bytes[start..self.pos])
            .ok()
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| "invalid number".to_owned())
    }

    fn parse_string(&mut self) -> Result<String, String> {
        if self.bytes.get(self.pos) != Some(&b'"') {
            return Err("expected quote".to_owned());
        }
        self.pos += 1;
        let mut out = String::new();
        while let Some(&b) = self.bytes.get(self.pos) {
            self.pos += 1;
            if b == b'"' {
                return Ok(out);
            }
            if b == b'\\' {
                let esc = *self
                    .bytes
                    .get(self.pos)
                    .ok_or_else(|| "unterminated escape".to_owned())?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'b' => out.push('\x08'),
                    b'f' => out.push('\x0c'),
                    b'u' => {
                        let hex_bytes = self
                            .bytes
                            .get(self.pos..self.pos + 4)
                            .ok_or_else(|| "invalid unicode escape".to_owned())?;
                        let hex_str = std::str::from_utf8(hex_bytes)
                            .map_err(|_| "invalid unicode escape".to_owned())?;
                        let code = u32::from_str_radix(hex_str, 16)
                            .map_err(|_| "invalid unicode escape".to_owned())?;
                        self.pos += 4;
                        let ch = char::from_u32(code).unwrap_or('\u{FFFD}');
                        let _ = write!(out, "{ch}");
                    }
                    _ => return Err("unknown escape".to_owned()),
                }
            } else {
                let start = self.pos - 1;
                let end = self.bytes[start..]
                    .iter()
                    .position(|&c| c == b'"' || c == b'\\')
                    .map_or(self.bytes.len(), |off| start + off);
                let chunk = std::str::from_utf8(&self.bytes[start..end])
                    .map_err(|_| "invalid utf-8".to_owned())?;
                out.push_str(chunk);
                self.pos = end;
            }
        }
        Err("unterminated string".to_owned())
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
                _ => return Err("expected ',' or ']'".to_owned()),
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
            self.skip_ws();
            let key = self.parse_string()?;
            if self.peek() != Some(b':') {
                return Err("expected ':'".to_owned());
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
                _ => return Err("expected ',' or '}'".to_owned()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_configured_and_unconfigured_status_json() {
        let unconf = r#"{"ok":true,"configured":false,"disabled":true,"ime_dir":"C:\\te.ime","autostart":{"enabled":false,"every":null,"mechanism":"windows-task-scheduler","detail":"未啟用"}}"#;
        let st = parse_status_json(unconf).unwrap();
        assert!(!st.configured);
        assert!(st.disabled);
        assert_eq!(st.ime_dir, "C:\\te.ime");
        assert!(!st.autostart.enabled);

        let conf = r#"{"ok":true,"configured":true,"disabled":false,"device":"0123456789abcdef","backend":"folder","target":"D:\\OneDrive\\te","ime_dir":"C:\\te.ime","last_sync":1800000000,"secret_storage":"windows-dpapi","options":{"settings":true,"keymaps":false,"custom_words":true,"learned":true,"local_settings":["font_scale","preset","shift_toggle"]},"autostart":{"enabled":true,"every":300,"mechanism":"windows-task-scheduler","detail":"Windows"}}"#;
        let st = parse_status_json(conf).unwrap();
        assert!(st.configured);
        assert_eq!(st.backend, "folder");
        assert_eq!(st.secret_storage, "windows-dpapi");
        assert!(!st.options.keymaps);
        assert_eq!(
            st.options.local_settings,
            ["font_scale", "preset", "shift_toggle"]
        );
        assert_eq!(st.autostart.every, Some(300));
    }

    #[test]
    fn parses_setup_report_error_and_local_settings_helpers() {
        let err = r#"{"ok":false,"error":"密碼和這個同步群組的不同"}"#;
        assert_eq!(
            parse_status_json(err).unwrap_err(),
            "密碼和這個同步群組的不同"
        );

        let setup = r#"{"ok":true,"made":true,"secret_storage":"windows-dpapi","report":{"ok":true,"devices":1,"skipped":0,"words":4,"files":["settings.ini","keymaps/k.ini"],"forgot":false,"uploaded":true}}"#;
        let res = parse_setup_json(setup).unwrap();
        assert!(res.made);
        assert_eq!(res.report.words, 4);
        assert_eq!(res.report.files, ["settings.ini", "keymaps/k.ini"]);

        let (checks, extra) = split_local_settings(&[
            "font_scale".to_owned(),
            "code_mode_apps".to_owned(),
            "shift_toggle".to_owned(),
            "disabled_plugins".to_owned(),
        ]);
        assert_eq!(checks, [true, false, false, false, false, true]);
        assert_eq!(extra, "shift_toggle");

        assert_eq!(
            merge_local_settings(checks, "default_mode, shift_toggle").unwrap(),
            "font_scale,code_mode_apps,code_mode_exclude_apps,default_mode,shift_toggle"
        );
        assert_eq!(merge_local_settings([false; 6], "").unwrap(), "none");
        assert!(merge_local_settings([false; 6], "not_a_real_key").is_err());
    }
}
