//! te-sync, the sync plugin of te.ime (docs/adr/0024-extensions-and-sync.md,
//! docs/adr/0028-sync-plugin.md): keeps the settings, custom words, custom keymaps and learned
//! words of the user's devices alike through a folder or a hub, encrypted with a password only
//! the devices know. te.ime itself never runs it.

mod acl;
mod autostart;
mod crypto;
#[cfg(test)]
#[path = "../../../core/te-core/tests/damage/mod.rs"]
mod damage;
mod http;
mod hub;
mod prompt;
mod secret;
mod snapshot;
mod state;
mod store;
mod sync;

use std::net::{IpAddr, SocketAddr, TcpListener, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use te_core::settings::{self, FILE_NAME};
use te_core::{Platform, Settings};

use crate::autostart::Overrides;
use crate::crypto::Kdf;
use crate::secret::Purpose;
use crate::state::{Backend, State, SyncOptions, parse_local_settings_spec};
use crate::sync::{Paths, Report};

/// The plugin's ID: `disabled_plugins = sync` in the settings turns it off.
const PLUGIN_ID: &str = "sync";
const MIN_PASSWORD_CHARS: usize = 8;
const DEFAULT_EVERY: u64 = 300;
const MIN_EVERY: u64 = 30;
const DEFAULT_LISTEN: &str = "127.0.0.1:7651";

const USAGE: &str = "te-sync：在多台裝置之間同步 te.ime 的設定、自訂鍵位、自訂詞與記住的詞（端對端加密）

用法：
  te-sync setup folder <資料夾> [--replace] [--stdin-secrets] [--json]
                                  用雲端硬碟等會自動同步的資料夾
  te-sync setup hub <網址> [--replace] [--stdin-secrets] [--json]
                                  用自架的 hub（te-sync hub serve）或 Cloudflare Worker
  te-sync group-exists folder <資料夾> [--json]
  te-sync group-exists hub <網址> [--stdin-secrets] [--json]
                                  檢查目標是否已建立同步群組
  te-sync now [--json]            立即同步一次
  te-sync watch [--every <秒>]    持續同步，預設每 300 秒
  te-sync status [--json]         顯示這台裝置的同步設定與選項
  te-sync config show [--json]    顯示選擇性同步開關與本機保留設定欄位
  te-sync config set [--settings on|off] [--keymaps on|off] [--custom-words on|off] [--learned on|off] [--local-settings <欄位|default|none>] [--json]
                                  修改這台裝置的選擇性同步選項
  te-sync autostart enable [--every <秒>] [--json]
                                  啟用登入後背景定期同步（Windows 排程／macOS LaunchAgent／Linux systemd）
  te-sync autostart disable [--json]
                                  停用登入後背景定期同步
  te-sync autostart status [--json]
                                  查看背景自動同步排程狀態
  te-sync forget [--json]         刪除這台裝置的同步設定（不影響其他裝置與已同步的資料）
  te-sync hub serve [--listen <位址:埠>] [--data <資料夾>]
                                  執行 hub，預設只聽 127.0.0.1:7651
  te-sync hub secret [--data <資料夾>]
                                  顯示 hub 的密鑰

選項：
  --ime-dir <資料夾>    te.ime 的資料夾（預設是設定檔所在的資料夾）
  --state-dir <資料夾>  這台裝置的同步設定資料夾
  --replace             這台裝置已經設定同步時，改用新的設定（保留裝置 ID 與同步選項）
  --stdin-secrets       非互動從標準輸入逐行讀取密碼／hub 密鑰（供設定視窗子行程使用）
  --json                以 JSON 格式輸出
  -V, --version         顯示版本號
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let wants_json = args.iter().any(|arg| arg == "--json");
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            if wants_json {
                println!("{{\"ok\":false,\"error\":{}}}", json_str(&message));
            } else {
                eprintln!("te-sync：{message}");
            }
            ExitCode::FAILURE
        }
    }
}

