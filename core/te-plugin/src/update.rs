//! The signed update index of te.ime itself (docs/adr/0051-automatic-updates.md).
//!
//! `update.ini` is one file: its first line signs every byte after it, so a download can never
//! pair a new index with an old signature. Nothing in it is parsed before the signature holds.

use std::collections::{BTreeMap, BTreeSet};

use ed25519_compact::{PublicKey, Signature};

use crate::catalog::{Asset, compare_versions, is_newer, valid_asset_url};
use crate::fetch::{self, FetchPolicy};
use crate::sha256::is_valid_sha256_hex;

const INDEX_URL: &str = "https://raw.githubusercontent.com/Twcat0503/te.ime/updates/update.ini";
/// The settings windows open a release's page, so only pages of te.ime's own releases pass.
const RELEASE_PAGES: &str = "https://github.com/Twcat0503/te.ime/releases/";
const INDEX_FORMAT: &str = "1";
const MAX_INDEX_BYTES: usize = 64 * 1024;
const SIGNATURE_LINE: &str = "signature = ";
const KEYS: &str = include_str!("../update-keys.txt");

const ENV_UPDATE_URL: &str = "TE_PLUGIN_UPDATE_URL";
const ENV_UPDATE_KEY: &str = "TE_PLUGIN_UPDATE_KEY";

/// Where the index comes from and which keys may sign it.
#[derive(Debug, Clone)]
pub struct Source {
    pub url: String,
    pub keys: Vec<PublicKey>,
}

impl Source {
    /// The overrides are read only in debug builds, so a released `te-plugin` trusts nothing
    /// but the keys built into it.
    pub fn from_env() -> Result<Self, String> {
        let over = |name: &str| {
            cfg!(debug_assertions)
                .then(|| std::env::var(name).ok())
                .flatten()
                .filter(|value| !value.is_empty())
        };
        Ok(Self {
            url: over(ENV_UPDATE_URL).unwrap_or_else(|| INDEX_URL.to_owned()),
            keys: parse_keys(over(ENV_UPDATE_KEY).as_deref().unwrap_or(KEYS))?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub date: Option<String>,
    pub page: String,
    /// Withdrawn after it was published: devices without it skip it.
    pub paused: bool,
    pub assets: BTreeMap<String, Asset>,
}

impl Release {
    pub fn is_prerelease(&self) -> bool {
        is_prerelease(&self.version)
    }

    /// Linux has one package per framework, named after the target: `linux-x64-ibus`.
    fn runs_on(&self, target: &str) -> bool {
        self.assets.keys().any(|key| {
            key.strip_prefix(target)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
        })
    }
}

fn is_prerelease(version: &str) -> bool {
    version.split('+').next().unwrap_or("").contains('-')
}

fn parse_keys(text: &str) -> Result<Vec<PublicKey>, String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            hex_bytes(line)
                .and_then(|bytes| PublicKey::from_slice(&bytes).ok())
                .ok_or_else(|| "更新用的公鑰格式不正確".to_owned())
        })
        .collect()
}

fn hex_bytes(text: &str) -> Option<Vec<u8>> {
    let digits = text.as_bytes();
    if !digits.len().is_multiple_of(2) || !digits.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    digits
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect()
}

pub fn fetch_index(source: &Source, policy: &FetchPolicy) -> Result<Vec<Release>, String> {
    if source.keys.is_empty() {
        return Err("這個版本還不能檢查更新".to_owned());
    }
    let bytes = fetch::download_bytes(&source.url, None, policy).map_err(|err| {
        if err.contains("404") {
            "還沒有更新資訊（HTTP 404）".to_owned()
        } else {
            err
        }
    })?;
    read_index(&bytes, &source.keys, policy)
}

/// The releases of an index signed by one of `keys`.
pub fn read_index(
    bytes: &[u8],
    keys: &[PublicKey],
    policy: &FetchPolicy,
) -> Result<Vec<Release>, String> {
    if bytes.len() > MAX_INDEX_BYTES {
        return Err("更新資訊超過 64 KiB".to_owned());
    }
    let body = signed_body(bytes, keys).ok_or_else(|| "更新資訊的簽章不正確".to_owned())?;
    let text = std::str::from_utf8(body).map_err(|_| "更新資訊不是有效的 UTF-8".to_owned())?;
    parse_index(text, policy)
}

