//! Plugin catalog parser and validation (ADR-0043 Phase 2).
//!
//! `catalog.ini` (`format = 1`) carries one `[plugin.<id>]` section per plugin with
//! platform-specific HTTPS `.zip` URLs and mandatory SHA-256 checksums.

use std::collections::{BTreeMap, BTreeSet};

use te_core::plugins::{Kind, valid_id};

use crate::sha256::is_valid_sha256_hex;

pub const OFFICIAL_CATALOG_URL: &str =
    "https://raw.githubusercontent.com/Twcat0503/te.ime-plugins/main/catalog.ini";
pub const CATALOG_FORMAT: u32 = 1;
const MAX_URL_BYTES: usize = 1024;
const ENV_TRUST_TEST_CATALOG: &str = "TE_PLUGIN_TRUST_TEST_CATALOG";

const KNOWN_TARGETS: &[&str] = &[
    "any",
    "windows-x64",
    "windows-arm64",
    "linux-x64",
    "linux-arm64",
    "macos-arm64",
    "macos-x64",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trust {
    Official,
    Verified,
    ThirdParty,
}

impl Trust {
    pub fn as_str(self) -> &'static str {
        match self {
            Trust::Official => "official",
            Trust::Verified => "verified",
            Trust::ThirdParty => "third-party",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        match text {
            "official" => Some(Trust::Official),
            "verified" => Some(Trust::Verified),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub url: String,
    pub sha256: String,
    pub size: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogEntry {
    pub id: String,
    pub name: String,
    pub version: String,
    pub kind: Kind,
    pub trust: Trust,
    pub license: String,
    pub author: Option<String>,
    pub homepage: Option<String>,
    pub description: Option<String>,
    pub min_te_version: Option<String>,
    pub assets: BTreeMap<String, Asset>,
}

impl CatalogEntry {
    pub fn asset_for(&self, target: &str) -> Option<&Asset> {
        self.assets.get(target).or_else(|| {
            (self.kind == Kind::Data)
                .then(|| self.assets.get("any"))
                .flatten()
        })
    }

    pub fn compatible_with(&self, current_te_version: &str) -> bool {
        let Some(min) = &self.min_te_version else {
            return true;
        };
        let Some(needed) = version_number(min) else {
            return false;
        };
        let Some(current) = version_number(current_te_version) else {
            return false;
        };
        current >= needed
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalog {
    pub updated: Option<String>,
    pub official: bool,
    pub entries: Vec<CatalogEntry>,
}

pub fn current_target() -> &'static str {
    if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        "windows-x64"
    } else if cfg!(all(target_os = "windows", target_arch = "aarch64")) {
        "windows-arm64"
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        "linux-x64"
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        "linux-arm64"
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "macos-arm64"
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        "macos-x64"
    } else {
        "unknown"
    }
}

/// Only the official address earns the official and verified badges; the test override that
/// trusts any catalog is read in debug builds only.
pub fn is_official_catalog_url(url: &str) -> bool {
    url.trim() == OFFICIAL_CATALOG_URL
        || (cfg!(debug_assertions)
            && std::env::var_os(ENV_TRUST_TEST_CATALOG).is_some_and(|v| v == "1"))
}

/// Whether `candidate` is a later release than `installed`. Versions follow SemVer ordering
/// (a pre-release sorts before its release); text that is not a version counts as newer
/// whenever it differs, so the user can still reinstall.
pub fn is_newer(candidate: &str, installed: &str) -> bool {
    match compare_versions(candidate, installed) {
        Some(order) => order == std::cmp::Ordering::Greater,
        None => candidate != installed,
    }
}

pub fn compare_versions(a: &str, b: &str) -> Option<std::cmp::Ordering> {
    use std::cmp::Ordering;

    let (a_core, a_pre) = split_pre_release(a);
    let (b_core, b_pre) = split_pre_release(b);
    let order = version_number(a_core)?.cmp(&version_number(b_core)?);
    if order != Ordering::Equal {
        return Some(order);
    }
    Some(match (a_pre, b_pre) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(x), Some(y)) => compare_pre_release(x, y),
    })
}

fn split_pre_release(text: &str) -> (&str, Option<&str>) {
    let without_build = text.trim().split('+').next().unwrap_or("");
    match without_build.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (without_build, None),
    }
}

fn compare_pre_release(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;

    let mut left = a.split('.');
    let mut right = b.split('.');
    loop {
        match (left.next(), right.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) => {
                let order = match (x.parse::<u64>(), y.parse::<u64>()) {
                    (Ok(m), Ok(n)) => m.cmp(&n),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => x.cmp(y),
                };
                if order != Ordering::Equal {
                    return order;
                }
            }
        }
    }
}

