//! Installs what `te-plugin download-update` left in a folder (docs/adr/0051-automatic-updates.md).
//! The window starts te-settings.exe again behind the administrator prompt, as
//! `te-settings.exe --apply-update <folder> <release|dev>`.
//!
//! Anything running as the user can start that step with a folder of its own, set its
//! environment, and change the folder meanwhile. So the step takes its paths and DLLs from the
//! system and not from the environment, copies the download, following no links, to a folder
//! only administrators can open, and verifies and installs that copy.

use std::collections::hash_map::RandomState;
use std::ffi::{OsStr, OsString, c_void};
use std::fs::{self, File, OpenOptions};
use std::hash::{BuildHasher, Hasher};
use std::io::{self, Read};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::os::windows::process::CommandExt;
use std::path::{Component, Path, PathBuf, Prefix};
use std::process::{Command, ExitCode, Output, Stdio};

use windows::Wdk::Foundation::OBJECT_ATTRIBUTES;
use windows::Wdk::Storage::FileSystem::{
    FILE_NON_DIRECTORY_FILE, FILE_OPEN, FILE_SYNCHRONOUS_IO_NONALERT, NtCreateFile,
};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_CANCELLED, ERROR_SHARING_VIOLATION, GENERIC_WRITE, HANDLE, HLOCAL, HWND,
    LocalFree, OBJ_CASE_INSENSITIVE, OBJ_DONT_REPARSE, UNICODE_STRING,
};
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{
    GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, SECURITY_QUALITY_OF_SERVICE,
    SecurityIdentification, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
};
use windows::Win32::Storage::FileSystem::{
    CreateDirectoryW, CreateFileW, FILE_ATTRIBUTE_DEVICE, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_FLAGS_AND_ATTRIBUTES, FILE_GENERIC_READ, FILE_READ_ATTRIBUTES, FILE_SHARE_NONE,
    FILE_SHARE_READ, FILE_TRAVERSE, FILE_TYPE_DISK, GETFINALPATHNAMEBYHANDLE_FLAGS, GetDriveTypeW,
    GetFileType, GetFinalPathNameByHandleW, OPEN_ALWAYS, VOLUME_NAME_DOS, VOLUME_NAME_GUID,
};
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::System::IO::IO_STATUS_BLOCK;
use windows::Win32::System::LibraryLoader::{
    LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_DWORD, RegCloseKey, RegGetValueW, RegOpenKeyExW,
};
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, GetCurrentProcess, GetExitCodeProcess, INFINITE, OpenProcessToken,
    PROCESS_NAME_WIN32, QueryFullProcessImageNameW, WaitForSingleObject,
};
use windows::Win32::System::WindowsProgramming::DRIVE_REMOTE;
use windows::Win32::UI::Shell::{
    FOLDERID_ProgramData, FOLDERID_ProgramFiles, FOLDERID_System, FOLDERID_Windows,
    KF_FLAG_DEFAULT, SEE_MASK_CLASSKEY, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS,
    SHELLEXECUTEINFOW, SHGetKnownFolderPath, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{GUID, HSTRING, PCWSTR, PWSTR, w};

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
/// Which indexes were installed from. te-plugin reads it, and leaves the next one in the work
/// folder under the same name.
const SERIALS: &str = "update-serials.ini";
const WORK_PREFIX: &str = "update-";
/// Owned by and open to SYSTEM and administrators only, and nothing is inherited. A system
/// policy may make the user the owner of what an administrator creates in the folder: without
/// the last entry an owner could change the access list.
const ADMINISTRATORS_ONLY: &str = "O:BAG:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;RC;;;OW)";
/// The only thing said about a download that cannot be read: more would tell about files the
/// user cannot see.
const UNREADABLE: &str = "無法讀取下載的檔案，請重新下載";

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
            system: system_folder()?,
            program_files,
            program_data: known_folder(&FOLDERID_ProgramData)?,
        })
    }

    /// Whether this program is the installed one, beside the te-plugin.exe it relies on, and
    /// not an older one that an update has moved away.
    fn hold_this_program(&self) -> bool {
        let installed = fs::canonicalize(self.install.join(PROGRAM)).ok();
        installed.is_some()
            && installed == this_program().and_then(|exe| fs::canonicalize(exe).ok())
    }
}

