//! The display attributes of the composition: one for its text and one for the phrase marked
//! inside it with Shift+←/→. Applications that draw text themselves (Word, browsers, terminals)
//! only mark the composition when its range carries one; without it the composition looks like
//! text already typed.

use std::sync::atomic::{AtomicUsize, Ordering};

use windows::Win32::Foundation::{E_INVALIDARG, E_NOTIMPL, S_FALSE};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::TextServices::{
    CLSID_TF_CategoryMgr, GUID_PROP_ATTRIBUTE, IEnumTfDisplayAttributeInfo,
    IEnumTfDisplayAttributeInfo_Impl, ITfCategoryMgr, ITfContext, ITfDisplayAttributeInfo,
    ITfDisplayAttributeInfo_Impl, ITfRange, TF_ATTR_INPUT, TF_ATTR_TARGET_CONVERTED,
    TF_DISPLAYATTRIBUTE, TF_LS_DOT, TF_LS_SOLID,
};
use windows::core::{BOOL, BSTR, GUID, Result, implement};

use crate::com::guard;
use crate::guids::{GUID_DISPLAY_ATTRIBUTE_INPUT, GUID_DISPLAY_ATTRIBUTE_MARKED};
use crate::variant;

#[derive(Debug, Clone, Copy)]
enum Kind {
    /// The composition.
    Input,
    /// The phrase marked inside it.
    Marked,
}

/// In the order they are enumerated.
const KINDS: [Kind; 2] = [Kind::Input, Kind::Marked];
const ATTRIBUTES: usize = KINDS.len();

impl Kind {
    fn guid(self) -> GUID {
        match self {
            Kind::Input => GUID_DISPLAY_ATTRIBUTE_INPUT,
            Kind::Marked => GUID_DISPLAY_ATTRIBUTE_MARKED,
        }
    }

    fn from_guid(guid: &GUID) -> Option<Self> {
        KINDS.into_iter().find(|kind| kind.guid() == *guid)
    }

    fn description(self) -> &'static str {
        match self {
            Kind::Input => "te.ime 組字",
            Kind::Marked => "te.ime 標記",
        }
    }

    /// Colours are left to the application so the underline follows light, dark and high
    /// contrast themes.
    fn attribute(self) -> TF_DISPLAYATTRIBUTE {
        match self {
            Kind::Input => TF_DISPLAYATTRIBUTE {
                lsStyle: TF_LS_DOT,
                bAttr: TF_ATTR_INPUT,
                ..Default::default()
            },
            // Applications draw the converted target as the active clause of a composition.
            Kind::Marked => TF_DISPLAYATTRIBUTE {
                lsStyle: TF_LS_SOLID,
                fBoldLine: BOOL::from(true),
                bAttr: TF_ATTR_TARGET_CONVERTED,
                ..Default::default()
            },
        }
    }
}

#[implement(ITfDisplayAttributeInfo)]
struct Attribute {
    kind: Kind,
}

impl ITfDisplayAttributeInfo_Impl for Attribute_Impl {
    fn GetGUID(&self) -> Result<GUID> {
        Ok(self.kind.guid())
    }

    fn GetDescription(&self) -> Result<BSTR> {
        Ok(BSTR::from(self.kind.description()))
    }

