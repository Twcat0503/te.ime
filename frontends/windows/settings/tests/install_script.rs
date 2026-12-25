//! Runs install.ps1 on folders of the test's own: it installs all files or leaves all as they
//! were, whichever step fails (docs/adr/0051-automatic-updates.md).

#![cfg(windows)]

use std::collections::hash_map::RandomState;
use std::fs::{self, File, OpenOptions};
use std::hash::{BuildHasher, Hasher};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::thread;

const FILES: [&str; 11] = [
    "LICENSE",
    "NOTICE",
    "data\\mcbopomofo\\LICENSE.txt",
    "data\\scowl\\Copyright",
    "data\\bigram\\LICENSE.txt",
    "x64\\teime.dll",
    "x86\\teime.dll",
    "te-settings.exe",
    "te-plugin.exe",
    "install.ps1",
    "uninstall.cmd",
];

const PROGRAMS: [&str; 2] = ["te-settings.exe", "te-plugin.exe"];

/// Writes down what it is asked and fails for the one the test names.
const REGSVR32: &str = "@echo off\r\n\
    setlocal\r\n\
    set \"verb=register\"\r\n\
    set \"dll=%~2\"\r\n\
    if /i \"%~2\"==\"/u\" set \"verb=unregister\"\r\n\
    if /i \"%~2\"==\"/u\" set \"dll=%~3\"\r\n\
    set /p line=<\"%dll%\"\r\n\
    echo %verb% %line%>>\"%~dp0log.txt\"\r\n\
    if \"%verb% %line%\"==\"%TE_TEST_FAIL%\" exit 5\r\n\
    exit 0\r\n";

/// As regsvr32, for a program that is asked for its version.
const PROGRAM: &str = "@echo off\r\n\
    echo %~1>>\"%~dp0%~n0.txt\"\r\n\
    if \"%~n0\"==\"%TE_TEST_FAIL%\" exit 5\r\n\
    if \"%~n0\"==\"te-plugin.exe\" echo te-plugin 9.9.9-test\r\n\
    exit 0\r\n";

const FILE_SHARE_READ: u32 = 1;
const FILE_SHARE_WRITE: u32 = 2;

/// A package beside a `Program Files` of its own.
struct Computer(PathBuf);

impl Computer {
    fn new() -> Self {
        let random = RandomState::new().build_hasher().finish();
        let root = std::env::temp_dir().join(format!("te-install-script {random:016x}"));
        let computer = Self(root);
        for file in FILES {
            write(
                &computer.0.join("package").join(file),
                &format!("new {file}"),
            );
        }
        for arch in ["x64", "x86"] {
            write(&computer.0.join(arch).join("regsvr32.cmd"), REGSVR32);
        }
        for program in PROGRAMS {
            write(&computer.program(program), PROGRAM);
        }
        write(&computer.0.join("package\\install.ps1"), &script());
        computer
    }

    fn with_an_old_version() -> Self {
        let computer = Self::new();
        for file in FILES {
            write(&computer.installed(file), &format!("old {file}"));
        }
        computer
    }

    /// What runs in place of an installed program, whose file is only text here.
    fn program(&self, name: &str) -> PathBuf {
        self.0.join("programs").join(format!("{name}.cmd"))
    }

    fn installed(&self, file: &str) -> PathBuf {
        self.0.join("Program Files\\te.ime").join(file)
    }

    fn update(&self, fail: &str, times: u32) -> Result<(), String> {
        self.update_with(fail, times, |_| {})
    }