/// The file this process runs, as Windows knows it. `current_exe` answers with the path it was
/// started by, and a link in that path may lead somewhere else by now.
fn this_program() -> Option<PathBuf> {
    let mut name = vec![0_u16; 32_768];
    let mut length = name.len() as u32;
    // SAFETY: a buffer of the length given, which the call changes to what it wrote.
    unsafe {
        QueryFullProcessImageNameW(
            GetCurrentProcess(),
            PROCESS_NAME_WIN32,
            PWSTR(name.as_mut_ptr()),
            &mut length,
        )
    }
    .ok()?;
    Some(OsString::from_wide(&name[..length as usize]).into())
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

/// Whether Smart App Control is on, which blocks unsigned files that Microsoft does not know.
/// This program runs, but a new version is a new file.
pub fn smart_app_control_is_on() -> bool {
    let mut state = 0_u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: constant names, and a DWORD that is written only when its size fits.
    let read = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("SYSTEM\\CurrentControlSet\\Control\\CI\\Policy"),
            w!("VerifiedAndReputablePolicyState"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut state).cast()),
            Some(&mut size),
        )
    };
    // 2 only watches, and older versions of Windows have no such value.
    read.is_ok() && state == 1
}

/// `System32`, whatever the environment says.
pub fn system_folder() -> Result<PathBuf, String> {
    known_folder(&FOLDERID_System)
}

