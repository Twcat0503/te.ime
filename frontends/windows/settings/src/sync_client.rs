//! Platform-neutral JSON models, `local_settings` helpers, and (on Windows) background-safe
//! `te-sync` subprocess runner for the settings window's sync dialog.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use te_core::settings::is_valid_key;

/// Quick-toggle groups shown in the 不同步 section across platforms.
pub const QUICK_LOCAL_KEYS: [(&str, &str); 6] = [
    ("font_scale", "字級"),
    ("preset", "按鍵風格"),
    ("punctuation_preset", "標點風格"),
    ("caps_lock", "Caps Lock"),
    ("mode_scope", "模式範圍"),
    ("code_mode_apps", "Code 模式應用程式"),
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
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncStatus {
    pub configured: bool,
    pub disabled: bool,
    pub backend: String,
    pub target: String,
    pub last_sync: u64,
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
            return Err(format!("不認得的設定：{}", part.trim()));
        }
        push(&key);
    }
    if out.is_empty() {
        Ok("none".to_owned())
    } else {
        Ok(out.join(","))
    }
}

/// The same line `te-sync` prints for a report, so the window and the command line agree.
pub fn describe_report(report: &SyncReport) -> String {
    let mut parts = vec![if report.devices == 0 {
        "已同步".to_owned()
    } else {
        format!("已同步（其他 {} 台裝置）", report.devices)
    }];
    if report.words > 0 {
        parts.push(format!("新增 {} 個詞", report.words));
    }
    if !report.files.is_empty() {
        parts.push(format!("更新 {}", report.files.join("、")));
    }
    if report.forgot {
        parts.push("已清除記住的詞".to_owned());
    }
    if report.uploaded {
        parts.push("已上傳".to_owned());
    }
    if report.skipped > 0 {
        parts.push(format!("{} 份無法讀取", report.skipped));
    }
    parts.join("・")
}

/// How long ago the last sync was, in the largest whole unit from a minute up. A time after
/// `now` (the clocks of two devices differ) reads as just now.
pub fn last_sync_text(last_sync: u64, now: u64) -> String {
    if last_sync == 0 {
        return "尚未同步".to_owned();
    }
    let elapsed = now.saturating_sub(last_sync);
    match elapsed {
        0..60 => "剛剛".to_owned(),
        60..3600 => format!("{} 分鐘前", elapsed / 60),
        3600..86_400 => format!("{} 小時前", elapsed / 3600),
        _ => format!("{} 天前", elapsed / 86_400),
    }
}

/// The line of the sync plugin in the list of plugins, in the words of the sync window. Without
/// it, a schedule that keeps running on a device that is not set up passes for a sync. `None`
/// while the plugin is off, which its check box already shows.
pub fn status_line(status: &Result<SyncStatus, String>, now: u64) -> Option<String> {
    match status {
        Err(_) => Some("無法讀取同步狀態".to_owned()),
        Ok(status) if status.disabled => None,
        Ok(status) if !status.configured => Some("尚未設定".to_owned()),
        Ok(status) => Some(format!(
            "上次同步：{}",
            last_sync_text(status.last_sync, now)
        )),
    }
}

/// What is wrong with the confirmation once it is known whether the group exists. The first
/// device creates the group and so asks for the password twice; a later one joins with the
/// password it already has and may leave the confirmation empty.
pub fn confirm_problem(password: &str, confirm: &str, group_exists: bool) -> Option<&'static str> {
    if !group_exists && confirm.is_empty() {
        Some("第一台裝置請再輸入一次密碼")
    } else if !confirm.is_empty() && confirm != password {
        Some("兩次輸入的密碼不同")
    } else {
        None
    }
}

