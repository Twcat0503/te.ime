//! Reading a password or secret without showing it. From a pipe or a file, a line is read as
//! is, so scripts can set up a device.

use std::io::{self, BufRead, IsTerminal, Write};

pub fn hidden(prompt: &str) -> io::Result<String> {
    let mut stderr = io::stderr();
    write!(stderr, "{prompt}")?;
    stderr.flush()?;
    let terminal = io::stdin().is_terminal();
    let echo = if terminal { Echo::off() } else { None };
    let mut line = String::new();
    let read = io::stdin().lock().read_line(&mut line);
    drop(echo);
    if terminal {
        writeln!(stderr)?;
    }
    if read? == 0 {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "沒有輸入"));
    }
    // Windows PowerShell starts what it pipes with a byte order mark; no password does.
    let line = line.strip_prefix('\u{feff}').unwrap_or(&line);
    Ok(line.trim_end_matches(['\r', '\n']).to_owned())
}

/// Reads one secret line from stdin without printing an interactive prompt (used with
/// `--stdin-secrets` by settings GUI subprocesses).
pub fn stdin_line() -> io::Result<String> {
    let mut line = String::new();
    if io::stdin().lock().read_line(&mut line)? == 0 {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "沒有輸入"));
    }
    let line = line.strip_prefix('\u{feff}').unwrap_or(&line);
    Ok(line.trim_end_matches(['\r', '\n']).to_owned())
}

/// Echo turned off while alive.
struct Echo {
    #[cfg(windows)]
    restore: (
        windows::Win32::Foundation::HANDLE,
        windows::Win32::System::Console::CONSOLE_MODE,
    ),
}

#[cfg(windows)]
impl Echo {
    fn off() -> Option<Echo> {
        use windows::Win32::System::Console::{
            CONSOLE_MODE, ENABLE_ECHO_INPUT, GetConsoleMode, GetStdHandle, STD_INPUT_HANDLE,
            SetConsoleMode,
        };
        // SAFETY: the process's own standard input handle and a writable mode.
        unsafe {
            let handle = GetStdHandle(STD_INPUT_HANDLE).ok()?;
            let mut mode = CONSOLE_MODE::default();
            GetConsoleMode(handle, &mut mode).ok()?;
            SetConsoleMode(handle, mode & !ENABLE_ECHO_INPUT).ok()?;
            Some(Echo {
                restore: (handle, mode),
            })
        }
    }
}

#[cfg(windows)]
impl Drop for Echo {
    fn drop(&mut self) {
        let (handle, mode) = self.restore;
        // SAFETY: the handle and the mode read in `off`.
        let _ = unsafe { windows::Win32::System::Console::SetConsoleMode(handle, mode) };
    }
}

#[cfg(not(windows))]
impl Echo {
    fn off() -> Option<Echo> {
        stty("-echo").then_some(Echo {})
    }
}

#[cfg(not(windows))]
impl Drop for Echo {
    fn drop(&mut self) {
        stty("echo");
    }
}

#[cfg(not(windows))]
fn stty(setting: &str) -> bool {
    std::process::Command::new("stty")
        .arg(setting)
        .stdin(std::process::Stdio::inherit())
        .status()
        .is_ok_and(|status| status.success())
}
