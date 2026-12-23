//! Installs what `te-plugin download-update` left in a folder (docs/adr/0051-automatic-updates.md).
//! The window starts te-settings.exe again behind the administrator prompt, as
//! `te-settings.exe --apply-update <folder> <release|dev>`.
//!
//! Anything running as the user can start that step with a folder of its own, set its
//! environment, and change the folder meanwhile. So the step takes its paths from the system
//! and not from the environment, copies the download to a folder only administrators can open,
//! and verifies and installs that copy.

use std::collections::hash_map::RandomState;
use std::ffi::{OsStr, OsString, c_void};
use std::fs::{self, File, OpenOptions};
use std::hash::{BuildHasher, Hasher};
use std::io::{self, Read};
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Component, Path, PathBuf, Prefix};
use std::process::{Command, ExitCode, Output, Stdio};

use windows::Win32::Foundation::{
    CloseHandle, ERROR_CANCELLED, ERROR_SHARING_VIOLATION, HANDLE, HLOCAL, HWND, LocalFree,
};
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{
    GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_ELEVATION, TOKEN_QUERY,
    TokenElevation,
};
use windows::Win32::Storage::FileSystem::{
    CreateDirectoryW, FILE_ATTRIBUTE_DEVICE, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_DELETE_ON_CLOSE, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_SHARE_READ, FILE_TYPE_DISK, GetDriveTypeW, GetFileType, SECURITY_IDENTIFICATION,
};
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, GetCurrentProcess, GetExitCodeProcess, INFINITE, OpenProcessToken,
    WaitForSingleObject,
};
use windows::Win32::System::WindowsProgramming::DRIVE_REMOTE;
use windows::Win32::UI::Shell::{
    FOLDERID_ProgramData, FOLDERID_ProgramFiles, FOLDERID_System, FOLDERID_Windows,
    KF_FLAG_DEFAULT, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
    SHGetKnownFolderPath, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{GUID, HSTRING, PCWSTR, w};

use crate::catalog_client::{Channel, parse_verified_json};

pub const FLAG: &str = "--apply-update";

const PROGRAM: &str = "te-settings.exe";
const INDEX: &str = "update.ini";
const PACKAGE: &str = "te.ime.zip";
/// More than te-plugin reads of an index, and than any package so far: te-plugin compares the
/// exact size afterwards, this only keeps a wrong file from filling the disk.
const MAX_INDEX: u64 = 64 * 1024;
const MAX_PACKAGE: u64 = 256 * 1024 * 1024;

const LOCK: &str = "update.lock";
/// Why the last install failed, for the window. It lies in Program Files, where the user can
/// read it but nobody without the rights can put a link in its place.
const REPORT: &str = "update-error.txt";
const WORK_PREFIX: &str = "update-";
/// Owned by and open to SYSTEM and administrators only, and nothing is inherited.
const ADMINISTRATORS_ONLY: &str = "O:BAG:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)";

const FAILED: u8 = 1;
const BUSY: u8 = 2;
/// The download is not one to install; nothing was changed.
const REFUSED: u8 = 3;
/// Failed without a reason in [`REPORT`], where an older one may lie.
const UNEXPLAINED: u8 = 4;
/// The window shows the reason as one line of text.
const MAX_REASON: usize = 400;

#[derive(Debug)]
struct Failure {
    code: u8,
    reason: String,
}

impl<T: Into<String>> From<T> for Failure {
    fn from(reason: T) -> Self {
        Self {
            code: FAILED,
            reason: reason.into(),
        }
    }
}

/// The folders of the system, asked from it: the environment is the user's.
struct Places {
    install: PathBuf,
    windows: PathBuf,
    system: PathBuf,
    program_files: PathBuf,
    program_data: PathBuf,
}

impl Places {
    fn of_system() -> Result<Self, String> {
        let program_files = known_folder(&FOLDERID_ProgramFiles)?;
        Ok(Self {
            install: program_files.join("te.ime"),
            windows: known_folder(&FOLDERID_Windows)?,
            system: known_folder(&FOLDERID_System)?,
            program_files,
            program_data: known_folder(&FOLDERID_ProgramData)?,
        })
    }

    /// Whether this program is the installed one, beside the te-plugin.exe it relies on.
    fn hold_this_program(&self) -> bool {
        let folder = std::env::current_exe()
            .ok()
            .and_then(|exe| fs::canonicalize(exe.parent()?).ok());
        folder.is_some() && folder == fs::canonicalize(&self.install).ok()
    }
}

fn known_folder(id: &GUID) -> Result<PathBuf, String> {
    // SAFETY: a constant ID; the string returned is read once and freed.
    unsafe {
        let path = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None)
            .map_err(|error| format!("找不到系統資料夾：{error}"))?;
        let folder = PathBuf::from(OsString::from_wide(path.as_wide()));
        CoTaskMemFree(Some(path.0.cast::<c_void>()));
        Ok(folder)
    }
}