pub fn parse_catalog(
    text: &str,
    official_source: bool,
    allow_loopback_http: bool,
) -> Result<Catalog, String> {
    let mut format: Option<u32> = None;
    let mut updated: Option<String> = None;
    let mut current_id: Option<String> = None;
    let mut current_map: BTreeMap<String, String> = BTreeMap::new();
    let mut sections: Vec<(String, BTreeMap<String, String>)> = Vec::new();
    let mut seen_ids = BTreeSet::new();

    for (line_no, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            if let Some(prev_id) = current_id.take() {
                sections.push((prev_id, std::mem::take(&mut current_map)));
            }
            let header = line[1..line.len() - 1].trim();
            let id = header
                .strip_prefix("plugin.")
                .ok_or_else(|| format!("第 {} 行不認得的區段：[{header}]", line_no + 1))?;
            if !valid_id(id) {
                return Err(format!("第 {} 行外掛 ID 格式無效：{id}", line_no + 1));
            }
            if !seen_ids.insert(id.to_owned()) {
                return Err(format!("第 {} 行外掛 ID 重複：{id}", line_no + 1));
            }
            current_id = Some(id.to_owned());
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            return Err(format!("第 {} 行不是 key = value 格式", line_no + 1));
        };
        let key = k.trim().to_owned();
        let val = v.trim().to_owned();
        if current_id.is_some() {
            current_map.insert(key, val);
        } else {
            match key.as_str() {
                "format" => {
                    format = val.parse::<u32>().ok().filter(|&n| n == CATALOG_FORMAT);
                    if format.is_none() {
                        return Err(format!("不支援的外掛目錄版本：format = {val}"));
                    }
                }
                "updated" => {
                    if !val.is_empty() {
                        updated = Some(val);
                    }
                }
                other => return Err(format!("第 {} 行頂層欄位不認得：{other}", line_no + 1)),
            }
        }
    }
    if let Some(last_id) = current_id.take() {
        sections.push((last_id, current_map));
    }

    if format != Some(CATALOG_FORMAT) {
        return Err("外掛目錄缺少 format = 1".to_owned());
    }

    let mut entries = Vec::with_capacity(sections.len());
    for (id, map) in sections {
        entries.push(parse_entry(
            &id,
            &map,
            official_source,
            allow_loopback_http,
        )?);
    }

    Ok(Catalog {
        updated,
        official: official_source,
        entries,
    })
}

