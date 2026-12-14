//! Document edits. TSF only lets a text service touch a document inside an edit session,
//! and the composition text lives in the document itself: ending a composition leaves its
//! text where it is.

use std::cell::RefCell;
use std::mem::ManuallyDrop;
use std::ops::Range;

use windows::Win32::Foundation::RECT;
use windows::Win32::UI::TextServices::{
    INSERT_TEXT_AT_SELECTION_FLAGS, ITfComposition, ITfCompositionSink, ITfContext,
    ITfContextComposition, ITfEditSession, ITfEditSession_Impl, ITfInsertAtSelection, ITfRange,
    TF_AE_NONE, TF_ANCHOR_END, TF_ANCHOR_START, TF_CONTEXT_EDIT_CONTEXT_FLAGS,
    TF_DEFAULT_SELECTION, TF_IAS_QUERYONLY, TF_SELECTION, TF_SELECTIONSTYLE,
};
use windows::core::{BOOL, Interface, Result, implement};

use crate::com::{Apartment, guard};
use crate::display::{self, Atoms};
use crate::hint::Anchor;
use crate::logger::APP;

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

/// Makes the collapsed range `caret` the selection of `context`.
fn select(cookie: u32, context: &ITfContext, caret: ITfRange) -> Result<()> {
    let selection = TF_SELECTION {
        range: ManuallyDrop::new(Some(caret)),
        style: TF_SELECTIONSTYLE {
            ase: TF_AE_NONE,
            fInterimChar: BOOL::from(false),
        },
    };
    // SAFETY: called inside an edit session with its cookie; the selection holds a live range
    // that is released right after the call.
    unsafe {
        let result = context.SetSelection(cookie, std::slice::from_ref(&selection));
        drop(ManuallyDrop::into_inner(selection.range));
        result
    }
}

/// Puts the caret right after `range`.
fn caret_after(cookie: u32, context: &ITfContext, range: &ITfRange) -> Result<()> {
    // SAFETY: called inside an edit session with its cookie; all objects are live.
    let caret = unsafe {
        let caret = range.Clone()?;
        caret.Collapse(cookie, TF_ANCHOR_END)?;
        caret
    };
    select(cookie, context, caret)
}

/// Puts the caret `offset` UTF-16 units into `range`, where the engine's cursor is. The
/// caret is moved by shifting the end of an empty range at the start, so it never depends on
/// how a text store treats a start that passes its end. When the text store refuses to move,
/// the caret goes to the end as it always did.
fn caret_inside(cookie: u32, context: &ITfContext, range: &ITfRange, offset: usize) -> Result<()> {
    // SAFETY: called inside an edit session with its cookie; all objects are live, and a null
    // halt condition is allowed.
    let caret = unsafe {
        let caret = range.Clone()?;
        caret.Collapse(cookie, TF_ANCHOR_START)?;
        if offset > 0 {
            let mut moved = 0;
            let wanted = i32::try_from(offset).unwrap_or(i32::MAX);
            if let Err(error) = caret.ShiftEnd(cookie, wanted, &mut moved, std::ptr::null()) {
                log::warn!(target: APP, "caret not moved into the composition: {error}");
                return caret_after(cookie, context, range);
            }
            caret.Collapse(cookie, TF_ANCHOR_END)?;
        }
        caret
    };
    select(cookie, context, caret)
}

/// Removes the composition underline, so the text reads as typed text. Also needed when the
/// application ends the composition, or the underline stays on committed text.
pub fn plain(cookie: u32, composition: &ITfComposition) {
    // SAFETY: called inside an edit session with its cookie; the composition is live.
    unsafe {
        if let Ok(range) = composition.GetRange()
            && let Ok(context) = range.GetContext()
        {
            let _ = display::clear(cookie, &context, &range);
        }
    }
}

fn end(cookie: u32, composition: &ITfComposition) -> Result<()> {
    plain(cookie, composition);
    // SAFETY: called inside an edit session with its cookie; the composition is live.
    unsafe { composition.EndComposition(cookie) }
}

