//! Protects the derived group key and hub bearer secret with the operating system's native
//! credential facility without adding third-party crates:
//! - Windows: DPAPI (`CryptProtectData` / `CryptUnprotectData`), bound to the current user and
//!   stored inline in `sync.ini` so isolated `--state-dir` instances never collide.
//! - macOS: Keychain via `/usr/bin/security -i` (secrets passed on stdin as hex, never argv).
//! - Linux: Secret Service via `secret-tool` (secrets passed on stdin as hex, never argv).
//!
//! When a headless environment has no unlocked keyring, or when `TE_SYNC_KEYRING=file` is set,
//! secrets fall back to the private `0600` `sync.ini` file.

use std::io;

use crate::crypto::hex;
#[cfg(any(windows, unix))]
use crate::crypto::unhex_vec;

/// Override for tests and headless environments: `TE_SYNC_KEYRING=file` forces file storage.
const ENV_KEYRING: &str = "TE_SYNC_KEYRING";
#[cfg(unix)]
const KEYRING_SERVICE: &str = "te.ime.sync";

/// Which secret is being protected; used as distinct DPAPI entropy and keyring account prefix so
/// a group key and hub secret cannot be substituted for one another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    GroupKey,
    HubSecret,
}

impl Purpose {
    #[cfg(windows)]
    fn entropy(self) -> &'static [u8] {
        match self {
            Purpose::GroupKey => b"te.ime.sync.group-key.v1",
            Purpose::HubSecret => b"te.ime.sync.hub-secret.v1",
        }
    }

    #[cfg(unix)]
    fn account(self, device: &str) -> String {
        match self {
            Purpose::GroupKey => format!("key:{device}"),
            Purpose::HubSecret => format!("secret:{device}"),
        }
    }
}

/// How a device's secrets are currently persisted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StorageKind {
    Dpapi,
    Keychain,
    SecretService,
    #[default]
    File,
}

impl StorageKind {
    pub fn id(self) -> &'static str {
        match self {
            StorageKind::Dpapi => "windows-dpapi",
            StorageKind::Keychain => "macos-keychain",
            StorageKind::SecretService => "linux-secret-service",
            StorageKind::File => "file",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            StorageKind::Dpapi => "Windows DPAPI",
            StorageKind::Keychain => "macOS Keychain",
            StorageKind::SecretService => "Linux Secret Service",
            StorageKind::File => "本機設定檔（僅限本人讀取）",
        }
    }
}

/// Representation written to `sync.ini`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoredSecret {
    Dpapi(String),
    Keychain(String),
    SecretService(String),
    Plain(String),
}

impl StoredSecret {
    pub fn kind(&self) -> StorageKind {
        match self {
            StoredSecret::Dpapi(_) => StorageKind::Dpapi,
            StoredSecret::Keychain(_) => StorageKind::Keychain,
            StoredSecret::SecretService(_) => StorageKind::SecretService,
            StoredSecret::Plain(_) => StorageKind::File,
        }
    }
}

/// Account names stored in `sync.ini` for external keyrings are restricted to safe ASCII tokens.
#[cfg(any(unix, test))]
pub fn valid_account(account: &str) -> bool {
    (1..=80).contains(&account.len())
        && account
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b':' | b'-' | b'_'))
}

fn force_file_storage() -> bool {
    std::env::var(ENV_KEYRING)
        .map(|v| v.eq_ignore_ascii_case("file"))
        .unwrap_or(false)
}