/// Whether the window may offer to install: only the installed copy can, whose folder nobody
/// without administrator rights can change.
pub fn can_install() -> bool {
    Places::of_system().is_ok_and(|places| places.hold_this_program())
}

/// Installs the download in `folder` behind the administrator prompt and waits for the end.
/// False when the user declined. Call it on a thread of its own; `owner` is the window's handle.
pub fn request(owner: isize, folder: &str, channel: Channel) -> Result<bool, String> {
    let places = Places::of_system()?;
    if folder.contains('"') || folder.ends_with('\\') {
        return Err("下載資料夾不正確".to_owned());
    }
    // SAFETY: balanced below; the prompt may use COM on this thread.
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
    let code = run_as_administrator(
        HWND(owner as *mut c_void),
        &places.install,
        &format!("{FLAG} \"{folder}\" {}", channel.as_str()),
    );
    if com.is_ok() {
        // SAFETY: pairs with the successful CoInitializeEx above.
        unsafe { CoUninitialize() };
    }
    match code {
        Ok(0) => Ok(true),
        Ok(code) if code == u32::from(BUSY) => Err("另一個更新正在安裝".to_owned()),
        Ok(code) => Err(fs::read_to_string(places.install.join(REPORT))
            .ok()
            .filter(|_| [FAILED, REFUSED].map(u32::from).contains(&code))
            .map(|text| text.trim().to_owned())
            .filter(|text| !text.is_empty())
            .unwrap_or_else(|| format!("安裝步驟沒有完成（結束碼 {code}）"))),
        Err(error) if error.code() == ERROR_CANCELLED.to_hresult() => Ok(false),
        Err(error) => Err(format!("無法以系統管理員身分執行：{error}")),
    }
}

/// The exit code of the installed te-settings.exe, started with `arguments`.
fn run_as_administrator(
    owner: HWND,
    install: &Path,
    arguments: &str,
) -> windows::core::Result<u32> {
    let program = HSTRING::from(install.join(PROGRAM).as_os_str());
    let folder = HSTRING::from(install.as_os_str());
    let arguments = HSTRING::from(arguments);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        hwnd: owner,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(program.as_ptr()),
        lpParameters: PCWSTR(arguments.as_ptr()),
        lpDirectory: PCWSTR(folder.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    let mut code = u32::MAX;
    // SAFETY: a complete structure whose strings outlive the call; the process handle it
    // returns is used until it is closed here.
    unsafe {
        ShellExecuteExW(&mut info)?;
        if info.hProcess.is_invalid() {
            return Ok(code);
        }
        WaitForSingleObject(info.hProcess, INFINITE);
        let read = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
        read?;
    }
    Ok(code)
}

/// The elevated step: `arguments` are what follows [`FLAG`].
pub fn run(arguments: &[OsString]) -> ExitCode {
    let Ok(places) = Places::of_system() else {
        return ExitCode::from(UNEXPLAINED);
    };
    // Any other copy has no te-plugin.exe beside it that can be relied on.
    if !places.hold_this_program() || !is_elevated() {
        return ExitCode::from(UNEXPLAINED);
    }
    let _lock = match lock(&places.install) {
        Ok(lock) => lock,
        Err(error) if error.raw_os_error() == Some(ERROR_SHARING_VIOLATION.0 as i32) => {
            return ExitCode::from(BUSY);
        }
        Err(_) => return ExitCode::from(UNEXPLAINED),
    };
    let report = places.install.join(REPORT);
    let _ = fs::remove_file(&report);
    let verify = |work: &Path, channel| verify(&places, work, channel);
    match apply(&places, arguments, ADMINISTRATORS_ONLY, verify) {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            let explained = fs::write(&report, one_line(&failure.reason)).is_ok();
            ExitCode::from(if explained { failure.code } else { UNEXPLAINED })
        }
    }
}