/// Writes committed text: over the composition when there is one (ending it), otherwise at
/// the selection. An error means the composition, if any, is still open.
pub fn commit(
    cookie: u32,
    context: &ITfContext,
    composition: Option<&ITfComposition>,
    text: &str,
) -> Result<()> {
    let text = utf16(text);
    // SAFETY: called inside an edit session with its cookie; all objects are live.
    let range = unsafe {
        match composition {
            Some(composition) => {
                let range = composition.GetRange()?;
                range.SetText(cookie, 0, &text)?;
                range
            }
            None => context
                .cast::<ITfInsertAtSelection>()?
                .InsertTextAtSelection(cookie, INSERT_TEXT_AT_SELECTION_FLAGS(0), &text)?,
        }
    };
    // Once the text is in, the composition has to end even if the caret cannot follow:
    // left open, the next update would overwrite the committed text.
    if let Err(error) = caret_after(cookie, context, &range) {
        log::warn!(target: APP, "caret not moved after committed text: {error}");
    }
    if let Some(composition) = composition {
        end(cookie, composition)?;
    }
    Ok(())
}

/// A composition as it is shown. Positions count UTF-16 units, the unit TSF counts text in.
#[derive(Debug, Clone)]
pub struct Preedit {
    pub text: String,
    /// Where the caret goes in `text`.
    pub caret: usize,
    /// The phrase being marked in `text` with Shift+←/→.
    pub marked: Option<Range<usize>>,
    /// The display attributes to mark `text` with; none while they are not registered.
    pub atoms: Option<Atoms>,
}

/// The part of `range` from UTF-16 unit `part.start` to `part.end`. Like `caret_inside`, it
/// shifts the end of an empty range at the start first and only then the start, so no step
/// depends on how a text store treats a start that passes its end.
fn part_of(cookie: u32, range: &ITfRange, part: &Range<usize>) -> Result<ITfRange> {
    let units = |count: usize| i32::try_from(count).unwrap_or(i32::MAX);
    // SAFETY: called inside an edit session with its cookie; all objects are live, and a null
    // halt condition is allowed.
    unsafe {
        let phrase = range.Clone()?;
        phrase.Collapse(cookie, TF_ANCHOR_START)?;
        let mut moved = 0;
        phrase.ShiftEnd(cookie, units(part.end), &mut moved, std::ptr::null())?;
        if part.start > 0 {
            phrase.ShiftStart(cookie, units(part.start), &mut moved, std::ptr::null())?;
        }
        Ok(phrase)
    }
}

/// Gives the phrase `marked` of `range` the display attribute `atom`, over the one `range`
/// has. The phrase is not selected: a selection that is not a caret ends the composition
/// (`caret_in_composition`). Only the look of the phrase depends on this, so a failure leaves it
/// unmarked instead of failing the edit.
fn mark(cookie: u32, context: &ITfContext, range: &ITfRange, marked: &Range<usize>, atom: u32) {
    let applied = part_of(cookie, range, marked)
        .and_then(|phrase| display::apply(cookie, context, &phrase, atom));
    if let Err(error) = applied {
        log::warn!(target: APP, "marked phrase not shown: {error}");
    }
}