/// Stores `plaintext` in the platform's credential store when available, falling back to
/// [`StoredSecret::Plain`] when disabled or unavailable in a headless session.
pub fn store(purpose: Purpose, device: &str, plaintext: &str) -> StoredSecret {
    let _ = device;
    if force_file_storage() {
        return StoredSecret::Plain(plaintext.to_owned());
    }
    #[cfg(windows)]
    {
        if let Ok(blob) = dpapi_protect(purpose.entropy(), plaintext.as_bytes()) {
            return StoredSecret::Dpapi(hex(&blob));
        }
    }
    #[cfg(target_os = "macos")]
    {
        let account = purpose.account(device);
        if valid_account(&account) && keychain_store(&account, &hex(plaintext.as_bytes())).is_ok() {
            return StoredSecret::Keychain(account);
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let account = purpose.account(device);
        if valid_account(&account)
            && secret_service_store(&account, &hex(plaintext.as_bytes())).is_ok()
        {
            return StoredSecret::SecretService(account);
        }
    }
    let _ = (purpose, hex(b""));
    StoredSecret::Plain(plaintext.to_owned())
}

/// Recovers the plaintext secret described by `stored`.
pub fn load(purpose: Purpose, stored: &StoredSecret) -> io::Result<String> {
    let _ = purpose;
    match stored {
        StoredSecret::Plain(plain) => Ok(plain.clone()),
        StoredSecret::Dpapi(blob_hex) => load_dpapi(purpose, blob_hex),
        StoredSecret::Keychain(account) => load_keychain(account),
        StoredSecret::SecretService(account) => load_secret_service(account),
    }
}

/// Removes any entry previously stored in an external OS keyring for `(purpose, device)`.
/// Best-effort: missing entries or headless environments are ignored.
pub fn delete(purpose: Purpose, device: &str) {
    let _ = (purpose, device);
    #[cfg(target_os = "macos")]
    {
        let account = purpose.account(device);
        if valid_account(&account) {
            let _ = keychain_delete(&account);
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let account = purpose.account(device);
        if valid_account(&account) {
            let _ = secret_service_delete(&account);
        }
    }
}

#[cfg(windows)]
fn load_dpapi(purpose: Purpose, blob_hex: &str) -> io::Result<String> {
    let blob = unhex_vec(blob_hex).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "同步設定檔中的 DPAPI 金鑰格式不正確",
        )
    })?;
    let bytes = dpapi_unprotect(purpose.entropy(), &blob).map_err(|_| {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            "無法解密本機保存的同步金鑰（可能換了使用者或裝置）：請重新執行 te-sync setup",
        )
    })?;
    String::from_utf8(bytes)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "解密後的同步金鑰格式不正確"))
}

#[cfg(not(windows))]
fn load_dpapi(_purpose: Purpose, _blob_hex: &str) -> io::Result<String> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "此設定檔的金鑰由 Windows DPAPI 保護，無法在此系統讀取：請重新執行 te-sync setup",
    ))
}

#[cfg(target_os = "macos")]
fn load_keychain(account: &str) -> io::Result<String> {
    if !valid_account(account) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "同步設定檔中的 Keychain 帳號名稱不正確",
        ));
    }
    let encoded = keychain_load(account).map_err(|_| {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            "無法從 macOS Keychain 讀取同步金鑰：請確認鑰匙圈已解鎖，或重新執行 te-sync setup",
        )
    })?;
    decode_hex_secret(&encoded)
}

#[cfg(not(target_os = "macos"))]
fn load_keychain(_account: &str) -> io::Result<String> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "此設定檔的金鑰由 macOS Keychain 保護，無法在此系統讀取：請重新執行 te-sync setup",
    ))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn load_secret_service(account: &str) -> io::Result<String> {
    if !valid_account(account) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "同步設定檔中的 Secret Service 帳號名稱不正確",
        ));
    }
    let encoded = secret_service_load(account).map_err(|_| {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            "無法從 Linux Secret Service 讀取同步金鑰：請確認鑰匙圈已解鎖，或重新執行 te-sync setup",
        )
    })?;
    decode_hex_secret(&encoded)
}

#[cfg(not(all(unix, not(target_os = "macos"))))]
fn load_secret_service(_account: &str) -> io::Result<String> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "此設定檔的金鑰由 Linux Secret Service 保護，無法在此系統讀取：請重新執行 te-sync setup",
    ))
}

#[cfg(unix)]
fn decode_hex_secret(encoded: &str) -> io::Result<String> {
    let bytes = unhex_vec(encoded).ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidData, "憑證庫中的同步金鑰格式不正確")
    })?;
    String::from_utf8(bytes)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "憑證庫中的同步金鑰格式不正確"))
}

#[cfg(windows)]
fn dpapi_protect(entropy: &[u8], plaintext: &[u8]) -> io::Result<Vec<u8>> {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData,
    };
    use windows::core::w;

    let mut input = plaintext.to_vec();
    let mut ent = entropy.to_vec();
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(input.len())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "金鑰過長"))?,
        pbData: input.as_mut_ptr(),
    };
    let ent_blob = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(ent.len())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "熵值過長"))?,
        pbData: ent.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB::default();
    // SAFETY: `in_blob` and `ent_blob` point to valid buffers for the duration of the call;
    // `out_blob.pbData` is allocated by DPAPI on success and freed via `LocalFree` below.
    unsafe {
        CryptProtectData(
            &in_blob,
            w!("te.ime te-sync"),
            Some(&ent_blob),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    }
    .map_err(io::Error::other)?;
    // SAFETY: `out_blob.pbData` is valid for `out_blob.cbData` bytes until freed with `LocalFree`.
    let protected = unsafe {
        let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let vec = slice.to_vec();
        LocalFree(Some(HLOCAL(out_blob.pbData.cast())));
        vec
    };
    Ok(protected)
}

