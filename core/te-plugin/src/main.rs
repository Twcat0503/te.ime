//! `te-plugin`: standalone CLI for browsing, verifying, and installing official/verified and
//! third-party plugins for te.ime via system `curl`, SHA-256 verification, and safe ZIP extraction
//! (ADR-0043 Phase 2–3), and for checking whether te.ime or a plugin has a newer version
//! (ADR-0051).

#[cfg(windows)]
#[path = "../../../frontends/windows/src/acl.rs"]
mod acl;
mod background;
mod catalog;
#[cfg(test)]
#[path = "../../te-core/tests/damage/mod.rs"]
mod damage;
mod fetch;
mod installer;
mod plugin_update;
mod sha256;
mod state;
mod temp;
mod update;
mod zip;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use te_core::plugins::{self, Kind, Plugin};
use te_core::settings;

use crate::catalog::{Catalog, CatalogEntry, OFFICIAL_CATALOG_URL, current_target};
use crate::fetch::FetchPolicy;
use crate::sha256::sha256_hex;
use crate::state::{AutoUpdate, State};
use crate::update::{Channel, Release};

const ENV_CATALOG_URL: &str = "TE_PLUGIN_CATALOG_URL";

const USAGE: &str = "te-plugin：安裝與管理 te.ime 外掛

用法：
  te-plugin catalog [--catalog <網址>] [--json]
  te-plugin install <id> [--catalog <網址>] [--overwrite] [--json]
  te-plugin inspect-source <github:owner/repo[@tag]|https://...zip> [--sha256 <hex>] [--json]
  te-plugin install-source <github:owner/repo[@tag]|https://...zip> [--sha256 <hex>] [--overwrite] [--json]
  te-plugin list [--json]
  te-plugin validate-catalog <catalog.ini> [--json]
  te-plugin update-channel [release|dev] [--json]
  te-plugin auto-update [off|notify|download] [--json]
  te-plugin check-update [--json]
  te-plugin background-update [--metered] [--json]
  te-plugin download-update [--json]
  te-plugin verify-update <資料夾> --channel release|dev [--serials <檔案>] [--json]
  te-plugin verify-update-index <update.ini> [--channel release|dev]
  te-plugin --version";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let wants_json = args.iter().any(|a| a == "--json");
    match run(&args) {
        Ok(out) => {
            println!("{out}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            if wants_json {
                println!("{{\"ok\":false,\"error\":\"{}\"}}", json_escape(&err));
            } else {
                eprintln!("錯誤：{err}");
            }
            ExitCode::FAILURE
        }
    }
}

fn default_ime_dir() -> Result<PathBuf, String> {
    settings::default_path()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .ok_or_else(|| "找不到設定資料夾".to_owned())
}

/// `--catalog` picks another catalog; the environment override is for debug builds only.
fn default_catalog_url() -> String {
    cfg!(debug_assertions)
        .then(|| std::env::var(ENV_CATALOG_URL).ok())
        .flatten()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| OFFICIAL_CATALOG_URL.to_owned())
}

/// Store apps and the Start menu read the te.ime folder through an app container, so files
/// installed here must stay readable to them, as the DLL and te-settings.exe keep them.
fn allow_app_containers(ime_dir: &Path) {
    #[cfg(windows)]
    {
        let _ = acl::allow_app_containers(ime_dir, true);
    }
    #[cfg(not(windows))]
    let _ = ime_dir;
}

struct Options {
    ime_dir: Option<PathBuf>,
    catalog_url: Option<String>,
    sha256: Option<String>,
    channel: Option<Channel>,
    serials: Option<PathBuf>,
    overwrite: bool,
    metered: bool,
    json: bool,
    positional: Vec<String>,
}

fn parse_args(args: &[String]) -> Result<Options, String> {
    let mut opts = Options {
        ime_dir: None,
        catalog_url: None,
        sha256: None,
        channel: None,
        serials: None,
        overwrite: false,
        metered: false,
        json: false,
        positional: Vec::new(),
    };
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--ime-dir" => {
                i += 1;
                let val = args.get(i).ok_or_else(|| "--ime-dir 缺少路徑".to_owned())?;
                opts.ime_dir = Some(PathBuf::from(val));
            }
            "--catalog" => {
                i += 1;
                let val = args.get(i).ok_or_else(|| "--catalog 缺少網址".to_owned())?;
                opts.catalog_url = Some(val.clone());
            }
            "--sha256" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| "--sha256 缺少雜湊值".to_owned())?;
                opts.sha256 = Some(val.clone());
            }
            "--channel" => {
                i += 1;
                let val = args.get(i).and_then(|val| Channel::parse(val));
                opts.channel = Some(val.ok_or_else(|| "--channel 要是 release 或 dev".to_owned())?);
            }
            "--serials" => {
                i += 1;
                let val = args.get(i).ok_or_else(|| "--serials 缺少路徑".to_owned())?;
                opts.serials = Some(PathBuf::from(val));
            }
            "--overwrite" => opts.overwrite = true,
            "--metered" => opts.metered = true,
            "--json" => opts.json = true,
            "--version" | "-V" | "--help" | "-h" => opts.positional.push(args[i].clone()),
            flag if flag.starts_with('-') => {
                return Err(format!("不認得的參數：{flag}"));
            }
            pos => opts.positional.push(pos.to_owned()),
        }
        i += 1;
    }
    Ok(opts)
}

fn run(args: &[String]) -> Result<String, String> {
    run_with_policy(args, &FetchPolicy::from_env(), current_target())
}

