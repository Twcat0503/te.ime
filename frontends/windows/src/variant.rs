//! `VT_I4` VARIANTs, the only kind the text service reads or writes (compartments and the
//! display attribute property). windows-rs 0.101 has no conversions for them.

use windows::Win32::System::Variant::{VARIANT, VT_I4};

pub fn i4(value: i32) -> VARIANT {
    let mut variant = VARIANT::default();
    // SAFETY: sets the type tag and the matching union member of a zeroed VARIANT.
    unsafe {
        let inner = &mut *variant.Anonymous.Anonymous;
        inner.vt = VT_I4;
        inner.Anonymous.lVal = value;
    }
    variant
}

pub fn as_i4(variant: &VARIANT) -> Option<i32> {
    // SAFETY: the union member is read only after checking the type tag.
    unsafe {
        let inner = &variant.Anonymous.Anonymous;
        (inner.vt == VT_I4).then(|| inner.Anonymous.lVal)
    }
}
