//! HTTPS downloader via system `curl` and GitHub Releases resolver (ADR-0043 Phase 2).
//!
//! No TLS crate is linked into `te-plugin`; all network transfers invoke the OS `curl` binary
//! with a stdin `--config -` script so URLs/headers never leak in argv and HTTP downgrades are
//! rejected (`--proto =https --proto-redir =https`).

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};

use crate::sha256::is_valid_sha256_hex;
use crate::temp::PrivateDir;

const MAX_DOWNLOAD_BYTES: u64 = 68 * 1024 * 1024;
const DEFAULT_GITHUB_API_BASE: &str = "https://api.github.com";
const ENV_ALLOW_LOOPBACK: &str = "TE_PLUGIN_ALLOW_HTTP_LOOPBACK";
const ENV_GITHUB_API_BASE: &str = "TE_PLUGIN_GITHUB_API_BASE";

#[derive(Debug, Clone, Default)]
pub struct FetchPolicy {
    pub allow_loopback_http: bool,
    pub github_api_base: Option<String>,
}

impl FetchPolicy {
    /// The test overrides are read only in debug builds, so a released `te-plugin` always
    /// insists on HTTPS and the real GitHub API whatever the environment says.
    pub fn from_env() -> Self {
        if !cfg!(debug_assertions) {
            return Self::default();
        }
        let allow_loopback_http = std::env::var_os(ENV_ALLOW_LOOPBACK).is_some_and(|v| v == "1");
        let github_api_base = std::env::var(ENV_GITHUB_API_BASE)
            .ok()
            .map(|s| s.trim().trim_end_matches('/').to_owned())
            .filter(|s| !s.is_empty());
        Self {
            allow_loopback_http,
            github_api_base,
        }
    }

    pub fn allow_url(&self, url: &str) -> Result<bool, String> {
        if url.is_empty()
            || url.len() > 1024
            || url
                .bytes()
                .any(|b| b.is_ascii_control() || b.is_ascii_whitespace() || b == b'"' || b == b'\\')
        {
            return Err(format!("網址不正確：{url}"));
        }
        if url.starts_with("https://") {
            return Ok(false);
        }
        if self.allow_loopback_http && is_loopback_http_url(url) {
            return Ok(true);
        }
        Err(format!("只能下載 https:// 網址：{url}"))
    }
}

pub fn is_loopback_http_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    let authority = rest.split('/').next().unwrap_or("");
    if authority.contains('@') {
        return false;
    }
    if let Some(after_bracket) = authority.strip_prefix('[') {
        let Some((host, tail)) = after_bracket.split_once(']') else {
            return false;
        };
        if !tail.is_empty() && !tail.starts_with(':') {
            return false;
        }
        return host == "::1";
    }
    let host = authority.split(':').next().unwrap_or("");
    matches!(host, "127.0.0.1" | "localhost")
}

pub fn download_bytes(
    url: &str,
    accept: Option<&str>,
    policy: &FetchPolicy,
) -> Result<Vec<u8>, String> {
    download(url, accept, None, policy)
}

/// An installer of `size` bytes. A slow line may take far longer than the other downloads, so
/// only a stalled transfer or half an hour ends it.
pub fn download_installer(url: &str, size: u64, policy: &FetchPolicy) -> Result<Vec<u8>, String> {
    download(url, None, Some(size), policy)
}