/// Shows `preedit` as the composition, starting one at the selection if needed. The whole text
/// gets the display attribute of a composition and the marked phrase, if any, the attribute of
/// a marked phrase over it. The caret goes `preedit.caret` units into the text.
pub fn show(
    cookie: u32,
    context: &ITfContext,
    composition: Option<&ITfComposition>,
    sink: &ITfCompositionSink,
    preedit: &Preedit,
) -> Result<ITfComposition> {
    // SAFETY: called inside an edit session with its cookie; all objects are live.
    unsafe {
        let composition = match composition {
            Some(composition) => composition.clone(),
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
        let units = utf16(&preedit.text);
        range.SetText(cookie, 0, &units)?;
        if let Some(atoms) = preedit.atoms {
            // Without the underline the composition still works, so this may fail.
            let _ = display::apply(cookie, context, &range, atoms.input);
            if let Some(marked) = &preedit.marked {
                mark(cookie, context, &range, marked, atoms.marked);
            }
        }
        if preedit.caret >= units.len() {
            caret_after(cookie, context, &range)?;
        } else {
            caret_inside(cookie, context, &range, preedit.caret)?;
        }
        Ok(composition)
    }
}

/// Removes the composition text and ends the composition (the composition became empty).
pub fn clear(cookie: u32, composition: &ITfComposition) -> Result<()> {
    // SAFETY: called inside an edit session with its cookie; the composition is live.
    unsafe { composition.GetRange()?.SetText(cookie, 0, &[])? };
    end(cookie, composition)
}

/// Ends the composition and keeps its text: the user sees it committed as it was shown.
pub fn finish(cookie: u32, composition: ITfComposition) -> Result<()> {
    end(cookie, &composition)
}

/// Screen position of `range` and the window showing it. Fails while the application has
/// no layout for the text yet.
fn anchor(cookie: u32, context: &ITfContext, range: &ITfRange) -> Option<Anchor> {
    // SAFETY: called inside an edit session with its cookie; all objects are live.
    unsafe {
        let view = context.GetActiveView().ok()?;
        let mut rect = RECT::default();
        let mut clipped = BOOL::default();
        view.GetTextExt(cookie, range, &mut rect, &mut clipped)
            .ok()?;
        if rect == RECT::default() {
            return None;
        }
        let owner = view.GetWnd().unwrap_or_default();
        Some(Anchor { rect, owner })
    }
}

pub fn composition_anchor(
    cookie: u32,
    context: &ITfContext,
    composition: &ITfComposition,
) -> Option<Anchor> {
    // SAFETY: called inside an edit session with its cookie; the composition is live.
    let range = unsafe { composition.GetRange() }.ok()?;
    anchor(cookie, context, &range)
}

/// Whether a selection is still the composition's: an empty caret within it, which is all
/// this service ever sets. `None` stands for a question the text store could not answer,
/// and such a failure never ends the composition.
fn caret_kept(empty: Option<bool>, start_order: Option<i32>, end_order: Option<i32>) -> bool {
    empty != Some(false)
        && start_order.is_none_or(|order| order >= 0)
        && end_order.is_none_or(|order| order <= 0)
}

/// Whether the selection of `context` is still a caret inside `composition`. It is not
/// once the application selects text (Ctrl+A, Shift+click) or moves the caret elsewhere.
pub fn caret_in_composition(
    cookie: u32,
    context: &ITfContext,
    composition: &ITfComposition,
) -> bool {
    let mut selection = [TF_SELECTION::default()];
    let mut fetched = 0;
    // SAFETY: called with a cookie that allows reading; the returned range is owned and
    // released when `range` drops.
    let range = unsafe {
        if let Err(error) =
            context.GetSelection(cookie, TF_DEFAULT_SELECTION, &mut selection, &mut fetched)
        {
            log::trace!(target: APP, "selection unreadable: {error}");
            return true;
        }
        ManuallyDrop::take(&mut selection[0].range)
    };
    let (Some(range), 1) = (range, fetched) else {
        log::trace!(target: APP, "no selection fetched={fetched}");
        return true;
    };
    // SAFETY: called with a cookie that allows reading; both ranges are live.
    let (empty, start, end) = unsafe {
        let Ok(composed) = composition.GetRange() else {
            return true;
        };
        (
            range.IsEmpty(cookie).ok().map(|empty| empty.as_bool()),
            range.CompareStart(cookie, &composed, TF_ANCHOR_START).ok(),
            range.CompareEnd(cookie, &composed, TF_ANCHOR_END).ok(),
        )
    };
    log::trace!(target: APP, "selection empty={empty:?} start={start:?} end={end:?}");
    caret_kept(empty, start, end)
}

pub fn selection_anchor(cookie: u32, context: &ITfContext) -> Option<Anchor> {
    let mut selection = [TF_SELECTION::default()];
    let mut fetched = 0;
    // SAFETY: called inside an edit session with its cookie; the returned range is owned
    // and released when `range` drops.
    let range = unsafe {
        context
            .GetSelection(cookie, TF_DEFAULT_SELECTION, &mut selection, &mut fetched)
            .ok()?;
        ManuallyDrop::take(&mut selection[0].range)
    };
    if fetched == 0 {
        return None;
    }
    anchor(cookie, context, range.as_ref()?)
}

#[cfg(test)]
mod tests {
    use super::caret_kept;

    #[test]
    fn caret_anywhere_in_the_composition_keeps_it() {
        assert!(caret_kept(Some(true), Some(0), Some(-1)));
        assert!(caret_kept(Some(true), Some(1), Some(-1)));
        assert!(caret_kept(Some(true), Some(1), Some(0)));
    }

    #[test]
    fn selected_text_ends_the_composition() {
        // Ctrl+A in a document that holds only the composition selects exactly its range.
        assert!(!caret_kept(Some(false), Some(0), Some(0)));
        assert!(!caret_kept(Some(false), Some(-1), Some(1)));
    }

    #[test]
    fn caret_outside_the_composition_ends_it() {
        assert!(!caret_kept(Some(true), Some(-1), Some(-1)));
        assert!(!caret_kept(Some(true), Some(1), Some(1)));
    }

    #[test]
    fn unanswered_questions_keep_the_composition() {
        assert!(caret_kept(None, None, None));
        assert!(caret_kept(None, Some(0), None));
    }
}