fn one_line(reason: &str) -> String {
    let words: Vec<&str> = reason.split_whitespace().collect();
    words.join(" ").chars().take(MAX_REASON).collect()
}

fn is_elevated() -> bool {
    let mut token = HANDLE::default();
    let mut elevation = TOKEN_ELEVATION::default();
    let mut size = 0;
    // SAFETY: this process's own token, closed after a query into a structure of the size
    // given.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let read = GetTokenInformation(
            token,
            TokenElevation,
            Some((&raw mut elevation).cast()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut size,
        );
        let _ = CloseHandle(token);
        read.is_ok() && elevation.TokenIsElevated != 0
    }
}

/// Held for the whole install: two at once would replace each other's files. The system
/// deletes the file with the handle, also when the process is ended.
fn lock(install: &Path) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(install.join(LOCK))
}

fn apply(
    places: &Places,
    arguments: &[OsString],
    security: &str,
    verify: impl Fn(&Path, Channel) -> Result<String, String>,
) -> Result<(), Failure> {
    let [folder, channel] = arguments else {
        return Err("參數不正確".into());
    };
    let channel = channel
        .to_str()
        .and_then(Channel::parse)
        .ok_or("更新來源不正確")?;
    let folder = Path::new(folder);
    if !is_local(folder) {
        return Err("下載資料夾不正確".into());
    }
    remove_leftovers(&places.install);
    let work = WorkFolder::new(&places.install, security)
        .map_err(|error| format!("無法建立安裝用的資料夾：{error}"))?;
    for (name, limit) in [(INDEX, MAX_INDEX), (PACKAGE, MAX_PACKAGE)] {
        copy_regular_file(&folder.join(name), &work.0.join(name), limit)
            .map_err(|error| format!("無法複製下載的 {name}：{error}"))?;
    }
    let version = verify(&work.0, channel).map_err(|reason| Failure {
        code: REFUSED,
        reason,
    })?;
    Ok(install(places, &work.0, &version)?)
}

/// A folder on a drive of this computer, written out in full. Opening one on a server would
/// sign the administrator in there.
fn is_local(folder: &Path) -> bool {
    let mut parts = folder.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return false;
    };
    let Prefix::Disk(letter) = prefix.kind() else {
        return false;
    };
    let root = HSTRING::from(format!("{}:\\", char::from(letter)));
    parts.next() == Some(Component::RootDir)
        && parts.all(|part| matches!(part, Component::Normal(_)))
        // SAFETY: a NUL-terminated string that outlives the call.
        && unsafe { GetDriveTypeW(&root) } != DRIVE_REMOTE
}

/// The folder the copy is verified and unpacked in, gone with everything in it when dropped.
struct WorkFolder(PathBuf);

impl WorkFolder {
    fn new(parent: &Path, security: &str) -> windows::core::Result<Self> {
        let random = RandomState::new().build_hasher().finish();
        let path = parent.join(format!("{WORK_PREFIX}{random:016x}"));
        create_folder(&path, security)?;
        Ok(Self(path))
    }
}