fn signed_body<'a>(bytes: &'a [u8], keys: &[PublicKey]) -> Option<&'a [u8]> {
    let end = bytes.iter().position(|&b| b == b'\n')?;
    let hex = std::str::from_utf8(&bytes[..end])
        .ok()?
        .strip_prefix(SIGNATURE_LINE)?;
    let signature = Signature::from_slice(&hex_bytes(hex)?).ok()?;
    let body = &bytes[end + 1..];
    keys.iter()
        .any(|key| key.verify(body, &signature).is_ok())
        .then_some(body)
}

/// Keys and sections this version does not know are skipped: installed versions keep reading
/// the index for years, and only a new `format` may break them.
fn parse_index(text: &str, policy: &FetchPolicy) -> Result<Vec<Release>, String> {
    let mut top = BTreeMap::new();
    let mut sections: Vec<(&str, BTreeMap<&str, &str>)> = Vec::new();
    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            sections.push((name, BTreeMap::new()));
            continue;
        }
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| format!("更新資訊第 {} 行不是 key = value 格式", index + 1))?;
        sections
            .last_mut()
            .map_or(&mut top, |(_, map)| map)
            .insert(key.trim(), value.trim());
    }
    match top.get("format") {
        Some(&INDEX_FORMAT) => {}
        Some(_) => return Err("更新資訊是較新的格式，請到下載頁更新 te.ime".to_owned()),
        None => return Err("更新資訊缺少 format".to_owned()),
    }

    let mut seen = BTreeSet::new();
    let mut releases = Vec::new();
    for (name, map) in &sections {
        let Some(version) = name.strip_prefix("release.") else {
            continue;
        };
        if compare_versions(version, version).is_none() || !seen.insert(version) {
            return Err(format!("更新資訊的版本不正確或重複：{version}"));
        }
        releases.push(parse_release(version, map, policy)?);
    }
    Ok(releases)
}

/// A page below `RELEASE_PAGES` that a browser cannot be led out of with `..`, an escape or a
/// query.
fn valid_page(url: &str) -> bool {
    url.strip_prefix(RELEASE_PAGES).is_some_and(|page| {
        !page.contains("..")
            && page
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-._/".contains(&b))
    })
}

fn parse_release(
    version: &str,
    map: &BTreeMap<&str, &str>,
    policy: &FetchPolicy,
) -> Result<Release, String> {
    let bad = |key: &str| format!("更新資訊 {version} 的 {key} 不正確");
    let page = map
        .get("page")
        .filter(|url| valid_page(url))
        .ok_or_else(|| bad("page"))?;
    let paused = match map.get("paused").copied() {
        None | Some("no") => false,
        Some("yes") => true,
        Some(_) => return Err(bad("paused")),
    };
    let mut assets = BTreeMap::new();
    for (key, url) in map {
        let Some(target) = key.strip_prefix("url.") else {
            continue;
        };
        let field = |name: &str| {
            let key = format!("{name}.{target}");
            map.get(key.as_str()).copied().ok_or_else(|| bad(&key))
        };
        if !valid_asset_url(url, policy.allow_loopback_http) {
            return Err(bad(key));
        }
        let sha256 = field("sha256")?;
        if !is_valid_sha256_hex(sha256) {
            return Err(bad(&format!("sha256.{target}")));
        }
        let size = field("size")?
            .parse()
            .map_err(|_| bad(&format!("size.{target}")))?;
        assets.insert(
            target.to_owned(),
            Asset {
                url: (*url).to_owned(),
                sha256: sha256.to_ascii_lowercase(),
                size: Some(size),
            },
        );
    }
    Ok(Release {
        version: version.to_owned(),
        date: map.get("date").map(|date| (*date).to_owned()),
        page: (*page).to_owned(),
        paused,
        assets,
    })
}

/// The latest release `target` can move to from `current`. Pre-releases are offered only to
/// someone already on one, and an older index never offers an older version.
pub fn newer_release<'a>(
    releases: &'a [Release],
    current: &str,
    target: &str,
) -> Option<&'a Release> {
    releases
        .iter()
        .filter(|release| !release.paused && release.runs_on(target))
        .filter(|release| !release.is_prerelease() || is_prerelease(current))
        .filter(|release| is_newer(&release.version, current))
        .max_by(|a, b| {
            compare_versions(&a.version, &b.version).unwrap_or(std::cmp::Ordering::Equal)
        })
}