fn run_with_policy(args: &[String], policy: &FetchPolicy, target: &str) -> Result<String, String> {
    if args.is_empty() || matches!(args.first().map(String::as_str), Some("--help" | "-h")) {
        return Ok(USAGE.to_owned());
    }
    if args.len() == 1 && matches!(args[0].as_str(), "--version" | "-V") {
        return Ok(format!("te-plugin {}", env!("CARGO_PKG_VERSION")));
    }

    let opts = parse_args(args)?;
    let Some(cmd) = opts.positional.first().map(String::as_str) else {
        return Ok(USAGE.to_owned());
    };

    match cmd {
        "catalog" => {
            let ime_dir = match &opts.ime_dir {
                Some(d) => d.clone(),
                None => default_ime_dir()?,
            };
            let url = opts.catalog_url.unwrap_or_else(default_catalog_url);
            let cat = fetch_catalog(&url, policy)?;
            let installed = installed_versions(&ime_dir);
            if opts.json {
                Ok(format_catalog_json(&cat, &url, target, &installed))
            } else {
                Ok(format_catalog_text(&cat, target, &installed))
            }
        }
        "install" => {
            let id = opts
                .positional
                .get(1)
                .ok_or_else(|| "請指定要安裝的外掛 ID".to_owned())?;
            let ime_dir = match &opts.ime_dir {
                Some(d) => d.clone(),
                None => default_ime_dir()?,
            };
            let url = opts.catalog_url.unwrap_or_else(default_catalog_url);
            let cat = fetch_catalog(&url, policy)?;
            let entry = cat
                .entries
                .iter()
                .find(|e| e.id == *id)
                .ok_or_else(|| format!("目錄裡找不到外掛：{id}"))?;
            let official = catalog::is_official_catalog_url(&url);
            let plugin =
                install_from_catalog(&ime_dir, entry, opts.overwrite, policy, target, official)?;
            if opts.json {
                Ok(format_install_json(&plugin, entry.trust.as_str()))
            } else {
                Ok(format!(
                    "已安裝「{}」（{}，{}）",
                    plugin.name, plugin.id, plugin.version
                ))
            }
        }
        "inspect-source" => {
            let spec = opts.positional.get(1).ok_or_else(|| {
                "請指定第三方來源（github:owner/repo 或 https://...zip）".to_owned()
            })?;
            let resolved = fetch::resolve_source(spec, target, opts.sha256.as_deref(), policy)?;
            let expected_sha = resolved
                .sha256
                .clone()
                .ok_or_else(|| "這個來源沒有 SHA-256，請提供（--sha256）".to_owned())?;
            let zip_bytes = fetch::download_bytes(&resolved.archive_url, None, policy)?;
            let actual_sha = sha256_hex(&zip_bytes);
            if actual_sha != expected_sha {
                return Err(format!(
                    "SHA-256 不符：預期 {expected_sha}，實際 {actual_sha}"
                ));
            }
            let extracted = zip::extract_and_inspect(&zip_bytes)?;
            let ime_dir = match &opts.ime_dir {
                Some(d) => d.clone(),
                None => default_ime_dir()?,
            };
            let installed_ver = installed_versions(&ime_dir)
                .get(&extracted.plugin.id)
                .cloned();
            if opts.json {
                Ok(format_inspect_source_json(
                    &extracted.plugin,
                    &resolved,
                    &actual_sha,
                    installed_ver.as_deref(),
                ))
            } else {
                Ok(format!(
                    "檢查通過：{}（{}，{}，授權 {}，SHA-256：{actual_sha}）",
                    extracted.plugin.name,
                    extracted.plugin.id,
                    extracted.plugin.version,
                    extracted.plugin.license
                ))
            }
        }
        "install-source" => {
            let spec = opts.positional.get(1).ok_or_else(|| {
                "請指定第三方來源（github:owner/repo 或 https://...zip）".to_owned()
            })?;
            let ime_dir = match &opts.ime_dir {
                Some(d) => d.clone(),
                None => default_ime_dir()?,
            };
            let resolved = fetch::resolve_source(spec, target, opts.sha256.as_deref(), policy)?;
            let expected_sha = resolved
                .sha256
                .clone()
                .ok_or_else(|| "沒有 SHA-256 不能安裝，請提供（--sha256）".to_owned())?;
            let zip_bytes = fetch::download_bytes(&resolved.archive_url, None, policy)?;
            let actual_sha = sha256_hex(&zip_bytes);
            if actual_sha != expected_sha {
                return Err(format!(
                    "SHA-256 不符：預期 {expected_sha}，實際 {actual_sha}"
                ));
            }
            let extracted = zip::extract_and_inspect(&zip_bytes)?;
            let installed =
                plugins::install_from_folder(&ime_dir, &extracted.plugin_dir, opts.overwrite)
                    .map_err(|e| format!("無法安裝外掛：{e}"))?;
            allow_app_containers(&ime_dir);
            if opts.json {
                Ok(format_install_json(&installed, "third-party"))
            } else {
                Ok(format!(
                    "已安裝「{}」（{}，{}）",
                    installed.name, installed.id, installed.version
                ))
            }
        }
        "list" => {
            let ime_dir = match &opts.ime_dir {
                Some(d) => d.clone(),
                None => default_ime_dir()?,
            };
            let listed = plugins::list(&ime_dir);
            if opts.json {
                Ok(format_list_json(&listed))
            } else if listed.is_empty() {
                Ok("還沒有外掛".to_owned())
            } else {
                let mut out = String::new();
                for item in listed {
                    match item.plugin {
                        Ok(p) => {
                            let _ = writeln!(out, "{} ({}, {})", p.name, p.id, p.version);
                        }
                        Err(prob) => {
                            let _ = writeln!(out, "{} (錯誤：{prob})", item.folder);
                        }
                    }
                }
                Ok(out.trim_end().to_owned())
            }
        }
        "validate-catalog" => {
            let path = opts
                .positional
                .get(1)
                .ok_or_else(|| "請指定要驗證的 catalog.ini 檔案路徑".to_owned())?;
            let text =
                std::fs::read_to_string(path).map_err(|e| format!("無法讀取 {path}：{e}"))?;
            let cat = catalog::parse_catalog(&text, true, policy.allow_loopback_http)?;
            if opts.json {
                Ok(format!("{{\"ok\":true,\"entries\":{}}}", cat.entries.len()))
            } else {
                Ok(format!(
                    "catalog 驗證通過（共 {} 個外掛）",
                    cat.entries.len()
                ))
            }
        }
        "update-channel" => {
            let ime_dir = match &opts.ime_dir {
                Some(d) => d.clone(),
                None => default_ime_dir()?,
            };
            let channel = match opts.positional.get(1) {
                None => State::load(&ime_dir).channel,
                Some(value) => {
                    let channel = Channel::parse(value)
                        .ok_or_else(|| "更新來源要是 release 或 dev".to_owned())?;
                    // Every later check would say that nothing is newer.
                    if channel == Channel::Dev && target.starts_with("linux-") {
                        return Err("這個平台沒有開發版".to_owned());
                    }
                    State::change(&ime_dir, |state| {
                        if state.channel != channel {
                            state.channel = channel;
                            state.checked = None;
                        }
                        Ok(channel)
                    })?
                }
            };
            let channel = channel.as_str();
            Ok(if opts.json {
                format!("{{\"ok\":true,\"channel\":\"{channel}\"}}")
            } else {
                channel.to_owned()
            })
        }
        "auto-update" => {
            let ime_dir = match &opts.ime_dir {
                Some(d) => d.clone(),
                None => default_ime_dir()?,
            };
            let auto = match opts.positional.get(1) {
                None => State::load(&ime_dir).auto,
                Some(value) => {
                    let auto = AutoUpdate::parse(value)
                        .ok_or_else(|| "自動更新要是 off、notify 或 download".to_owned())?;
                    State::change(&ime_dir, |state| {
                        state.auto = Some(auto);
                        Ok(state.auto)
                    })?
                }
            };
            let auto = auto.map(AutoUpdate::as_str);
            Ok(if opts.json {
                format!("{{\"ok\":true,\"auto\":{}}}", json_opt(auto))
            } else {
                auto.unwrap_or("還沒有選擇").to_owned()
            })
        }
        "background-update" => {
            let ime_dir = match &opts.ime_dir {
                Some(d) => d.clone(),
                None => default_ime_dir()?,
            };
            let url = opts.catalog_url.unwrap_or_else(default_catalog_url);
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|_| "系統時間不正確".to_owned())?;
            let found = background::run(&background::Job {
                ime_dir: &ime_dir,
                downloads: &installer::updates_dir()?,
                source: &update::Source::from_env(State::load(&ime_dir).channel)?,
                catalog_url: &url,
                policy,
                target,
                current: env!("CARGO_PKG_VERSION"),
                official_catalog: catalog::is_official_catalog_url(&url),
                metered: opts.metered,
                now: now.as_secs(),
                patience: background::PATIENCE,
            })?;
            Ok(match (found, opts.json) {
                (Some(found), true) => found.to_json(),
                (Some(found), false) => found.to_text(),
                (None, true) => "{\"ok\":true,\"checked\":false}".to_owned(),
                (None, false) => "這次不檢查".to_owned(),
            })
        }
        "check-update" => {
            let ime_dir = match &opts.ime_dir {
                Some(d) => d.clone(),
                None => default_ime_dir()?,
            };
            let url = opts.catalog_url.unwrap_or_else(default_catalog_url);
            let source = update::Source::from_env(State::load(&ime_dir).channel)?;
            let current = env!("CARGO_PKG_VERSION");
            let found = check_updates(&ime_dir, &source, &url, policy, target, current)?;
            Ok(if opts.json {
                found.to_json()
            } else {
                found.to_text()
            })
        }
        "download-update" => {
            let ime_dir = match &opts.ime_dir {
                Some(d) => d.clone(),
                None => default_ime_dir()?,
            };
            let source = update::Source::from_env(State::load(&ime_dir).channel)?;
            let parent = installer::updates_dir()?;
            let current = env!("CARGO_PKG_VERSION");
            let found = installer::download(&ime_dir, &parent, &source, policy, target, current)?;
            let package = found.package.to_string_lossy();
            Ok(if opts.json {
                let folder = found
                    .package
                    .parent()
                    .map(|folder| folder.to_string_lossy());
                format!(
                    "{{\"ok\":true,\"version\":{},\"folder\":{},\"package\":{}}}",
                    json_opt(Some(&found.version)),
                    json_opt(folder.as_deref()),
                    json_opt(Some(&package)),
                )
            } else {
                format!("已下載 te.ime {}：{package}", found.version)
            })
        }
        "verify-update" => {
            let folder = opts
                .positional
                .get(1)
                .ok_or_else(|| "請指定要驗證的下載資料夾".to_owned())?;
            let channel = opts
                .channel
                .ok_or_else(|| "請以 --channel 指定 release 或 dev".to_owned())?;
            let source = update::Source::from_env(channel)?;
            let found = installer::verify(
                Path::new(folder),
                channel,
                &source.keys,
                policy,
                target,
                env!("CARGO_PKG_VERSION"),
            )?;
            if let Some(installed) = &opts.serials {
                installer::check_serial(Path::new(folder), installed, channel, found.serial)?;
            }
            let package = found.package.to_string_lossy();
            Ok(if opts.json {
                format!(
                    "{{\"ok\":true,\"version\":{},\"package\":{}}}",
                    json_opt(Some(&found.version)),
                    json_opt(Some(&package)),
                )
            } else {
                format!("安裝檔驗證通過：te.ime {}", found.version)
            })
        }
        "verify-update-index" => {
            let path = opts
                .positional
                .get(1)
                .ok_or_else(|| "請指定要驗證的 update.ini 檔案路徑".to_owned())?;
            let bytes = std::fs::read(path).map_err(|e| format!("無法讀取 {path}：{e}"))?;
            let channel = opts.channel.unwrap_or_default();
            let source = update::Source::from_env(channel)?;
            let index = update::read_index(&bytes, channel, &source.keys, policy)?;
            Ok(format_index_text(&index.releases))
        }
        other => Err(format!("不認得的指令：{other}")),
    }
}

/// What `check-update` found. The two halves come from different servers' files, so one can
/// fail while the other still has something to show.
struct Updates {
    current: String,
    channel: Channel,
    te_ime: Result<Option<Release>, String>,
    plugins: Result<Vec<PluginUpdate>, String>,
}

struct PluginUpdate {
    installed: String,
    entry: CatalogEntry,
}

fn check_updates(
    ime_dir: &Path,
    source: &update::Source,
    catalog_url: &str,
    policy: &FetchPolicy,
    target: &str,
    current: &str,
) -> Result<Updates, String> {
    // An updated sync may have ended since.
    plugins::remove_leftovers(ime_dir);
    let installed = installed_versions(ime_dir);
    let (te_ime, plugins) = std::thread::scope(|scope| {
        let plugins = scope.spawn(|| {
            if installed.is_empty() {
                return Ok(Vec::new());
            }
            let cat = fetch_catalog(catalog_url, policy)?;
            Ok(plugin_updates(&cat, target, current, &installed))
        });
        let te_ime = update::fetch_index(source, policy).and_then(|(_, index)| {
            state::accept_serial(ime_dir, source.channel, index.serial)?;
            let found = update::newer_release(&index.releases, source.channel, current, target);
            Ok(found.cloned())
        });
        let plugins = plugins
            .join()
            .unwrap_or_else(|_| Err("無法讀取外掛目錄".to_owned()));
        (te_ime, plugins)
    });
    match (te_ime, plugins) {
        (Err(err), Err(_)) => Err(err),
        (te_ime, plugins) => Ok(Updates {
            current: current.to_owned(),
            channel: source.channel,
            te_ime,
            plugins,
        }),
    }
}