    fn GetAttributeInfo(&self, info: *mut TF_DISPLAYATTRIBUTE) -> Result<()> {
        if info.is_null() {
            return Err(E_INVALIDARG.into());
        }
        // SAFETY: checked non-null; TSF passes a writable structure.
        unsafe { info.write(self.kind.attribute()) };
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
                let kind = KINDS[self.next.fetch_add(1, Ordering::Relaxed)];
                // SAFETY: the caller provides room for `count` entries; `write` does not drop
                // the uninitialised value it replaces.
                unsafe {
                    infos
                        .add(written as usize)
                        .write(Some(Attribute { kind }.into()))
                };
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
    match unsafe { guid.as_ref() }.and_then(Kind::from_guid) {
        Some(kind) => Ok(Attribute { kind }.into()),
        None => Err(E_INVALIDARG.into()),
    }
}

/// The atoms that mark a range with each attribute.
#[derive(Debug, Clone, Copy)]
pub struct Atoms {
    /// For the whole composition.
    pub input: u32,
    /// For the phrase marked inside it.
    pub marked: u32,
}

/// Creating the category manager needs COM; in an application that never initialised it the
/// composition simply has no underline.
pub fn register_atoms() -> Result<Atoms> {
    // SAFETY: plain COM calls on this thread; the manager is released on return.
    unsafe {
        let categories: ITfCategoryMgr =
            CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER)?;
        Ok(Atoms {
            input: categories.RegisterGUID(&GUID_DISPLAY_ATTRIBUTE_INPUT)?,
            marked: categories.RegisterGUID(&GUID_DISPLAY_ATTRIBUTE_MARKED)?,
        })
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

#[cfg(test)]
mod tests {
    use super::*;

    fn attribute(guid: &GUID) -> TF_DISPLAYATTRIBUTE {
        let info = info(guid).unwrap();
        // SAFETY: live object.
        let named = unsafe { info.GetGUID() }.unwrap();
        assert_eq!(named, *guid);
        let mut attribute = TF_DISPLAYATTRIBUTE::default();
        // SAFETY: live object and a writable structure.
        unsafe { info.GetAttributeInfo(&mut attribute) }.unwrap();
        attribute
    }

    /// Fetches up to `wanted` attributes and returns their GUIDs.
    fn fetch(attributes: &IEnumTfDisplayAttributeInfo, wanted: usize) -> Vec<GUID> {
        let mut found = vec![None; wanted];
        let mut fetched = 0;
        // SAFETY: live object; the slice has room for `wanted` entries.
        unsafe { attributes.Next(&mut found, &mut fetched) }.unwrap();
        let guids: Vec<GUID> = found
            .iter()
            .flatten()
            .map(|info| {
                // SAFETY: live object.
                unsafe { info.GetGUID() }.unwrap()
            })
            .collect();
        assert_eq!(guids.len(), fetched as usize);
        guids
    }

    #[test]
    fn each_guid_gives_its_own_attribute() {
        let input = attribute(&GUID_DISPLAY_ATTRIBUTE_INPUT);
        assert_eq!(input.lsStyle, TF_LS_DOT);
        assert!(!input.fBoldLine.as_bool());
        assert_eq!(input.bAttr, TF_ATTR_INPUT);

        let marked = attribute(&GUID_DISPLAY_ATTRIBUTE_MARKED);
        assert_eq!(marked.lsStyle, TF_LS_SOLID);
        assert!(marked.fBoldLine.as_bool());
        assert_eq!(marked.bAttr, TF_ATTR_TARGET_CONVERTED);
    }

    #[test]
    fn other_guids_and_null_are_refused() {
        let other = GUID::from_u128(1);
        assert_eq!(info(&other).unwrap_err().code(), E_INVALIDARG);
        assert_eq!(info(std::ptr::null()).unwrap_err().code(), E_INVALIDARG);
    }

    #[test]
    fn the_enumerator_lists_both_attributes_once() {
        let attributes: IEnumTfDisplayAttributeInfo = AttributeEnum::new().into();
        assert_eq!(
            fetch(&attributes, 5),
            [GUID_DISPLAY_ATTRIBUTE_INPUT, GUID_DISPLAY_ATTRIBUTE_MARKED]
        );
        assert!(fetch(&attributes, 1).is_empty());
    }

    #[test]
    fn the_enumerator_hands_them_out_one_at_a_time() {
        let attributes: IEnumTfDisplayAttributeInfo = AttributeEnum::new().into();
        assert_eq!(fetch(&attributes, 1), [GUID_DISPLAY_ATTRIBUTE_INPUT]);
        assert_eq!(fetch(&attributes, 1), [GUID_DISPLAY_ATTRIBUTE_MARKED]);
        assert!(fetch(&attributes, 1).is_empty());
    }

    #[test]
    fn skip_and_reset_move_through_the_attributes() {
        let attributes: IEnumTfDisplayAttributeInfo = AttributeEnum::new().into();
        // SAFETY: live object.
        unsafe { attributes.Skip(1) }.unwrap();
        assert_eq!(fetch(&attributes, 5), [GUID_DISPLAY_ATTRIBUTE_MARKED]);

        // SAFETY: as above.
        unsafe { attributes.Reset() }.unwrap();
        assert_eq!(fetch(&attributes, 1), [GUID_DISPLAY_ATTRIBUTE_INPUT]);

        // Skipping past the end stops at the end.
        // SAFETY: as above.
        unsafe { attributes.Skip(9) }.unwrap();
        assert!(fetch(&attributes, 1).is_empty());
    }

    #[test]
    fn a_clone_continues_where_the_original_is() {
        let attributes: IEnumTfDisplayAttributeInfo = AttributeEnum::new().into();
        assert_eq!(fetch(&attributes, 1), [GUID_DISPLAY_ATTRIBUTE_INPUT]);
        // SAFETY: live object.
        let copy = unsafe { attributes.Clone() }.unwrap();
        assert_eq!(fetch(&copy, 5), [GUID_DISPLAY_ATTRIBUTE_MARKED]);
        assert_eq!(fetch(&attributes, 5), [GUID_DISPLAY_ATTRIBUTE_MARKED]);
    }
}
