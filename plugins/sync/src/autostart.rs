//! OS-native periodic background sync management for `te-sync` without adding crates:
//! - Windows: Task Scheduler (`schtasks`) running `conhost.exe --headless te-sync.exe now`
//!   so no console window flashes. The logon trigger names the current user: one for any user
//!   needs administrator privilege. A registration trigger repeats too, so sync starts when
//!   enabled instead of at the next logon, like RunAtLoad and the elapsed OnBootSec below.
//! - macOS: LaunchAgent plist (`~/Library/LaunchAgents/io.github.twcat0503.te-ime.sync.plist`).
//! - Linux: systemd user service + timer (`~/.config/systemd/user/te-ime-sync.{service,timer}`).

use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;

#[cfg(windows)]
const WINDOWS_TASK_NAME: &str = r"te.ime\te-sync";
#[cfg(any(target_os = "macos", test))]
const MACOS_LABEL: &str = "io.github.twcat0503.te-ime.sync";
#[cfg(all(unix, not(target_os = "macos")))]
const SYSTEMD_SERVICE: &str = "te-ime-sync.service";
#[cfg(all(unix, not(target_os = "macos")))]
const SYSTEMD_TIMER: &str = "te-ime-sync.timer";

/// Current autostart state reported by `te-sync autostart status` and `te-sync status`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub enabled: bool,
    pub every: Option<u64>,
    pub mechanism: &'static str,
    pub detail: String,
}

/// Optional directory overrides forwarded into the scheduled command line.
#[derive(Debug, Clone, Default)]
pub struct Overrides<'a> {
    pub ime_dir: Option<&'a Path>,
    pub state_dir: Option<&'a Path>,
}

pub fn mechanism() -> &'static str {
    if cfg!(windows) {
        "windows-task-scheduler"
    } else if cfg!(target_os = "macos") {
        "macos-launchd"
    } else {
        "linux-systemd-user"
    }
}

/// The interval in the words the messages use: whole minutes when it divides evenly.
#[cfg(any(windows, unix, test))]
fn every_text(every: u64) -> String {
    if every >= 60 && every.is_multiple_of(60) {
        format!("每 {} 分鐘", every / 60)
    } else {
        format!("每 {every} 秒")
    }
}

/// The message of a schedule that is running, the same on every system.
#[cfg(any(windows, unix, test))]
fn enabled_message(every: u64) -> String {
    format!("已啟用自動同步（{}）", every_text(every))
}

pub fn enable(
    exe: &Path,
    every: u64,
    overrides: &Overrides<'_>,
    state_dir: &Path,
) -> Result<String, String> {
    let _ = state_dir;
    #[cfg(windows)]
    {
        windows_enable(exe, every, overrides, state_dir)
    }
    #[cfg(target_os = "macos")]
    {
        macos_enable(exe, every, overrides)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        linux_enable(exe, every, overrides)
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = (exe, every, overrides);
        Err("這個系統不支援自動同步".to_owned())
    }
}

pub fn disable() -> Result<String, String> {
    #[cfg(windows)]
    {
        windows_disable()
    }
    #[cfg(target_os = "macos")]
    {
        macos_disable()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        linux_disable()
    }
    #[cfg(not(any(windows, unix)))]
    {
        Err("這個系統不支援自動同步".to_owned())
    }
}

pub fn status() -> Status {
    #[cfg(windows)]
    {
        windows_status()
    }
    #[cfg(target_os = "macos")]
    {
        macos_status()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        linux_status()
    }
    #[cfg(not(any(windows, unix)))]
    {
        Status {
            enabled: false,
            every: None,
            mechanism: mechanism(),
            detail: "不支援".to_owned(),
        }
    }
}

fn command_args(overrides: &Overrides<'_>) -> Vec<String> {
    let mut args = Vec::new();
    if let Some(dir) = overrides.ime_dir {
        args.push("--ime-dir".to_owned());
        args.push(dir.to_string_lossy().into_owned());
    }
    if let Some(dir) = overrides.state_dir {
        args.push("--state-dir".to_owned());
        args.push(dir.to_string_lossy().into_owned());
    }
    args.push("now".to_owned());
    args
}