fn download(
    url: &str,
    accept: Option<&str>,
    installer_size: Option<u64>,
    policy: &FetchPolicy,
) -> Result<Vec<u8>, String> {
    let max_bytes = installer_size.unwrap_or(MAX_DOWNLOAD_BYTES);
    let loopback_http = policy.allow_url(url)?;
    let dir =
        PrivateDir::new("te-plugin-dl").map_err(|e| format!("無法建立暫存下載資料夾：{e}"))?;
    let tmp = dir.path().join("download.tmp");

    let protos = if loopback_http {
        "=http,https"
    } else {
        "=https"
    };

    let mut cfg = vec![
        format!("url = {}", quote_cfg(url)),
        format!("output = {}", quote_cfg(&tmp.to_string_lossy())),
        format!("proto = {}", quote_cfg(protos)),
        format!("proto-redir = {}", quote_cfg(protos)),
        // Without the version: servers learn nothing about the device they need not know.
        "user-agent = \"te-plugin\"".to_owned(),
        "location".to_owned(),
        "max-redirs = 5".to_owned(),
        "connect-timeout = 15".to_owned(),
        format!("max-filesize = {max_bytes}"),
        "fail".to_owned(),
        "silent".to_owned(),
        "show-error".to_owned(),
    ];
    if installer_size.is_some() {
        cfg.push("speed-limit = 1024".to_owned());
        cfg.push("speed-time = 30".to_owned());
        cfg.push("max-time = 1800".to_owned());
    } else {
        cfg.push("max-time = 120".to_owned());
    }
    if let Some(acc) = accept {
        cfg.push(format!("header = {}", quote_cfg(&format!("Accept: {acc}"))));
    }

    let mut cmd = Command::new("curl");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = cmd
        // `-q` has to come first: without it curl reads the .curlrc of the user as well.
        .args(["-q", "--config", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| match err.kind() {
            std::io::ErrorKind::NotFound => "找不到 curl，無法下載".to_owned(),
            _ => format!("無法執行 curl：{err}"),
        })?;

    if let Some(mut stdin) = child.stdin.take() {
        let script = format!("{}\n", cfg.join("\n"));
        stdin
            .write_all(script.as_bytes())
            .map_err(|e| format!("無法寫入 curl 設定：{e}"))?;
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("無法等待 curl 結束：{e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if stderr.is_empty() {
            format!("無法下載（curl 結束碼 {:?}）", output.status.code())
        } else {
            format!("無法下載：{stderr}")
        });
    }

    let meta = fs::symlink_metadata(&tmp).map_err(|e| format!("無法讀取暫存下載檔：{e}"))?;
    if meta.len() > max_bytes {
        return Err(if installer_size.is_some() {
            "檔案超過預期的大小".to_owned()
        } else {
            "檔案超過 68 MiB".to_owned()
        });
    }
    fs::read(&tmp).map_err(|e| format!("無法讀取下載內容：{e}"))
}