impl Drop for WorkFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// What an install that was cut off left behind; the lock says that none is running.
fn remove_leftovers(install: &Path) {
    for entry in fs::read_dir(install).into_iter().flatten().flatten() {
        let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
        if is_folder && entry.file_name().to_string_lossy().starts_with(WORK_PREFIX) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// Creates `path`, which must not exist, with the access list `security` from the start.
fn create_folder(path: &Path, security: &str) -> windows::core::Result<()> {
    let path = HSTRING::from(path.as_os_str());
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: the strings outlive the calls; the descriptor is freed after its only use.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            &HSTRING::from(security),
            SDDL_REVISION_1,
            &mut descriptor,
            None,
        )?;
        let attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
            bInheritHandle: false.into(),
        };
        let created = CreateDirectoryW(&path, Some(&attributes));
        LocalFree(Some(HLOCAL(descriptor.0)));
        created
    }
}

/// Copies a file of the user's to a new one. A link is refused, not followed: it could name
/// anything the administrator can open. Nor may what is opened act as the administrator.
fn copy_regular_file(from: &Path, to: &Path, limit: u64) -> io::Result<()> {
    let source = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ.0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .security_qos_flags(SECURITY_IDENTIFICATION.0)
        .open(from)?;
    let details = source.metadata()?;
    let special = FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_DEVICE;
    // SAFETY: the handle of the open file.
    let kind = unsafe { GetFileType(HANDLE(source.as_raw_handle())) };
    if details.file_attributes() & special.0 != 0 || kind != FILE_TYPE_DISK {
        return Err(io::Error::other("不是一般檔案"));
    }
    let mut target = OpenOptions::new().write(true).create_new(true).open(to)?;
    if io::copy(&mut source.take(limit + 1), &mut target)? > limit {
        return Err(io::Error::other("檔案太大"));
    }
    Ok(())
}

/// The installed te-plugin.exe checks the signature, that the version is newer, and the size
/// and SHA-256 of the package, and answers with the version.
fn verify(places: &Places, work: &Path, channel: Channel) -> Result<String, String> {
    let output = clean_command(places, &places.install.join("te-plugin.exe"), work)
        .arg("verify-update")
        .arg(work)
        .args(["--channel", channel.as_str(), "--json"])
        .output()
        .map_err(|error| format!("無法執行 te-plugin：{error}"))?;
    let version = parse_verified_json(&String::from_utf8_lossy(&output.stdout))?;
    if output.status.success() {
        Ok(version)
    } else {
        Err("安裝檔驗證沒有通過".to_owned())
    }
}

/// Unpacks the verified package and runs its own install.ps1.
fn install(places: &Places, work: &Path, version: &str) -> Result<(), String> {
    let temporary = work.join("temp");
    fs::create_dir(&temporary).map_err(|error| format!("無法建立暫存資料夾：{error}"))?;
    let powershell = places
        .system
        .join("WindowsPowerShell\\v1.0\\powershell.exe");
    let output = clean_command(places, &powershell, &temporary)
        .args(["-NoProfile", "-NonInteractive"])
        .args(["-ExecutionPolicy", "Bypass", "-Command"])
        .arg(install_script(
            &work.join(PACKAGE),
            &work.join("files"),
            version,
        ))
        .output()
        .map_err(|error| format!("無法執行 PowerShell：{error}"))?;
    if output.status.success() {
        return Ok(());
    }
    Err(install_failure(&output))
}

fn install_failure(output: &Output) -> String {
    let said = String::from_utf8_lossy(&output.stderr);
    if said.trim().is_empty() {
        let code = output.status.code().unwrap_or(-1);
        format!("install.ps1 沒有完成（結束碼 {code}）")
    } else {
        said.trim().to_owned()
    }
}