#[cfg(any(windows, test))]
fn xml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(any(windows, test))]
fn quote_windows_arg(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '\t', '"']) {
        return arg.to_owned();
    }
    let mut out = String::from("\"");
    let mut backslashes = 0usize;
    for ch in arg.chars() {
        if ch == '\\' {
            backslashes += 1;
        } else if ch == '"' {
            for _ in 0..backslashes * 2 + 1 {
                out.push('\\');
            }
            out.push('"');
            backslashes = 0;
        } else {
            for _ in 0..backslashes {
                out.push('\\');
            }
            backslashes = 0;
            out.push(ch);
        }
    }
    for _ in 0..backslashes * 2 {
        out.push('\\');
    }
    out.push('"');
    out
}

#[cfg(any(windows, test))]
fn render_windows_task_xml(
    exe: &Path,
    every: u64,
    overrides: &Overrides<'_>,
    user_sid: &str,
) -> String {
    let mut args = vec![
        "--headless".to_owned(),
        quote_windows_arg(&exe.to_string_lossy()),
    ];
    for arg in command_args(overrides) {
        args.push(quote_windows_arg(&arg));
    }
    let joined = xml_escape(&args.join(" "));
    let user = xml_escape(user_sid);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-16\"?>\r\n\
<Task version=\"1.2\" xmlns=\"http://schemas.microsoft.com/windows/2004/02/mit/task\">\r\n\
  <RegistrationInfo>\r\n\
    <Description>Periodic encrypted sync for te.ime settings and user words</Description>\r\n\
  </RegistrationInfo>\r\n\
  <Triggers>\r\n\
    <RegistrationTrigger>\r\n\
      <Repetition>\r\n\
        <Interval>PT{every}S</Interval>\r\n\
        <StopAtDurationEnd>false</StopAtDurationEnd>\r\n\
      </Repetition>\r\n\
      <Enabled>true</Enabled>\r\n\
    </RegistrationTrigger>\r\n\
    <LogonTrigger>\r\n\
      <Repetition>\r\n\
        <Interval>PT{every}S</Interval>\r\n\
        <StopAtDurationEnd>false</StopAtDurationEnd>\r\n\
      </Repetition>\r\n\
      <Enabled>true</Enabled>\r\n\
      <UserId>{user}</UserId>\r\n\
    </LogonTrigger>\r\n\
  </Triggers>\r\n\
  <Principals>\r\n\
    <Principal id=\"Author\">\r\n\
      <LogonType>InteractiveToken</LogonType>\r\n\
      <RunLevel>LeastPrivilege</RunLevel>\r\n\
    </Principal>\r\n\
  </Principals>\r\n\
  <Settings>\r\n\
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>\r\n\
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>\r\n\
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>\r\n\
    <AllowHardTerminate>true</AllowHardTerminate>\r\n\
    <StartWhenAvailable>true</StartWhenAvailable>\r\n\
    <RunOnlyIfNetworkAvailable>false</RunOnlyIfNetworkAvailable>\r\n\
    <Enabled>true</Enabled>\r\n\
    <Hidden>true</Hidden>\r\n\
    <ExecutionTimeLimit>PT5M</ExecutionTimeLimit>\r\n\
  </Settings>\r\n\
  <Actions Context=\"Author\">\r\n\
    <Exec>\r\n\
      <Command>C:\\Windows\\System32\\conhost.exe</Command>\r\n\
      <Arguments>{joined}</Arguments>\r\n\
    </Exec>\r\n\
  </Actions>\r\n\
</Task>\r\n"
    )
}

#[cfg(any(windows, test))]
fn parse_windows_interval(xml: &str) -> Option<u64> {
    let start = xml.find("<Interval>")? + "<Interval>".len();
    let end = xml[start..].find("</Interval>")?;
    parse_iso_duration(&xml[start..start + end])
}

#[cfg(any(windows, test))]
fn parse_iso_duration(text: &str) -> Option<u64> {
    let body = text.trim().strip_prefix("PT")?;
    let mut total = 0u64;
    let mut num = String::new();
    for ch in body.chars() {
        if ch.is_ascii_digit() {
            num.push(ch);
            continue;
        }
        let value: u64 = num.parse().ok()?;
        num.clear();
        let mult = match ch {
            'H' => 3600,
            'M' => 60,
            'S' => 1,
            _ => return None,
        };
        total = total.checked_add(value.checked_mul(mult)?)?;
    }
    (num.is_empty() && total > 0).then_some(total)
}

