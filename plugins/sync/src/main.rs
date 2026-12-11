//! te-sync, the sync plugin of te.ime (docs/adr/0024-extensions-and-sync.md,
//! docs/adr/0028-sync-plugin.md): keeps the settings, custom words and learned words of the
//! user's devices alike through a folder or a hub, encrypted with a password only the devices
//! know. te.ime itself never runs it.

mod crypto;
mod http;
mod hub;
mod prompt;
mod snapshot;
mod state;
mod store;
mod sync;

use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use te_core::settings::{self, FILE_NAME};
use te_core::{Platform, Settings};

use crate::crypto::Kdf;
use crate::state::{Backend, State};
use crate::sync::{Paths, Report};

/// The plugin's ID: `disabled_plugins = sync` in the settings turns it off.
const PLUGIN_ID: &str = "sync";
const MIN_PASSWORD_CHARS: usize = 8;
const DEFAULT_EVERY: u64 = 300;
const MIN_EVERY: u64 = 30;
const DEFAULT_LISTEN: &str = "127.0.0.1:7651";

const USAGE: &str = "te-sync：在多台裝置之間同步 te.ime 的設定、使用者詞庫與記住的詞（端對端加密）

用法：
  te-sync setup folder <資料夾>   用雲端硬碟等會自動同步的資料夾
  te-sync setup hub <網址>        用自架的 hub（te-sync hub serve）或 Cloudflare Worker
  te-sync now                     立即同步一次
  te-sync watch [--every <秒>]    持續同步，預設每 300 秒
  te-sync status                  顯示這台裝置的同步設定
  te-sync forget                  刪除這台裝置的同步設定（不影響其他裝置與已同步的資料）
  te-sync hub serve [--listen <位址:埠>] [--data <資料夾>]
                                  執行 hub，預設只聽 127.0.0.1:7651
  te-sync hub secret [--data <資料夾>]
                                  顯示 hub 的密鑰

選項：
  --ime-dir <資料夾>    te.ime 的資料夾（預設是設定檔所在的資料夾）
  --state-dir <資料夾>  這台裝置的同步設定資料夾
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("te-sync：{message}");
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
    words: Vec<String>,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut parsed = Args {
        ime_dir: None,
        state_dir: None,
        every: None,
        listen: None,
        data: None,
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
            "-h" | "--help" => parsed.words = vec!["help".to_owned()],
            option if option.starts_with("--") => return Err(format!("不認得的選項：{option}")),
            word => parsed.words.push(word.to_owned()),
        }
    }
    Ok(parsed)
}