    /// Ends with the message of the script when it fails. It gets the environment an installed
    /// te-settings.exe gives it (`clean_command` in update_install.rs), without PATHEXT.
    fn update_with(
        &self,
        fail: &str,
        times: u32,
        change: impl FnOnce(&mut Command),
    ) -> Result<(), String> {
        let windows = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
        let system = windows.join("System32");
        let shell = system.join("WindowsPowerShell\\v1.0");
        let mut command = Command::new(shell.join("powershell.exe"));
        command
            .env_clear()
            .env("SystemRoot", &windows)
            .env("windir", &windows)
            .env("ProgramData", self.0.join("ProgramData"))
            .env("PATH", &system)
            .env("TEMP", &self.0)
            .env("TMP", &self.0)
            .env("PSModulePath", shell.join("Modules"))
            .current_dir(&system)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
            ])
            .args([
                "-Command",
                "$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'; \
                    [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false); \
                    try { & $env:TE_TEST_SCRIPT -Update } \
                    catch { [Console]::Error.WriteLine($_.Exception.Message); exit 1 }",
            ])
            .env("TE_TEST_SCRIPT", self.0.join("package\\install.ps1"))
            .env("TE_TEST_ROOT", &self.0)
            .env("TE_TEST_FAIL", fail)
            .env("TE_TEST_TIMES", times.to_string());
        change(&mut command);
        let output = command.output().unwrap();
        if output.status.success() {
            return Ok(());
        }
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }

    /// Every file of the install folder with what it holds.
    fn contents(&self) -> Vec<(String, String)> {
        fn read(root: &Path, folder: &Path, into: &mut Vec<(String, String)>) {
            for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    assert!(!entry.file_name().to_string_lossy().starts_with("previous-"));
                    read(root, &path, into);
                } else {
                    let name = path.strip_prefix(root).unwrap().to_string_lossy();
                    into.push((name.into_owned(), fs::read_to_string(&path).unwrap()));
                }
            }
        }
        let root = self.installed("");
        let mut found = Vec::new();
        read(&root, &root, &mut found);
        found.sort();
        found
    }

    fn registry_key(&self) -> String {
        format!(
            "HKCU\\Software\\{}",
            self.0.file_name().unwrap().to_string_lossy()
        )
    }

    /// A value of the entry in the installed apps.
    fn installed_app(&self, value: &str) -> Option<String> {
        let output = reg(&["query", &self.registry_key(), "/v", value]);
        let text = String::from_utf8_lossy(&output.stdout).into_owned();
        let line = text.lines().find(|line| line.trim().starts_with(value))?;
        Some(line.split("    ").last()?.trim().to_owned())
    }

    /// What the last registration of an architecture was, and of which DLL.
    fn registered(&self, arch: &str) -> Option<String> {
        let log = fs::read_to_string(self.0.join(arch).join("log.txt")).ok()?;
        log.lines().last().map(|line| line.trim().to_owned())
    }
}