#[cfg(any(target_os = "macos", test))]
fn render_macos_plist(exe: &Path, every: u64, overrides: &Overrides<'_>) -> String {
    let mut items = vec![format!(
        "    <string>{}</string>",
        plist_escape(&exe.to_string_lossy())
    )];
    for arg in command_args(overrides) {
        items.push(format!("    <string>{}</string>", plist_escape(&arg)));
    }
    let args = items.join("\n");
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n\
<dict>\n\
  <key>Label</key>\n\
  <string>{MACOS_LABEL}</string>\n\
  <key>ProgramArguments</key>\n\
  <array>\n\
{args}\n\
  </array>\n\
  <key>RunAtLoad</key>\n\
  <true/>\n\
  <key>StartInterval</key>\n\
  <integer>{every}</integer>\n\
  <key>ProcessType</key>\n\
  <string>Background</string>\n\
</dict>\n\
</plist>\n"
    )
}

#[cfg(any(target_os = "macos", test))]
fn plist_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(any(target_os = "macos", test))]
fn parse_macos_interval(plist: &str) -> Option<u64> {
    let key = plist.find("<key>StartInterval</key>")?;
    let after = &plist[key..];
    let start = after.find("<integer>")? + "<integer>".len();
    let end = after[start..].find("</integer>")?;
    after[start..start + end].trim().parse().ok()
}

#[cfg(any(all(unix, not(target_os = "macos")), test))]
fn systemd_quote(arg: &str) -> String {
    let mut out = String::from("\"");
    for ch in arg.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '%' => out.push_str("%%"),
            '\n' | '\r' => out.push(' '),
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}

#[cfg(any(all(unix, not(target_os = "macos")), test))]
fn render_linux_systemd_units(
    exe: &Path,
    every: u64,
    overrides: &Overrides<'_>,
) -> (String, String) {
    let mut exec = vec![systemd_quote(&exe.to_string_lossy())];
    for arg in command_args(overrides) {
        exec.push(systemd_quote(&arg));
    }
    let service = format!(
        "[Unit]\n\
Description=te.ime cross-device sync\n\
\n\
[Service]\n\
Type=oneshot\n\
ExecStart={}\n",
        exec.join(" ")
    );
    let timer = format!(
        "[Unit]\n\
Description=Periodic te.ime cross-device sync\n\
\n\
[Timer]\n\
OnBootSec=60s\n\
OnUnitActiveSec={every}s\n\
Persistent=true\n\
\n\
[Install]\n\
WantedBy=timers.target\n"
    );
    (service, timer)
}

#[cfg(any(all(unix, not(target_os = "macos")), test))]
fn parse_systemd_interval(timer: &str) -> Option<u64> {
    for line in timer.lines() {
        if let Some(val) = line.trim().strip_prefix("OnUnitActiveSec=")
            && let Some(secs) = val.trim().strip_suffix('s')
        {
            return secs.parse().ok();
        }
    }
    None
}

#[cfg(windows)]
fn windows_enable(
    exe: &Path,
    every: u64,
    overrides: &Overrides<'_>,
    state_dir: &Path,
) -> Result<String, String> {
    use std::process::Command;

    std::fs::create_dir_all(state_dir).map_err(|e| format!("無法建立同步設定資料夾：{e}"))?;
    let user = current_user_sid().map_err(|e| format!("無法取得目前的使用者：{e}"))?;
    let xml = render_windows_task_xml(exe, every, overrides, &user);
    let mut utf16 = Vec::with_capacity((xml.len() + 1) * 2);
    utf16.extend_from_slice(&[0xFF, 0xFE]);
    for unit in xml.encode_utf16() {
        utf16.extend_from_slice(&unit.to_le_bytes());
    }
    let xml_path = state_dir.join("autostart-task.xml");
    std::fs::write(&xml_path, &utf16).map_err(|e| format!("無法寫入工作排程檔：{e}"))?;
    let output = Command::new("schtasks")
        .args(["/Create", "/TN", WINDOWS_TASK_NAME, "/XML"])
        .arg(&xml_path)
        .arg("/F")
        .output();
    let _ = std::fs::remove_file(&xml_path);
    let output = output.map_err(|e| format!("無法執行 schtasks：{e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("無法建立工作排程：{}", stderr.trim()));
    }
    Ok(enabled_message(every))
}

/// The SID of the account this process runs as. Unlike the account name, it needs no domain
/// and does not change when the account is renamed.
#[cfg(windows)]
fn current_user_sid() -> windows::core::Result<String> {
    use windows::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree};
    use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
    use windows::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows::core::{Error, PWSTR};

    let mut token = HANDLE::default();
    // SAFETY: the pseudo handle of this process; the token is closed below.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }?;
    let mut size = 0u32;
    // SAFETY: no buffer, so the call only reports the size it needs.
    let _ = unsafe { GetTokenInformation(token, TokenUser, None, 0, &mut size) };
    // TOKEN_USER holds a pointer, so the buffer needs the alignment of one.
    let mut buffer = vec![0usize; (size as usize).div_ceil(size_of::<usize>())];
    // SAFETY: the buffer is writable for at least `size` bytes.
    let queried = unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            size,
            &mut size,
        )
    };
    // SAFETY: opened above and not used after this.
    let _ = unsafe { CloseHandle(token) };
    queried?;
    if (size as usize) < size_of::<TOKEN_USER>() {
        return Err(Error::empty());
    }
    // SAFETY: the query filled an aligned TOKEN_USER, whose SID points into `buffer`.
    let sid = unsafe { (*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid };
    let mut text = PWSTR::null();
    // SAFETY: `sid` is valid while `buffer` lives; `text` is freed below.
    unsafe { ConvertSidToStringSidW(sid, &mut text) }?;
    // SAFETY: a null-terminated string from the call above.
    let result = unsafe { text.to_string() }.map_err(|_| Error::empty());
    // SAFETY: allocated by ConvertSidToStringSidW; freed once.
    unsafe { LocalFree(Some(HLOCAL(text.0.cast()))) };
    result
}

