use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicPtr, Ordering};

use windows::Win32::Foundation::{
    CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_POINTER, E_UNEXPECTED, HINSTANCE, HMODULE,
    S_FALSE,
};
use windows::Win32::System::Com::{IClassFactory, IClassFactory_Impl};
use windows::Win32::System::SystemServices::DLL_PROCESS_ATTACH;
use windows::Win32::UI::TextServices::{ITfFnConfigure, ITfFunction};
use windows::core::{BOOL, GUID, HRESULT, IUnknown, Interface, Ref, Result, implement};

use crate::guids::CLSID_TEXT_SERVICE;
use crate::launch::Configure;
use crate::logger::APP;
use crate::tip::TextService;

static MODULE: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

/// Apartment-threaded data inside a COM object. windows-rs requires every implementation to
/// be `Send + Sync` because an agile object may be called from any thread. The text service
/// is registered with `ThreadingModel=Apartment` and its objects are declared
/// `Agile = false`, so COM marshals cross-apartment calls and only the creating thread ever
/// touches this data.
pub struct Apartment<T>(pub T);

// SAFETY: see the type documentation; access is confined to the object's apartment thread.
unsafe impl<T> Send for Apartment<T> {}
// SAFETY: as above.
unsafe impl<T> Sync for Apartment<T> {}

impl<T> std::ops::Deref for Apartment<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

pub fn module() -> HMODULE {
    HMODULE(MODULE.load(Ordering::Relaxed))
}

/// Runs a COM method body, turning a panic into `E_UNEXPECTED`. The DLL lives inside other
/// people's processes: a panic must never unwind into them or abort them.
pub fn guard<T>(body: impl FnOnce() -> Result<T>) -> Result<T> {
    catch_unwind(AssertUnwindSafe(body)).unwrap_or_else(|payload| {
        let reason = payload
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
            .unwrap_or("unknown");
        log::error!(target: APP, "panic in a COM method: {reason}");
        Err(E_UNEXPECTED.into())
    })
}

#[implement(IClassFactory)]
struct ClassFactory;

impl IClassFactory_Impl for ClassFactory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<IUnknown>,
        iid: *const GUID,
        object: *mut *mut c_void,
    ) -> Result<()> {
        guard(|| {
            if object.is_null() {
                return Err(E_POINTER.into());
            }
            // SAFETY: checked non-null; COM callers pass a writable out pointer.
            unsafe { *object = std::ptr::null_mut() };
            if outer.is_some() {
                return Err(CLASS_E_NOAGGREGATION.into());
            }
            if iid.is_null() {
                return Err(E_POINTER.into());
            }
            // SAFETY: checked non-null; COM callers pass a readable interface ID.
            let wanted = unsafe { *iid };
            let service: IUnknown = if wanted == ITfFnConfigure::IID || wanted == ITfFunction::IID {
                Configure::new().into()
            } else {
                TextService::new().into()
            };
            // SAFETY: `iid` and `object` come from the caller under the COM contract.
            unsafe { service.query(iid, object).ok() }
        })
    }

    fn LockServer(&self, _lock: BOOL) -> Result<()> {
        Ok(())
    }
}

#[unsafe(no_mangle)]
extern "system" fn DllMain(module: HINSTANCE, reason: u32, _reserved: *mut c_void) -> BOOL {
    if reason == DLL_PROCESS_ATTACH {
        MODULE.store(module.0, Ordering::Relaxed);
    }
    BOOL::from(true)
}

/// # Safety
/// Called by COM with valid pointers.
#[unsafe(no_mangle)]
unsafe extern "system" fn DllGetClassObject(
    clsid: *const GUID,
    iid: *const GUID,
    object: *mut *mut c_void,
) -> HRESULT {
    if clsid.is_null() || iid.is_null() || object.is_null() {
        return E_POINTER;
    }
    // SAFETY: checked non-null above; COM passes valid pointers.
    unsafe {
        *object = std::ptr::null_mut();
        if *clsid != CLSID_TEXT_SERVICE {
            return CLASS_E_CLASSNOTAVAILABLE;
        }
        let factory: IUnknown = ClassFactory.into();
        factory.query(iid, object)
    }
}

/// TSF keeps a text service loaded for the life of the thread; unloading it while the
/// thread manager may still call back is never worth the risk.
#[unsafe(no_mangle)]
extern "system" fn DllCanUnloadNow() -> HRESULT {
    S_FALSE
}

#[unsafe(no_mangle)]
extern "system" fn DllRegisterServer() -> HRESULT {
    guard(crate::register::register).into()
}

#[unsafe(no_mangle)]
extern "system" fn DllUnregisterServer() -> HRESULT {
    guard(crate::register::unregister).into()
}
