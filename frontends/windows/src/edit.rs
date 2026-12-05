//! Document edits. TSF only lets a text service touch a document inside an edit session,
//! and the composition text lives in the document itself: ending a composition leaves its
//! text where it is.

use std::cell::RefCell;
use std::mem::ManuallyDrop;

use windows::Win32::UI::TextServices::{
    INSERT_TEXT_AT_SELECTION_FLAGS, ITfComposition, ITfCompositionSink, ITfContext,
    ITfContextComposition, ITfEditSession, ITfEditSession_Impl, ITfInsertAtSelection, ITfRange,
    TF_AE_NONE, TF_ANCHOR_END, TF_CONTEXT_EDIT_CONTEXT_FLAGS, TF_IAS_QUERYONLY, TF_SELECTION,
    TF_SELECTIONSTYLE,
};
use windows::core::{BOOL, Interface, Result, implement};

use crate::com::{Apartment, guard};

type Action = Box<dyn FnOnce(u32) -> Result<()>>;

#[implement(ITfEditSession, Agile = false)]
struct EditSession {
    action: Apartment<RefCell<Option<Action>>>,
}

impl ITfEditSession_Impl for EditSession_Impl {
    fn DoEditSession(&self, cookie: u32) -> Result<()> {
        let action = self.action.borrow_mut().take();
        match action {
            Some(action) => guard(|| action(cookie)),
            None => Ok(()),
        }
    }
}

/// Runs `action` with an edit cookie for `context`. With `TF_ES_SYNC` it runs before this
/// returns, which is only granted while a keystroke is being handled.
pub fn request(
    context: &ITfContext,
    client_id: u32,
    flags: TF_CONTEXT_EDIT_CONTEXT_FLAGS,
    action: impl FnOnce(u32) -> Result<()> + 'static,
) -> Result<()> {
    let session: ITfEditSession = EditSession {
        action: Apartment(RefCell::new(Some(Box::new(action)))),
    }
    .into();
    // SAFETY: `context` and `session` are live COM objects owned by this call.
    let result = unsafe { context.RequestEditSession(client_id, &session, flags)? };
    result.ok()
}

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// Puts the caret right after `range`.
fn caret_after(cookie: u32, context: &ITfContext, range: &ITfRange) -> Result<()> {
    // SAFETY: called inside an edit session with its cookie; all objects are live.
    unsafe {
        let caret = range.Clone()?;
        caret.Collapse(cookie, TF_ANCHOR_END)?;
        let selection = TF_SELECTION {
            range: ManuallyDrop::new(Some(caret)),
            style: TF_SELECTIONSTYLE {
                ase: TF_AE_NONE,
                fInterimChar: BOOL::from(false),
            },
        };
        let result = context.SetSelection(cookie, std::slice::from_ref(&selection));
        drop(ManuallyDrop::into_inner(selection.range));
        result
    }
}

/// Writes committed text: over the composition when there is one (ending it), otherwise at
/// the selection.
pub fn commit(
    cookie: u32,
    context: &ITfContext,
    composition: Option<ITfComposition>,
    text: &str,
) -> Result<()> {
    let text = utf16(text);
    // SAFETY: called inside an edit session with its cookie; all objects are live.
    unsafe {
        let range = match &composition {
            Some(composition) => {
                let range = composition.GetRange()?;
                range.SetText(cookie, 0, &text)?;
                range
            }
            None => context
                .cast::<ITfInsertAtSelection>()?
                .InsertTextAtSelection(cookie, INSERT_TEXT_AT_SELECTION_FLAGS(0), &text)?,
        };
        caret_after(cookie, context, &range)?;
        if let Some(composition) = composition {
            composition.EndComposition(cookie)?;
        }
    }
    Ok(())
}

/// Shows `text` as the composition, starting one at the selection if needed.
pub fn show(
    cookie: u32,
    context: &ITfContext,
    composition: Option<ITfComposition>,
    sink: &ITfCompositionSink,
    text: &str,
) -> Result<ITfComposition> {
    // SAFETY: called inside an edit session with its cookie; all objects are live.
    unsafe {
        let composition = match composition {
            Some(composition) => composition,
            None => {
                let start = context
                    .cast::<ITfInsertAtSelection>()?
                    .InsertTextAtSelection(cookie, TF_IAS_QUERYONLY, &[])?;
                context
                    .cast::<ITfContextComposition>()?
                    .StartComposition(cookie, &start, sink)?
            }
        };
        let range = composition.GetRange()?;
        range.SetText(cookie, 0, &utf16(text))?;
        caret_after(cookie, context, &range)?;
        Ok(composition)
    }
}

/// Removes the composition text and ends the composition (the composition became empty).
pub fn clear(cookie: u32, composition: ITfComposition) -> Result<()> {
    // SAFETY: called inside an edit session with its cookie; the composition is live.
    unsafe {
        composition.GetRange()?.SetText(cookie, 0, &[])?;
        composition.EndComposition(cookie)
    }
}

/// Ends the composition and keeps its text: the user sees it committed as it was shown.
pub fn finish(cookie: u32, composition: ITfComposition) -> Result<()> {
    // SAFETY: called inside an edit session with its cookie; the composition is live.
    unsafe { composition.EndComposition(cookie) }
}