#[cfg(windows)]
fn windows_disable() -> Result<String, String> {
    use std::process::Command;

    let output = Command::new("schtasks")
        .args(["/Delete", "/TN", WINDOWS_TASK_NAME, "/F"])
        .output()
        .map_err(|e| format!("無法執行 schtasks：{e}"))?;
    if output.status.success() {
        return Ok("已停用自動同步".to_owned());
    }
    if !windows_status().enabled {
        return Ok("自動同步沒有啟用".to_owned());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    Err(format!("無法移除工作排程：{}", stderr.trim()))
}

#[cfg(windows)]
fn windows_status() -> Status {
    use std::process::Command;

    let output = Command::new("schtasks")
        .args(["/Query", "/TN", WINDOWS_TASK_NAME, "/XML"])
        .output();
    match output {
        Ok(out) if out.status.success() => {
            let xml = decode_xml_bytes(&out.stdout);
            let every = parse_windows_interval(&xml);
            Status {
                enabled: true,
                every,
                mechanism: mechanism(),
                detail: format!("Windows 工作排程「{WINDOWS_TASK_NAME}」"),
            }
        }
        _ => Status {
            enabled: false,
            every: None,
            mechanism: mechanism(),
            detail: "未啟用".to_owned(),
        },
    }
}

#[cfg(windows)]
fn decode_xml_bytes(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let (pairs, _) = bytes[2..].as_chunks::<2>();
        let units: Vec<u16> = pairs.iter().map(|&pair| u16::from_le_bytes(pair)).collect();
        return String::from_utf16_lossy(&units);
    }
    String::from_utf8_lossy(bytes).into_owned()
}

#[cfg(target_os = "macos")]
fn macos_plist_path() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| "找不到 HOME 目錄".to_owned())?;
    Ok(home
        .join("Library")
        .join("LaunchAgents")
        .join(format!("{MACOS_LABEL}.plist")))
}

#[cfg(target_os = "macos")]
fn macos_uid() -> Option<String> {
    let output = std::process::Command::new("id").arg("-u").output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        .filter(|s| !s.is_empty())
}

#[cfg(target_os = "macos")]
fn macos_enable(exe: &Path, every: u64, overrides: &Overrides<'_>) -> Result<String, String> {
    use std::process::Command;

    let path = macos_plist_path()?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("無法建立 LaunchAgents 目錄：{e}"))?;
    }
    let plist = render_macos_plist(exe, every, overrides);
    let tmp = path.with_extension("plist.new");
    std::fs::write(&tmp, plist).map_err(|e| format!("無法寫入 LaunchAgent：{e}"))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("無法更新 LaunchAgent：{e}"))?;
    if let Some(uid) = macos_uid() {
        let domain = format!("gui/{uid}");
        let _ = Command::new("launchctl")
            .args(["bootout", &domain])
            .arg(&path)
            .output();
        let boot = Command::new("launchctl")
            .args(["bootstrap", &domain])
            .arg(&path)
            .output();
        if boot.is_ok_and(|o| o.status.success()) {
            return Ok(enabled_message(every));
        }
    }
    Ok(format!("{}，重新登入後生效", enabled_message(every)))
}

