//! `regsvr32` registration: the COM in-process server, the TSF input profile and the
//! categories that tell Windows what the text service supports.

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize,
};
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey,
    RegCreateKeyExW, RegDeleteTreeW, RegSetValueExW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::HKL;
use windows::Win32::UI::TextServices::{
    CLSID_TF_CategoryMgr, CLSID_TF_InputProcessorProfiles, GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER,
    GUID_TFCAT_TIP_KEYBOARD, GUID_TFCAT_TIPCAP_COMLESS, GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT,
    GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT, ITfCategoryMgr, ITfInputProcessorProfileMgr,
};
use windows::core::{GUID, HSTRING, PCWSTR, Result};

use crate::com::module;
use crate::guids::{CLSID_TEXT_SERVICE, DISPLAY_NAME, GUID_PROFILE, LANGID_ZH_TW};

/// Immersive support lets Store apps, the Start menu and search load the text service; it
/// requires the DLL to be readable by app containers (installed under Program Files). The
/// display attribute provider category is how applications find the composition underline.
/// COM-less: nothing at run time depends on COM being initialised except the underline,
/// which is skipped when it is not.
const CATEGORIES: [GUID; 5] = [
    GUID_TFCAT_TIP_KEYBOARD,
    GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT,
    GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT,
    GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER,
    GUID_TFCAT_TIPCAP_COMLESS,
];

fn clsid_key() -> String {
    format!("Software\\Classes\\CLSID\\{{{CLSID_TEXT_SERVICE:?}}}")
}

fn module_path() -> Result<Vec<u16>> {
    let mut buffer = vec![0u16; 1024];
    // SAFETY: the buffer is writable and its length is passed along.
    let len = unsafe { GetModuleFileNameW(Some(module()), &mut buffer) } as usize;
    if len == 0 || len >= buffer.len() {
        return Err(windows::core::Error::from_thread());
    }
    buffer.truncate(len);
    Ok(buffer)
}

fn check(code: WIN32_ERROR) -> Result<()> {
    if code == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(code.to_hresult().into())
    }
}

/// Writes a `REG_SZ` value (UTF-16 with its terminating NUL) under HKLM.
fn set_string(subkey: &str, name: Option<&str>, value: &[u16]) -> Result<()> {
    let mut data: Vec<u8> = value.iter().flat_map(|unit| unit.to_le_bytes()).collect();
    data.extend_from_slice(&[0, 0]);
    let name = name.map(HSTRING::from);
    let mut key = HKEY::default();
    // SAFETY: all pointers refer to live locals; the key is closed below.
    unsafe {
        check(RegCreateKeyExW(
            HKEY_LOCAL_MACHINE,
            &HSTRING::from(subkey),
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut key,
            None,
        ))?;
        let value_name = name.as_ref().map_or(PCWSTR::null(), |n| PCWSTR(n.as_ptr()));
        let result = check(RegSetValueExW(key, value_name, None, REG_SZ, Some(&data)));
        let _ = RegCloseKey(key);
        result
    }
}

/// COM must be initialised on the calling thread; `regsvr32` normally has done it already.
fn with_com<T>(body: impl FnOnce() -> Result<T>) -> Result<T> {
    // SAFETY: balanced with CoUninitialize when this call initialised COM.
    let initialised = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    let result = body();
    if initialised {
        // SAFETY: matches the successful CoInitializeEx above.
        unsafe { CoUninitialize() };
    }
    result
}

pub fn register() -> Result<()> {
    let path = module_path()?;
    let key = clsid_key();
    set_string(&key, None, &DISPLAY_NAME.encode_utf16().collect::<Vec<_>>())?;
    set_string(&format!("{key}\\InprocServer32"), None, &path)?;
    set_string(
        &format!("{key}\\InprocServer32"),
        Some("ThreadingModel"),
        &"Apartment".encode_utf16().collect::<Vec<_>>(),
    )?;
    with_com(|| {
        let name: Vec<u16> = DISPLAY_NAME.encode_utf16().collect();
        // SAFETY: COM is initialised; arguments are live locals.
        unsafe {
            let profiles: ITfInputProcessorProfileMgr =
                CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)?;
            profiles.RegisterProfile(
                &CLSID_TEXT_SERVICE,
                LANGID_ZH_TW,
                &GUID_PROFILE,
                &name,
                &path,
                0,
                HKL::default(),
                0,
                true,
                0,
            )?;
            let categories: ITfCategoryMgr =
                CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER)?;
            for category in &CATEGORIES {
                categories.RegisterCategory(&CLSID_TEXT_SERVICE, category, &CLSID_TEXT_SERVICE)?;
            }
        }
        Ok(())
    })
}

/// Removes everything `register` wrote; parts already gone are not an error.
pub fn unregister() -> Result<()> {
    with_com(|| {
        // SAFETY: COM is initialised; arguments are live locals.
        unsafe {
            if let Ok(profiles) = CoCreateInstance::<_, ITfInputProcessorProfileMgr>(
                &CLSID_TF_InputProcessorProfiles,
                None,
                CLSCTX_INPROC_SERVER,
            ) {
                let _ =
                    profiles.UnregisterProfile(&CLSID_TEXT_SERVICE, LANGID_ZH_TW, &GUID_PROFILE, 0);
            }
            if let Ok(categories) = CoCreateInstance::<_, ITfCategoryMgr>(
                &CLSID_TF_CategoryMgr,
                None,
                CLSCTX_INPROC_SERVER,
            ) {
                for category in &CATEGORIES {
                    let _ = categories.UnregisterCategory(
                        &CLSID_TEXT_SERVICE,
                        category,
                        &CLSID_TEXT_SERVICE,
                    );
                }
            }
        }
        Ok(())
    })?;
    // SAFETY: deletes only this service's CLSID key.
    let deleted = unsafe { RegDeleteTreeW(HKEY_LOCAL_MACHINE, &HSTRING::from(clsid_key())) };
    if deleted == ERROR_FILE_NOT_FOUND {
        Ok(())
    } else {
        check(deleted)
    }
}