/// Options and the words left after them.
struct Args {
    ime_dir: Option<PathBuf>,
    state_dir: Option<PathBuf>,
    every: Option<u64>,
    listen: Option<String>,
    data: Option<PathBuf>,
    json: bool,
    stdin_secrets: bool,
    replace: bool,
    opt_settings: Option<bool>,
    opt_keymaps: Option<bool>,
    opt_custom_words: Option<bool>,
    opt_learned: Option<bool>,
    opt_local_settings: Option<String>,
    words: Vec<String>,
}

fn parse_on_off_flag(flag: &str, raw: &str) -> Result<bool, String> {
    let v = raw.trim();
    if v.eq_ignore_ascii_case("on") || v.eq_ignore_ascii_case("true") || v == "1" {
        Ok(true)
    } else if v.eq_ignore_ascii_case("off") || v.eq_ignore_ascii_case("false") || v == "0" {
        Ok(false)
    } else {
        Err(format!("{flag} 只接受 on 或 off：{raw}"))
    }
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut parsed = Args {
        ime_dir: None,
        state_dir: None,
        every: None,
        listen: None,
        data: None,
        json: false,
        stdin_secrets: false,
        replace: false,
        opt_settings: None,
        opt_keymaps: None,
        opt_custom_words: None,
        opt_learned: None,
        opt_local_settings: None,
        words: Vec::new(),
    };
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut value = || {
            args.next()
                .cloned()
                .ok_or_else(|| format!("{arg} 後面要有值"))
        };
        match arg.as_str() {
            "--ime-dir" => parsed.ime_dir = Some(PathBuf::from(value()?)),
            "--state-dir" => parsed.state_dir = Some(PathBuf::from(value()?)),
            "--every" => {
                let every = value()?;
                parsed.every = Some(every.parse().map_err(|_| format!("秒數不正確：{every}"))?);
            }
            "--listen" => parsed.listen = Some(value()?),
            "--data" => parsed.data = Some(PathBuf::from(value()?)),
            "--json" => parsed.json = true,
            "--stdin-secrets" => parsed.stdin_secrets = true,
            "--replace" => parsed.replace = true,
            "--settings" => {
                let raw = value()?;
                parsed.opt_settings = Some(parse_on_off_flag("--settings", &raw)?);
            }
            "--keymaps" => {
                let raw = value()?;
                parsed.opt_keymaps = Some(parse_on_off_flag("--keymaps", &raw)?);
            }
            "--custom-words" => {
                let raw = value()?;
                parsed.opt_custom_words = Some(parse_on_off_flag("--custom-words", &raw)?);
            }
            "--learned" => {
                let raw = value()?;
                parsed.opt_learned = Some(parse_on_off_flag("--learned", &raw)?);
            }
            "--local-settings" => parsed.opt_local_settings = Some(value()?),
            "-V" | "--version" => parsed.words = vec!["version".to_owned()],
            "-h" | "--help" => parsed.words = vec!["help".to_owned()],
            option if option.starts_with("--") => return Err(format!("不認得的選項：{option}")),
            word => parsed.words.push(word.to_owned()),
        }
    }
    Ok(parsed)
}

fn read_secret(args: &Args, prompt_label: &str) -> Result<String, String> {
    if args.stdin_secrets {
        prompt::stdin_line().map_err(|e| e.to_string())
    } else {
        prompt::hidden(prompt_label).map_err(|e| e.to_string())
    }
}

/// The address and secret of a hub. Both are often pasted, with a space or line end around them.
fn hub_address(args: &Args, url: &str) -> Result<(String, String), String> {
    let url = url.trim();
    http::Url::parse(url)?;
    let secret = read_secret(args, "hub 密鑰：")?.trim().to_owned();
    if !http::valid_secret(&secret) {
        return Err(http::BAD_SECRET.to_owned());
    }
    Ok((url.to_owned(), secret))
}