fn plugin_updates(
    cat: &Catalog,
    target: &str,
    current: &str,
    installed: &BTreeMap<String, String>,
) -> Vec<PluginUpdate> {
    cat.entries
        .iter()
        .filter(|e| e.asset_for(target).is_some() && e.compatible_with(current))
        .filter_map(|e| {
            let have = installed.get(&e.id)?;
            catalog::is_newer(&e.version, have).then(|| PluginUpdate {
                installed: have.clone(),
                entry: e.clone(),
            })
        })
        .collect()
}

impl Updates {
    fn to_text(&self) -> String {
        let mut out = match &self.te_ime {
            Ok(Some(release)) => format!(
                "te.ime {}，有新版 {}：{}",
                self.current, release.version, release.page
            ),
            Ok(None) => format!("te.ime {}，已是最新版本", self.current),
            Err(err) => format!("te.ime {}，無法檢查更新：{err}", self.current),
        };
        match &self.plugins {
            Ok(plugins) => {
                for p in plugins {
                    let _ = write!(
                        out,
                        "\n「{}」有新版 {}，已安裝 {}",
                        p.entry.name, p.entry.version, p.installed
                    );
                }
            }
            Err(err) => {
                let _ = write!(out, "\n無法檢查外掛：{err}");
            }
        }
        out
    }

    fn to_json(&self) -> String {
        let release = self.te_ime.as_ref().ok().and_then(Option::as_ref);
        let plugins: Vec<String> = self
            .plugins
            .iter()
            .flatten()
            .map(|p| {
                format!(
                    "{{\"id\":{},\"name\":{},\"installed_version\":{},\"version\":{}}}",
                    json_opt(Some(&p.entry.id)),
                    json_opt(Some(&p.entry.name)),
                    json_opt(Some(&p.installed)),
                    json_opt(Some(&p.entry.version)),
                )
            })
            .collect();
        format!(
            "{{\"ok\":true,\"current_version\":{},\"channel\":\"{}\",\
             \"update_available\":{},\"version\":{},\
             \"prerelease\":{},\"date\":{},\"page_url\":{},\"update_error\":{},\
             \"plugins\":[{}],\"plugins_error\":{}}}",
            json_opt(Some(&self.current)),
            self.channel.as_str(),
            release.is_some(),
            json_opt(release.map(|r| r.version.as_str())),
            release.is_some_and(Release::is_prerelease),
            json_opt(release.and_then(|r| r.date.as_deref())),
            json_opt(release.map(|r| r.page.as_str())),
            json_opt(self.te_ime.as_ref().err().map(String::as_str)),
            plugins.join(","),
            json_opt(self.plugins.as_ref().err().map(String::as_str)),
        )
    }
}

fn json_opt(value: Option<&str>) -> String {
    value.map_or_else(|| "null".to_owned(), |v| format!("\"{}\"", json_escape(v)))
}

fn format_index_text(releases: &[Release]) -> String {
    let mut out = format!("簽章正確（共 {} 個版本）", releases.len());
    for release in releases {
        let _ = write!(
            out,
            "\n{}{}",
            release.version,
            if release.paused { "（暫停）" } else { "" }
        );
        for (target, asset) in &release.assets {
            let _ = write!(
                out,
                "\n  {target} {} {} {}",
                asset.sha256,
                asset.size.unwrap_or_default(),
                asset.url
            );
        }
    }
    out
}

fn fetch_catalog(url: &str, policy: &FetchPolicy) -> Result<Catalog, String> {
    let official = catalog::is_official_catalog_url(url);
    let bytes = fetch::download_bytes(url, None, policy)
        .map_err(|err| describe_catalog_error(err, official))?;
    if bytes.len() > 512 * 1024 {
        return Err("外掛目錄超過 512 KiB".to_owned());
    }
    let text = std::str::from_utf8(&bytes).map_err(|_| "外掛目錄不是有效的 UTF-8".to_owned())?;
    catalog::parse_catalog(text, official, policy.allow_loopback_http)
}

/// A missing official catalog means it has not been published (or has moved), which the raw
/// curl message does not tell the user.
fn describe_catalog_error(err: String, official: bool) -> String {
    if official && err.contains("404") {
        "官方目錄還沒發布或已搬移（HTTP 404）".to_owned()
    } else {
        err
    }
}

/// `official` says that `entry` is from the official catalog, so that later versions of it may
/// be installed without asking.
fn install_from_catalog(
    ime_dir: &Path,
    entry: &CatalogEntry,
    overwrite: bool,
    policy: &FetchPolicy,
    target: &str,
    official: bool,
) -> Result<Plugin, String> {
    if !entry.compatible_with(env!("CARGO_PKG_VERSION")) {
        return Err(format!(
            "「{}」需要 te.ime {} 以上",
            entry.name,
            entry.min_te_version.as_deref().unwrap_or("")
        ));
    }
    let asset = entry
        .asset_for(target)
        .ok_or_else(|| format!("「{}」不支援 {target}", entry.name))?;
    let zip_bytes = fetch::download_bytes(&asset.url, None, policy)?;
    if let Some(expected_len) = asset.size
        && zip_bytes.len() as u64 != expected_len
    {
        return Err(format!(
            "下載大小不符：預期 {expected_len} bytes，實際 {} bytes",
            zip_bytes.len()
        ));
    }
    let actual_sha = sha256_hex(&zip_bytes);
    if actual_sha != asset.sha256 {
        return Err(format!(
            "SHA-256 不符，檔案可能遭竄改：預期 {}，實際 {actual_sha}",
            asset.sha256
        ));
    }
    let extracted = zip::extract_and_inspect(&zip_bytes)?;
    if extracted.plugin.id != entry.id
        || extracted.plugin.kind != entry.kind
        || extracted.plugin.version != entry.version
    {
        return Err(format!(
            "外掛內容與目錄不符（預期 {} / {} / {}，實際 {} / {} / {}）",
            entry.id,
            kind_str(entry.kind),
            entry.version,
            extracted.plugin.id,
            kind_str(extracted.plugin.kind),
            extracted.plugin.version,
        ));
    }
    let installed = plugins::install_from_folder(ime_dir, &extracted.plugin_dir, overwrite)
        .map_err(|e| format!("無法安裝外掛：{}", e))?;
    allow_app_containers(ime_dir);
    if official {
        // Without the note the plugin works all the same; its updates are only announced.
        let _ = plugin_update::remember(ime_dir, &installed.id);
    }
    Ok(installed)
}

fn installed_versions(ime_dir: &Path) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for item in plugins::list(ime_dir) {
        if let Ok(p) = item.plugin {
            map.insert(p.id, p.version);
        }
    }
    map
}

fn kind_str(kind: Kind) -> &'static str {
    match kind {
        Kind::Data => "data",
        Kind::Program => "program",
    }
}

fn format_catalog_text(
    cat: &Catalog,
    target: &str,
    installed: &BTreeMap<String, String>,
) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "外掛目錄（{}，平台 {target}）：",
        if cat.official {
            "官方清單"
        } else {
            "第三方清單"
        }
    );
    for e in &cat.entries {
        let supported =
            e.asset_for(target).is_some() && e.compatible_with(env!("CARGO_PKG_VERSION"));
        let status = match installed.get(&e.id) {
            Some(ver) if catalog::is_newer(&e.version, ver) => format!("可更新，已安裝 {ver}"),
            Some(ver) => format!("已安裝 {ver}"),
            None if supported => "可安裝".to_owned(),
            None => "不支援".to_owned(),
        };
        let _ = writeln!(
            out,
            "- {} ({}, {}, {}, {}, {})",
            e.name,
            e.id,
            e.version,
            kind_str(e.kind),
            e.trust.as_str(),
            status
        );
    }
    out.trim_end().to_owned()
}

fn format_catalog_json(
    cat: &Catalog,
    catalog_url: &str,
    target: &str,
    installed: &BTreeMap<String, String>,
) -> String {
    let mut items = Vec::with_capacity(cat.entries.len());
    for e in &cat.entries {
        let asset = e.asset_for(target);
        let compatible = e.compatible_with(env!("CARGO_PKG_VERSION"));
        let supported = asset.is_some() && compatible;
        let inst_ver = installed.get(&e.id);
        let update_available = inst_ver.is_some_and(|v| catalog::is_newer(&e.version, v));
        let sha256 = asset.map_or("", |a| a.sha256.as_str());
        let size = asset.and_then(|a| a.size);
        let mut obj = String::from("{");
        let _ = write!(
            obj,
            "\"id\":\"{}\",\"name\":\"{}\",\"version\":\"{}\",\"kind\":\"{}\",\
             \"trust\":\"{}\",\"license\":\"{}\",\"supported\":{},\"installed\":{},\
             \"update_available\":{},\"sha256\":\"{}\"",
            json_escape(&e.id),
            json_escape(&e.name),
            json_escape(&e.version),
            kind_str(e.kind),
            e.trust.as_str(),
            json_escape(&e.license),
            supported,
            inst_ver.is_some(),
            update_available,
            json_escape(sha256),
        );
        if let Some(iv) = inst_ver {
            let _ = write!(obj, ",\"installed_version\":\"{}\"", json_escape(iv));
        } else {
            obj.push_str(",\"installed_version\":null");
        }
        if let Some(author) = &e.author {
            let _ = write!(obj, ",\"author\":\"{}\"", json_escape(author));
        } else {
            obj.push_str(",\"author\":null");
        }
        if let Some(homepage) = &e.homepage {
            let _ = write!(obj, ",\"homepage\":\"{}\"", json_escape(homepage));
        } else {
            obj.push_str(",\"homepage\":null");
        }
        if let Some(desc) = &e.description {
            let _ = write!(obj, ",\"description\":\"{}\"", json_escape(desc));
        } else {
            obj.push_str(",\"description\":null");
        }
        if let Some(sz) = size {
            let _ = write!(obj, ",\"size\":{sz}");
        } else {
            obj.push_str(",\"size\":null");
        }
        obj.push('}');
        items.push(obj);
    }

    let updated = match &cat.updated {
        Some(u) => format!("\"{}\"", json_escape(u)),
        None => "null".to_owned(),
    };
    format!(
        "{{\"ok\":true,\"official\":{},\"catalog_url\":\"{}\",\"target\":\"{}\",\"updated\":{},\"plugins\":[{}]}}",
        cat.official,
        json_escape(catalog_url),
        json_escape(target),
        updated,
        items.join(",")
    )
}