/// Installs the download in `folder` behind the administrator prompt and waits for the end.
/// False when the user declined. Call it on a thread of its own; `owner` is the window's handle.
pub fn request(owner: isize, folder: &str, channel: Channel) -> Result<bool, String> {
    let places = Places::of_system()?;
    let folder = without_links(folder)
        .filter(|folder| !folder.contains('"') && !folder.ends_with('\\'))
        .ok_or("下載資料夾不正確")?;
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

/// The step behind the prompt follows no links. Those on the way to the download are followed
/// here, as the user: a profile may well lie on another drive behind one. A drive without a
/// letter is reached only through a link, so it goes by the name of its volume.
fn without_links(folder: &str) -> Option<String> {
    [VOLUME_NAME_DOS, VOLUME_NAME_GUID]
        .into_iter()
        .filter_map(|name| final_path(Path::new(folder), name))
        .find(|folder| {
            let folder = Path::new(folder);
            is_local(folder) && open_without_links(&folder.join(INDEX)).is_ok()
        })
}

/// Where `folder` really is, on a drive with a letter or on a named volume.
fn final_path(folder: &Path, name: GETFINALPATHNAMEBYHANDLE_FLAGS) -> Option<String> {
    let folder = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES.0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
        .open(folder)
        .ok()?;
    let mut path = vec![0_u16; 32_768];
    // SAFETY: the handle of the open folder and a buffer that knows its length.
    let length =
        unsafe { GetFinalPathNameByHandleW(HANDLE(folder.as_raw_handle()), &mut path, name) };
    let path = path
        .get(..length as usize)
        .filter(|path| !path.is_empty())?;
    let path = String::from_utf16(path).ok()?;
    Some(if name == VOLUME_NAME_DOS {
        path.strip_prefix("\\\\?\\")?.to_owned()
    } else {
        path
    })
}

/// The exit code of the installed te-settings.exe, started with `arguments`.
fn run_as_administrator(
    owner: HWND,
    install: &Path,
    arguments: &str,
) -> windows::core::Result<u32> {
    start_and_wait(owner, w!("runas"), &install.join(PROGRAM), arguments)
}

/// Windows is told what a program file is and how to start one. It would look that up where the
/// registry of the user comes before that of the system.
fn start_and_wait(
    owner: HWND,
    verb: PCWSTR,
    program: &Path,
    arguments: &str,
) -> windows::core::Result<u32> {
    let mut class = HKEY::default();
    // SAFETY: constant names, and a key that is closed at the end.
    unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            w!("SOFTWARE\\Classes\\exefile"),
            None,
            KEY_READ,
            &mut class,
        )
    }
    .ok()?;
    let folder = program.parent().unwrap_or(program);
    let folder = HSTRING::from(folder.as_os_str());
    let program = HSTRING::from(program.as_os_str());
    let arguments = HSTRING::from(arguments);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_CLASSKEY,
        hwnd: owner,
        hkeyClass: class,
        lpVerb: verb,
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
        let started = ShellExecuteExW(&mut info);
        let _ = RegCloseKey(class);
        started?;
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
    let Some(places) = enter_system() else {
        return ExitCode::from(UNEXPLAINED);
    };
    // Any other copy has no te-plugin.exe beside it that can be relied on.
    if !places.hold_this_program() || !is_elevated() {
        return ExitCode::from(UNEXPLAINED);
    }
    let _lock = match lock(&places.install, ADMINISTRATORS_ONLY) {
        Ok(lock) => lock,
        Err(error) if error.code() == ERROR_SHARING_VIOLATION.to_hresult() => {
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

/// The working folder and the `PATH` are the caller's as well: from here on Windows looks for
/// DLLs in neither.
fn enter_system() -> Option<Places> {
    // SAFETY: a constant flag, before anything else of this program loads a DLL.
    unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) }.ok()?;
    let places = Places::of_system().ok()?;
    std::env::set_current_dir(&places.system).ok()?;
    Some(places)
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

/// Held for the whole install: two at once would replace each other's files. The file stays:
/// a deleted one could not be made again while any program still looks at its attributes. Only
/// administrators can do more than that with it, such as hold the lock.
fn lock(install: &Path, security: &str) -> windows::core::Result<File> {
    let path = HSTRING::from(install.join(LOCK).as_os_str());
    let security = Security::new(security)?;
    // SAFETY: the path and the descriptor outlive the call; the new handle has one owner.
    unsafe {
        let handle = CreateFileW(
            &path,
            GENERIC_WRITE.0,
            FILE_SHARE_NONE,
            Some(&security.attributes()),
            OPEN_ALWAYS,
            FILE_FLAG_OPEN_REPARSE_POINT,
            None,
        )?;
        Ok(File::from_raw_handle(handle.0))
    }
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
        let contents = read_regular_file(&folder.join(name), limit).map_err(|_| UNREADABLE)?;
        fs::write(work.0.join(name), contents)
            .map_err(|error| format!("無法寫入安裝用的資料夾：{error}"))?;
    }
    let version = verify(&work.0, channel).map_err(|reason| Failure {
        code: REFUSED,
        reason,
    })?;
    install(places, &work.0, &version)?;
    keep_serials(&work.0, &places.install);
    Ok(())
}

/// The new version is installed whether this works or not, and the next update tries again.
fn keep_serials(work: &Path, install: &Path) {
    let (next, kept) = (work.join(SERIALS), install.join(SERIALS));
    if fs::rename(&next, &kept).is_err() {
        // A program that looks at the attributes of the old file can stop that, but not this.
        let _ = fs::read(&next).and_then(|serials| fs::write(&kept, serials));
    }
}

/// A folder on a drive of this computer, written out in full from the letter of the drive or
/// from `\\\\?\\Volume{...}`. Opening one on a server would sign the administrator in there.
fn is_local(folder: &Path) -> bool {
    let mut parts = folder.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return false;
    };
    let named = match prefix.kind() {
        Prefix::Disk(_) => true,
        Prefix::Verbatim(name) => name
            .to_str()
            .is_some_and(|name| name.starts_with("Volume{") && name.ends_with('}')),
        _ => false,
    };
    if !named {
        return false;
    }
    let mut root = prefix.as_os_str().to_owned();
    root.push("\\");
    let root = HSTRING::from(root);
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
    let security = Security::new(security)?;
    // SAFETY: the path and the descriptor outlive the call.
    unsafe { CreateDirectoryW(&path, Some(&security.attributes())) }
}