#[cfg(target_os = "macos")]
fn macos_disable() -> Result<String, String> {
    use std::process::Command;

    let path = macos_plist_path()?;
    if let Some(uid) = macos_uid() {
        let domain = format!("gui/{uid}");
        let _ = Command::new("launchctl")
            .args(["bootout", &domain])
            .arg(&path)
            .output();
    }
    match std::fs::remove_file(&path) {
        Ok(()) => Ok("已停用自動同步".to_owned()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Ok("自動同步沒有啟用".to_owned())
        }
        Err(error) => Err(format!("無法移除 LaunchAgent：{error}")),
    }
}

#[cfg(target_os = "macos")]
fn macos_status() -> Status {
    let Ok(path) = macos_plist_path() else {
        return Status {
            enabled: false,
            every: None,
            mechanism: mechanism(),
            detail: "未啟用".to_owned(),
        };
    };
    match std::fs::read_to_string(&path) {
        Ok(text) => Status {
            enabled: true,
            every: parse_macos_interval(&text),
            mechanism: mechanism(),
            detail: path.display().to_string(),
        },
        Err(_) => Status {
            enabled: false,
            every: None,
            mechanism: mechanism(),
            detail: "未啟用".to_owned(),
        },
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn linux_systemd_dir() -> Result<PathBuf, String> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .map(|h| h.join(".config"))
        })
        .ok_or_else(|| "找不到設定目錄（XDG_CONFIG_HOME／HOME）".to_owned())?;
    Ok(base.join("systemd").join("user"))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn linux_enable(exe: &Path, every: u64, overrides: &Overrides<'_>) -> Result<String, String> {
    use std::process::Command;

    let dir = linux_systemd_dir()?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("無法建立 systemd user 目錄：{e}"))?;
    let (service, timer) = render_linux_systemd_units(exe, every, overrides);
    std::fs::write(dir.join(SYSTEMD_SERVICE), service)
        .map_err(|e| format!("無法寫入 {SYSTEMD_SERVICE}：{e}"))?;
    std::fs::write(dir.join(SYSTEMD_TIMER), timer)
        .map_err(|e| format!("無法寫入 {SYSTEMD_TIMER}：{e}"))?;
    let _ = Command::new("systemctl")
        .args(["--user", "daemon-reload"])
        .output();
    let enabled = Command::new("systemctl")
        .args(["--user", "enable", "--now", SYSTEMD_TIMER])
        .output();
    if enabled.is_ok_and(|o| o.status.success()) {
        return Ok(enabled_message(every));
    }
    Ok(format!(
        "已寫入自動同步的設定，請在桌面工作階段執行 systemctl --user enable --now {SYSTEMD_TIMER}"
    ))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn linux_disable() -> Result<String, String> {
    use std::process::Command;

    let dir = linux_systemd_dir()?;
    let _ = Command::new("systemctl")
        .args(["--user", "disable", "--now", SYSTEMD_TIMER])
        .output();
    let mut removed = false;
    for name in [SYSTEMD_TIMER, SYSTEMD_SERVICE] {
        match std::fs::remove_file(dir.join(name)) {
            Ok(()) => removed = true,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("無法移除 {name}：{error}")),
        }
    }
    let _ = Command::new("systemctl")
        .args(["--user", "daemon-reload"])
        .output();
    if removed {
        Ok("已停用自動同步".to_owned())
    } else {
        Ok("自動同步沒有啟用".to_owned())
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn linux_status() -> Status {
    let Ok(dir) = linux_systemd_dir() else {
        return Status {
            enabled: false,
            every: None,
            mechanism: mechanism(),
            detail: "未啟用".to_owned(),
        };
    };
    let timer_path = dir.join(SYSTEMD_TIMER);
    match std::fs::read_to_string(&timer_path) {
        Ok(text) => Status {
            enabled: true,
            every: parse_systemd_interval(&text),
            mechanism: mechanism(),
            detail: timer_path.display().to_string(),
        },
        Err(_) => Status {
            enabled: false,
            every: None,
            mechanism: mechanism(),
            detail: "未啟用".to_owned(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn windows_task_xml_escapes_and_parses_interval() {
        let exe = PathBuf::from(r"C:\Program Files\te.ime\plugins\sync\te-sync.exe");
        let ime = PathBuf::from(r"C:\Users\A & B\te.ime");
        let xml = render_windows_task_xml(
            &exe,
            180,
            &Overrides {
                ime_dir: Some(&ime),
                state_dir: None,
            },
            "S-1-5-21-1-2-3-1001",
        );
        assert!(xml.contains("<Command>C:\\Windows\\System32\\conhost.exe</Command>"));
        assert!(xml.contains("--headless"));
        assert!(xml.contains("A &amp; B"));
        assert_eq!(parse_windows_interval(&xml), Some(180));
        assert_eq!(parse_iso_duration("PT5M"), Some(300));
        assert_eq!(parse_iso_duration("PT1H30S"), Some(3630));
        assert_eq!(parse_iso_duration("P1D"), None);
    }

    /// Without a user the logon trigger means any user's logon, which only an administrator
    /// may register (docs/issues/0019-windows-background-sync-schedule-denied.md).
    #[test]
    fn windows_task_logon_trigger_names_the_user() {
        let sid = "S-1-5-21-1-2-3-1001";
        let xml = render_windows_task_xml(
            Path::new(r"C:\te-sync.exe"),
            300,
            &Overrides::default(),
            sid,
        );
        let start = xml.find("<LogonTrigger>").unwrap();
        let end = xml.find("</LogonTrigger>").unwrap();
        let trigger = &xml[start..end];
        let user = trigger.find(&format!("<UserId>{sid}</UserId>")).unwrap();
        // The task schema fixes the order: the base trigger's elements come first.
        assert!(trigger.find("</Repetition>").unwrap() < user);
        assert!(trigger.find("<Enabled>").unwrap() < user);
    }

    /// The logon trigger alone left sync off until the next logon
    /// (docs/issues/0019-windows-background-sync-schedule-denied.md).
    #[test]
    fn windows_task_starts_repeating_when_registered() {
        let xml = render_windows_task_xml(
            Path::new(r"C:\te-sync.exe"),
            240,
            &Overrides::default(),
            "S-1-5-21-1-2-3-1001",
        );
        let start = xml.find("<RegistrationTrigger>").unwrap();
        let end = xml.find("</RegistrationTrigger>").unwrap();
        let trigger = &xml[start..end];
        assert_eq!(parse_windows_interval(trigger), Some(240));
        assert!(trigger.contains("<StopAtDurationEnd>false</StopAtDurationEnd>"));
        assert!(trigger.contains("<Enabled>true</Enabled>"));
        assert!(!trigger.contains("<UserId>"));
        assert!(end < xml.find("<LogonTrigger>").unwrap());
    }

    #[cfg(windows)]
    #[test]
    fn current_user_sid_is_a_user_account() {
        let sid = current_user_sid().unwrap();
        assert!(sid.starts_with("S-1-"));
        assert!(
            sid.split('-')
                .skip(1)
                .all(|part| part.parse::<u64>().is_ok())
        );
    }

    #[test]
    fn macos_plist_renders_and_parses_interval() {
        let exe =
            PathBuf::from("/Users/test/Library/Application Support/te.ime/plugins/sync/te-sync");
        let plist = render_macos_plist(&exe, 600, &Overrides::default());
        assert!(plist.contains(MACOS_LABEL));
        assert!(plist.contains("<string>now</string>"));
        assert_eq!(parse_macos_interval(&plist), Some(600));
    }

    #[test]
    fn linux_systemd_units_render_and_parse_interval() {
        let exe = PathBuf::from("/home/user/.config/te.ime/plugins/sync/te-sync");
        let state = PathBuf::from("/tmp/100% safe");
        let (service, timer) = render_linux_systemd_units(
            &exe,
            90,
            &Overrides {
                ime_dir: None,
                state_dir: Some(&state),
            },
        );
        assert!(service.contains("ExecStart="));
        assert!(service.contains("100%% safe"));
        assert!(service.contains("\"now\""));
        assert_eq!(parse_systemd_interval(&timer), Some(90));
    }

    #[test]
    fn the_interval_is_said_in_minutes_when_it_divides_evenly() {
        assert_eq!(enabled_message(300), "已啟用自動同步（每 5 分鐘）");
        assert_eq!(enabled_message(60), "已啟用自動同步（每 1 分鐘）");
        assert_eq!(enabled_message(90), "已啟用自動同步（每 90 秒）");
        assert_eq!(enabled_message(30), "已啟用自動同步（每 30 秒）");
    }
}
