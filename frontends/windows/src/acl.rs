//! Read access for text services inside app containers (Store applications, the Start menu
//! search box): they may only read files that grant ALL APPLICATION PACKAGES or ALL RESTRICTED
//! APPLICATION PACKAGES. Compiled into the DLL, te-settings.exe and te-plugin.exe.

use std::ffi::c_void;
use std::path::Path;

use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{
    ConvertStringSidToSidW, EXPLICIT_ACCESS_W, GRANT_ACCESS, GetNamedSecurityInfoW,
    NO_MULTIPLE_TRUSTEE, SE_FILE_OBJECT, SetEntriesInAclW, SetNamedSecurityInfoW, TRUSTEE_IS_SID,
    TRUSTEE_IS_WELL_KNOWN_GROUP, TRUSTEE_W,
};
use windows::Win32::Security::{
    ACL, DACL_SECURITY_INFORMATION, NO_INHERITANCE, PSECURITY_DESCRIPTOR, PSID,
    SUB_CONTAINERS_AND_OBJECTS_INHERIT,
};
use windows::Win32::Storage::FileSystem::FILE_GENERIC_READ;
use windows::core::{HSTRING, PWSTR, w};

/// Memory the security functions allocate with LocalAlloc.
struct Local(*mut c_void);

impl Drop for Local {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: allocated by the security function that returned it; freed once.
            unsafe { LocalFree(Some(HLOCAL(self.0))) };
        }
    }
}

/// Grants app containers read access to `path`; with `inherit`, a folder passes it on to the
/// files and folders later created in it.
pub fn allow_app_containers(path: &Path, inherit: bool) -> windows::core::Result<()> {
    let name = HSTRING::from(path.as_os_str());
    let mut dacl: *mut ACL = std::ptr::null_mut();
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: out-pointers to locals; the descriptor, which holds `dacl`, is freed by `_owner`.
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
    .ok()?;
    let _owner = Local(descriptor.0);
    let mut sids = Vec::new();
    for text in [w!("S-1-15-2-1"), w!("S-1-15-2-2")] {
        let mut sid = PSID::default();
        // SAFETY: a constant SID string; the SID is freed when `sids` goes.
        unsafe { ConvertStringSidToSidW(text, &mut sid) }?;
        sids.push(Local(sid.0));
    }
    let inheritance = if inherit {
        SUB_CONTAINERS_AND_OBJECTS_INHERIT
    } else {
        NO_INHERITANCE
    };
    let entries: Vec<EXPLICIT_ACCESS_W> = sids
        .iter()
        .map(|sid| EXPLICIT_ACCESS_W {
            grfAccessPermissions: FILE_GENERIC_READ.0,
            grfAccessMode: GRANT_ACCESS,
            grfInheritance: inheritance,
            Trustee: TRUSTEE_W {
                pMultipleTrustee: std::ptr::null_mut(),
                MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
                TrusteeForm: TRUSTEE_IS_SID,
                TrusteeType: TRUSTEE_IS_WELL_KNOWN_GROUP,
                // With TRUSTEE_IS_SID the name field carries the SID.
                ptstrName: PWSTR(sid.0.cast()),
            },
        })
        .collect();
    let mut merged: *mut ACL = std::ptr::null_mut();
    // SAFETY: `dacl` stays valid while `_owner` lives; `merged` is freed by `_merged`.
    unsafe { SetEntriesInAclW(Some(&entries), Some(dacl), &mut merged) }.ok()?;
    let _merged = Local(merged.cast());
    // SAFETY: `merged` is a valid ACL for the duration of the call.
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
}