impl Drop for Computer {
    fn drop(&mut self) {
        let _ = reg(&["delete", &self.registry_key(), "/f"]);
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn reg(arguments: &[&str]) -> Output {
    let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32");
    Command::new(system.join("reg.exe"))
        .args(arguments)
        .output()
        .unwrap()
}

fn write(path: &Path, contents: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

/// The script with the parts replaced that need an administrator or change the system, and a
/// move that fails when the test asks for it.
fn script() -> String {
    let source = concat!(env!("CARGO_MANIFEST_DIR"), "\\..\\install.ps1");
    let mut script = fs::read_to_string(source).unwrap();
    // An administrator, as in CI, can do with the real access list.
    if !is_administrator() {
        patch(
            &mut script,
            "$principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)",
            "$true",
        );
        patch(
            &mut script,
            "D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;RC;;;OW)",
            "D:P(A;OICI;FA;;;WD)",
        );
    }
    for (old, new) in [
        // Windows sets %ProgramFiles% of a new process itself: a value given to it is lost.
        (
            "Join-Path $env:ProgramFiles 'te.ime'",
            "Join-Path $env:TE_TEST_ROOT 'Program Files\\te.ime'",
        ),
        (
            "Join-Path $env:SystemRoot 'System32\\regsvr32.exe'",
            "Join-Path $env:TE_TEST_ROOT 'x64\\regsvr32.cmd'",
        ),
        (
            "Join-Path $env:SystemRoot 'SysWOW64\\regsvr32.exe'",
            "Join-Path $env:TE_TEST_ROOT 'x86\\regsvr32.cmd'",
        ),
        (
            "Test-Program (Join-Path $installDir $program)",
            "Test-Program (Join-Path $env:TE_TEST_ROOT \"programs\\$program.cmd\")",
        ),
        (
            "'HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\te.ime'",
            "\"HKCU:\\Software\\$(Split-Path $env:TE_TEST_ROOT -Leaf)\"",
        ),
        (
            "            Move-Item -LiteralPath $from",
            "            if ($from -eq $env:TE_TEST_FAIL -and $script:failed++ -lt [int]$env:TE_TEST_TIMES) { throw 'refused' }\n\
             \x20           Move-Item -LiteralPath $from",
        ),
    ] {
        patch(&mut script, old, new);
    }
    assert!(script.is_ascii());
    // Nothing may lead to the copy installed on this computer.
    for place in ["$env:ProgramFiles", "$env:SystemRoot", "HKLM:"] {
        assert!(!script.contains(place), "{place}");
    }
    script
}

fn patch(script: &mut String, old: &str, new: &str) {
    assert_eq!(script.matches(old).count(), 1, "{old}");
    *script = script.replace(old, new);
}

/// Nobody else can list this folder.
fn is_administrator() -> bool {
    let windows = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
    fs::read_dir(windows.join("System32\\config")).is_ok()
}

fn all(version: &str) -> Vec<(String, String)> {
    let mut files: Vec<_> = FILES
        .iter()
        .map(|file| {
            let contents = match (version, *file) {
                ("new", "install.ps1") => script(),
                _ => format!("{version} {file}"),
            };
            ((*file).to_owned(), contents)
        })
        .collect();
    files.sort();
    files
}

/// Held as by a program that does not let others rename or delete it.
fn hold(path: &Path) -> File {
    OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .open(path)
        .unwrap()
}

fn on_every_file(check: impl Fn(&str) + Sync) {
    thread::scope(|scope| {
        for file in FILES {
            let check = &check;
            scope.spawn(move || check(file));
        }
    });
}

#[test]
fn an_update_replaces_every_file_and_registers_the_new_dlls() {
    let computer = Computer::with_an_old_version();
    // Left by the versions before this script, and by an install that was cut off.
    write(
        &computer.installed("x64\\teime.dll.20260101000000.old"),
        "older",
    );
    write(
        &computer.installed("previous-0123\\x64-teime.dll.0123.old"),
        "older",
    );
    write(&computer.installed("te-plugin.exe.new"), "half");
    computer.update("", 0).unwrap();
    assert_eq!(computer.contents(), all("new"));
    for arch in ["x64", "x86"] {
        let registered = computer.registered(arch).unwrap();
        assert_eq!(registered, format!("register new {arch}\\teime.dll"));
    }
    for program in PROGRAMS {
        let asked = fs::read_to_string(computer.0.join("programs").join(format!("{program}.txt")));
        assert_eq!(asked.unwrap().trim(), "--version", "{program}");
    }
}

#[test]
fn the_installed_apps_name_the_version_and_how_to_remove_it() {
    let computer = Computer::with_an_old_version();
    assert!(computer.update("te-plugin.exe", 0).is_err());
    assert_eq!(computer.installed_app("DisplayName"), None);

    computer.update("", 0).unwrap();
    let value = |name: &str| computer.installed_app(name).unwrap();
    assert_eq!(value("DisplayName"), "te.ime");
    assert_eq!(value("DisplayVersion"), "9.9.9-test");
    assert_eq!(value("NoModify"), "0x1");
    let size = u32::from_str_radix(value("EstimatedSize").trim_start_matches("0x"), 16);
    assert!((1..1000).contains(&size.unwrap()));
    let remove = value("UninstallString").to_lowercase();
    let script = computer.installed("uninstall.cmd");
    let script = script.to_string_lossy().to_lowercase();
    assert!(
        remove.ends_with(&format!("\\system32\\cmd.exe\" /d /c \"{script}\"")),
        "{remove}"
    );
}

#[test]
fn a_program_that_does_not_run_brings_back_the_old_version() {
    for program in PROGRAMS {
        let computer = Computer::with_an_old_version();
        let error = computer.update(program, 0).unwrap_err();
        assert!(error.contains("exit code 5"), "{program}: {error}");
        assert_eq!(computer.contents(), all("old"), "{program}");

        // Refused by Windows itself, whose reason is passed on.
        fs::remove_file(computer.program(program)).unwrap();
        let error = computer.update("", 0).unwrap_err();
        let (refusal, reason) = error.split_once(".cmd: ").unwrap();
        assert!(refusal.starts_with("Windows does not run "), "{error}");
        assert!(!reason.is_empty() && !reason.contains("Start"), "{error}");
        assert_eq!(computer.contents(), all("old"), "{program}");
        // The old DLLs stayed registered all the time.
        assert_eq!(computer.registered("x64"), None);
    }
}

#[test]
fn the_modules_of_powershell_7_do_not_stop_windows_powershell() {
    let computer = Computer::with_an_old_version();
    // As in the folder of PowerShell 7, which its other programs pass on.
    let modules = computer.0.join("Modules");
    write(
        &modules.join("Microsoft.PowerShell.Security\\Microsoft.PowerShell.Security.psd1"),
        "@{ ModuleVersion = '7.0.0.0'; PowerShellVersion = '7.0'; CompatiblePSEditions = @('Core')\n\
         CmdletsToExport = 'Get-Acl', 'Set-Acl' }\n",
    );
    let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap())
        .join("System32\\WindowsPowerShell\\v1.0\\Modules");
    let search = format!("{};{}", modules.display(), system.display());
    computer
        .update_with("", 0, |command| {
            command.env("PSModulePath", search);
        })
        .unwrap();
    assert_eq!(computer.contents(), all("new"));
}

#[test]
fn a_file_that_cannot_be_moved_away_leaves_the_old_version() {
    on_every_file(|file| {
        let computer = Computer::with_an_old_version();
        let held = hold(&computer.installed(file));
        assert!(computer.update("", 0).is_err(), "{file}");
        drop(held);
        assert_eq!(computer.contents(), all("old"), "{file}");
        // Nothing was registered, so nothing has to be registered again.
        assert_eq!(computer.registered("x64"), None);
    });
}

#[test]
fn a_file_that_cannot_be_put_in_place_leaves_the_old_version() {
    on_every_file(|file| {
        let computer = Computer::with_an_old_version();
        let incoming = computer.installed(&format!("{file}.new"));
        let error = computer.update(&incoming.to_string_lossy(), u32::MAX >> 1);
        assert_eq!(error.unwrap_err(), "refused", "{file}");
        assert_eq!(computer.contents(), all("old"), "{file}");
    });
}

#[test]
fn a_file_missing_from_the_package_changes_nothing() {
    on_every_file(|file| {
        // Without the script itself nothing runs.
        if file == "install.ps1" {
            return;
        }
        let computer = Computer::with_an_old_version();
        fs::remove_file(computer.0.join("package").join(file)).unwrap();
        let error = computer.update("", 0).unwrap_err();
        assert!(error.starts_with("Missing"), "{file}: {error}");
        assert_eq!(computer.contents(), all("old"), "{file}");
    });
}

#[test]
fn a_dll_that_cannot_be_registered_brings_back_the_old_ones() {
    for failing in ["x64", "x86"] {
        let computer = Computer::with_an_old_version();
        let error = computer
            .update(&format!("register new {failing}\\teime.dll"), 0)
            .unwrap_err();
        assert!(error.contains("exit code 5"), "{failing}: {error}");
        assert_eq!(computer.contents(), all("old"), "{failing}");
        let old = |arch: &str| Some(format!("register old {arch}\\teime.dll"));
        assert_eq!(computer.registered(failing), old(failing));
        if failing == "x86" {
            assert_eq!(computer.registered("x64"), old("x64"));
        }
    }
}

#[test]
fn a_first_install_that_fails_leaves_no_file_and_no_registration() {
    let computer = Computer::new();
    assert!(computer.update("register new x86\\teime.dll", 0).is_err());
    assert_eq!(computer.contents(), []);
    for arch in ["x64", "x86"] {
        let last = computer.registered(arch).unwrap();
        assert_eq!(last, format!("unregister new {arch}\\teime.dll"));
    }
}

#[test]
fn a_file_held_for_a_moment_is_tried_again() {
    let computer = Computer::with_an_old_version();
    let held = computer.installed("te-settings.exe");
    computer.update(&held.to_string_lossy(), 2).unwrap();
    assert_eq!(computer.contents(), all("new"));
}

#[test]
fn what_cannot_be_put_back_is_named_and_kept() {
    let computer = Computer::with_an_old_version();
    let old = "register old x64\\teime.dll";
    // The new DLL cannot be registered, and then the old one cannot either.
    let refuse = computer.0.join("x64\\regsvr32.cmd");
    write(&refuse, &REGSVR32.replace("exit 0", "exit 6"));
    let error = computer.update("", 0).unwrap_err();
    assert!(error.contains("registration of x64\\teime.dll"), "{error}");
    assert_eq!(computer.registered("x64").as_deref(), Some(old));
}