fn run(args: &[String]) -> Result<(), String> {
    let args = parse(args)?;
    let words: Vec<&str> = args.words.iter().map(String::as_str).collect();
    match words.as_slice() {
        [] | ["help"] => {
            print!("{USAGE}");
            Ok(())
        }
        ["setup", "folder", folder] => {
            let folder = PathBuf::from(folder);
            if !folder.is_dir() {
                return Err(format!("資料夾不存在：{}", folder.display()));
            }
            setup(&args, Backend::Folder(folder))
        }
        ["setup", "hub", url] => {
            http::Url::parse(url)?;
            let secret = prompt::hidden("hub 密鑰：").map_err(|e| e.to_string())?;
            if !http::valid_secret(&secret) {
                return Err("hub 密鑰不正確".to_owned());
            }
            setup(
                &args,
                Backend::Hub {
                    url: (*url).to_owned(),
                    secret,
                },
            )
        }
        ["now"] => {
            let (paths, mut state) = load(&args)?;
            let report = sync::sync_once(&paths, &mut state)?;
            println!("{}", describe(&report));
            Ok(())
        }
        ["watch"] => {
            let every = args.every.unwrap_or(DEFAULT_EVERY).max(MIN_EVERY);
            let (paths, mut state) = load(&args)?;
            println!("每 {every} 秒同步一次，按 Ctrl+C 結束。");
            loop {
                if disabled(&paths.ime) {
                    println!("同步外掛在設定中已關閉，暫停同步。");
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
        ["forget"] => {
            let state_dir = state_dir(&args)?;
            match std::fs::remove_file(State::path(&state_dir)) {
                Ok(()) => println!("已刪除這台裝置的同步設定。"),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    println!("這台裝置沒有同步設定。");
                }
                Err(error) => return Err(error.to_string()),
            }
            Ok(())
        }
        ["hub", "serve"] => {
            let data = hub_dir(&args)?;
            let (secret, made) = hub::secret(&data).map_err(|e| e.to_string())?;
            let listen = args.listen.as_deref().unwrap_or(DEFAULT_LISTEN);
            let listener =
                TcpListener::bind(listen).map_err(|e| format!("無法聽 {listen}：{e}"))?;
            println!(
                "hub 在 http://{} 等待連線，資料在 {}",
                listener.local_addr().map_err(|e| e.to_string())?,
                data.display()
            );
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
        _ => Err(format!("不認得的指令。\n\n{USAGE}")),
    }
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
        .ok_or_else(|| "找不到存放同步設定的資料夾，請用 --state-dir 指定".to_owned())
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

fn load(args: &Args) -> Result<(Paths, State), String> {
    let paths = paths(args)?;
    if disabled(&paths.ime) {
        return Err("同步外掛在 te.ime 設定中已關閉（disabled_plugins）".to_owned());
    }
    let state = State::load(&paths.state)
        .map_err(|e| e.to_string())?
        .ok_or("這台裝置還沒設定同步：請先執行 te-sync setup")?;
    Ok((paths, state))
}

fn setup(args: &Args, backend: Backend) -> Result<(), String> {
    let paths = paths(args)?;
    let joining = sync::group_exists(&paths, &backend)?;
    let password = prompt::hidden("同步密碼：").map_err(|e| e.to_string())?;
    if !joining {
        if password.chars().count() < MIN_PASSWORD_CHARS {
            return Err(format!("密碼至少要 {MIN_PASSWORD_CHARS} 個字"));
        }
        let again = prompt::hidden("再輸入一次同步密碼：").map_err(|e| e.to_string())?;
        if again != password {
            return Err("兩次輸入的密碼不同".to_owned());
        }
    }
    println!("正在產生金鑰……");
    let (mut state, made) = sync::setup(&paths, backend, &password, Kdf::DEFAULT)?;
    if made {
        println!("已建立新的同步群組。其他裝置用同一個資料夾或 hub 與同一個密碼加入。");
    } else {
        println!("已加入同步群組。");
    }
    let report = sync::sync_once(&paths, &mut state)?;
    println!("{}", describe(&report));
    Ok(())
}

fn status(args: &Args) -> Result<(), String> {
    let paths = paths(args)?;
    let Some(state) = State::load(&paths.state).map_err(|e| e.to_string())? else {
        println!("這台裝置還沒設定同步。");
        return Ok(());
    };
    println!("裝置：{}", state.device);
    match &state.backend {
        Backend::Folder(folder) => println!("同步資料夾：{}", folder.display()),
        Backend::Hub { url, .. } => println!("hub：{url}"),
    }
    println!("te.ime 資料夾：{}", paths.ime.display());
    if state.last_sync == 0 {
        println!("還沒同步過。");
    } else {
        let minutes = sync::now_seconds().saturating_sub(state.last_sync) / 60;
        println!("上次同步：{minutes} 分鐘前");
    }
    if disabled(&paths.ime) {
        println!("同步外掛在 te.ime 設定中已關閉。");
    }
    Ok(())
}

fn describe(report: &Report) -> String {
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
        parts.push(format!(
            "{} 份資料無法讀取（密碼不同或格式較新）",
            report.skipped
        ));
    }
    parts.join("，")
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(parse(&["--every".to_owned()]).is_err());
        assert!(parse(&["--every".to_owned(), "x".to_owned()]).is_err());
        assert!(parse(&["--what".to_owned()]).is_err());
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
    fn reports_say_what_changed() {
        let report = Report {
            devices: 2,
            words: 3,
            files: vec!["settings.ini".to_owned()],
            ..Report::default()
        };
        assert_eq!(
            describe(&report),
            "已同步：讀到 2 台其他裝置，加入 3 個記住的詞，更新 settings.ini"
        );
    }
}