#[cfg(test)]
pub mod tests {
    use ed25519_compact::{KeyPair, Seed};

    use super::*;

    const SHA: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    pub fn test_key() -> KeyPair {
        KeyPair::from_seed(Seed::from_slice(&[7; 32]).unwrap())
    }

    pub fn sign(body: &str, key: &KeyPair) -> Vec<u8> {
        use std::fmt::Write as _;
        let mut hex = String::new();
        for byte in key.sk.sign(body, None).as_ref() {
            let _ = write!(hex, "{byte:02x}");
        }
        format!("{SIGNATURE_LINE}{hex}\n{body}").into_bytes()
    }

    pub fn release(version: &str, targets: &[&str], extra: &str) -> String {
        let mut out = format!(
            "[release.{version}]\ndate = 2026-12-24\npage = {RELEASE_PAGES}tag/v{version}\n{extra}"
        );
        for target in targets {
            out.push_str(&format!(
                "url.{target} = {RELEASE_PAGES}download/v{version}/{target}\n\
                 sha256.{target} = {SHA}\nsize.{target} = 10\n"
            ));
        }
        out
    }

    fn read(body: &str) -> Result<Vec<Release>, String> {
        let key = test_key();
        read_index(&sign(body, &key), &[key.pk], &FetchPolicy::default())
    }

    fn offered(body: &str, current: &str, target: &str) -> Option<String> {
        newer_release(&read(body).unwrap(), current, target).map(|r| r.version.clone())
    }

    #[test]
    fn damaged_indexes_are_refused_or_offer_only_newer_versions() {
        let targets = ["windows-x64", "linux-x64"];
        let body = format!(
            "format = 1\n{}{}",
            release("0.2.0", &targets, "paused = no\n"),
            release("0.3.0-beta.1", &targets, "")
        );
        let policy = FetchPolicy::default();
        crate::damage::over_damaged_text(&[&body], |text| {
            let Ok(releases) = parse_index(text, &policy) else {
                return;
            };
            if let Some(release) = newer_release(&releases, "0.1.0", "windows-x64") {
                let order = compare_versions(&release.version, "0.1.0");
                assert_eq!(order, Some(std::cmp::Ordering::Greater));
                assert!(release.page.starts_with(RELEASE_PAGES));
            }
        });
        let signed = sign(&body, &test_key());
        crate::damage::over_damaged(&[&signed], |bytes| {
            if read_index(bytes, &[test_key().pk], &policy).is_ok() {
                assert!(bytes.ends_with(format!("\n{body}").as_bytes()));
            }
        });
    }

    #[test]
    fn accepts_a_signature_made_by_openssl() {
        // openssl pkeyutl -sign -rawin with a throwaway key, as the release workflow signs.
        let keys = parse_keys(
            "# comment\n\nb0169d5e71eebc92ba6b44f8059daeec7329b5b91be75d2d2994e1edf332994c\n",
        )
        .unwrap();
        let index = "signature = 80260f10dbde5110c51054b9710b24910b5b35941033dc74dd57dde8b40bdd2a\
                     a59c041bee5268a4ceb88a9fa838acacf7a9f247d1183b5c0981608138bfef03\n\
                     format = 1\n";
        let policy = FetchPolicy::default();
        assert_eq!(read_index(index.as_bytes(), &keys, &policy), Ok(vec![]));
    }

    #[test]
    fn refuses_anything_not_signed_by_a_listed_key() {
        let policy = FetchPolicy::default();
        let key = test_key();
        let other = KeyPair::from_seed(Seed::from_slice(&[8; 32]).unwrap());
        let body = format!("format = 1\n{}", release("0.2.0", &["windows-x64"], ""));
        let good = sign(&body, &key);
        assert!(read_index(&good, &[other.pk, key.pk], &policy).is_ok());

        let refused = |bytes: &[u8], keys: &[PublicKey]| {
            assert_eq!(
                read_index(bytes, keys, &policy),
                Err("更新資訊的簽章不正確".to_owned())
            );
        };
        refused(&good, &[]);
        refused(&good, &[other.pk]);
        refused(body.as_bytes(), &[key.pk]);
        refused(b"", &[key.pk]);
        refused(b"signature = 00\nformat = 1\n", &[key.pk]);
        for at in [SIGNATURE_LINE.len(), good.len() / 2, good.len() - 2] {
            let mut changed = good.clone();
            changed[at] = if changed[at] == b'1' { b'2' } else { b'1' };
            refused(&changed, &[key.pk]);
        }
        let mut longer = good.clone();
        longer.extend_from_slice(b"[release.9.0.0]\n");
        refused(&longer, &[key.pk]);
    }