fn parse_entry(
    id: &str,
    map: &BTreeMap<String, String>,
    official_source: bool,
    allow_loopback_http: bool,
) -> Result<CatalogEntry, String> {
    let req = |k: &str| -> Result<String, String> {
        map.get(k)
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
            .ok_or_else(|| format!("外掛 {id} 缺少 {k}"))
    };
    let opt = |k: &str| -> Option<String> {
        map.get(k)
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
    };

    let name = req("name")?;
    let version = req("version")?;
    let kind = match req("kind")?.as_str() {
        "data" => Kind::Data,
        "program" => Kind::Program,
        other => return Err(format!("外掛 {id} 的 kind 無效：{other}")),
    };
    let parsed_trust = Trust::parse(&req("trust")?)
        .ok_or_else(|| format!("外掛 {id} 的 trust 必須是 official 或 verified"))?;
    let trust = if official_source {
        parsed_trust
    } else {
        // Never allow untrusted custom catalogs to spoof official/verified badges.
        Trust::ThirdParty
    };
    let license = req("license")?;
    let author = opt("author");
    let homepage = match opt("homepage") {
        Some(url) if valid_http_url(&url) => Some(url),
        Some(bad) => return Err(format!("外掛 {id} 的 homepage 網址無效：{bad}")),
        None => None,
    };
    let description = opt("description");
    let min_te_version = match opt("min_te_version") {
        Some(ver) => {
            if version_number(&ver).is_none() {
                return Err(format!("外掛 {id} 的 min_te_version 無效：{ver}"));
            }
            Some(ver)
        }
        None => None,
    };

    let mut urls: BTreeMap<String, String> = BTreeMap::new();
    let mut sha256s: BTreeMap<String, String> = BTreeMap::new();
    let mut sizes: BTreeMap<String, u64> = BTreeMap::new();

    for (key, value) in map {
        if let Some(target) = key.strip_prefix("url.") {
            if !KNOWN_TARGETS.contains(&target) {
                return Err(format!("外掛 {id} 使用未知平台目標：{target}"));
            }
            if !valid_asset_url(value, allow_loopback_http) {
                return Err(format!(
                    "外掛 {id} 的 {key} 必須是有效 HTTPS（或本機測試 HTTP）網址"
                ));
            }
            urls.insert(target.to_owned(), value.clone());
        } else if let Some(target) = key.strip_prefix("sha256.") {
            if !KNOWN_TARGETS.contains(&target) {
                return Err(format!("外掛 {id} 使用未知平台目標：{target}"));
            }
            if !is_valid_sha256_hex(value) {
                return Err(format!(
                    "外掛 {id} 的 {key} 必須是 64 碼 SHA-256 十六進位字串"
                ));
            }
            sha256s.insert(target.to_owned(), value.to_ascii_lowercase());
        } else if let Some(target) = key.strip_prefix("size.") {
            if !KNOWN_TARGETS.contains(&target) {
                return Err(format!("外掛 {id} 使用未知平台目標：{target}"));
            }
            let sz = value
                .parse::<u64>()
                .map_err(|_| format!("外掛 {id} 的 {key} 不是有效整數"))?;
            sizes.insert(target.to_owned(), sz);
        }
    }

    if urls.is_empty() {
        return Err(format!("外掛 {id} 至少需要一個 url.<target>"));
    }

    let mut assets = BTreeMap::new();
    for (target, url) in urls {
        if kind == Kind::Program && target == "any" {
            return Err(format!("程式外掛 {id} 不可使用 url.any，須依平台建置"));
        }
        let sha256 = sha256s
            .remove(&target)
            .ok_or_else(|| format!("外掛 {id} 缺少對應的 sha256.{target}"))?;
        let size = sizes.remove(&target);
        assets.insert(target, Asset { url, sha256, size });
    }
    if let Some((orphan_target, _)) = sha256s.into_iter().next() {
        return Err(format!("外掛 {id} 有未配對的 sha256.{orphan_target}"));
    }
    if let Some((orphan_target, _)) = sizes.into_iter().next() {
        return Err(format!("外掛 {id} 有未配對的 size.{orphan_target}"));
    }

    Ok(CatalogEntry {
        id: id.to_owned(),
        name,
        version,
        kind,
        trust,
        license,
        author,
        homepage,
        description,
        min_te_version,
        assets,
    })
}

fn valid_http_url(url: &str) -> bool {
    (url.starts_with("https://") || url.starts_with("http://"))
        && url.len() <= MAX_URL_BYTES
        && !url
            .bytes()
            .any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
}

pub fn valid_asset_url(url: &str, allow_loopback_http: bool) -> bool {
    if url.len() > MAX_URL_BYTES
        || url
            .bytes()
            .any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
    {
        return false;
    }
    if url.starts_with("https://") {
        return true;
    }
    allow_loopback_http && crate::fetch::is_loopback_http_url(url)
}

