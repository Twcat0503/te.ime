//! Integer compartments: the shared mode, the keyboard open/close state, and the flags an
//! application sets on a context to say it takes no keyboard input.

use windows::Win32::UI::TextServices::{ITfCompartment, ITfCompartmentMgr};
use windows::core::{GUID, Interface, Result};

use crate::variant;

/// `owner` is a thread manager, document manager or context.
pub fn get(owner: &impl Interface, guid: &GUID) -> Option<ITfCompartment> {
    // SAFETY: `owner` is a live TSF object.
    unsafe {
        owner
            .cast::<ITfCompartmentMgr>()
            .ok()?
            .GetCompartment(guid)
            .ok()
    }
}

/// `None` also when TSF cannot tell; [`try_read`] keeps the two apart.
pub fn read(compartment: &ITfCompartment) -> Option<i32> {
    try_read(compartment).ok().flatten()
}

/// `Ok(None)` while the compartment is empty.
pub fn try_read(compartment: &ITfCompartment) -> Result<Option<i32>> {
    // SAFETY: the compartment is live.
    let value = unsafe { compartment.GetValue() }?;
    Ok(variant::as_i4(&value))
}

pub fn write(compartment: &ITfCompartment, client_id: u32, value: i32) -> Result<()> {
    let value = variant::i4(value);
    // SAFETY: the compartment is live and the VARIANT outlives the call.
    unsafe { compartment.SetValue(client_id, &value) }
}

/// An empty compartment reads as off.
pub fn is_on(owner: &impl Interface, guid: &GUID) -> bool {
    get(owner, guid)
        .and_then(|compartment| read(&compartment))
        .is_some_and(|value| value != 0)
}