fn run(args: &[String]) -> Result<(), String> {
    let args = parse(args)?;
    let words: Vec<&str> = args.words.iter().map(String::as_str).collect();
    match words.as_slice() {
        [] | ["help"] => {
            print!("{USAGE}");
            Ok(())
        }
        ["version"] => {
            println!("te-sync {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["group-exists", "folder", folder] => {
            let folder = PathBuf::from(folder);
            if !folder.is_dir() {
                return Err(format!("資料夾不存在：{}", folder.display()));
            }
            let paths = paths(&args)?;
            let exists = sync::group_exists(&paths, &Backend::Folder(folder))?;
            if args.json {
                println!("{{\"ok\":true,\"exists\":{exists}}}");
            } else {
                println!(
                    "{}",
                    if exists {
                        "已有同步群組"
                    } else {
                        "尚未建立同步群組"
                    }
                );
            }
            Ok(())
        }
        ["group-exists", "hub", url] => {
            let (url, secret) = hub_address(&args, url)?;
            let paths = paths(&args)?;
            let exists = sync::group_exists(&paths, &Backend::Hub { url, secret })?;
            if args.json {
                println!("{{\"ok\":true,\"exists\":{exists}}}");
            } else {
                println!(
                    "{}",
                    if exists {
                        "已有同步群組"
                    } else {
                        "尚未建立同步群組"
                    }
                );
            }
            Ok(())
        }
        ["setup", "folder", folder] => {
            refuse_to_replace(&args)?;
            let folder = PathBuf::from(folder);
            if !folder.is_dir() {
                return Err(format!("資料夾不存在：{}", folder.display()));
            }
            setup(&args, Backend::Folder(folder))
        }
        ["setup", "hub", url] => {
            refuse_to_replace(&args)?;
            let (url, secret) = hub_address(&args, url)?;
            setup(&args, Backend::Hub { url, secret })
        }
        ["now"] => {
            let (paths, mut state) = load(&args)?;
            let report = sync::sync_once(&paths, &mut state)?;
            if args.json {
                println!("{}", report_json(&report));
            } else {
                println!("{}", describe(&report));
            }
            Ok(())
        }
        ["watch"] => {
            let every = args.every.unwrap_or(DEFAULT_EVERY).max(MIN_EVERY);
            let (paths, mut state) = load(&args)?;
            println!("每 {every} 秒同步一次，按 Ctrl+C 結束");
            loop {
                if disabled(&paths.ime) {
                    println!("同步外掛已停用，暫停同步");
                } else {
                    match sync::sync_once(&paths, &mut state) {
                        Ok(report) => println!("{}", describe(&report)),
                        Err(message) => eprintln!("te-sync：{message}"),
                    }
                }
                std::thread::sleep(Duration::from_secs(every));
            }
        }
        ["status"] => status(&args),
        ["config", "show"] => {
            let (_paths, state) = load_configured_state(&args)?;
            if args.json {
                println!(
                    "{{\"ok\":true,\"options\":{}}}",
                    options_json(&state.options)
                );
            } else {
                print_options(&state.options);
            }
            Ok(())
        }
        ["config", "set"] => {
            let (paths, mut state) = load_configured_state(&args)?;
            if let Some(v) = args.opt_settings {
                state.options.settings = v;
            }
            if let Some(v) = args.opt_keymaps {
                state.options.keymaps = v;
            }
            if let Some(v) = args.opt_custom_words {
                state.options.custom_words = v;
            }
            if let Some(v) = args.opt_learned {
                state.options.learned = v;
            }
            if let Some(spec) = args.opt_local_settings.as_deref() {
                state.options.local_settings = parse_local_settings_spec(spec)?;
            }
            state
                .save(&paths.state)
                .map_err(|e| format!("無法儲存同步設定：{e}"))?;
            if args.json {
                println!(
                    "{{\"ok\":true,\"options\":{}}}",
                    options_json(&state.options)
                );
            } else {
                print_options(&state.options);
            }
            Ok(())
        }
        ["autostart", "enable"] => {
            let every = args.every.unwrap_or(DEFAULT_EVERY).max(MIN_EVERY);
            let state_dir = state_dir(&args)?;
            let exe = std::env::current_exe()
                .map_err(|e| format!("找不到目前的 te-sync 執行檔路徑：{e}"))?;
            let overrides = Overrides {
                ime_dir: args.ime_dir.as_deref(),
                state_dir: args.state_dir.as_deref(),
            };
            let message = autostart::enable(&exe, every, &overrides, &state_dir)?;
            if args.json {
                let st = autostart::status();
                println!(
                    "{{\"ok\":true,\"message\":{},\"autostart\":{}}}",
                    json_str(&message),
                    autostart_json(&st)
                );
            } else {
                println!("{message}");
            }
            Ok(())
        }
        ["autostart", "disable"] => {
            let message = autostart::disable()?;
            if args.json {
                let st = autostart::status();
                println!(
                    "{{\"ok\":true,\"message\":{},\"autostart\":{}}}",
                    json_str(&message),
                    autostart_json(&st)
                );
            } else {
                println!("{message}");
            }
            Ok(())
        }
        ["autostart", "status"] => {
            let st = autostart::status();
            if args.json {
                println!("{}", autostart_json(&st));
            } else if st.enabled {
                match st.every {
                    Some(every) => println!("自動同步：已啟用（每 {every} 秒，{}）", st.detail),
                    None => println!("自動同步：已啟用（{}）", st.detail),
                }
            } else {
                println!("自動同步：未啟用（{}）", st.mechanism);
            }
            Ok(())
        }
        ["forget"] => {
            let state_dir = state_dir(&args)?;
            if let Some(device) = State::peek_device(&state_dir) {
                secret::delete(Purpose::GroupKey, &device);
                secret::delete(Purpose::HubSecret, &device);
            }
            let message = match std::fs::remove_file(State::path(&state_dir)) {
                Ok(()) => "已停止同步",
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    "這台裝置還沒設定同步"
                }
                Err(error) => return Err(error.to_string()),
            };
            if args.json {
                println!("{{\"ok\":true,\"message\":{}}}", json_str(message));
            } else {
                println!("{message}");
            }
            Ok(())
        }
        ["hub", "serve"] => {
            let data = hub_dir(&args)?;
            let (secret, made) = hub::secret(&data).map_err(|e| e.to_string())?;
            let listen = args.listen.as_deref().unwrap_or(DEFAULT_LISTEN);
            let listener = TcpListener::bind(listen).map_err(|e| match e.kind() {
                std::io::ErrorKind::AddrInUse => {
                    format!("{listen} 已經有程式在用：hub 可能已經在執行，或用 --listen 換一個埠")
                }
                _ => format!("無法聽 {listen}：{e}"),
            })?;
            let address = listener.local_addr().map_err(|e| e.to_string())?;
            println!("hub 在 {address} 等待連線，資料在 {}", data.display());
            println!("{}", reach_hint(address, own_address()));
            if made {
                println!(
                    "已建立 hub 密鑰（只顯示這一次，之後用 te-sync hub secret 查看）：\n{secret}"
                );
            }
            hub::serve(listener, &data, &secret).map_err(|e| e.to_string())
        }
        ["hub", "secret"] => {
            let (secret, _) = hub::secret(&hub_dir(&args)?).map_err(|e| e.to_string())?;
            println!("{secret}");
            Ok(())
        }
        _ => Err(format!("不認得的指令\n\n{USAGE}")),
    }
}

