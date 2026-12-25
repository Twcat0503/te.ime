//! The task that lets te.ime look for updates in the background
//! (docs/adr/0051-automatic-updates.md). It belongs to the user who chose it and needs no
//! administrator; te-plugin decides whether a run checks at all.

#[cfg(windows)]
pub use windows_task::{ensure, remove};

/// The argument that makes te-settings.exe check in the background instead of opening the window.
pub const FLAG: &str = "--background-update";

/// `install.ps1 -Uninstall` removes every task in this folder whose name starts like this. The
/// rest is the account: the folder is shared by all of them.
const NAME_PREFIX: &str = r"te.ime\update-";

fn task_name(user: &str) -> String {
    format!("{NAME_PREFIX}{user}")
}

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn command(program: &str) -> String {
    format!("<Command>{}</Command>", xml_escape(program))
}

/// Runs every four hours, as a computer that is off at a fixed time would never check; te-plugin
/// lets one of them a day through. The logon trigger names the user, as one for any user needs
/// an administrator. The first trigger is for the time until the next logon. The time limit is
/// longer than a notification stays (`notice.rs`).
fn task_xml(program: &str, user: &str) -> String {
    let command = command(program);
    let repetition = "<Repetition><Interval>PT4H</Interval>\
         <StopAtDurationEnd>false</StopAtDurationEnd></Repetition>";
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>Looks for new versions of te.ime and its plugins</Description>
  </RegistrationInfo>
  <Triggers>
    <RegistrationTrigger>{repetition}<Enabled>true</Enabled><Delay>PT1H</Delay></RegistrationTrigger>
    <LogonTrigger>{repetition}<Enabled>true</Enabled><UserId>{user}</UserId><Delay>PT5M</Delay></LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <UserId>{user}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>LeastPrivilege</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <StartWhenAvailable>true</StartWhenAvailable>
    <RunOnlyIfNetworkAvailable>true</RunOnlyIfNetworkAvailable>
    <Enabled>true</Enabled>
    <ExecutionTimeLimit>PT5H</ExecutionTimeLimit>
  </Settings>
  <Actions Context="Author">
    <Exec>{command}<Arguments>{FLAG}</Arguments></Exec>
  </Actions>
</Task>
"#
    )
}

#[cfg(windows)]
mod windows_task {
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    use std::process::{Command, Output, Stdio};

    use windows::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree};
    use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
    use windows::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
    use windows::Win32::System::Threading::{
        CREATE_NO_WINDOW, GetCurrentProcess, OpenProcessToken,
    };
    use windows::core::{Error, PWSTR};

    use super::{command, task_name, task_xml};
    use crate::update_install;

    /// Creates the task, or changes one that starts another program.
    pub fn ensure() -> Result<(), String> {
        let program = std::env::current_exe().map_err(|error| error.to_string())?;
        ensure_for(&program, &task_name(&user()?))
    }

    /// Removes the task if there is one.
    pub fn remove() -> Result<(), String> {
        remove_named(&task_name(&user()?))
    }

    fn user() -> Result<String, String> {
        current_user_sid().map_err(|error| format!("無法取得目前的使用者：{error}"))
    }

    pub(super) fn ensure_for(program: &Path, name: &str) -> Result<(), String> {
        let program = program.to_str().ok_or("程式的路徑不正確")?;
        if query(name)?.is_some_and(|xml| xml.contains(&command(program))) {
            return Ok(());
        }
        let xml: Vec<u8> = std::iter::once(0xFEFF)
            .chain(task_xml(program, &user()?).encode_utf16())
            .flat_map(u16::to_le_bytes)
            .collect();
        let file = std::env::temp_dir().join(format!("te-ime-task-{}.xml", std::process::id()));
        std::fs::write(&file, xml).map_err(|error| format!("無法建立工作排程：{error}"))?;
        let created = schtasks(&[
            "/Create",
            "/F",
            "/TN",
            name,
            "/XML",
            &file.to_string_lossy(),
        ]);
        let _ = std::fs::remove_file(&file);
        succeeded(&created?, "無法建立工作排程")
    }

    pub(super) fn remove_named(name: &str) -> Result<(), String> {
        if query(name)?.is_none() {
            return Ok(());
        }
        succeeded(
            &schtasks(&["/Delete", "/F", "/TN", name])?,
            "無法移除工作排程",
        )
    }

    /// The definition of the task; `None` when there is no such task.
    pub(super) fn query(name: &str) -> Result<Option<String>, String> {
        let output = schtasks(&["/Query", "/XML", "/TN", name])?;
        // The names this looks for are ASCII, whatever the code page of the rest.
        Ok(output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).into_owned()))
    }

    fn succeeded(output: &Output, failure: &str) -> Result<(), String> {
        if output.status.success() {
            return Ok(());
        }
        let code = output.status.code().unwrap_or(-1);
        Err(format!("{failure}（結束碼 {code}）"))
    }

    fn schtasks(arguments: &[&str]) -> Result<Output, String> {
        Command::new(update_install::system_folder()?.join("schtasks.exe"))
            .creation_flags(CREATE_NO_WINDOW.0)
            .args(arguments)
            .stdin(Stdio::null())
            .output()
            .map_err(|error| format!("無法執行 schtasks：{error}"))
    }

    /// The SID of the account this process runs as. Unlike the account name, it needs no domain
    /// and does not change when the account is renamed.
    pub(super) fn current_user_sid() -> windows::core::Result<String> {
        let mut token = HANDLE::default();
        // SAFETY: the pseudo handle of this process; the token is closed below.
        unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }?;
        let mut size = 0u32;
        // SAFETY: no buffer, so the call only reports the size it needs.
        let _ = unsafe { GetTokenInformation(token, TokenUser, None, 0, &mut size) };
        // TOKEN_USER holds a pointer, so the buffer needs the alignment of one.
        let mut buffer = vec![0usize; (size as usize).div_ceil(size_of::<usize>())];
        let data = Some(buffer.as_mut_ptr().cast());
        // SAFETY: the buffer is writable for at least `size` bytes.
        let queried = unsafe { GetTokenInformation(token, TokenUser, data, size, &mut size) };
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_task_runs_this_program_for_this_user_only() {
        let xml = task_xml(r"C:\Program Files\R&D\te-settings.exe", "S-1-5-21-1");
        assert!(xml.contains(
            r"<Command>C:\Program Files\R&amp;D\te-settings.exe</Command><Arguments>--background-update</Arguments>"
        ));
        assert_eq!(xml.matches("<UserId>S-1-5-21-1</UserId>").count(), 2);
        assert!(xml.contains("LeastPrivilege") && xml.contains("InteractiveToken"));
    }

    /// The system accepts the task, reports it back, and changes one for another program.
    #[cfg(windows)]
    #[test]
    fn a_task_is_created_changed_and_removed() {
        use std::path::Path;
        use windows_task::{current_user_sid, ensure_for, query, remove_named};

        // Not the name of the real task: this account may use te.ime.
        let user = current_user_sid().unwrap();
        let name = format!(r"te.ime\test-{}-{user}", std::process::id());
        remove_named(&name).unwrap();
        for program in [r"C:\te.ime test\first.exe", r"C:\te.ime test\second.exe"] {
            for _ in 0..2 {
                ensure_for(Path::new(program), &name).unwrap();
                let xml = query(&name).unwrap().unwrap();
                assert!(xml.contains(&command(program)), "{xml}");
            }
        }
        remove_named(&name).unwrap();
        assert_eq!(query(&name), Ok(None));
    }
}