fn version_number(text: &str) -> Option<(u32, u32, u32)> {
    let core = text.split(['-', '+']).next()?;
    let mut parts = core.split('.').map(|p| p.parse::<u32>());
    let major = parts.next()?.ok()?;
    let minor = parts.next().unwrap_or(Ok(0)).ok()?;
    let patch = parts.next().unwrap_or(Ok(0)).ok()?;
    parts.next().is_none().then_some((major, minor, patch))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
format = 1
updated = 2026-12-17T00:00:00Z

[plugin.example-pack]
name = 範例詞表
version = 1.0.0
kind = data
trust = official
license = Apache-2.0
author = The te.ime Authors
homepage = https://github.com/Twcat0503/te.ime
description = 範例詞表包
url.any = https://example.com/example-pack.zip
sha256.any = 0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef

[plugin.sync]
name = 跨裝置同步
version = 0.1.0-beta.6
kind = program
trust = verified
license = Apache-2.0
min_te_version = 0.1.0
url.windows-x64 = https://example.com/sync-win.zip
sha256.windows-x64 = abcdefabcdefabcdefabcdefabcdefabcdefabcdefabcdefabcdefabcdefabcd
url.linux-x64 = https://example.com/sync-linux.zip
sha256.linux-x64 = 1111111111111111111111111111111111111111111111111111111111111111
";

    #[test]
    fn damaged_catalogs_are_refused_or_offer_only_safe_downloads() {
        crate::damage::over_damaged_text(&[SAMPLE], |text| {
            let Ok(catalog) = parse_catalog(text, false, false) else {
                return;
            };
            for entry in &catalog.entries {
                assert!(valid_id(&entry.id));
                assert_eq!(entry.trust, Trust::ThirdParty);
                assert!(!entry.assets.is_empty());
                for asset in entry.assets.values() {
                    assert!(asset.url.starts_with("https://"));
                    assert_eq!(asset.sha256.len(), 64);
                }
            }
        });
    }

    #[test]
    fn parses_official_and_downgrades_untrusted_catalogs() {
        let official = parse_catalog(SAMPLE, true, false).unwrap();
        assert_eq!(official.entries.len(), 2);
        assert_eq!(official.entries[0].trust, Trust::Official);
        assert_eq!(official.entries[1].trust, Trust::Verified);
        assert!(official.entries[0].asset_for("windows-x64").is_some());
        assert!(official.entries[1].asset_for("windows-x64").is_some());
        assert!(official.entries[1].compatible_with("0.1.0-beta.6"));
        assert!(!official.entries[1].compatible_with("0.0.9"));

        let third_party = parse_catalog(SAMPLE, false, false).unwrap();
        assert_eq!(third_party.entries[0].trust, Trust::ThirdParty);
        assert_eq!(third_party.entries[1].trust, Trust::ThirdParty);
    }

    #[test]
    fn newer_versions_follow_semver_order() {
        assert!(is_newer("0.1.0-beta.7", "0.1.0-beta.6"));
        assert!(is_newer("0.1.0-beta.10", "0.1.0-beta.9"));
        assert!(is_newer("1.0.0", "1.0.0-rc.1"));
        assert!(is_newer("1.10", "1.2"));
        assert!(!is_newer("1.2.0", "1.2.0"));
        assert!(!is_newer("1.2", "1.2.0"));
        assert!(!is_newer("1.0.0", "1.1.0"));
        assert!(!is_newer("1.0.0-beta", "1.0.0"));
        assert!(is_newer("nightly-b", "nightly-a"));
        assert!(!is_newer("nightly", "nightly"));
    }

    #[test]
    fn rejects_program_any_and_missing_sha256() {
        let bad_prog = "\
format = 1
[plugin.bad]
name = Bad
version = 1.0
kind = program
trust = official
license = MIT
url.any = https://example.com/bad.zip
sha256.any = 0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef
";
        assert!(parse_catalog(bad_prog, true, false).is_err());

        let missing_sha = "\
format = 1
[plugin.bad]
name = Bad
version = 1.0
kind = data
trust = official
license = MIT
url.any = https://example.com/bad.zip
";
        assert!(parse_catalog(missing_sha, true, false).is_err());
    }
}