/// Where other devices find a hub listening on `listening`.
fn reach_hint(listening: SocketAddr, own: Option<IpAddr>) -> String {
    let port = listening.port();
    if listening.ip().is_loopback() {
        format!("只有這台裝置連得到；要讓其他裝置連線，加上 --listen 0.0.0.0:{port}")
    } else if !listening.ip().is_unspecified() {
        format!("其他裝置的 hub 網址：http://{listening}")
    } else if let Some(own) = own.filter(|ip| http::is_private(*ip) && !ip.is_loopback()) {
        format!("其他裝置的 hub 網址：http://{}", SocketAddr::new(own, port))
    } else {
        format!("其他裝置的 hub 網址：http://<這台裝置的 IP 位址>:{port}")
    }
}

/// This machine's address on the network it uses by default. Connecting a UDP socket only
/// picks the route: nothing is sent.
fn own_address() -> Option<IpAddr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    Some(socket.local_addr().ok()?.ip())
}

fn ime_dir(args: &Args) -> Result<PathBuf, String> {
    args.ime_dir
        .clone()
        .or_else(|| settings::default_path()?.parent().map(Path::to_path_buf))
        .ok_or_else(|| "找不到 te.ime 的資料夾，請用 --ime-dir 指定".to_owned())
}

fn state_dir(args: &Args) -> Result<PathBuf, String> {
    args.state_dir
        .clone()
        .or_else(state::default_dir)
        .ok_or_else(|| "找不到同步設定資料夾，請用 --state-dir 指定".to_owned())
}