fn quote_cfg(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' | '\r' | '\0' => {}
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedSource {
    pub source_spec: String,
    pub archive_url: String,
    pub sha256: Option<String>,
    pub sha256_source: Option<String>,
    pub is_third_party: bool,
}

#[derive(Debug, Clone)]
struct GitHubAsset {
    name: String,
    url: String,
    digest_sha256: Option<String>,
}

pub fn resolve_source(
    spec: &str,
    target: &str,
    explicit_sha256: Option<&str>,
    policy: &FetchPolicy,
) -> Result<ResolvedSource, String> {
    if let Some(hex) = explicit_sha256
        && !is_valid_sha256_hex(hex)
    {
        return Err("SHA-256 必須是 64 個十六進位字元".to_owned());
    }
    let normalized_explicit = explicit_sha256.map(str::to_ascii_lowercase);

    if let Some(gh_spec) = spec.strip_prefix("github:") {
        return resolve_github(gh_spec, spec, target, normalized_explicit, policy);
    }

    policy.allow_url(spec)?;
    Ok(ResolvedSource {
        source_spec: spec.to_owned(),
        archive_url: spec.to_owned(),
        sha256: normalized_explicit.clone(),
        sha256_source: normalized_explicit.map(|_| "user".to_owned()),
        is_third_party: true,
    })
}

fn valid_github_ident(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 100
        && !s.contains("..")
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

fn valid_tag(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && !s.contains("..")
        && !s.bytes().any(|b| {
            b.is_ascii_control()
                || b.is_ascii_whitespace()
                || matches!(b, b'/' | b'?' | b'#' | b'\\')
        })
}

fn resolve_github(
    gh_spec: &str,
    full_spec: &str,
    target: &str,
    explicit_sha256: Option<String>,
    policy: &FetchPolicy,
) -> Result<ResolvedSource, String> {
    let (repo_part, tag_opt) = match gh_spec.split_once('@') {
        Some((repo, tag)) => (repo, Some(tag)),
        None => (gh_spec, None),
    };
    let Some((owner, repo)) = repo_part.split_once('/') else {
        return Err("GitHub 來源要寫成 github:owner/repo 或 github:owner/repo@tag".to_owned());
    };
    if !valid_github_ident(owner) || !valid_github_ident(repo) {
        return Err(format!("GitHub owner/repo 名稱無效：{repo_part}"));
    }
    if let Some(tag) = tag_opt
        && !valid_tag(tag)
    {
        return Err(format!("GitHub tag 格式無效：{tag}"));
    }

    let base = policy
        .github_api_base
        .as_deref()
        .unwrap_or(DEFAULT_GITHUB_API_BASE);
    let api_url = match tag_opt {
        Some(tag) => format!("{base}/repos/{owner}/{repo}/releases/tags/{tag}"),
        None => format!("{base}/repos/{owner}/{repo}/releases/latest"),
    };

    let bytes = download_bytes(&api_url, Some("application/vnd.github+json"), policy)?;
    // The parser's own messages describe JSON, which nobody installing a plugin can act on.
    let unreadable = || "GitHub 的回應無法解析".to_owned();
    let text = std::str::from_utf8(&bytes).map_err(|_| unreadable())?;
    let assets = parse_github_release_assets(text).map_err(|_| unreadable())?;
    let chosen = pick_release_asset(&assets, target)
        .ok_or_else(|| format!("這個 GitHub Release 沒有 {target} 的 .zip"))?;

    policy.allow_url(&chosen.url)?;

    let (sha256, sha256_source) = if let Some(hex) = explicit_sha256 {
        (Some(hex), Some("user".to_owned()))
    } else if let Some(digest) = &chosen.digest_sha256 {
        (Some(digest.clone()), Some("github-digest".to_owned()))
    } else if let Some(sums_asset) = assets
        .iter()
        .find(|a| a.name == "SHA256SUMS" || a.name == "SHA256SUMS.txt")
    {
        let sums_bytes = download_bytes(&sums_asset.url, None, policy)?;
        let sums_text = std::str::from_utf8(&sums_bytes)
            .map_err(|_| "SHA256SUMS 檔案不是有效的 UTF-8".to_owned())?;
        if let Some(found) = find_sha256_in_sums(sums_text, &chosen.name) {
            (Some(found), Some("SHA256SUMS".to_owned()))
        } else {
            (None, None)
        }
    } else {
        (None, None)
    };

    Ok(ResolvedSource {
        source_spec: full_spec.to_owned(),
        archive_url: chosen.url.clone(),
        sha256,
        sha256_source,
        is_third_party: true,
    })
}

fn pick_release_asset<'a>(assets: &'a [GitHubAsset], target: &str) -> Option<&'a GitHubAsset> {
    let target_suffix = format!("-{target}.zip");
    if let Some(exact) = assets.iter().find(|a| a.name.ends_with(&target_suffix)) {
        return Some(exact);
    }
    let known_os_tags = [
        "-windows-x64.zip",
        "-windows-arm64.zip",
        "-linux-x64.zip",
        "-linux-arm64.zip",
        "-macos-arm64.zip",
        "-macos-x64.zip",
    ];
    let generic: Vec<&GitHubAsset> = assets
        .iter()
        .filter(|a| {
            a.name.ends_with(".zip") && !known_os_tags.iter().any(|tag| a.name.ends_with(tag))
        })
        .collect();
    if generic.len() == 1 {
        return Some(generic[0]);
    }
    None
}

fn find_sha256_in_sums(sums: &str, filename: &str) -> Option<String> {
    for raw in sums.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.splitn(2, char::is_whitespace);
        let hash = parts.next()?.trim();
        let rest = parts.next()?.trim().trim_start_matches('*');
        let leaf = rest.rsplit('/').next().unwrap_or(rest);
        if (rest == filename || leaf == filename) && is_valid_sha256_hex(hash) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

// --- Minimal zero-dependency JSON parser for GitHub Release API responses ---

#[derive(Debug)]
enum JsonVal {
    Str(String),
    Array(Vec<JsonVal>),
    Object(BTreeMap<String, JsonVal>),
    Other,
}

fn parse_github_release_assets(text: &str) -> Result<Vec<GitHubAsset>, String> {
    let mut parser = JsonParser {
        bytes: text.as_bytes(),
        pos: 0,
        depth: 0,
    };
    let root = parser.parse_value()?;
    let JsonVal::Object(map) = root else {
        return Err("GitHub API 回應不是 JSON 物件".to_owned());
    };
    let Some(JsonVal::Array(arr)) = map.get("assets") else {
        return Err("GitHub API 回應缺少 assets 清單".to_owned());
    };
    let mut out = Vec::new();
    for item in arr {
        let JsonVal::Object(obj) = item else {
            continue;
        };
        let Some(JsonVal::Str(name)) = obj.get("name") else {
            continue;
        };
        let Some(JsonVal::Str(url)) = obj.get("browser_download_url") else {
            continue;
        };
        let digest_sha256 = match obj.get("digest") {
            Some(JsonVal::Str(d)) => d
                .strip_prefix("sha256:")
                .filter(|h| is_valid_sha256_hex(h))
                .map(str::to_ascii_lowercase),
            _ => None,
        };
        out.push(GitHubAsset {
            name: name.clone(),
            url: url.clone(),
            digest_sha256,
        });
    }
    Ok(out)
}

/// Far deeper than GitHub's replies, and nowhere near the end of the stack.
const MAX_JSON_DEPTH: usize = 64;

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
}