/// A security descriptor Windows allocated.
struct Security(PSECURITY_DESCRIPTOR);

impl Security {
    fn new(text: &str) -> windows::core::Result<Self> {
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: the string outlives the call; the descriptor is freed when dropped.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                &HSTRING::from(text),
                SDDL_REVISION_1,
                &mut descriptor,
                None,
            )?;
        }
        Ok(Self(descriptor))
    }

    /// Valid as long as `self`.
    fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.0.0,
            bInheritHandle: false.into(),
        }
    }
}

impl Drop for Security {
    fn drop(&mut self) {
        // SAFETY: allocated by the conversion in `new` and freed only here.
        unsafe { LocalFree(Some(HLOCAL(self.0.0))) };
    }
}

/// Opens a file for reading. No folder on the way to it, nor the file, may be a link: it could
/// lead to anything the administrator can open. Nor may what is opened act as the
/// administrator.
fn open_without_links(path: &Path) -> io::Result<File> {
    let mut parts = path.components();
    let (Some(Component::Prefix(drive)), Some(Component::RootDir)) = (parts.next(), parts.next())
    else {
        return Err(io::ErrorKind::InvalidInput.into());
    };
    // The name of a drive is a link itself, so that step is taken first.
    let mut root = drive.as_os_str().to_owned();
    root.push("\\");
    let root = OpenOptions::new()
        .access_mode(FILE_TRAVERSE.0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
        .open(root)?;
    let below: Vec<&OsStr> = parts.map(Component::as_os_str).collect();
    let mut below: Vec<u16> = below.join(OsStr::new("\\")).encode_wide().collect();
    let bytes = u16::try_from(below.len() * 2).map_err(|_| io::ErrorKind::InvalidInput)?;
    let name = UNICODE_STRING {
        Length: bytes,
        MaximumLength: bytes,
        Buffer: PWSTR(below.as_mut_ptr()),
    };
    let service = SECURITY_QUALITY_OF_SERVICE {
        Length: size_of::<SECURITY_QUALITY_OF_SERVICE>() as u32,
        ImpersonationLevel: SecurityIdentification,
        ..Default::default()
    };
    let attributes = OBJECT_ATTRIBUTES {
        Length: size_of::<OBJECT_ATTRIBUTES>() as u32,
        RootDirectory: HANDLE(root.as_raw_handle()),
        ObjectName: &raw const name,
        Attributes: OBJ_CASE_INSENSITIVE | OBJ_DONT_REPARSE,
        SecurityDescriptor: std::ptr::null(),
        SecurityQualityOfService: &raw const service,
    };
    let mut handle = HANDLE::default();
    let mut status = IO_STATUS_BLOCK::default();
    // SAFETY: every structure and what it points to outlives the call; the new handle has one
    // owner.
    unsafe {
        NtCreateFile(
            &mut handle,
            FILE_GENERIC_READ,
            &attributes,
            &mut status,
            None,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            FILE_SHARE_READ,
            FILE_OPEN,
            FILE_NON_DIRECTORY_FILE | FILE_SYNCHRONOUS_IO_NONALERT,
            None,
            0,
        )
        .ok()?;
        Ok(File::from_raw_handle(handle.0))
    }
}

fn read_regular_file(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    let source = open_without_links(path)?;
    let details = source.metadata()?;
    let special = FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_DEVICE;
    // SAFETY: the handle of the open file.
    let kind = unsafe { GetFileType(HANDLE(source.as_raw_handle())) };
    if details.file_attributes() & special.0 != 0 || kind != FILE_TYPE_DISK {
        return Err(io::Error::other("不是一般檔案"));
    }
    let mut contents = Vec::new();
    if source.take(limit + 1).read_to_end(&mut contents)? as u64 > limit {
        return Err(io::Error::other("檔案太大"));
    }
    Ok(contents)
}

/// The installed te-plugin.exe checks the signature, that the index is not older than the last
/// one installed from, that the version is newer, and the size and SHA-256 of the package, and
/// answers with the version.
fn verify(places: &Places, work: &Path, channel: Channel) -> Result<String, String> {
    let output = clean_command(places, &places.install.join("te-plugin.exe"), work)
        .arg("verify-update")
        .arg(work)
        .args(["--channel", channel.as_str(), "--json", "--serials"])
        .arg(places.install.join(SERIALS))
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

/// `PSModulePath` comes first: PowerShell adds folders to the one it was given. A script that
/// ends with `exit 5` throws nothing, but has failed as well.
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
           & {script} -Update; \
           if (-not $?) {{ exit $LASTEXITCODE }} \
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
        // Without it PowerShell starts with a folder of the user's in the list.
        .env(
            "PSModulePath",
            places.system.join("WindowsPowerShell\\v1.0\\Modules"),
        )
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

    use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, FreeLibrary};
    use windows::Win32::Security::Authorization::{SE_FILE_OBJECT, SetNamedSecurityInfoW};
    use windows::Win32::Security::DACL_SECURITY_INFORMATION;
    use windows::Win32::System::LibraryLoader::LoadLibraryW;
    use windows::Win32::System::Registry::{
        HKEY_CLASSES_ROOT, KEY_ALL_ACCESS, REG_SZ, RegLoadAppKeyW, RegOverridePredefKey,
        RegSetKeyValueW,
    };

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

    /// This program has no console, so one it starts would open a window of its own, which may
    /// stay open afterwards.
    fn without_window(program: &str) -> Command {
        let mut command = Command::new(program);
        command.creation_flags(CREATE_NO_WINDOW.0);
        command
    }

    /// Another name for a folder, which needs no rights to make.
    fn link(link: &Path, target: &Path) {
        let made = without_window("cmd.exe")
            .raw_arg(format!(
                "/c mklink /J \"{}\" \"{}\"",
                link.display(),
                target.display()
            ))
            .stdout(Stdio::null())
            .status()
            .unwrap();
        assert!(made.success());
    }

    /// Set for a test that runs again in a process of its own, because it is about what belongs
    /// to a whole process.
    const AGAIN: &str = "TE_SETTINGS_TEST_AGAIN";

    fn again(program: &Path, test: &str, value: impl AsRef<OsStr>) -> Command {
        let mut command = Command::new(program);
        command
            .args(["--exact", &format!("update_install::tests::{test}")])
            .env(AGAIN, value);
        command
    }

    fn passes(command: &mut Command) {
        let output = command.output().unwrap();
        let said = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "{said}");
        assert!(said.contains("1 passed"), "{said}");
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
        let packed = without_window("powershell.exe")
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
        let volume = final_path(&std::env::temp_dir(), VOLUME_NAME_GUID).unwrap();
        assert!(volume.starts_with("\\\\?\\Volume{"), "{volume}");
        for folder in ["C:\\Users\\a\\updates\\ready", "c:/a", &volume] {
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
            "\\\\?\\UNC\\server\\share",
            "\\\\?\\GLOBALROOT\\a",
            &format!("{volume}\\..\\a"),
            "\\\\.\\pipe\\a",
        ] {
            assert!(!is_local(Path::new(folder)), "{folder}");
        }
    }

    #[test]
    fn reads_files_but_no_folders_links_or_large_files() {
        let folder = Folder::new();
        let at = |name: &str| folder.0.join(name);
        fs::create_dir_all(at("王 小明\\ready")).unwrap();
        let file = at("王 小明\\ready\\file");
        fs::write(&file, b"12345").unwrap();
        assert_eq!(read_regular_file(&file, 5).unwrap(), b"12345");
        let slashes = file.to_string_lossy().replace('\\', "/");
        assert!(read_regular_file(Path::new(&slashes), 5).is_ok());
        assert!(read_regular_file(&file, 4).is_err());
        assert!(read_regular_file(&at("none"), 5).is_err());
        assert!(read_regular_file(&at("王 小明"), 5).is_err());

        // A link in any place, also to where the file really is.
        link(&at("profile"), &at("王 小明"));
        link(&at("ready"), &at("王 小明\\ready"));
        for linked in ["profile\\ready\\file", "ready\\file"] {
            assert!(fs::read(at(linked)).is_ok());
            assert!(read_regular_file(&at(linked), 5).is_err(), "{linked}");
        }
        // Making one to a file needs developer mode or administrator rights.
        if std::os::windows::fs::symlink_file(&file, at("link")).is_ok() {
            assert!(read_regular_file(&at("link"), 5).is_err());
        }

        // The window follows the links before it asks, so such a profile can still update.
        let resolve = |name: &str| without_links(at(name).to_str().unwrap());
        assert_eq!(resolve("profile\\ready"), None);
        fs::write(at("王 小明\\ready").join(INDEX), b"index").unwrap();
        let real = resolve("profile\\ready").unwrap();
        assert!(real.ends_with("\\王 小明\\ready"), "{real}");
        assert_eq!(real.as_bytes()[1], b':');
        assert!(is_local(Path::new(&real)));
        assert_eq!(resolve("none"), None);
        // The name for a drive without a letter; no test can count on having one.
        let volume = final_path(&at("profile\\ready"), VOLUME_NAME_GUID).unwrap();
        assert!(is_local(Path::new(&volume)), "{volume}");
        let index = read_regular_file(&Path::new(&volume).join(INDEX), 5);
        assert_eq!(index.unwrap(), b"index");
    }

    #[test]
    fn only_the_installed_program_counts_and_not_where_it_was_started_from() {
        if let Some(value) = std::env::var_os(AGAIN) {
            let value = value.into_string().unwrap();
            let (expected, root) = value.split_once(' ').unwrap();
            let root = Path::new(root);
            // Now the way this program was started by leads to the installed one.
            fs::remove_dir(root.join("link")).unwrap();
            link(&root.join("link"), &root.join("installed"));
            let held = places(&root.join("installed")).hold_this_program();
            assert_eq!(held.to_string(), expected);
            return;
        }
        let folder = Folder::new();
        let this = std::env::current_exe().unwrap();
        for (name, program) in [
            ("installed", PROGRAM),
            ("installed", "te-settings.exe.20260101000000.old"),
            ("elsewhere", PROGRAM),
        ] {
            let _ = fs::create_dir(folder.0.join(name));
            fs::copy(&this, folder.0.join(name).join(program)).unwrap();
        }
        for (target, started, expected) in [
            ("installed", "installed\\te-settings.exe", "true"),
            ("installed", "link\\te-settings.exe", "true"),
            (
                "installed",
                "installed\\te-settings.exe.20260101000000.old",
                "false",
            ),
            ("elsewhere", "elsewhere\\te-settings.exe", "false"),
            ("elsewhere", "link\\te-settings.exe", "false"),
        ] {
            let _ = fs::remove_dir(folder.0.join("link"));
            link(&folder.0.join("link"), &folder.0.join(target));
            passes(&mut again(
                &folder.0.join(started),
                "only_the_installed_program_counts_and_not_where_it_was_started_from",
                format!("{expected} {}", folder.0.display()),
            ));
        }
    }

    #[test]
    fn dlls_come_from_neither_the_folder_nor_the_path_of_the_caller() {
        if std::env::var_os(AGAIN).is_some() {
            let load = || {
                // SAFETY: a copy of a DLL of the system, freed before the next use.
                unsafe { LoadLibraryW(w!("te-probe.dll")).and_then(|dll| FreeLibrary(dll)) }
            };
            load().unwrap();
            let places = enter_system().unwrap();
            assert!(load().is_err());
            assert_eq!(std::env::current_dir().unwrap(), places.system);
            return;
        }
        let test = "dlls_come_from_neither_the_folder_nor_the_path_of_the_caller";
        let folder = Folder::new();
        let system = Places::of_system().unwrap().system;
        fs::copy(system.join("version.dll"), folder.0.join("te-probe.dll")).unwrap();
        let this = std::env::current_exe().unwrap();
        passes(again(&this, test, "").current_dir(&folder.0));
        passes(again(&this, test, "").env("PATH", &folder.0));
    }

    #[test]
    fn the_registry_of_the_user_does_not_say_how_to_start_a_program() {
        let system = Places::of_system().unwrap().system;
        let cmd = system.join("cmd.exe");
        if let Some(folder) = std::env::var_os(AGAIN) {
            let hive = HSTRING::from(Path::new(&folder).join("classes").as_os_str());
            let other = HSTRING::from(format!("\"{}\" /c exit 77", cmd.display()));
            let set = |root, key, value: &HSTRING| {
                let bytes = size_of_val::<[u16]>(value) + 2;
                // SAFETY: a NUL-terminated string and its size in bytes with the NUL.
                unsafe {
                    RegSetKeyValueW(
                        root,
                        key,
                        None,
                        REG_SZ.0,
                        Some(value.as_ptr().cast()),
                        bytes as u32,
                    )
                }
                .ok()
                .unwrap();
            };
            // A registry in a file of the test's own stands in for the one Windows puts together
            // from the user's and the system's, in this process only.
            let mut root = HKEY::default();
            // SAFETY: the strings outlive the call; the key stays open until the process ends.
            unsafe { RegLoadAppKeyW(&hive, &mut root, KEY_ALL_ACCESS.0, 0, None) }
                .ok()
                .unwrap();
            set(root, w!(".exe"), &HSTRING::from("exefile"));
            set(root, w!("exefile\\shell\\open\\command"), &other);
            // SAFETY: a key that is open.
            unsafe { RegOverridePredefKey(HKEY_CLASSES_ROOT, Some(root)) }
                .ok()
                .unwrap();
            // This program opens no window, and ends with 101 for an option it does not know.
            let this = std::env::current_exe().unwrap();
            let start =
                |verb| start_and_wait(HWND::default(), verb, &this, "--no-such-option").unwrap();
            assert_eq!(start(w!("open")), 101);
            // Asks nobody where this runs as an administrator already.
            if is_elevated() {
                assert_eq!(start(w!("runas")), 101);
            }
            return;
        }
        let folder = Folder::new();
        passes(&mut again(
            &std::env::current_exe().unwrap(),
            "the_registry_of_the_user_does_not_say_how_to_start_a_program",
            &folder.0,
        ));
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
        let first = lock(&folder.0, access()).unwrap();
        let error = lock(&folder.0, access()).unwrap_err();
        assert_eq!(error.code(), ERROR_SHARING_VIOLATION.to_hresult());
        // Anyone may look at the attributes, and that must not stop the next install.
        let looking = look_at(&folder.0.join(LOCK));
        drop(first);
        drop(lock(&folder.0, access()).unwrap());
        drop(looking);
        assert_eq!(names(&folder.0), [LOCK]);
    }

    fn look_at(path: &Path) -> File {
        OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES.0)
            .share_mode(0)
            .open(path)
            .unwrap()
    }

    #[test]
    fn the_serials_take_the_place_of_the_old_ones() {
        let folder = Folder::new();
        let (work, install) = (folder.0.join("work"), folder.0.join("installed"));
        fs::create_dir(&work).unwrap();
        fs::create_dir(&install).unwrap();
        let kept = install.join(SERIALS);
        for (text, watched) in [("1", false), ("2", false), ("3", true)] {
            fs::write(work.join(SERIALS), text).unwrap();
            let looking = watched.then(|| look_at(&kept));
            keep_serials(&work, &install);
            drop(looking);
            assert_eq!(fs::read_to_string(&kept).unwrap(), text);
        }
    }

    #[test]
    fn the_owner_of_a_file_cannot_open_it_for_others() {
        // An administrator may do everything here.
        if is_elevated() {
            return;
        }
        let folder = Folder::new();
        let path = folder.0.join("owned");
        let list = ADMINISTRATORS_ONLY.strip_prefix("O:BAG:BA").unwrap();
        // Deleting is for the end of the test.
        create_folder(&path, &format!("{list}(A;;0x110000;;;WD)")).unwrap();
        let name = HSTRING::from(path.as_os_str());
        // SAFETY: a NUL-terminated string that outlives the call; no list means everyone.
        let changed = unsafe {
            SetNamedSecurityInfoW(
                &name,
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION,
                None,
                None,
                None,
                None,
            )
        };
        assert_eq!(changed, ERROR_ACCESS_DENIED);
        fs::remove_dir(&path).unwrap();
    }

    #[test]
    fn programs_start_without_the_modules_of_the_user() {
        let folder = Folder::new();
        let places = places(&folder.0);
        let powershell = places
            .system
            .join("WindowsPowerShell\\v1.0\\powershell.exe");
        let output = clean_command(&places, &powershell, &folder.0)
            .args(["-NoProfile", "-NonInteractive", "-Command"])
            .arg("$env:PSModulePath")
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&output.stdout).to_lowercase();
        let folders: Vec<&str> = said.trim().split(';').collect();
        assert!(!folders.is_empty());
        for folder in folders {
            let of_system = [&places.system, &places.program_files]
                .iter()
                .any(|place| folder.starts_with(&place.to_string_lossy().to_lowercase()));
            assert!(of_system, "{folder}");
        }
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
                fs::write(work.join(SERIALS), "serial.dev = 7").unwrap();
                Ok("9.9.9".to_owned())
            },
        )
        .unwrap();
        let work = seen.into_inner();
        assert_eq!(work.parent(), Some(install.as_path()));
        assert_eq!(names(&install), [SERIALS]);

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
            let verify = |work: &Path, _| {
                fs::write(work.join(SERIALS), "serial.dev = 7").unwrap();
                verified.map(str::to_owned).map_err(str::to_owned)
            };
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
        // The same words whatever is wrong with the files.
        let dev = arguments(&folder.0, "dev");
        assert_eq!(run(&dev, Ok("9.9.9")), failed(UNREADABLE));
        fs::write(folder.0.join(INDEX), vec![b'x'; MAX_INDEX as usize + 1]).unwrap();
        assert_eq!(run(&dev, Ok("9.9.9")), failed(UNREADABLE));
    }

    #[test]
    fn a_script_that_ends_with_a_code_has_failed() {
        // Without PATHEXT PowerShell opens a program like a document: in a window, and without
        // its exit code.
        let program = "$env:PATHEXT = '.EXE'\n& \"$env:SystemRoot\\System32\\cmd.exe\" /c exit 5";
        let checked = format!("{program}\nif ($LASTEXITCODE -ne 5) {{ throw 'not run' }}\nexit 0");
        for (script, failure) in [
            ("exit 5", Some("install.ps1 沒有完成（結束碼 5）")),
            (&checked, None),
            // What a program it ran says is for the script to judge.
            (program, None),
            (
                "Remove-Item C:\\none\\none -ErrorAction SilentlyContinue",
                None,
            ),
        ] {
            let folder = Folder::new();
            let install = folder.0.join("installed");
            fs::create_dir(&install).unwrap();
            let download = download(&folder.0, &format!("param([switch]$Update)\n{script}\n"));
            let done = apply(
                &places(&install),
                &arguments(&download, "dev"),
                access(),
                |_, _| Ok("9.9.9".to_owned()),
            );
            let reason = done.err().map(|failure| failure.reason);
            assert_eq!(reason.as_deref(), failure, "{script}");
        }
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
        Security::new(ADMINISTRATORS_ONLY).unwrap();
        assert!(!can_install());
    }
}
