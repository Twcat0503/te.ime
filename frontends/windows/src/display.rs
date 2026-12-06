//! The display attribute of the composition. Applications that draw text themselves (Word,
//! browsers, terminals) only mark the composition when its range carries one; without it the
//! composition looks like text already typed.

use std::sync::atomic::{AtomicUsize, Ordering};

use windows::Win32::Foundation::{E_INVALIDARG, E_NOTIMPL, S_FALSE};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::TextServices::{
    CLSID_TF_CategoryMgr, GUID_PROP_ATTRIBUTE, IEnumTfDisplayAttributeInfo,
    IEnumTfDisplayAttributeInfo_Impl, ITfCategoryMgr, ITfContext, ITfDisplayAttributeInfo,
    ITfDisplayAttributeInfo_Impl, ITfRange, TF_ATTR_INPUT, TF_DISPLAYATTRIBUTE, TF_LS_DOT,
};
use windows::core::{BSTR, GUID, Result, implement};

use crate::com::guard;
use crate::guids::GUID_DISPLAY_ATTRIBUTE_INPUT;
use crate::variant;

const ATTRIBUTES: usize = 1;

/// Colours are left to the application so the underline follows light, dark and high
/// contrast themes.
fn input_attribute() -> TF_DISPLAYATTRIBUTE {
    TF_DISPLAYATTRIBUTE {
        lsStyle: TF_LS_DOT,
        bAttr: TF_ATTR_INPUT,
        ..Default::default()
    }
}

#[implement(ITfDisplayAttributeInfo)]
struct InputAttribute;

impl ITfDisplayAttributeInfo_Impl for InputAttribute_Impl {
    fn GetGUID(&self) -> Result<GUID> {
        Ok(GUID_DISPLAY_ATTRIBUTE_INPUT)
    }

    fn GetDescription(&self) -> Result<BSTR> {
        Ok(BSTR::from("te.ime 組字"))
    }

    fn GetAttributeInfo(&self, info: *mut TF_DISPLAYATTRIBUTE) -> Result<()> {
        if info.is_null() {
            return Err(E_INVALIDARG.into());
        }
        // SAFETY: checked non-null; TSF passes a writable structure.
        unsafe { info.write(input_attribute()) };
        Ok(())
    }

    fn SetAttributeInfo(&self, _info: *const TF_DISPLAYATTRIBUTE) -> Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn Reset(&self) -> Result<()> {
        Ok(())
    }
}

#[implement(IEnumTfDisplayAttributeInfo)]
#[derive(Debug)]
pub struct AttributeEnum {
    next: AtomicUsize,
}

impl AttributeEnum {
    pub fn new() -> Self {
        Self {
            next: AtomicUsize::new(0),
        }
    }
}

impl IEnumTfDisplayAttributeInfo_Impl for AttributeEnum_Impl {
    fn Clone(&self) -> Result<IEnumTfDisplayAttributeInfo> {
        Ok(AttributeEnum {
            next: AtomicUsize::new(self.next.load(Ordering::Relaxed)),
        }
        .into())
    }

    fn Next(
        &self,
        count: u32,
        infos: *mut Option<ITfDisplayAttributeInfo>,
        fetched: *mut u32,
    ) -> Result<()> {
        guard(|| {
            if infos.is_null() {
                return Err(E_INVALIDARG.into());
            }
            let mut written = 0;
            while written < count && self.next.load(Ordering::Relaxed) < ATTRIBUTES {
                // SAFETY: the caller provides room for `count` entries; `write` does not drop
                // the uninitialised value it replaces.
                unsafe {
                    infos
                        .add(written as usize)
                        .write(Some(InputAttribute.into()))
                };
                self.next.fetch_add(1, Ordering::Relaxed);
                written += 1;
            }
            if !fetched.is_null() {
                // SAFETY: checked non-null; the caller passes a writable count.
                unsafe { fetched.write(written) };
            }
            if written == count {
                Ok(())
            } else {
                Err(S_FALSE.into())
            }
        })
    }

    fn Reset(&self) -> Result<()> {
        self.next.store(0, Ordering::Relaxed);
        Ok(())
    }

    fn Skip(&self, count: u32) -> Result<()> {
        let next = self.next.load(Ordering::Relaxed);
        let target = next.saturating_add(count as usize);
        self.next.store(target.min(ATTRIBUTES), Ordering::Relaxed);
        if target <= ATTRIBUTES {
            Ok(())
        } else {
            Err(S_FALSE.into())
        }
    }
}

pub fn info(guid: *const GUID) -> Result<ITfDisplayAttributeInfo> {
    // SAFETY: TSF passes a valid GUID pointer or null.
    if guid.is_null() || unsafe { *guid } != GUID_DISPLAY_ATTRIBUTE_INPUT {
        return Err(E_INVALIDARG.into());
    }
    Ok(InputAttribute.into())
}

/// The atom that marks a range with the attribute. Creating the category manager needs COM;
/// in an application that never initialised it the composition simply has no underline.
pub fn register_atom() -> Result<u32> {
    // SAFETY: plain COM calls on this thread; the manager is released on return.
    unsafe {
        let categories: ITfCategoryMgr =
            CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER)?;
        categories.RegisterGUID(&GUID_DISPLAY_ATTRIBUTE_INPUT)
    }
}

pub fn apply(cookie: u32, context: &ITfContext, range: &ITfRange, atom: u32) -> Result<()> {
    // Atoms are small positive numbers; the property stores them as VT_I4.
    let value = variant::i4(atom as i32);
    // SAFETY: called inside an edit session with its cookie; all objects are live.
    unsafe {
        context
            .GetProperty(&GUID_PROP_ATTRIBUTE)?
            .SetValue(cookie, range, &value)
    }
}

pub fn clear(cookie: u32, context: &ITfContext, range: &ITfRange) -> Result<()> {
    // SAFETY: called inside an edit session with its cookie; all objects are live.
    unsafe {
        context
            .GetProperty(&GUID_PROP_ATTRIBUTE)?
            .Clear(cookie, range)
    }
}