impl<'a> JsonParser<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self) -> Result<JsonVal, String> {
        match self.peek() {
            Some(b'"') => self.parse_string().map(JsonVal::Str),
            Some(b'{') => self.nested(Self::parse_object),
            Some(b'[') => self.nested(Self::parse_array),
            Some(b't') if self.bytes[self.pos..].starts_with(b"true") => {
                self.pos += 4;
                Ok(JsonVal::Other)
            }
            Some(b'f') if self.bytes[self.pos..].starts_with(b"false") => {
                self.pos += 5;
                Ok(JsonVal::Other)
            }
            Some(b'n') if self.bytes[self.pos..].starts_with(b"null") => {
                self.pos += 4;
                Ok(JsonVal::Other)
            }
            Some(b'-' | b'0'..=b'9') => {
                if self.bytes[self.pos] == b'-' {
                    self.pos += 1;
                }
                while self.pos < self.bytes.len()
                    && matches!(
                        self.bytes[self.pos],
                        b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-'
                    )
                {
                    self.pos += 1;
                }
                Ok(JsonVal::Other)
            }
            _ => Err("JSON 語法無效".to_owned()),
        }
    }

    fn nested(
        &mut self,
        parse: fn(&mut Self) -> Result<JsonVal, String>,
    ) -> Result<JsonVal, String> {
        if self.depth == MAX_JSON_DEPTH {
            return Err("JSON 巢狀過深".to_owned());
        }
        self.depth += 1;
        let value = parse(self);
        self.depth -= 1;
        value
    }

    fn parse_object(&mut self) -> Result<JsonVal, String> {
        self.pos += 1; // '{'
        let mut map = BTreeMap::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonVal::Object(map));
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
                    return Ok(JsonVal::Object(map));
                }
                _ => return Err("JSON 物件結尾格式錯誤".to_owned()),
            }
        }
    }

    fn parse_array(&mut self) -> Result<JsonVal, String> {
        self.pos += 1; // '['
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonVal::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonVal::Array(items));
                }
                _ => return Err("JSON 陣列結尾格式錯誤".to_owned()),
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
            let ch_len = utf8_char_len(b);
            let slice = self
                .bytes
                .get(self.pos..self.pos + ch_len)
                .ok_or_else(|| "JSON UTF-8 字串截斷".to_owned())?;
            let ch = std::str::from_utf8(slice)
                .map_err(|_| "JSON 字串不是有效 UTF-8".to_owned())?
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
            .ok_or_else(|| "JSON \\u 跳脫長度不足".to_owned())?;
        let s = std::str::from_utf8(hex).map_err(|_| "JSON \\u 無效".to_owned())?;
        self.pos += 4;
        u16::from_str_radix(s, 16).map_err(|_| "JSON \\u 十六進位無效".to_owned())
    }
}

fn utf8_char_len(first: u8) -> usize {
    if first < 0x80 {
        1
    } else if first & 0xE0 == 0xC0 {
        2
    } else if first & 0xF0 == 0xE0 {
        3
    } else {
        4
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RELEASE: &str = r#"{"id": 12, "draft": false, "author": {"login": "a"}, "body": "x\ud83d\ude00\n",
"assets": [{"name": "te-plugin.zip", "size": 1.5e3, "label": null, "digest":
"sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
"browser_download_url": "https://example.org/te-plugin.zip"}]}"#;

    #[test]
    fn damaged_release_replies_are_read_or_refused() {
        let assets = parse_github_release_assets(RELEASE).unwrap();
        assert_eq!(assets[0].name, "te-plugin.zip");
        assert!(assets[0].digest_sha256.is_some());
        crate::damage::over_damaged_text(&[RELEASE], |text| {
            let _ = parse_github_release_assets(text);
        });
    }

    #[test]
    fn a_reply_nested_without_end_is_refused() {
        for open in ["[", "{\"a\":"] {
            assert!(parse_github_release_assets(&open.repeat(1_000_000)).is_err());
        }
    }
}