pub fn parse_status_json(text: &str) -> Result<SyncStatus, String> {
    let root = parse_root_object(text)?;
    let autostart = parse_autostart_val(root.get("autostart"));
    let configured = get_bool(&root, "configured").unwrap_or(false);
    let disabled = get_bool(&root, "disabled").unwrap_or(false);
    if !configured {
        return Ok(SyncStatus {
            configured: false,
            disabled,
            backend: String::new(),
            target: String::new(),
            last_sync: 0,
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
        backend: get_str(&root, "backend").unwrap_or_default(),
        target: get_str(&root, "target").unwrap_or_default(),
        last_sync: get_u64(&root, "last_sync").unwrap_or(0),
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
    let report = match root.get("report") {
        Some(Json::Object(map)) => report_from_map(map),
        _ => return Err(UNREADABLE_REPLY.to_owned()),
    };
    Ok(SetupResult { made, report })
}

pub fn parse_group_exists_json(text: &str) -> Result<bool, String> {
    let root = parse_root_object(text)?;
    get_bool(&root, "exists").ok_or_else(|| UNREADABLE_REPLY.to_owned())
}

pub fn parse_options_json(text: &str) -> Result<SyncOptions, String> {
    let root = parse_root_object(text)?;
    match root.get("options") {
        Some(Json::Object(map)) => Ok(parse_options_map(map)),
        _ => Err(UNREADABLE_REPLY.to_owned()),
    }
}

pub fn parse_message_json(text: &str) -> Result<(String, Option<AutostartStatus>), String> {
    let root = parse_root_object(text)?;
    let message = get_str(&root, "message").unwrap_or_default();
    let autostart = root
        .get("autostart")
        .map(|val| parse_autostart_val(Some(val)));
    Ok((message, autostart))
}

#[cfg(windows)]
pub fn now_secs() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};

    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// Reads local files only: te-sync does not connect for this.
#[cfg(windows)]
pub fn fetch_status(
    exe: &std::path::Path,
    ime_dir: &std::path::Path,
) -> Result<SyncStatus, String> {
    parse_status_json(&run_te_sync(exe, ime_dir, &["status", "--json"], None)?)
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
        // te-sync that stops before it reads them, at a mistyped address for one, says why in
        // its reply: that is what the user has to see.
        match stdin.write_all(secret_text.as_bytes()) {
            Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => {
                return Err(format!("無法執行 te-sync：{e}"));
            }
            _ => {}
        }
    }
    let output = child
        .wait_with_output()
        .map_err(|e| format!("無法執行 te-sync：{e}"))?;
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
    Err(format!(
        "te-sync 沒有回應（結束碼 {}）",
        output.status.code().unwrap_or(-1)
    ))
}

/// What the window says for any reply it cannot read, whichever way it is malformed.
const UNREADABLE_REPLY: &str = "te-sync 的回應無法解析";

fn parse_root_object(text: &str) -> Result<BTreeMap<String, Json>, String> {
    let Ok(Json::Object(map)) = JsonParser::new(text).parse() else {
        return Err(UNREADABLE_REPLY.to_owned());
    };
    if get_bool(&map, "ok") == Some(false) {
        return Err(get_str(&map, "error").unwrap_or_else(|| "te-sync 執行失敗".to_owned()));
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

fn parse_autostart_val(val: Option<&Json>) -> AutostartStatus {
    let Some(Json::Object(map)) = val else {
        return AutostartStatus {
            enabled: false,
            every: None,
        };
    };
    AutostartStatus {
        enabled: get_bool(map, "enabled").unwrap_or(false),
        every: get_u64(map, "every"),
    }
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

/// Far deeper than any reply, and nowhere near the end of the stack.
const MAX_JSON_DEPTH: usize = 64;

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
}

impl<'a> JsonParser<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            bytes: text.as_bytes(),
            pos: 0,
            depth: 0,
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
            Some(b'{') => self.nested(Self::parse_object),
            Some(b'[') => self.nested(Self::parse_array),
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

    fn nested(&mut self, parse: fn(&mut Self) -> Result<Json, String>) -> Result<Json, String> {
        if self.depth == MAX_JSON_DEPTH {
            return Err("nested too deep".to_owned());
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
        // te-sync still sends the device, the folder and the key storage; the window ignores them.
        let unconf = r#"{"ok":true,"configured":false,"disabled":true,"ime_dir":"C:\\te.ime","autostart":{"enabled":false,"every":null,"mechanism":"windows-task-scheduler","detail":"未啟用"}}"#;
        let st = parse_status_json(unconf).unwrap();
        assert!(!st.configured);
        assert!(st.disabled);
        assert!(!st.autostart.enabled);

        let conf = r#"{"ok":true,"configured":true,"disabled":false,"device":"0123456789abcdef","backend":"folder","target":"D:\\OneDrive\\te","ime_dir":"C:\\te.ime","last_sync":1800000000,"secret_storage":"windows-dpapi","options":{"settings":true,"keymaps":false,"custom_words":true,"learned":true,"local_settings":["font_scale","preset","shift_toggle"]},"autostart":{"enabled":true,"every":300,"mechanism":"windows-task-scheduler","detail":"Windows"}}"#;
        let st = parse_status_json(conf).unwrap();
        assert!(st.configured);
        assert_eq!(st.backend, "folder");
        assert_eq!(st.target, "D:\\OneDrive\\te");
        assert_eq!(st.last_sync, 1_800_000_000);
        assert!(!st.options.keymaps);
        assert_eq!(
            st.options.local_settings,
            ["font_scale", "preset", "shift_toggle"]
        );
        assert_eq!(st.autostart.every, Some(300));
    }

    #[test]
    fn parses_setup_report_error_and_local_settings_helpers() {
        // What te-sync says in `error` is shown as it is.
        let err = r#"{"ok":false,"error":"同步密碼不正確"}"#;
        assert_eq!(parse_status_json(err).unwrap_err(), "同步密碼不正確");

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
        assert_eq!(
            merge_local_settings([false; 6], "not_a_real_key").unwrap_err(),
            "不認得的設定：not_a_real_key"
        );
    }

    #[test]
    fn damaged_replies_are_read_or_refused() {
        let status = r#"{"ok":true,"configured":true,"disabled":false,"backend":"folder","target":"D:\\te\u5b57","last_sync":1800000000,"options":{"settings":true,"local_settings":["preset"]},"autostart":{"enabled":true,"every":null,"detail":"Windows"}}"#;
        let setup = r#"{"ok":true,"made":true,"report":{"ok":true,"devices":1,"skipped":0,"words":4,"files":["settings.ini"],"forgot":false,"uploaded":true}}"#;
        crate::damage::over_damaged_text(&[status, setup], |text| {
            let _ = parse_status_json(text);
            let _ = parse_setup_json(text);
            let _ = parse_report_json(text);
            let _ = parse_options_json(text);
            let _ = parse_message_json(text);
            let _ = parse_group_exists_json(text);
        });
    }

    #[test]
    fn a_reply_nested_without_end_is_refused() {
        for open in ["[", "{\"a\":"] {
            assert!(parse_status_json(&open.repeat(1_000_000)).is_err());
        }
    }

    #[test]
    fn every_unreadable_reply_gets_one_message() {
        let unreadable = "te-sync 的回應無法解析";
        // Not JSON, not an object, and objects without what the caller needs.
        assert_eq!(parse_status_json("oops").unwrap_err(), unreadable);
        assert_eq!(parse_status_json("[1]").unwrap_err(), unreadable);
        assert_eq!(parse_report_json("{\"ok\":tru").unwrap_err(), unreadable);
        assert_eq!(parse_setup_json("{\"ok\":true}").unwrap_err(), unreadable);
        assert_eq!(
            parse_group_exists_json("{\"ok\":true}").unwrap_err(),
            unreadable
        );
        assert_eq!(parse_options_json("{\"ok\":true}").unwrap_err(), unreadable);
        assert_eq!(
            parse_message_json("{\"ok\":true,\"x\":}").unwrap_err(),
            unreadable
        );
        // A failure without a text of its own.
        assert_eq!(
            parse_status_json("{\"ok\":false}").unwrap_err(),
            "te-sync 執行失敗"
        );
    }

    #[test]
    fn a_report_reads_like_the_command_line_says_it() {
        let report = SyncReport {
            devices: 2,
            skipped: 0,
            words: 3,
            files: vec![
                "settings.ini".to_owned(),
                "keymaps/my-layout.ini".to_owned(),
            ],
            forgot: false,
            uploaded: true,
        };
        assert_eq!(
            describe_report(&report),
            "已同步（其他 2 台裝置）・新增 3 個詞・更新 settings.ini、keymaps/my-layout.ini・已上傳"
        );
        let alone = SyncReport {
            devices: 0,
            skipped: 0,
            words: 0,
            files: Vec::new(),
            forgot: false,
            uploaded: false,
        };
        assert_eq!(describe_report(&alone), "已同步");
        let partial = SyncReport {
            devices: 1,
            skipped: 2,
            forgot: true,
            ..alone
        };
        assert_eq!(
            describe_report(&partial),
            "已同步（其他 1 台裝置）・已清除記住的詞・2 份無法讀取"
        );
    }

    #[test]
    fn the_last_sync_reads_as_how_long_ago() {
        let now = 1_800_000_000;
        assert_eq!(last_sync_text(0, now), "尚未同步");
        assert_eq!(last_sync_text(now + 30, now), "剛剛");
        assert_eq!(last_sync_text(now, now), "剛剛");
        assert_eq!(last_sync_text(now - 59, now), "剛剛");
        assert_eq!(last_sync_text(now - 60, now), "1 分鐘前");
        assert_eq!(last_sync_text(now - 180, now), "3 分鐘前");
        assert_eq!(last_sync_text(now - 3599, now), "59 分鐘前");
        assert_eq!(last_sync_text(now - 3600, now), "1 小時前");
        assert_eq!(last_sync_text(now - 86_399, now), "23 小時前");
        assert_eq!(last_sync_text(now - 86_400, now), "1 天前");
        assert_eq!(last_sync_text(now - 3 * 86_400, now), "3 天前");
    }

    #[test]
    fn the_plugin_list_tells_a_device_that_does_not_sync() {
        let now = 1_700_000_000;
        let line = |json: &str| status_line(&parse_status_json(json), now);
        // The schedule is on and reports success, but nothing is synced.
        assert_eq!(
            line(
                r#"{"ok":true,"configured":false,"disabled":false,"autostart":{"enabled":true,"every":300}}"#
            )
            .as_deref(),
            Some("尚未設定")
        );
        assert_eq!(
            line(
                r#"{"ok":true,"configured":true,"disabled":false,"backend":"hub","target":"https://hub.example","last_sync":1699654400}"#
            )
            .as_deref(),
            Some("上次同步：4 天前")
        );
        assert_eq!(
            line(r#"{"ok":true,"configured":true,"disabled":false,"last_sync":0}"#).as_deref(),
            Some("上次同步：尚未同步")
        );
        assert_eq!(
            line(r#"{"ok":true,"configured":true,"disabled":true,"last_sync":1}"#),
            None
        );
        assert_eq!(
            line(r#"{"ok":false,"error":"無法解密"}"#).as_deref(),
            Some("無法讀取同步狀態")
        );
    }

    #[test]
    fn the_first_device_confirms_the_password_and_a_later_one_may_not() {
        assert_eq!(
            confirm_problem("secret", "", false),
            Some("第一台裝置請再輸入一次密碼")
        );
        assert_eq!(
            confirm_problem("secret", "other", false),
            Some("兩次輸入的密碼不同")
        );
        assert_eq!(confirm_problem("secret", "secret", false), None);
        assert_eq!(confirm_problem("secret", "", true), None);
        assert_eq!(
            confirm_problem("secret", "other", true),
            Some("兩次輸入的密碼不同")
        );
        assert_eq!(confirm_problem("secret", "secret", true), None);
    }
}