fn hub_dir(args: &Args) -> Result<PathBuf, String> {
    match &args.data {
        Some(data) => Ok(data.clone()),
        None => Ok(state_dir(args)?.join("hub")),
    }
}

fn paths(args: &Args) -> Result<Paths, String> {
    Ok(Paths {
        ime: ime_dir(args)?,
        state: state_dir(args)?,
    })
}

/// Whether the user turned the plugin off in te.ime's settings.
fn disabled(ime: &Path) -> bool {
    std::fs::read(ime.join(FILE_NAME)).is_ok_and(|bytes| {
        Settings::parse(&String::from_utf8_lossy(&bytes), Platform::current())
            .settings
            .disabled_plugins
            .iter()
            .any(|id| id == PLUGIN_ID)
    })
}

fn load_configured_state(args: &Args) -> Result<(Paths, State), String> {
    let paths = paths(args)?;
    let state = State::load(&paths.state)
        .map_err(|e| e.to_string())?
        .ok_or("這台裝置還沒設定同步：請先執行 te-sync setup")?;
    Ok((paths, state))
}

fn load(args: &Args) -> Result<(Paths, State), String> {
    let (paths, state) = load_configured_state(args)?;
    if disabled(&paths.ime) {
        return Err("同步外掛已停用（disabled_plugins）".to_owned());
    }
    Ok((paths, state))
}

/// Setting up a device that already syncs throws away its keys, so it has to be asked for.
fn refuse_to_replace(args: &Args) -> Result<(), String> {
    let dir = state_dir(args)?;
    if args.replace {
        return Ok(());
    }
    let current = match State::load(&dir) {
        Ok(None) => return Ok(()),
        Ok(Some(state)) => match state.backend {
            Backend::Folder(folder) => format!("同步資料夾：{}", folder.display()),
            Backend::Hub { url, .. } => format!("hub：{url}"),
        },
        Err(error) => format!("目前的設定無法讀取：{error}"),
    };
    Err(format!(
        "這台裝置已經設定同步（{current}），沒有做任何變更。要改用新的設定，請加上 --replace；要停止同步，請執行 te-sync forget"
    ))
}

fn setup(args: &Args, backend: Backend) -> Result<(), String> {
    let paths = paths(args)?;
    let joining = sync::group_exists(&paths, &backend)?;
    let password = read_secret(args, "同步密碼：")?;
    if !joining {
        if password.chars().count() < MIN_PASSWORD_CHARS {
            return Err(format!("同步密碼至少要 {MIN_PASSWORD_CHARS} 個字"));
        }
        if !args.stdin_secrets {
            let again = prompt::hidden("再輸入一次同步密碼：").map_err(|e| e.to_string())?;
            if again != password {
                return Err("兩次輸入的密碼不同".to_owned());
            }
        }
    }
    if !args.json {
        println!("產生金鑰中…");
    }
    let (mut state, made) = sync::setup(&paths, backend, &password, Kdf::DEFAULT)?;
    let report = sync::sync_once(&paths, &mut state)?;
    if args.json {
        println!(
            "{{\"ok\":true,\"made\":{made},\"secret_storage\":{},\"report\":{}}}",
            json_str(state.secret_storage.id()),
            report_json(&report)
        );
    } else {
        println!(
            "{}",
            if made {
                "已建立同步群組"
            } else {
                "已加入同步群組"
            }
        );
        println!("{}", describe(&report));
        println!("金鑰保存：{}", state.secret_storage.label());
    }
    Ok(())
}

