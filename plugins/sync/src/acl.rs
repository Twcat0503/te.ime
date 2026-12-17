//! Grants Windows AppContainer processes (Store apps, Start search) read access to the te.ime
//! folder when `te-sync` creates or updates synced files before `teime.dll` or `te-settings.exe`
//! has run on a new device (docs/adr/0026-forgetting-and-the-shared-folder.md).

use std::path::Path;

#[cfg(windows)]
pub fn allow_app_containers(path: &Path) -> std::io::Result<()> {
    use std::ffi::c_void;

    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Authorization::{
        ConvertStringSidToSidW, EXPLICIT_ACCESS_W, GRANT_ACCESS, GetNamedSecurityInfoW,
        NO_MULTIPLE_TRUSTEE, SE_FILE_OBJECT, SetEntriesInAclW, SetNamedSecurityInfoW,
        TRUSTEE_IS_SID, TRUSTEE_IS_WELL_KNOWN_GROUP, TRUSTEE_W,
    };
    use windows::Win32::Security::{
        ACL, DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
        SUB_CONTAINERS_AND_OBJECTS_INHERIT,
    };
    use windows::Win32::Storage::FileSystem::FILE_GENERIC_READ;
    use windows::core::{HSTRING, PWSTR, w};

    struct Local(*mut c_void);

    impl Drop for Local {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: allocated by the Windows security API that returned it; freed once.
                unsafe { LocalFree(Some(HLOCAL(self.0))) };
            }
        }
    }

    let name = HSTRING::from(path.as_os_str());
    let mut dacl: *mut ACL = std::ptr::null_mut();
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: out-pointers to locals; the descriptor owning `dacl` is freed by `_owner`.
    unsafe {
        GetNamedSecurityInfoW(
            &name,
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(&mut dacl),
            None,
            &mut descriptor,
        )
    }
    .ok()
    .map_err(std::io::Error::other)?;
    let _owner = Local(descriptor.0);

    let mut sids = Vec::with_capacity(2);
    for text in [w!("S-1-15-2-1"), w!("S-1-15-2-2")] {
        let mut sid = PSID::default();
        // SAFETY: constant SID literal; freed when `sids` drops.
        unsafe { ConvertStringSidToSidW(text, &mut sid) }.map_err(std::io::Error::other)?;
        sids.push(Local(sid.0));
    }
    let entries: Vec<EXPLICIT_ACCESS_W> = sids
        .iter()
        .map(|sid| EXPLICIT_ACCESS_W {
            grfAccessPermissions: FILE_GENERIC_READ.0,
            grfAccessMode: GRANT_ACCESS,
            grfInheritance: SUB_CONTAINERS_AND_OBJECTS_INHERIT,
            Trustee: TRUSTEE_W {
                pMultipleTrustee: std::ptr::null_mut(),
                MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
                TrusteeForm: TRUSTEE_IS_SID,
                TrusteeType: TRUSTEE_IS_WELL_KNOWN_GROUP,
                ptstrName: PWSTR(sid.0.cast()),
            },
        })
        .collect();
    let mut merged: *mut ACL = std::ptr::null_mut();
    // SAFETY: `dacl` stays valid while `_owner` lives; `merged` is freed by `_merged`.
    unsafe { SetEntriesInAclW(Some(&entries), Some(dacl), &mut merged) }
        .ok()
        .map_err(std::io::Error::other)?;
    let _merged = Local(merged.cast());
    // SAFETY: `merged` is a valid ACL until `_merged` drops.
    unsafe {
        SetNamedSecurityInfoW(
            &name,
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(merged),
            None,
        )
    }
    .ok()
    .map_err(std::io::Error::other)
}

#[cfg(not(windows))]
pub fn allow_app_containers(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn grants_app_container_read_access_on_windows_folder() {
        let dir = std::env::temp_dir().join(format!("te-sync-acl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        allow_app_containers(&dir).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