/// As a PowerShell literal, which also ends at a typographic single quote.
fn quoted(path: &Path) -> String {
    let mut literal = String::from("'");
    for character in path.to_string_lossy().chars() {
        if matches!(character, '\'' | '\u{2018}'..='\u{201B}') {
            literal.push(character);
        }
        literal.push(character);
    }
    literal + "'"
}

/// `PSModulePath` comes first: its default includes a folder of the user's, where the next
/// command would look for its module.
fn install_script(package: &Path, files: &Path, version: &str) -> String {
    // As package.ps1 names it.
    let script = quoted(&files.join(format!("te.ime-{version}-windows\\install.ps1")));
    let (package, files) = (quoted(package), quoted(files));
    format!(
        "$env:PSModulePath = $PSHOME + '\\Modules'; \
         $ErrorActionPreference = 'Stop'; \
         $ProgressPreference = 'SilentlyContinue'; \
         [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false); \
         try {{ \
           Add-Type -AssemblyName System.IO.Compression.FileSystem; \
           [IO.Compression.ZipFile]::ExtractToDirectory({package}, {files}); \
           & {script} -Update \
         }} catch {{ \
           [Console]::Error.WriteLine($_.Exception.Message); \
           exit 1 \
         }}; \
         exit 0"
    )
}