#[cfg(windows)]
fn dpapi_unprotect(entropy: &[u8], protected: &[u8]) -> io::Result<Vec<u8>> {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptUnprotectData,
    };

    let mut input = protected.to_vec();
    let mut ent = entropy.to_vec();
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(input.len())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "密文過長"))?,
        pbData: input.as_mut_ptr(),
    };
    let ent_blob = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(ent.len())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "熵值過長"))?,
        pbData: ent.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB::default();
    // SAFETY: `in_blob` and `ent_blob` point to valid buffers; `out_blob.pbData` is allocated by
    // DPAPI on success and freed via `LocalFree` below.
    unsafe {
        CryptUnprotectData(
            &in_blob,
            None,
            Some(&ent_blob),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    }
    .map_err(io::Error::other)?;
    // SAFETY: `out_blob.pbData` is valid for `out_blob.cbData` bytes until freed with `LocalFree`.
    let plain = unsafe {
        let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let vec = slice.to_vec();
        LocalFree(Some(HLOCAL(out_blob.pbData.cast())));
        vec
    };
    Ok(plain)
}

#[cfg(target_os = "macos")]
fn keychain_store(account: &str, hex_value: &str) -> io::Result<()> {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let mut child = Command::new("/usr/bin/security")
        .arg("-i")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        writeln!(
            stdin,
            "add-generic-password -U -s {KEYRING_SERVICE} -a {account} -w {hex_value}"
        )?;
    }
    let status = child.wait()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other("security add-generic-password failed"))
    }
}

#[cfg(target_os = "macos")]
fn keychain_load(account: &str) -> io::Result<String> {
    use std::process::Command;

    let output = Command::new("/usr/bin/security")
        .args([
            "find-generic-password",
            "-s",
            KEYRING_SERVICE,
            "-a",
            account,
            "-w",
        ])
        .output()?;
    if !output.status.success() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "keychain entry not found",
        ));
    }
    String::from_utf8(output.stdout)
        .map(|s| s.trim().to_owned())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "non-utf8 keychain output"))
}

#[cfg(target_os = "macos")]
fn keychain_delete(account: &str) -> io::Result<()> {
    use std::process::{Command, Stdio};

    let status = Command::new("/usr/bin/security")
        .args([
            "delete-generic-password",
            "-s",
            KEYRING_SERVICE,
            "-a",
            account,
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other("security delete-generic-password failed"))
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn secret_service_store(account: &str, hex_value: &str) -> io::Result<()> {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let mut child = Command::new("secret-tool")
        .args([
            "store",
            "--label=te.ime-sync",
            "service",
            KEYRING_SERVICE,
            "account",
            account,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(hex_value.as_bytes())?;
    }
    let status = child.wait()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other("secret-tool store failed"))
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn secret_service_load(account: &str) -> io::Result<String> {
    use std::process::Command;

    let output = Command::new("secret-tool")
        .args(["lookup", "service", KEYRING_SERVICE, "account", account])
        .output()?;
    if !output.status.success() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "secret-tool lookup failed",
        ));
    }
    String::from_utf8(output.stdout)
        .map(|s| s.trim().to_owned())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "non-utf8 secret-tool output"))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn secret_service_delete(account: &str) -> io::Result<()> {
    use std::process::{Command, Stdio};

    let status = Command::new("secret-tool")
        .args(["clear", "service", KEYRING_SERVICE, "account", account])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other("secret-tool clear failed"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_account_rejects_injection_characters() {
        assert!(valid_account("key:0123456789abcdef"));
        assert!(valid_account("secret:deadbeef01234567"));
        for bad in ["", "a b", "a\nb", "a\"b", "a/b", "a;b"] {
            assert!(!valid_account(bad), "{bad}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn dpapi_round_trips_and_enforces_purpose_entropy() {
        let protected = store(Purpose::GroupKey, "0123456789abcdef", "deadbeef");
        assert!(matches!(protected, StoredSecret::Dpapi(_)));
        assert_eq!(load(Purpose::GroupKey, &protected).unwrap(), "deadbeef");
        // Entropy mismatch prevents swapping a group key blob for a hub secret.
        assert!(load(Purpose::HubSecret, &protected).is_err());
        assert!(load(Purpose::GroupKey, &StoredSecret::Dpapi("0011".to_owned())).is_err());
    }
}