fn format_install_json(plugin: &Plugin, trust: &str) -> String {
    format!(
        "{{\"ok\":true,\"id\":\"{}\",\"name\":\"{}\",\"version\":\"{}\",\"kind\":\"{}\",\"trust\":\"{}\",\"license\":\"{}\"}}",
        json_escape(&plugin.id),
        json_escape(&plugin.name),
        json_escape(&plugin.version),
        kind_str(plugin.kind),
        json_escape(trust),
        json_escape(&plugin.license),
    )
}

fn format_inspect_source_json(
    plugin: &Plugin,
    resolved: &fetch::ResolvedSource,
    sha256: &str,
    installed_version: Option<&str>,
) -> String {
    let inst_json = match installed_version {
        Some(v) => format!("\"{}\"", json_escape(v)),
        None => "null".to_owned(),
    };
    let author_json = match &plugin.author {
        Some(v) => format!("\"{}\"", json_escape(v)),
        None => "null".to_owned(),
    };
    let desc_json = match &plugin.description {
        Some(v) => format!("\"{}\"", json_escape(v)),
        None => "null".to_owned(),
    };
    let homepage_json = match &plugin.homepage {
        Some(v) => format!("\"{}\"", json_escape(v)),
        None => "null".to_owned(),
    };
    format!(
        "{{\"ok\":true,\"id\":\"{}\",\"name\":\"{}\",\"version\":\"{}\",\"kind\":\"{}\",\
         \"trust\":\"third-party\",\"license\":\"{}\",\"author\":{},\"homepage\":{},\
         \"description\":{},\"archive_url\":\"{}\",\"sha256\":\"{}\",\
         \"installed\":{},\"installed_version\":{}}}",
        json_escape(&plugin.id),
        json_escape(&plugin.name),
        json_escape(&plugin.version),
        kind_str(plugin.kind),
        json_escape(&plugin.license),
        author_json,
        homepage_json,
        desc_json,
        json_escape(&resolved.archive_url),
        json_escape(sha256),
        installed_version.is_some(),
        inst_json,
    )
}