    #[test]
    fn offers_the_latest_release_that_applies() {
        let body = [
            "format = 1\nlater_key = ignored\n".to_owned(),
            release("0.1.0-beta.13", &["windows-x64", "macos-arm64"], ""),
            release("0.1.0-beta.14", &["linux-x64-ibus", "linux-x64-fcitx5"], ""),
            release("0.1.0-beta.9", &["windows-x64"], ""),
            "[something.later]\nkey = value\n".to_owned(),
        ]
        .concat();
        let beta = "0.1.0-beta.12";
        assert_eq!(
            offered(&body, beta, "windows-x64").as_deref(),
            Some("0.1.0-beta.13")
        );
        assert_eq!(
            offered(&body, beta, "linux-x64").as_deref(),
            Some("0.1.0-beta.14")
        );
        assert_eq!(offered(&body, beta, "macos-x64"), None);
        assert_eq!(offered(&body, "0.1.0-beta.13", "windows-x64"), None);
        assert_eq!(offered(&body, "0.1.0-beta.20", "windows-x64"), None);
    }

    #[test]
    fn a_stable_version_is_not_offered_a_pre_release() {
        let body = [
            "format = 1\n".to_owned(),
            release("1.0.0", &["windows-x64"], ""),
            release("1.1.0-beta.1", &["windows-x64"], ""),
        ]
        .concat();
        assert_eq!(offered(&body, "1.0.0", "windows-x64"), None);
        assert_eq!(
            offered(&body, "0.9.0", "windows-x64").as_deref(),
            Some("1.0.0")
        );
        assert_eq!(
            offered(&body, "1.0.0-rc.1", "windows-x64").as_deref(),
            Some("1.1.0-beta.1")
        );
    }

    #[test]
    fn a_paused_release_falls_back_to_the_one_before() {
        let body = [
            "format = 1\n".to_owned(),
            release("0.1.0-beta.14", &["windows-x64"], "paused = yes\n"),
            release("0.1.0-beta.13", &["windows-x64"], "paused = no\n"),
        ]
        .concat();
        assert_eq!(
            offered(&body, "0.1.0-beta.12", "windows-x64").as_deref(),
            Some("0.1.0-beta.13")
        );
        assert_eq!(offered(&body, "0.1.0-beta.13", "windows-x64"), None);
    }

    #[test]
    fn a_signed_index_still_has_to_be_well_formed() {
        let good = release("0.2.0", &["windows-x64"], "");
        assert!(read(&format!("format = 1\n{good}")).is_ok());
        assert!(read(&good).is_err());
        assert!(
            read(&format!("format = 2\n{good}"))
                .unwrap_err()
                .contains("較新的格式")
        );
        for (from, to) in [
            ("[release.0.2.0]", "[release.next]"),
            (
                "page = https://github.com/Twcat0503/te.ime/",
                "page = https://example.com/",
            ),
            ("releases/tag/v0.2.0", "releases/../../other"),
            ("releases/tag/v0.2.0", "releases/%2e%2e/%2e%2e/other"),
            ("releases/tag/v0.2.0", "releases/tag/v0.2.0?next=1"),
            ("date = 2026-12-24", "paused = maybe"),
            ("size.windows-x64 = 10\n", ""),
            ("size.windows-x64 = 10", "size.windows-x64 = -1"),
            (SHA, "abc"),
            ("url.windows-x64 = https", "url.windows-x64 = http"),
            ("date = 2026-12-24", "not a pair"),
        ] {
            let bad = good.replace(from, to);
            assert_ne!(bad, good, "{from}");
            assert!(read(&format!("format = 1\n{bad}")).is_err(), "{to}");
        }
        assert!(read(&format!("format = 1\n{good}{good}")).is_err());
    }

    #[test]
    fn the_keys_in_the_repository_are_valid() {
        parse_keys(KEYS).unwrap();
        assert!(parse_keys("abcd").is_err());
        assert!(parse_keys(&"zz".repeat(32)).is_err());
    }
}