fn print_options(options: &SyncOptions) {
    let on_off = |on: bool| if on { "on" } else { "off" };
    println!("同步設定檔（settings.ini）：{}", on_off(options.settings));
    println!("同步自訂鍵位（keymaps）：{}", on_off(options.keymaps));
    println!("同步自訂詞：{}", on_off(options.custom_words));
    println!("同步記住的詞：{}", on_off(options.learned));
    if options.local_settings.is_empty() {
        println!("保留本機設定欄位：僅 disabled_plugins");
    } else {
        println!(
            "保留本機設定欄位：{}（另有永遠保留的 disabled_plugins）",
            options.local_settings.join(", ")
        );
    }
}

fn status(args: &Args) -> Result<(), String> {
    let paths = paths(args)?;
    let is_disabled = disabled(&paths.ime);
    let auto = autostart::status();
    let Some(state) = State::load(&paths.state).map_err(|e| e.to_string())? else {
        if args.json {
            println!("{}", status_json(None, &paths, is_disabled, &auto));
        } else {
            println!("這台裝置還沒設定同步");
        }
        return Ok(());
    };
    if args.json {
        println!("{}", status_json(Some(&state), &paths, is_disabled, &auto));
        return Ok(());
    }
    println!("裝置：{}", state.device);
    match &state.backend {
        Backend::Folder(folder) => println!("同步資料夾：{}", folder.display()),
        Backend::Hub { url, .. } => println!("hub：{url}"),
    }
    println!("te.ime 資料夾：{}", paths.ime.display());
    println!("金鑰保存：{}", state.secret_storage.label());
    if state.last_sync == 0 {
        println!("還沒同步過");
    } else {
        let minutes = sync::now_seconds().saturating_sub(state.last_sync) / 60;
        println!("上次同步：{minutes} 分鐘前");
    }
    print_options(&state.options);
    if auto.enabled {
        match auto.every {
            Some(every) => println!("自動同步：已啟用（每 {every} 秒，{}）", auto.detail),
            None => println!("自動同步：已啟用（{}）", auto.detail),
        }
    } else {
        println!("自動同步：未啟用");
    }
    if is_disabled {
        println!("同步外掛已停用");
    }
    Ok(())
}