fn format_list_json(listed: &[plugins::Listed]) -> String {
    let mut items = Vec::new();
    for item in listed {
        match &item.plugin {
            Ok(p) => {
                items.push(format!(
                    "{{\"id\":\"{}\",\"name\":\"{}\",\"version\":\"{}\",\"kind\":\"{}\",\"problem\":null}}",
                    json_escape(&p.id),
                    json_escape(&p.name),
                    json_escape(&p.version),
                    kind_str(p.kind),
                ));
            }
            Err(prob) => {
                items.push(format!(
                    "{{\"id\":\"{}\",\"name\":null,\"version\":null,\"kind\":null,\"problem\":\"{}\"}}",
                    json_escape(&item.folder),
                    json_escape(&prob.to_string()),
                ));
            }
        }
    }
    format!("{{\"ok\":true,\"plugins\":[{}]}}", items.join(","))
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    fn make_stored_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut cd = Vec::new();
        for &(name, raw) in entries {
            let off = out.len() as u32;
            let crc = crate::zip::crc32(raw);
            let nb = name.as_bytes();

            out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&(raw.len() as u32).to_le_bytes());
            out.extend_from_slice(&(raw.len() as u32).to_le_bytes());
            out.extend_from_slice(&(nb.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(nb);
            out.extend_from_slice(raw);

            cd.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
            cd.extend_from_slice(&((3u16 << 8) | 20u16).to_le_bytes());
            cd.extend_from_slice(&20u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&crc.to_le_bytes());
            cd.extend_from_slice(&(raw.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(raw.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(nb.len() as u16).to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&0u16.to_le_bytes());
            cd.extend_from_slice(&(0o100_644u32 << 16).to_le_bytes());
            cd.extend_from_slice(&off.to_le_bytes());
            cd.extend_from_slice(nb);
        }
        let cd_off = out.len() as u32;
        let cd_len = cd.len() as u32;
        out.extend_from_slice(&cd);
        let count = entries.len() as u16;
        out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&cd_len.to_le_bytes());
        out.extend_from_slice(&cd_off.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    fn start_http(routes: HashMap<String, Vec<u8>>) -> String {
        start_logged_http(routes).0
    }

    type Served = Arc<Mutex<HashMap<String, Vec<u8>>>>;
    type Requested = Arc<Mutex<Vec<String>>>;

    /// A server whose files can be changed and which records the paths asked for. Under
    /// `/cut/` the connection closes before the announced length has arrived.
    fn start_logged_http(routes: HashMap<String, Vec<u8>>) -> (String, Served, Requested) {
        let routes: Served = Arc::new(Mutex::new(routes));
        let requested = Requested::default();
        let (served, log) = (routes.clone(), requested.clone());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let path = req
                    .lines()
                    .next()
                    .and_then(|l| l.split_whitespace().nth(1))
                    .unwrap_or("/");
                log.lock().unwrap().push(path.to_owned());
                if let Some(body) = served.lock().unwrap().get(path) {
                    let missing = if path.starts_with("/cut/") { 10 } else { 0 };
                    let head = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len() + missing
                    );
                    let _ = stream.write_all(head.as_bytes());
                    let _ = stream.write_all(body);
                } else {
                    let _ = stream.write_all(
                        b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    );
                }
            }
        });
        let base = format!("http://127.0.0.1:{}", addr.port());
        (base, routes, requested)
    }

    #[test]
    fn installs_from_loopback_catalog_and_github_release() {
        let ini = b"format = 1\nid = tech-terms\nname = Tech Terms\nversion = 1.2.0\nkind = data\nlicense = CC0-1.0\nauthor = Author\nenglish_phrases = words.txt\n";
        let words = b"Kubernetes\nTypeScript\n";
        let zip = make_stored_zip(&[
            ("tech-terms/plugin.ini", ini),
            ("tech-terms/words.txt", words),
        ]);
        let zip_sha = sha256_hex(&zip);
        let zip_len = zip.len();
        let stale_ini = b"format = 1\nid = stale-pack\nname = Stale\nversion = 1.0.0\nkind = data\nlicense = MIT\nenglish_phrases = words.txt\n";
        let stale_zip = make_stored_zip(&[
            ("stale-pack/plugin.ini", stale_ini),
            ("stale-pack/words.txt", words),
        ]);
        let stale_sha = sha256_hex(&stale_zip);

        let bad_zip_sha = "0".repeat(64);
        let mut routes = HashMap::new();
        routes.insert("/tech-terms.zip".to_owned(), zip);
        routes.insert("/stale-pack.zip".to_owned(), stale_zip);
        routes.insert(
            "/bad-hash.zip".to_owned(),
            b"not-even-used-by-sha-check".to_vec(),
        );

        // Temporary placeholder rebuilt after server starts with exact port URL
        let base_port = start_http(routes);
        let catalog_body = format!(
            "format = 1\nupdated = 2026-12-17\n\
             [plugin.tech-terms]\n\
             name = Tech Terms\n\
             version = 1.2.0\n\
             kind = data\n\
             trust = official\n\
             license = CC0-1.0\n\
             url.any = {base_port}/tech-terms.zip\n\
             sha256.any = {zip_sha}\n\
             size.any = {zip_len}\n\
             [plugin.tampered]\n\
             name = Tampered\n\
             version = 1.0\n\
             kind = data\n\
             trust = official\n\
             license = MIT\n\
             url.any = {base_port}/bad-hash.zip\n\
             sha256.any = {bad_zip_sha}\n\
             [plugin.stale-pack]\n\
             name = Stale\n\
             version = 1.1.0\n\
             kind = data\n\
             trust = official\n\
             license = MIT\n\
             url.any = {base_port}/stale-pack.zip\n\
             sha256.any = {stale_sha}\n"
        );
        let gh_release = format!(
            "{{\"assets\":[\
              {{\"name\":\"tech-terms-1.2.0.zip\",\"browser_download_url\":\"{base_port}/tech-terms.zip\",\"digest\":\"sha256:{zip_sha}\"}}\
            ]}}"
        );

        let mut routes2 = HashMap::new();
        routes2.insert("/catalog.ini".to_owned(), catalog_body.into_bytes());
        routes2.insert(
            "/repos/Twcat0503/demo-pack/releases/latest".to_owned(),
            gh_release.into_bytes(),
        );
        let api_base = start_http(routes2);

        let ime_dir = std::env::temp_dir().join(format!("te-plugin-e2e-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ime_dir);
        std::fs::create_dir_all(&ime_dir).unwrap();

        let policy = FetchPolicy {
            allow_loopback_http: true,
            github_api_base: Some(api_base.clone()),
        };

        let cat_url = format!("{api_base}/catalog.ini");
        let cat_json = run_with_policy(
            &[
                "catalog".into(),
                "--ime-dir".into(),
                ime_dir.to_string_lossy().into(),
                "--catalog".into(),
                cat_url.clone(),
                "--json".into(),
            ],
            &policy,
            "windows-x64",
        )
        .unwrap();
        assert!(cat_json.contains("\"id\":\"tech-terms\""));
        assert!(cat_json.contains("\"trust\":\"third-party\""));

        // Tampered hash must be rejected
        let bad_err = run_with_policy(
            &[
                "install".into(),
                "tampered".into(),
                "--ime-dir".into(),
                ime_dir.to_string_lossy().into(),
                "--catalog".into(),
                cat_url.clone(),
                "--json".into(),
            ],
            &policy,
            "windows-x64",
        )
        .unwrap_err();
        assert!(bad_err.contains("SHA-256"), "{bad_err}");

        // A package whose plugin.ini disagrees with the catalog's version must be refused
        let stale_err = run_with_policy(
            &[
                "install".into(),
                "stale-pack".into(),
                "--ime-dir".into(),
                ime_dir.to_string_lossy().into(),
                "--catalog".into(),
                cat_url.clone(),
                "--json".into(),
            ],
            &policy,
            "windows-x64",
        )
        .unwrap_err();
        assert!(stale_err.contains("1.1.0"), "{stale_err}");
        assert!(!ime_dir.join("plugins/stale-pack").exists());

        // Valid catalog install succeeds
        let ok_install = run_with_policy(
            &[
                "install".into(),
                "tech-terms".into(),
                "--ime-dir".into(),
                ime_dir.to_string_lossy().into(),
                "--catalog".into(),
                cat_url,
                "--json".into(),
            ],
            &policy,
            "windows-x64",
        )
        .unwrap();
        assert!(ok_install.contains("\"ok\":true"), "{ok_install}");
        assert!(ime_dir.join("plugins/tech-terms/words.txt").is_file());

        // GitHub source inspect + overwrite install succeeds
        let inspected = run_with_policy(
            &[
                "inspect-source".into(),
                "github:Twcat0503/demo-pack".into(),
                "--ime-dir".into(),
                ime_dir.to_string_lossy().into(),
                "--json".into(),
            ],
            &policy,
            "windows-x64",
        )
        .unwrap();
        assert!(inspected.contains("\"installed\":true"), "{inspected}");
        assert!(
            inspected.contains("\"trust\":\"third-party\""),
            "{inspected}"
        );

        let list_json = run_with_policy(
            &[
                "list".into(),
                "--ime-dir".into(),
                ime_dir.to_string_lossy().into(),
                "--json".into(),
            ],
            &policy,
            "windows-x64",
        )
        .unwrap();
        assert!(list_json.contains("\"id\":\"tech-terms\""), "{list_json}");

        let _ = std::fs::remove_dir_all(&ime_dir);
    }

    #[test]
    fn checks_te_ime_and_the_installed_plugins() {
        use crate::update::tests::{release, sign, test_key};

        let ime_dir = temp::PrivateDir::new("te-plugin-check-update").unwrap();
        let pack = ime_dir.path().join("plugins/tech-terms");
        std::fs::create_dir_all(&pack).unwrap();
        std::fs::write(
            pack.join("plugin.ini"),
            "format = 1\nid = tech-terms\nname = 詞表\nversion = 1.0.0\nkind = data\n\
             license = MIT\nenglish_phrases = words.txt\n",
        )
        .unwrap();
        std::fs::write(pack.join("words.txt"), "Rust\n").unwrap();

        let key = test_key();
        let index = format!(
            "format = 1\nserial = 3\n{}",
            release("0.1.0-beta.13", &["windows-x64"], "")
        );
        let entry = |id: &str, version: &str| {
            format!(
                "[plugin.{id}]\nname = 「{id}」\nversion = {version}\nkind = data\n\
                 trust = official\nlicense = MIT\nurl.any = https://example.com/{id}.zip\n\
                 sha256.any = {}\n",
                "0".repeat(64)
            )
        };
        let catalog = format!(
            "format = 1\n{}{}",
            entry("tech-terms", "1.2.0"),
            entry("not-installed", "9.0.0")
        );
        let base = start_http(HashMap::from([
            ("/update.ini".to_owned(), sign(&index, &key)),
            (
                "/older.ini".to_owned(),
                sign(&index.replace("serial = 3", "serial = 2"), &key),
            ),
            ("/catalog.ini".to_owned(), catalog.into_bytes()),
        ]));
        let policy = FetchPolicy {
            allow_loopback_http: true,
            github_api_base: None,
        };
        let check = |index: &str, catalog: &str, current: &str| {
            let source = update::Source {
                channel: Channel::Release,
                url: format!("{base}{index}"),
                keys: vec![key.pk],
            };
            check_updates(
                ime_dir.path(),
                &source,
                &format!("{base}{catalog}"),
                &policy,
                "windows-x64",
                current,
            )
        };

        let found = check("/update.ini", "/catalog.ini", "0.1.0-beta.12").unwrap();
        assert_eq!(
            found.to_json(),
            "{\"ok\":true,\"current_version\":\"0.1.0-beta.12\",\"channel\":\"release\",\
             \"update_available\":true,\
             \"version\":\"0.1.0-beta.13\",\"prerelease\":true,\"date\":\"2026-12-24\",\
             \"page_url\":\"https://github.com/Twcat0503/te.ime/releases/tag/v0.1.0-beta.13\",\
             \"update_error\":null,\"plugins\":[{\"id\":\"tech-terms\",\"name\":\"「tech-terms」\",\
             \"installed_version\":\"1.0.0\",\"version\":\"1.2.0\"}],\"plugins_error\":null}"
        );

        let latest = check("/update.ini", "/missing", "0.1.0-beta.13").unwrap();
        let json = latest.to_json();
        assert!(
            json.contains("\"update_available\":false,\"version\":null"),
            "{json}"
        );
        assert!(
            json.contains("\"update_error\":null,\"plugins\":[]"),
            "{json}"
        );
        assert!(!json.contains("\"plugins_error\":null"), "{json}");

        let only_plugins = check("/missing", "/catalog.ini", "0.1.0-beta.12").unwrap();
        let json = only_plugins.to_json();
        assert!(json.contains("\"update_available\":false"), "{json}");
        assert!(json.contains("還沒有更新資訊"), "{json}");
        assert!(json.contains("\"id\":\"tech-terms\""), "{json}");

        assert!(check("/missing", "/missing", "0.1.0-beta.12").is_err());

        let older = check("/older.ini", "/catalog.ini", "0.1.0-beta.12").unwrap();
        let json = older.to_json();
        assert!(json.contains("\"update_available\":false"), "{json}");
        assert!(json.contains("比上次讀到的舊"), "{json}");
    }

    #[test]
    fn the_channel_is_release_until_another_is_stored() {
        let ime_dir = temp::PrivateDir::new("te-plugin-channel").unwrap();
        let channel_on = |target: &str, value: &[&str]| {
            let mut args = vec!["update-channel".to_owned()];
            args.extend(value.iter().map(|v| (*v).to_owned()));
            args.push("--json".to_owned());
            args.push("--ime-dir".to_owned());
            args.push(ime_dir.path().to_string_lossy().into());
            run_with_policy(&args, &FetchPolicy::default(), target)
        };
        let channel = |value: &[&str]| channel_on("macos-arm64", value);
        let is = |name: &str| Ok(format!("{{\"ok\":true,\"channel\":\"{name}\"}}"));
        assert_eq!(channel(&[]), is("release"));
        assert_eq!(channel(&["dev"]), is("dev"));
        assert_eq!(channel(&[]), is("dev"));
        assert!(channel(&["beta"]).is_err());
        assert_eq!(channel(&["release"]), is("release"));

        // There are no development builds for Linux.
        assert!(channel_on("linux-x64", &["dev"]).is_err());
        assert_eq!(channel_on("linux-x64", &["release"]), is("release"));
    }

    /// An index on the loopback server that offers `package` as `version`.
    fn offer(base: &str, serial: u64, version: &str, path: &str, package: &[u8]) -> Vec<u8> {
        use crate::update::tests::{sign, test_key};

        let (sha256, size) = (sha256_hex(package), package.len());
        let asset = |target: &str| {
            format!(
                "url.{target} = {base}{path}\nsha256.{target} = {sha256}\nsize.{target} = {size}\n"
            )
        };
        let body = format!(
            "format = 1\nserial = {serial}\n[release.{version}]\n\
             page = https://github.com/Twcat0503/te.ime/releases/tag/v{version}\n\
             {}{}",
            asset("macos-arm64"),
            asset("linux-x64-ibus"),
        );
        sign(&body, &test_key())
    }

    #[test]
    fn downloads_verifies_and_replaces_the_installer() {
        use crate::update::tests::test_key;

        let dir = temp::PrivateDir::new("te-plugin-download").unwrap();
        let ime_dir = dir.path().join("te.ime");
        let parent = dir.path().join("cache/updates");
        let (base, routes, requested) = start_logged_http(HashMap::new());
        let serve = |path: &str, body: &[u8]| {
            let mut routes = routes.lock().unwrap();
            routes.insert(path.to_owned(), body.to_vec());
        };
        let policy = FetchPolicy {
            allow_loopback_http: true,
            github_api_base: None,
        };
        let source = update::Source {
            channel: Channel::Release,
            url: format!("{base}/update.ini"),
            keys: vec![test_key().pk],
        };
        let download = |current: &str| {
            installer::download(&ime_dir, &parent, &source, &policy, "macos-arm64", current)
        };
        let ready = parent.join("ready");
        let entries = |path: &Path| {
            let mut names: Vec<String> = std::fs::read_dir(path)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        };

        let first = b"the first installer";
        serve("/first.pkg", first);
        let index = offer(&base, 1, "0.1.0-beta.13", "/first.pkg", first);
        serve("/update.ini", &index);
        temp::create_private_all(&parent.join("te-update-1-0-abc")).unwrap();
        temp::create_private_all(&parent.join("someone-else")).unwrap();
        let found = download("0.1.0-beta.12").unwrap();
        assert_eq!(found.version, "0.1.0-beta.13");
        assert_eq!(found.package, ready.join("te.ime.pkg"));
        assert_eq!(std::fs::read(&found.package).unwrap(), first);
        assert_eq!(std::fs::read(ready.join("update.ini")).unwrap(), index);
        assert_eq!(entries(&parent), ["ready", "someone-else"]);
        assert_eq!(entries(&ready), ["te.ime.pkg", "update.ini"]);
        #[cfg(unix)]
        for folder in [&parent, &ready] {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(folder).unwrap().permissions().mode();
            assert_eq!(mode & 0o077, 0, "{mode:o}");
        }

        download("0.1.0-beta.12").unwrap();
        let asked = |path: &str| {
            let requested = requested.lock().unwrap();
            requested.iter().filter(|asked| *asked == path).count()
        };
        assert_eq!(asked("/first.pkg"), 1);
        assert_eq!(download("0.1.0-beta.13").unwrap_err(), "已是最新版本");

        // None of these may touch what is ready.
        let second = b"the second installer";
        let longer = b"the second installer and more";
        let wrong = b"the second installeR";
        for (serial, path, served, reason) in [
            (2, "/hash.pkg", Some(&wrong[..]), "SHA-256"),
            (3, "/short.pkg", Some(&second[..5]), "大小不符"),
            (4, "/long.pkg", Some(&longer[..]), "無法下載"),
            (5, "/cut/second.pkg", Some(&second[..]), "無法下載"),
            (6, "/missing.pkg", None, "404"),
        ] {
            if let Some(served) = served {
                serve(path, served);
            }
            serve(
                "/update.ini",
                &offer(&base, serial, "0.1.0-beta.14", path, second),
            );
            let err = download("0.1.0-beta.12").unwrap_err();
            assert!(err.contains(reason), "{path}: {err}");
            assert_eq!(std::fs::read(ready.join("te.ime.pkg")).unwrap(), first);
            assert_eq!(entries(&parent), ["ready", "someone-else"]);
        }

        serve("/second.pkg", second);
        serve(
            "/update.ini",
            &offer(&base, 7, "0.1.0-beta.14", "/second.pkg", second),
        );
        assert_eq!(download("0.1.0-beta.12").unwrap().version, "0.1.0-beta.14");
        assert_eq!(std::fs::read(ready.join("te.ime.pkg")).unwrap(), second);

        serve("/update.ini", &index);
        assert!(download("0.1.0-beta.12").unwrap_err().contains("比上次"));

        let linux = installer::download(
            &ime_dir,
            &parent,
            &source,
            &policy,
            "linux-x64",
            "0.1.0-beta.12",
        );
        assert!(linux.is_err());
    }

    /// A device on `0.1.0-beta.12` with the plugin `tech-terms` 1.0.0, and the server it asks.
    struct Device {
        dir: temp::PrivateDir,
        base: String,
        routes: Served,
        requested: Requested,
    }

    const DAY: u64 = 24 * 60 * 60;
    const START: u64 = 1_798_000_000;

    impl Device {
        fn new() -> Self {
            let dir = temp::PrivateDir::new("te-plugin-background").unwrap();
            let pack = dir.path().join("te.ime/plugins/tech-terms");
            std::fs::create_dir_all(&pack).unwrap();
            std::fs::write(
                pack.join("plugin.ini"),
                "format = 1\nid = tech-terms\nname = 詞表\nversion = 1.0.0\nkind = data\n\
                 license = MIT\nenglish_phrases = words.txt\n",
            )
            .unwrap();
            std::fs::write(pack.join("words.txt"), "Rust\n").unwrap();
            let (base, routes, requested) = start_logged_http(HashMap::new());
            let device = Self {
                dir,
                base,
                routes,
                requested,
            };
            device.offer_te_ime(1, "0.1.0-beta.13");
            device.offer_plugin("1.0.0");
            device
        }

        fn serve(&self, path: &str, body: Vec<u8>) {
            self.routes.lock().unwrap().insert(path.to_owned(), body);
        }

        fn offer_te_ime(&self, serial: u64, version: &str) {
            let package = version.as_bytes();
            self.serve("/te.ime.pkg", package.to_vec());
            let index = offer(&self.base, serial, version, "/te.ime.pkg", package);
            self.serve("/update.ini", index);
        }

        fn offer_plugin(&self, version: &str) {
            let catalog = format!(
                "format = 1\n[plugin.tech-terms]\nname = 詞表\nversion = {version}\nkind = data\n\
                 trust = official\nlicense = MIT\nurl.any = https://example.com/t.zip\n\
                 sha256.any = {}\n",
                "0".repeat(64)
            );
            self.serve("/catalog.ini", catalog.into_bytes());
        }

        /// The same with files that can be installed: the plugin's own `files` and its
        /// descriptor, which has the lines `more` too.
        fn offer_files(&self, version: &str, more: &str, files: &[(&str, &[u8])]) {
            let kind = if more.contains("program = ") {
                "program"
            } else {
                "data"
            };
            let descriptor = format!(
                "format = 1\nid = tech-terms\nname = 詞表\nversion = {version}\nkind = {kind}\n\
                 license = MIT\n{more}\n"
            );
            let names: Vec<_> = files
                .iter()
                .map(|(name, _)| format!("tech-terms/{name}"))
                .collect();
            let mut entries = vec![("tech-terms/plugin.ini", descriptor.as_bytes())];
            entries.extend(
                names
                    .iter()
                    .map(String::as_str)
                    .zip(files.iter().map(|f| f.1)),
            );
            let zip = make_stored_zip(&entries);
            let catalog = format!(
                "format = 1\n[plugin.tech-terms]\nname = 詞表\nversion = {version}\nkind = {kind}\n\
                 trust = official\nlicense = MIT\nurl.macos-arm64 = {}/pack.zip\n\
                 sha256.macos-arm64 = {}\n",
                self.base,
                sha256_hex(&zip)
            );
            self.serve("/pack.zip", zip);
            self.serve("/catalog.ini", catalog.into_bytes());
        }

        fn offer_words(&self, version: &str) {
            let words = format!("Rust\nterm-{version}\n");
            let files = [("words.txt", words.as_bytes())];
            self.offer_files(version, "english_phrases = words.txt", &files);
        }

        fn policy() -> FetchPolicy {
            FetchPolicy {
                allow_loopback_http: true,
                github_api_base: None,
            }
        }

        /// Installs what is on offer, as the catalog of the settings window does.
        fn install(&self, official: bool) {
            let url = format!("{}/catalog.ini", self.base);
            let catalog = fetch_catalog(&url, &Self::policy()).unwrap();
            let entry = &catalog.entries[0];
            let (dir, policy) = (self.ime_dir(), Self::policy());
            install_from_catalog(&dir, entry, true, &policy, "macos-arm64", official).unwrap();
        }

        fn pack(&self) -> PathBuf {
            self.ime_dir().join("plugins/tech-terms")
        }

        fn installed(&self) -> String {
            installed_versions(&self.ime_dir())["tech-terms"].clone()
        }

        fn ime_dir(&self) -> PathBuf {
            self.dir.path().join("te.ime")
        }

        fn choose(&self, auto: &str) {
            let args = ["auto-update", auto, "--ime-dir"].map(str::to_owned);
            let folder = self.ime_dir().to_string_lossy().into_owned();
            let args: Vec<_> = args.into_iter().chain([folder]).collect();
            run_with_policy(&args, &FetchPolicy::default(), "macos-arm64").unwrap();
        }

        fn requests(&self) -> Vec<String> {
            let mut asked = std::mem::take(&mut *self.requested.lock().unwrap());
            asked.sort();
            asked
        }

        fn run_on(&self, target: &str, now: u64, metered: bool) -> Result<Option<String>, String> {
            self.run_with(target, now, metered, true)
        }

        fn run_with(
            &self,
            target: &str,
            now: u64,
            metered: bool,
            official_catalog: bool,
        ) -> Result<Option<String>, String> {
            background::run(&background::Job {
                ime_dir: &self.ime_dir(),
                downloads: &self.dir.path().join("downloads"),
                source: &update::Source {
                    channel: Channel::Release,
                    url: format!("{}/update.ini", self.base),
                    keys: vec![crate::update::tests::test_key().pk],
                },
                catalog_url: &format!("{}/catalog.ini", self.base),
                policy: &Self::policy(),
                target,
                current: "0.1.0-beta.12",
                official_catalog,
                metered,
                now,
                patience: std::time::Duration::from_millis(50),
            })
            .map(|found| found.map(|found| found.to_json()))
        }

        fn run(&self, now: u64) -> Option<String> {
            self.run_on("macos-arm64", now, false).unwrap()
        }
    }

    fn announces(found: Option<String>) -> bool {
        found.unwrap().contains("\"announce\":true")
    }

    #[test]
    fn nothing_is_checked_in_the_background_until_the_user_says_so() {
        let device = Device::new();
        assert_eq!(device.run(START), None);
        device.choose("off");
        assert_eq!(device.run(START), None);
        assert!(device.requests().is_empty());

        device.choose("notify");
        assert!(announces(device.run(START)));
        assert_eq!(device.requests(), ["/catalog.ini", "/update.ini"]);
        device.choose("off");
        assert_eq!(device.run(START + 9 * DAY), None);
        assert!(device.requests().is_empty());
    }

    #[test]
    fn the_background_check_runs_once_a_day() {
        let device = Device::new();
        device.choose("notify");
        assert!(device.run(START).is_some());
        for now in [START, START + 60, START + 19 * 60 * 60] {
            assert_eq!(device.run(now), None);
        }
        // The scheduler may be early, and the clock may have been ahead.
        assert!(device.run(START + DAY - 600).is_some());
        assert!(device.run(START - 30 * DAY).is_some());

        // Following the other channel does not wait for tomorrow.
        assert_eq!(device.run(START - 30 * DAY + 60), None);
        for channel in ["dev", "release"] {
            let folder = device.ime_dir().to_string_lossy().into_owned();
            let args = ["update-channel", channel, "--ime-dir", &folder].map(str::to_owned);
            run_with_policy(&args, &FetchPolicy::default(), "macos-arm64").unwrap();
        }
        assert!(device.run(START - 30 * DAY + 120).is_some());

        // Without the index nothing was learnt, so the next run tries again.
        device.routes.lock().unwrap().remove("/update.ini");
        let failed = device.run(START).unwrap();
        assert!(failed.contains("還沒有更新資訊"), "{failed}");
        assert!(device.run(START + 60).is_some());
        device.routes.lock().unwrap().clear();
        assert!(device.run_on("macos-arm64", START + 120, false).is_err());
    }

    #[test]
    fn each_version_is_announced_once() {
        let device = Device::new();
        device.choose("notify");
        let mut now = START;
        let mut next_day = || {
            now += DAY;
            announces(device.run(now))
        };
        assert!(next_day());
        assert!(!next_day());
        device.offer_plugin("1.2.0");
        assert!(next_day());
        assert!(!next_day());

        // A half that fails for a day must not be announced again once it is back.
        let catalog = device
            .routes
            .lock()
            .unwrap()
            .remove("/catalog.ini")
            .unwrap();
        assert!(!next_day());
        device.serve("/catalog.ini", catalog);
        assert!(!next_day());
        let index = device.routes.lock().unwrap().remove("/update.ini").unwrap();
        assert!(!next_day());
        device.serve("/update.ini", index);
        assert!(!next_day());

        device.offer_te_ime(2, "0.1.0-beta.14");
        assert!(next_day());
        assert!(!next_day());
    }

    #[test]
    fn the_installer_is_downloaded_only_when_chosen_and_not_on_a_metered_connection() {
        let device = Device::new();
        let ready = device.dir.path().join("downloads/ready/te.ime.pkg");
        device.choose("notify");
        let found = device.run(START).unwrap();
        assert!(found.contains("\"downloaded\":null,\"download_error\":null"));

        device.choose("download");
        for (target, metered) in [("macos-arm64", true), ("linux-x64", false)] {
            let folder = device.ime_dir();
            State::change(&folder, |state| {
                state.checked = None;
                Ok(())
            })
            .unwrap();
            let found = device.run_on(target, START, metered).unwrap().unwrap();
            assert!(found.contains("\"version\":\"0.1.0-beta.13\""), "{found}");
            assert!(found.contains("\"downloaded\":null,\"download_error\":null"));
        }
        assert!(!device.requests().contains(&"/te.ime.pkg".to_owned()));
        assert!(!ready.exists());

        let found = device.run(START + DAY).unwrap();
        assert!(
            found.contains("\"downloaded\":\"0.1.0-beta.13\""),
            "{found}"
        );
        assert_eq!(std::fs::read(&ready).unwrap(), b"0.1.0-beta.13");
        assert!(device.requests().contains(&"/te.ime.pkg".to_owned()));
        assert!(device.run(START + 2 * DAY).is_some());
        assert!(!device.requests().contains(&"/te.ime.pkg".to_owned()));

        // The user still hears of a version that could not be downloaded.
        device.offer_te_ime(2, "0.1.0-beta.14");
        device.serve("/te.ime.pkg", b"0.1.0-beta.1x".to_vec());
        let found = device.run(START + 3 * DAY).unwrap();
        assert!(found.contains("\"downloaded\":null"), "{found}");
        assert!(found.contains("SHA-256"), "{found}");
        assert!(announces(Some(found)));
        assert_eq!(std::fs::read(&ready).unwrap(), b"0.1.0-beta.13");
    }

    /// A device that chose to download and has 1.0.0 from the official catalog.
    fn device_with_words() -> Device {
        let device = Device::new();
        device.offer_te_ime(1, "0.1.0-beta.12");
        device.offer_words("1.0.0");
        device.install(true);
        device.choose("download");
        device
    }

    #[test]
    fn a_plugin_of_the_official_catalog_is_replaced_without_asking() {
        let device = device_with_words();
        assert!(!announces(device.run(START)));
        for (day, version) in [(1, "1.1.0"), (2, "1.2.0")] {
            device.offer_words(version);
            let found = device.run(START + day * DAY).unwrap();
            assert!(
                found.contains(&format!(
                    "\"announce\":false,\"downloaded\":null,\"download_error\":null,\
                     \"plugin_updates\":[{{\"id\":\"tech-terms\",\"name\":\"詞表\",\
                     \"version\":\"{version}\",\"error\":null}}]"
                )),
                "{found}"
            );
            assert!(found.contains("\"plugins\":[]"), "{found}");
            assert_eq!(device.installed(), version);
            let words = std::fs::read_to_string(device.pack().join("words.txt")).unwrap();
            assert!(words.contains(version), "{words}");
        }
    }

    #[test]
    fn other_plugins_are_only_announced() {
        type Change = fn(&Device);
        let cases: [(&str, Change); 7] = [
            ("not from the official catalog", |device| {
                device.install(false)
            }),
            ("a changed file", |device| {
                std::fs::write(device.pack().join("words.txt"), "Rust\nmine\n").unwrap();
            }),
            ("a file more", |device| {
                std::fs::write(device.pack().join("notes.txt"), "mine").unwrap();
            }),
            ("a file less", |device| {
                let license = device.pack().join("LICENSE");
                std::fs::write(&license, "MIT").unwrap();
                plugin_update::remember(&device.ime_dir(), "tech-terms").unwrap();
                std::fs::remove_file(license).unwrap();
            }),
            ("a folder more", |device| {
                std::fs::create_dir(device.pack().join("mine")).unwrap();
            }),
            ("only notifications wanted", |device| {
                device.choose("notify")
            }),
            ("no note, as from an older te-plugin", |device| {
                State::change(&device.ime_dir(), |state| {
                    state.catalog_plugins.clear();
                    Ok(())
                })
                .unwrap();
            }),
        ];
        for (name, change) in cases {
            let device = device_with_words();
            if name.starts_with("not from") {
                device.offer_files(
                    "1.0.0",
                    "english_phrases = words.txt",
                    &[("words.txt", b"another\n")],
                );
            }
            change(&device);
            device.offer_words("1.1.0");
            let found = device.run(START).unwrap();
            assert!(found.contains("\"plugin_updates\":[]"), "{name}: {found}");
            assert!(announces(Some(found)), "{name}");
            assert_eq!(device.installed(), "1.0.0", "{name}");
        }

        let device = device_with_words();
        device.offer_words("1.1.0");
        for (day, metered, official) in [(0, true, true), (1, false, false)] {
            let found = device.run_with("macos-arm64", START + day * DAY, metered, official);
            assert!(found.unwrap().unwrap().contains("\"plugin_updates\":[]"));
            assert_eq!(device.installed(), "1.0.0");
        }
        // What Finder leaves behind is nobody's change.
        std::fs::write(device.pack().join(".DS_Store"), "x").unwrap();
        device.run(START + 2 * DAY).unwrap();
        assert_eq!(device.installed(), "1.1.0");
    }

    #[test]
    fn a_data_pack_does_not_become_a_program_without_asking() {
        let device = device_with_words();
        device.offer_files("1.1.0", "program = tool", &[("tool", b"a program")]);
        let found = device.run(START).unwrap();
        assert!(found.contains("\"plugin_updates\":[]"), "{found}");
        assert!(announces(Some(found)));
        assert_eq!(device.installed(), "1.0.0");
    }

    #[test]
    fn a_plugin_that_cannot_be_replaced_stays_and_is_announced() {
        let device = device_with_words();
        device.offer_words("1.1.0");
        let zip = device.routes.lock().unwrap().remove("/pack.zip").unwrap();
        device.serve("/pack.zip", b"something else".to_vec());
        let found = device.run(START).unwrap();
        assert!(found.contains("SHA-256"), "{found}");
        assert!(found.contains("\"installed_version\":\"1.0.0\""), "{found}");
        assert!(announces(Some(found)));
        assert_eq!(device.installed(), "1.0.0");

        device.serve("/pack.zip", zip);
        assert!(!announces(device.run(START + DAY)));
        assert_eq!(device.installed(), "1.1.0");
    }

    /// A device whose plugin is a program that runs for a minute, and is running.
    #[cfg(not(target_os = "macos"))]
    fn device_with_a_running_program() -> (Device, std::process::Child) {
        use std::process::{Command, Stdio};

        let (from, arguments): (PathBuf, &[&str]) = if cfg!(windows) {
            let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
            (system.join("System32/ping.exe"), &["-n", "60", "127.0.0.1"])
        } else {
            (PathBuf::from("/bin/sleep"), &["60"])
        };
        let program = std::fs::read(from).unwrap();
        let device = Device::new();
        device.offer_te_ime(1, "0.1.0-beta.12");
        let offer = |version| {
            device.offer_files(version, "program = tool.exe", &[("tool.exe", &program)]);
        };
        std::fs::remove_dir_all(device.pack()).unwrap();
        offer("1.0.0");
        device.install(true);
        device.choose("download");
        offer("1.1.0");

        let path = device.pack().join("tool.exe");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let mut command = Command::new(&path);
        command.args(arguments).stdout(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let running = command.spawn().unwrap();
        (device, running)
    }

    #[cfg(not(target_os = "macos"))]
    fn plugin_folders(device: &Device) -> Vec<String> {
        std::fs::read_dir(device.ime_dir().join("plugins"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect()
    }

    /// macOS lets a running program be replaced, and the old one runs on.
    #[cfg(not(target_os = "macos"))]
    #[test]
    fn a_running_program_is_left_alone_until_it_ends() {
        let (device, mut running) = device_with_a_running_program();
        let found = device.run(START).unwrap();
        running.kill().unwrap();
        running.wait().unwrap();
        assert!(found.contains("\"error\":\"外掛正在執行\""), "{found}");
        assert!(announces(Some(found)));
        assert_eq!(device.installed(), "1.0.0");

        assert!(!announces(device.run(START + DAY)));
        assert_eq!(device.installed(), "1.1.0");
        assert_eq!(plugin_folders(&device), ["tech-terms"]);
    }

    /// The user may update it all the same; Windows then keeps the old program until it ends.
    #[cfg(not(target_os = "macos"))]
    #[test]
    fn nothing_stays_of_a_program_that_was_updated_while_it_ran() {
        let (device, mut running) = device_with_a_running_program();
        device.install(true);
        assert_eq!(device.installed(), "1.1.0");
        let kept = plugin_folders(&device).len();
        assert_eq!(kept, if cfg!(windows) { 2 } else { 1 });
        running.kill().unwrap();
        running.wait().unwrap();
        device.run(START).unwrap();
        assert_eq!(plugin_folders(&device), ["tech-terms"]);
        assert_eq!(device.installed(), "1.1.0");
    }

    #[test]
    fn the_choice_of_automatic_updates_is_unknown_until_made() {
        let dir = temp::PrivateDir::new("te-plugin-auto").unwrap();
        let auto = |value: &[&str]| {
            let folder = dir.path().to_string_lossy().into_owned();
            let mut args = vec!["auto-update".to_owned()];
            args.extend(value.iter().map(|v| (*v).to_owned()));
            args.extend(["--json".to_owned(), "--ime-dir".to_owned(), folder]);
            run_with_policy(&args, &FetchPolicy::default(), "linux-x64")
        };
        assert_eq!(auto(&[]).unwrap(), "{\"ok\":true,\"auto\":null}");
        assert!(auto(&["always"]).is_err());
        assert_eq!(auto(&[]).unwrap(), "{\"ok\":true,\"auto\":null}");
        for value in ["off", "notify", "download"] {
            let stored = format!("{{\"ok\":true,\"auto\":\"{value}\"}}");
            assert_eq!(auto(&[value]).unwrap(), stored);
            assert_eq!(auto(&[]).unwrap(), stored);
        }
    }

    #[test]
    fn a_downloaded_folder_is_checked_again_before_installing() {
        use crate::update::tests::test_key;

        let dir = temp::PrivateDir::new("te-plugin-verify").unwrap();
        let folder = dir.path();
        let policy = FetchPolicy {
            allow_loopback_http: true,
            github_api_base: None,
        };
        let package = b"an installer";
        let index = offer("http://127.0.0.1:9", 1, "0.1.0-beta.13", "/p", package);
        let index_file = folder.join("update.ini");
        let package_file = folder.join("te.ime.pkg");
        std::fs::write(&index_file, &index).unwrap();
        std::fs::write(&package_file, package).unwrap();
        let verify = |current: &str| {
            installer::verify(
                folder,
                Channel::Release,
                &[test_key().pk],
                &policy,
                "macos-arm64",
                current,
            )
        };
        assert_eq!(verify("0.1.0-beta.12").unwrap().version, "0.1.0-beta.13");
        assert!(verify("0.1.0-beta.13").is_err());
        assert!(verify("0.1.0").is_err());

        std::fs::write(&package_file, b"an installeR").unwrap();
        assert!(verify("0.1.0-beta.12").unwrap_err().contains("SHA-256"));
        std::fs::write(&package_file, b"an installer and more").unwrap();
        assert!(verify("0.1.0-beta.12").unwrap_err().contains("大小"));
        std::fs::remove_file(&package_file).unwrap();
        assert!(verify("0.1.0-beta.12").unwrap_err().contains("無法讀取"));
        #[cfg(unix)]
        {
            let elsewhere = folder.join("elsewhere");
            std::fs::write(&elsewhere, package).unwrap();
            std::os::unix::fs::symlink(&elsewhere, &package_file).unwrap();
            assert!(verify("0.1.0-beta.12").unwrap_err().contains("一般檔案"));
            std::fs::remove_file(&package_file).unwrap();
        }
        std::fs::write(&package_file, package).unwrap();

        let mut changed = index.clone();
        *changed.last_mut().unwrap() = b' ';
        std::fs::write(&index_file, &changed).unwrap();
        assert!(verify("0.1.0-beta.12").unwrap_err().contains("簽章"));
        std::fs::write(&index_file, vec![b'x'; update::MAX_INDEX_BYTES + 1]).unwrap();
        assert!(verify("0.1.0-beta.12").unwrap_err().contains("64 KiB"));
        #[cfg(unix)]
        {
            let elsewhere = folder.join("index-elsewhere");
            std::fs::write(&elsewhere, &index).unwrap();
            std::fs::remove_file(&index_file).unwrap();
            std::os::unix::fs::symlink(&elsewhere, &index_file).unwrap();
            assert!(verify("0.1.0-beta.12").unwrap_err().contains("一般檔案"));
            std::fs::remove_file(&index_file).unwrap();
        }

        // The step that installs also refuses an index older than the one it installed from.
        std::fs::write(&index_file, &index).unwrap();
        let installed = folder.join("installed.ini");
        let check = || {
            let serial = verify("0.1.0-beta.12").unwrap().serial;
            installer::check_serial(folder, &installed, Channel::Release, serial)
        };
        check().unwrap();
        assert!(!installed.exists());
        let next = folder.join("update-serials.ini");
        assert_eq!(
            std::fs::read_to_string(&next).unwrap(),
            "serial.release = 1\n"
        );
        std::fs::remove_file(&next).unwrap();
        std::fs::write(&installed, "serial.release = 2\n").unwrap();
        assert!(check().unwrap_err().contains("比上次讀到的舊"));
        assert!(!next.exists());

        use crate::update::tests::sign;
        let body = String::from_utf8(index).unwrap();
        let (_, body) = body.split_once('\n').unwrap();
        let paused = sign(&format!("{body}paused = yes\n"), &test_key());
        std::fs::write(&index_file, paused).unwrap();
        assert!(verify("0.1.0-beta.12").is_err());
    }

    #[test]
    fn downloads_do_not_follow_the_curl_settings_of_the_user() {
        const URL: &str = "TE_PLUGIN_TEST_CURL_URL";
        if let Ok(url) = std::env::var(URL) {
            let policy = FetchPolicy {
                allow_loopback_http: true,
                github_api_base: None,
            };
            let bytes = fetch::download_bytes(&url, None, &policy).unwrap();
            assert_eq!(bytes, b"contents");
            return;
        }
        let routes = HashMap::from([("/file".to_owned(), b"contents".to_vec())]);
        let (base, _routes, _requested) = start_logged_http(routes);
        let home = temp::PrivateDir::new("te-plugin-curlrc").unwrap();
        let nowhere = "proxy = \"http://127.0.0.1:1\"\nnoproxy = \"\"\n";
        std::fs::write(home.path().join(".curlrc"), nowhere).unwrap();
        // In a process of its own: the environment belongs to all tests.
        let name = "tests::downloads_do_not_follow_the_curl_settings_of_the_user";
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name])
            .env("CURL_HOME", home.path())
            .env(URL, format!("{base}/file"))
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "{said}");
        assert!(said.contains("1 passed"), "{said}");
    }

    #[test]
    fn a_missing_official_catalog_is_explained() {
        let curl = "無法下載：curl: (22) The requested URL returned error: 404".to_owned();
        assert!(describe_catalog_error(curl.clone(), true).contains("還沒發布"));
        assert_eq!(describe_catalog_error(curl.clone(), false), curl);
        let offline = "無法下載：curl: (6) Could not resolve host".to_owned();
        assert_eq!(describe_catalog_error(offline.clone(), true), offline);
    }
}