/// A program that gets nothing of the user's environment.
fn clean_command(places: &Places, program: &Path, temporary: &Path) -> Command {
    let search = [
        places.system.clone(),
        places.windows.clone(),
        places.system.join("Wbem"),
        places.system.join("WindowsPowerShell\\v1.0"),
    ];
    let search: Vec<&OsStr> = search.iter().map(|folder| folder.as_os_str()).collect();
    let mut command = Command::new(program);
    command
        .env_clear()
        .env("SystemRoot", &places.windows)
        .env("windir", &places.windows)
        .env("ProgramFiles", &places.program_files)
        .env("ProgramData", &places.program_data)
        .env("PATH", search.join(OsStr::new(";")))
        .env("TEMP", temporary)
        .env("TMP", temporary)
        .current_dir(&places.system)
        .creation_flags(CREATE_NO_WINDOW.0)
        .stdin(Stdio::null());
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The real access list where it can be used, as in CI. Without administrator rights nobody
    /// can make a folder that belongs to them, so there it is one open to everyone.
    fn access() -> &'static str {
        if is_elevated() {
            ADMINISTRATORS_ONLY
        } else {
            "D:P(A;OICI;FA;;;WD)"
        }
    }

    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Self {
            let random = RandomState::new().build_hasher().finish();
            let path = std::env::temp_dir().join(format!("te-settings-update-{random:016x}"));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// The real folders of the system with an install folder of the test's own.
    fn places(install: &Path) -> Places {
        Places {
            install: install.to_path_buf(),
            ..Places::of_system().unwrap()
        }
    }

    /// `download/` with an index and a package holding `script` as its install.ps1.
    fn download(folder: &Path, script: &str) -> PathBuf {
        let download = folder.join("download");
        let source = folder.join("source\\te.ime-9.9.9-windows");
        fs::create_dir(&download).unwrap();
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("install.ps1"), script).unwrap();
        fs::write(download.join(INDEX), "index").unwrap();
        let pack = format!(
            "Add-Type -AssemblyName System.IO.Compression.FileSystem; \
             [IO.Compression.ZipFile]::CreateFromDirectory({}, {})",
            quoted(&folder.join("source")),
            quoted(&download.join(PACKAGE))
        );
        let packed = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &pack])
            .status()
            .unwrap();
        assert!(packed.success());
        download
    }

    fn arguments(folder: &Path, channel: &str) -> [OsString; 2] {
        [folder.into(), channel.into()]
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn only_folders_of_this_computer_are_taken() {
        for folder in ["C:\\Users\\a\\updates\\ready", "c:/a"] {
            assert!(is_local(Path::new(folder)), "{folder}");
        }
        for folder in [
            "",
            "updates",
            "C:updates",
            "\\updates",
            "C:\\a\\..\\b",
            "\\\\server\\share\\ready",
            "\\\\?\\C:\\a",
            "\\\\.\\pipe\\a",
        ] {
            assert!(!is_local(Path::new(folder)), "{folder}");
        }
    }

    #[test]
    fn copies_files_but_no_folders_links_or_large_files() {
        let folder = Folder::new();
        let at = |name: &str| folder.0.join(name);
        fs::write(at("file"), b"12345").unwrap();
        copy_regular_file(&at("file"), &at("copy"), 5).unwrap();
        assert_eq!(fs::read(at("copy")).unwrap(), b"12345");
        assert!(copy_regular_file(&at("file"), &at("large"), 4).is_err());
        // Never over a file that is there.
        assert!(copy_regular_file(&at("file"), &at("copy"), 5).is_err());
        assert!(copy_regular_file(&at("none"), &at("a"), 5).is_err());
        fs::create_dir(at("folder")).unwrap();
        assert!(copy_regular_file(&at("folder"), &at("b"), 5).is_err());
        // Making a link needs developer mode or administrator rights.
        if std::os::windows::fs::symlink_file(at("file"), at("link")).is_ok() {
            assert!(copy_regular_file(&at("link"), &at("c"), 5).is_err());
        }
    }

    #[test]
    fn the_work_folder_is_new_and_removed() {
        let folder = Folder::new();
        let taken = folder.0.join("taken");
        create_folder(&taken, access()).unwrap();
        assert!(create_folder(&taken, access()).is_err());

        let work = WorkFolder::new(&folder.0, access()).unwrap();
        fs::write(work.0.join("file"), b"x").unwrap();
        assert_eq!(names(&folder.0).len(), 2);
        drop(work);
        assert_eq!(names(&folder.0), ["taken"]);

        fs::create_dir(folder.0.join("update-0123")).unwrap();
        fs::write(folder.0.join("update-error.txt"), b"x").unwrap();
        remove_leftovers(&folder.0);
        assert_eq!(names(&folder.0), ["taken", "update-error.txt"]);
    }

    #[test]
    fn one_install_at_a_time() {
        let folder = Folder::new();
        let first = lock(&folder.0).unwrap();
        let error = lock(&folder.0).unwrap_err();
        assert_eq!(error.raw_os_error(), Some(ERROR_SHARING_VIOLATION.0 as i32));
        drop(first);
        assert!(names(&folder.0).is_empty());
        drop(lock(&folder.0).unwrap());
    }

    #[test]
    fn installs_the_verified_copy_without_the_environment_of_the_user() {
        let folder = Folder::new();
        let install = folder.0.join("it's \u{2019}installed");
        fs::create_dir(&install).unwrap();
        let script = "param([switch]$Uninstall, [switch]$Update)\n\
             $names = (Get-ChildItem env: | ForEach-Object { $_.Name } | Sort-Object) -join ','\n\
             $lines = @(\"update $Update\", $names, $env:PSModulePath, $env:TEMP)\n\
             $target = Join-Path (Split-Path (Split-Path (Split-Path (Split-Path $PSScriptRoot)))) 'result.txt'\n\
             [IO.File]::WriteAllLines($target, [string[]]$lines)\n";
        let download = download(&folder.0, script);
        let places = places(&install);
        let seen = std::cell::RefCell::new(PathBuf::new());
        apply(
            &places,
            &arguments(&download, "dev"),
            access(),
            |work, channel| {
                assert_eq!(channel, Channel::Dev);
                assert_eq!(names(work), [PACKAGE, INDEX]);
                // Changing the download now has no effect.
                fs::write(download.join(PACKAGE), "changed").unwrap();
                *seen.borrow_mut() = work.to_path_buf();
                Ok("9.9.9".to_owned())
            },
        )
        .unwrap();
        let work = seen.into_inner();
        assert_eq!(work.parent(), Some(install.as_path()));
        assert!(names(&install).is_empty());

        let result = fs::read_to_string(folder.0.join("result.txt")).unwrap();
        let lines: Vec<&str> = result.lines().collect();
        assert_eq!(lines[0], "update True");
        // What PowerShell adds itself besides the names given to it.
        let given = [
            "PATH",
            "PATHEXT",
            "ProgramData",
            "ProgramFiles",
            "PSExecutionPolicyPreference",
            "PSModulePath",
            "SystemRoot",
            "TEMP",
            "TMP",
            "windir",
        ];
        for name in lines[1].split(',') {
            assert!(
                given.iter().any(|given| given.eq_ignore_ascii_case(name)),
                "{name}"
            );
        }
        assert!(
            lines[2].eq_ignore_ascii_case(
                &places
                    .system
                    .join("WindowsPowerShell\\v1.0\\Modules")
                    .to_string_lossy()
            ),
            "{}",
            lines[2]
        );
        assert_eq!(Path::new(lines[3]), work.join("temp"));
    }

    #[test]
    fn a_failure_says_why_and_leaves_nothing() {
        let folder = Folder::new();
        let install = folder.0.join("installed");
        fs::create_dir(&install).unwrap();
        // The message is 失敗, in ASCII as every script here.
        let download = download(
            &folder.0,
            "param([switch]$Update)\nthrow ([char]0x5931 + [char]0x6557 + ' 5')\n",
        );
        let places = places(&install);
        let run = |arguments: &[OsString], verified: Result<&str, &str>| {
            let verify = |_: &Path, _| verified.map(str::to_owned).map_err(str::to_owned);
            let failure = apply(&places, arguments, access(), verify).unwrap_err();
            assert!(names(&install).is_empty());
            (failure.code, failure.reason)
        };
        let failed = |reason: &str| (FAILED, reason.to_owned());
        let release = arguments(&download, "release");
        assert_eq!(run(&release, Ok("9.9.9")), failed("失敗 5"));
        assert_eq!(
            run(&release, Err("簽章不符")),
            (REFUSED, "簽章不符".to_owned())
        );
        // The folder in the package is the one of the version verified.
        let (code, reason) = run(&release, Ok("9.9.8"));
        assert_eq!(code, FAILED);
        assert!(reason.contains("te.ime-9.9.8-windows"), "{reason}");
        assert_eq!(run(&release[..1], Ok("9.9.9")), failed("參數不正確"));
        assert_eq!(
            run(&arguments(&download, "beta"), Ok("9.9.9")),
            failed("更新來源不正確")
        );
        assert_eq!(
            run(&arguments(Path::new("\\\\server\\a"), "dev"), Ok("9.9.9")),
            failed("下載資料夾不正確")
        );
        let (code, reason) = run(&arguments(&folder.0, "dev"), Ok("9.9.9"));
        assert_eq!(code, FAILED);
        assert!(
            reason.starts_with("無法複製下載的 update.ini："),
            "{reason}"
        );
    }

    #[test]
    fn a_reason_is_one_short_line_and_a_path_one_literal() {
        assert_eq!(one_line(" a\r\n  b\t失敗 \n"), "a b 失敗");
        assert_eq!(one_line(&"錯".repeat(1000)).chars().count(), MAX_REASON);
        assert_eq!(
            quoted(Path::new("C:\\it's \u{2019}a b")),
            "'C:\\it''s \u{2019}\u{2019}a b'"
        );
    }

    #[test]
    fn the_access_list_is_valid_and_test_builds_do_not_install() {
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: constant strings; the descriptor is freed after the check.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                &HSTRING::from(ADMINISTRATORS_ONLY),
                SDDL_REVISION_1,
                &mut descriptor,
                None,
            )
            .unwrap();
            LocalFree(Some(HLOCAL(descriptor.0)));
        }
        assert!(!can_install());
    }
}