/// The sync windows build this same line from the JSON report, so keep the two alike.
fn describe(report: &Report) -> String {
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

fn json_str(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn options_json(options: &SyncOptions) -> String {
    let local: Vec<String> = options.local_settings.iter().map(|k| json_str(k)).collect();
    format!(
        "{{\"settings\":{},\"keymaps\":{},\"custom_words\":{},\"learned\":{},\"local_settings\":[{}]}}",
        options.settings,
        options.keymaps,
        options.custom_words,
        options.learned,
        local.join(",")
    )
}

fn autostart_json(st: &autostart::Status) -> String {
    let every = st
        .every
        .map_or_else(|| "null".to_owned(), |v| v.to_string());
    format!(
        "{{\"enabled\":{},\"every\":{every},\"mechanism\":{},\"detail\":{}}}",
        st.enabled,
        json_str(st.mechanism),
        json_str(&st.detail)
    )
}

fn report_json(report: &Report) -> String {
    let files: Vec<String> = report.files.iter().map(|f| json_str(f)).collect();
    format!(
        "{{\"ok\":true,\"devices\":{},\"skipped\":{},\"words\":{},\"files\":[{}],\"forgot\":{},\"uploaded\":{}}}",
        report.devices,
        report.skipped,
        report.words,
        files.join(","),
        report.forgot,
        report.uploaded
    )
}

fn status_json(
    state: Option<&State>,
    paths: &Paths,
    is_disabled: bool,
    auto: &autostart::Status,
) -> String {
    let auto_obj = autostart_json(auto);
    let ime = json_str(&paths.ime.to_string_lossy());
    match state {
        None => format!(
            "{{\"ok\":true,\"configured\":false,\"disabled\":{is_disabled},\"ime_dir\":{ime},\"autostart\":{auto_obj}}}"
        ),
        Some(state) => {
            let (backend, target) = match &state.backend {
                Backend::Folder(folder) => ("folder", folder.to_string_lossy().into_owned()),
                Backend::Hub { url, .. } => ("hub", url.clone()),
            };
            format!(
                "{{\"ok\":true,\"configured\":true,\"disabled\":{is_disabled},\"device\":{},\"backend\":{},\"target\":{},\"ime_dir\":{ime},\"last_sync\":{},\"secret_storage\":{},\"options\":{},\"autostart\":{auto_obj}}}",
                json_str(&state.device),
                json_str(backend),
                json_str(&target),
                state.last_sync,
                json_str(state.secret_storage.id()),
                options_json(&state.options)
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::{GroupKey, KEY_LEN, SALT_LEN, TEST_KDF};
    use crate::secret::StorageKind;
    use std::collections::BTreeMap;

    #[test]
    fn options_and_words_are_read() {
        let args: Vec<String> = ["--ime-dir", "a", "watch", "--every", "60"]
            .map(str::to_owned)
            .to_vec();
        let parsed = parse(&args).unwrap();
        assert_eq!(parsed.ime_dir, Some(PathBuf::from("a")));
        assert_eq!(
            (parsed.every, parsed.words.as_slice()),
            (Some(60), ["watch".to_owned()].as_slice())
        );
        let config_args: Vec<String> = [
            "config",
            "set",
            "--settings",
            "off",
            "--keymaps",
            "on",
            "--custom-words",
            "off",
            "--learned",
            "on",
            "--local-settings",
            "font_scale,preset",
            "--stdin-secrets",
            "--json",
        ]
        .map(str::to_owned)
        .to_vec();
        let parsed_cfg = parse(&config_args).unwrap();
        assert!(parsed_cfg.json && parsed_cfg.stdin_secrets);
        assert_eq!(parsed_cfg.opt_settings, Some(false));
        assert_eq!(parsed_cfg.opt_keymaps, Some(true));
        assert_eq!(parsed_cfg.opt_custom_words, Some(false));
        assert_eq!(parsed_cfg.opt_learned, Some(true));
        assert_eq!(
            parsed_cfg.opt_local_settings.as_deref(),
            Some("font_scale,preset")
        );
        assert_eq!(parsed_cfg.words, ["config", "set"]);

        assert_eq!(parse(&["--version".to_owned()]).unwrap().words, ["version"]);
        assert!(parse(&["--settings".to_owned(), "maybe".to_owned()]).is_err());
        assert!(parse(&["--every".to_owned()]).is_err());
        assert!(parse(&["--every".to_owned(), "x".to_owned()]).is_err());
        assert!(parse(&["--what".to_owned()]).is_err());
    }

    #[test]
    fn a_hub_says_how_to_reach_it() {
        let hint = |listening: &str, own: Option<&str>| {
            reach_hint(
                listening.parse().unwrap(),
                own.map(|ip| ip.parse().unwrap()),
            )
        };
        assert!(hint("127.0.0.1:7651", None).contains("--listen 0.0.0.0:7651"));
        assert!(hint("0.0.0.0:7651", Some("192.168.1.10")).ends_with("http://192.168.1.10:7651"));
        assert!(hint("0.0.0.0:7651", Some("8.8.8.8")).contains("<這台裝置的 IP 位址>"));
        assert!(hint("10.0.0.2:80", None).ends_with("http://10.0.0.2:80"));
    }

    #[test]
    fn setting_up_again_needs_replace() {
        let root = std::env::temp_dir().join(format!("te-sync-replace-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let [ime, state, old, new] = ["ime", "state", "old", "new"].map(|name| root.join(name));
        for dir in [&ime, &old, &new] {
            std::fs::create_dir_all(dir).unwrap();
        }
        let paths = Paths {
            ime: ime.clone(),
            state: state.clone(),
        };
        let command = |words: &[&str]| -> Vec<String> {
            let dirs = [&ime, &state].map(|dir| dir.to_str().unwrap());
            [
                "--ime-dir",
                dirs[0],
                "--state-dir",
                dirs[1],
                "--stdin-secrets",
            ]
            .iter()
            .chain(words)
            .map(|word| (*word).to_owned())
            .collect()
        };
        let new_folder = new.to_str().unwrap();
        let allowed = |words: &[&str]| refuse_to_replace(&parse(&command(words)).unwrap());
        assert_eq!(allowed(&["setup", "folder", new_folder]), Ok(()));

        sync::setup(&paths, Backend::Folder(old.clone()), "a password", TEST_KDF).unwrap();
        let file = State::path(&state);
        let configured = std::fs::read(&file).unwrap();
        // Refused before a secret is read, and before the new folder or hub is touched.
        for target in [["folder", new_folder], ["hub", "http://127.0.0.1:9"]] {
            let error = run(&command(&["setup", target[0], target[1]])).unwrap_err();
            assert!(error.contains(old.to_str().unwrap()), "{error}");
            assert!(error.contains("--replace"), "{error}");
        }
        assert_eq!(std::fs::read(&file).unwrap(), configured);
        assert_eq!(std::fs::read_dir(&new).unwrap().count(), 0);
        assert_eq!(
            allowed(&["setup", "folder", new_folder, "--replace"]),
            Ok(())
        );

        // A setup that cannot be read is still the user's.
        std::fs::write(&file, "format = 9\n").unwrap();
        assert!(run(&command(&["setup", "folder", new_folder])).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), b"format = 9\n");

        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_plugin_can_be_turned_off_in_the_settings() {
        let dir = std::env::temp_dir().join(format!("te-sync-disabled-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!disabled(&dir));
        std::fs::write(dir.join(FILE_NAME), "disabled_plugins = places, sync\n").unwrap();
        assert!(disabled(&dir));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn reports_and_json_format_cleanly() {
        let report = Report {
            devices: 2,
            words: 3,
            files: vec![
                "settings.ini".to_owned(),
                "keymaps/my-layout.ini".to_owned(),
            ],
            uploaded: true,
            ..Report::default()
        };
        assert_eq!(
            describe(&report),
            "已同步（其他 2 台裝置）・新增 3 個詞・更新 settings.ini、keymaps/my-layout.ini・已上傳"
        );
        assert_eq!(describe(&Report::default()), "已同步");
        let skipped = Report {
            devices: 1,
            forgot: true,
            skipped: 2,
            ..Report::default()
        };
        assert_eq!(
            describe(&skipped),
            "已同步（其他 1 台裝置）・已清除記住的詞・2 份無法讀取"
        );
        assert_eq!(
            report_json(&report),
            "{\"ok\":true,\"devices\":2,\"skipped\":0,\"words\":3,\"files\":[\"settings.ini\",\"keymaps/my-layout.ini\"],\"forgot\":false,\"uploaded\":true}"
        );
        let state = State {
            device: "0123456789abcdef".to_owned(),
            backend: Backend::Folder(PathBuf::from("C:\\sync")),
            key: GroupKey::from_parts([1; SALT_LEN], TEST_KDF, [2; KEY_LEN]),
            secret_storage: StorageKind::Dpapi,
            options: SyncOptions::default(),
            founder: true,
            files: BTreeMap::new(),
            last_sync: 123,
            uploaded: None,
        };
        let paths = Paths {
            ime: PathBuf::from("C:\\ime"),
            state: PathBuf::from("C:\\state"),
        };
        let auto = autostart::Status {
            enabled: false,
            every: None,
            mechanism: "windows-task-scheduler",
            detail: "未啟用".to_owned(),
        };
        let status = status_json(Some(&state), &paths, false, &auto);
        assert!(status.contains("\"options\":{\"settings\":true,\"keymaps\":true,\"custom_words\":true,\"learned\":true,\"local_settings\":[\"font_scale\",\"preset\",\"punctuation_preset\"]}"));
        assert!(status.contains("\"secret_storage\":\"windows-dpapi\""));
        assert_eq!(json_str("a\"b\\c\n\x01"), "\"a\\\"b\\\\c\\n\\u0001\"");
    }
}
