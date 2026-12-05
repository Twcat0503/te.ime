//! The text service: TSF events in, `te-core` key events through, composition updates out.
//!
//! TSF first asks `OnTestKeyDown` whether a key would be handled and only calls
//! `OnKeyDown` for keys answered yes. Keys the engine passes through therefore have to be
//! fed to it during the test call (a letter typed while Shift is held is not a lone Shift
//! tap), and keys that commit text before passing through are answered yes, committed in
//! `OnKeyDown`, then returned as not eaten so the application still receives them.

use std::cell::RefCell;
use std::rc::Rc;

use te_core::{Engine, KeyEvent, Mode};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VK_CAPITAL, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::TextServices::{
    ITfCompartment, ITfCompartmentEventSink, ITfCompartmentEventSink_Impl, ITfComposition,
    ITfCompositionSink, ITfCompositionSink_Impl, ITfContext, ITfDocumentMgr, ITfKeyEventSink,
    ITfKeyEventSink_Impl, ITfKeystrokeMgr, ITfSource, ITfTextInputProcessor_Impl,
    ITfTextInputProcessorEx, ITfTextInputProcessorEx_Impl, ITfThreadMgr, ITfThreadMgrEventSink,
    ITfThreadMgrEventSink_Impl, TF_ES_ASYNCDONTCARE, TF_ES_READWRITE, TF_ES_SYNC,
};
use windows::core::{BOOL, GUID, IUnknownImpl, Interface, Ref, Result, implement};

use crate::com::{Apartment, guard};
use crate::edit;
use crate::guids::GUID_MODE_COMPARTMENT;
use crate::keymap::{self, KeyState};

const TF_INVALID_COOKIE: u32 = u32::MAX;

struct State {
    engine: Engine,
    thread_mgr: Option<ITfThreadMgr>,
    client_id: u32,
    thread_mgr_cookie: u32,
    mode_compartment: Option<ITfCompartment>,
    mode_cookie: u32,
    composition: Option<ITfComposition>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            engine: Engine::new(),
            thread_mgr: None,
            client_id: 0,
            thread_mgr_cookie: TF_INVALID_COOKIE,
            mode_compartment: None,
            mode_cookie: TF_INVALID_COOKIE,
            composition: None,
        }
    }
}

/// Never hold a borrow of `state` across a call into TSF: edit sessions and compartment
/// changes call back into this object synchronously.
#[implement(
    ITfTextInputProcessorEx,
    ITfThreadMgrEventSink,
    ITfKeyEventSink,
    ITfCompositionSink,
    ITfCompartmentEventSink,
    Agile = false
)]
pub(crate) struct TextService {
    state: Apartment<Rc<RefCell<State>>>,
}

impl TextService {
    pub fn new() -> Self {
        Self {
            state: Apartment(Rc::new(RefCell::new(State::default()))),
        }
    }
}

fn now_ms() -> u32 {
    // SAFETY: no preconditions.
    let ticks = unsafe { GetTickCount64() };
    // The core compares wrapping millisecond counters, so truncation is intended.
    ticks as u32
}

fn read_key(wparam: WPARAM, lparam: LPARAM, released: bool) -> KeyEvent {
    // SAFETY: GetKeyState has no preconditions; it reads this thread's keyboard state.
    let key_state = |vk: u16| unsafe { GetKeyState(i32::from(vk)) };
    let down = |vk: u16| key_state(vk) < 0;
    let state = KeyState {
        shift: down(VK_SHIFT.0),
        control: down(VK_CONTROL.0),
        alt: down(VK_MENU.0),
        win: down(VK_LWIN.0) || down(VK_RWIN.0),
        caps_lock: key_state(VK_CAPITAL.0) & 1 != 0,
    };
    keymap::key_event(
        wparam.0 as u32,
        keymap::scan_code(lparam.0),
        state,
        released,
        now_ms(),
    )
}

fn mode_value(mode: Mode) -> i32 {
    match mode {
        Mode::Smart => 0,
        Mode::English => 1,
    }
}

fn read_mode(compartment: &ITfCompartment) -> Option<Mode> {
    // SAFETY: the compartment is live; the union member read matches the checked type.
    unsafe {
        let value = compartment.GetValue().ok()?;
        let inner = &value.Anonymous.Anonymous;
        if inner.vt != VT_I4 {
            return None;
        }
        match inner.Anonymous.lVal {
            0 => Some(Mode::Smart),
            1 => Some(Mode::English),
            _ => None,
        }
    }
}

impl TextService_Impl {
    /// Runs `body` on the engine and reports whether it changed the mode.
    fn with_engine<T>(&self, body: impl FnOnce(&mut Engine) -> T) -> (T, bool) {
        let mut state = self.state.borrow_mut();
        let before = state.engine.mode();
        let result = body(&mut state.engine);
        let changed = state.engine.mode() != before;
        (result, changed)
    }

    fn publish_mode(&self) {
        let (compartment, client_id, mode) = {
            let state = self.state.borrow();
            (
                state.mode_compartment.clone(),
                state.client_id,
                state.engine.mode(),
            )
        };
        let Some(compartment) = compartment else {
            return;
        };
        let mut value = VARIANT::default();
        // SAFETY: writes the I4 member of a zeroed VARIANT and passes it to a live object.
        unsafe {
            let inner = &mut *value.Anonymous.Anonymous;
            inner.vt = VT_I4;
            inner.Anonymous.lVal = mode_value(mode);
            let _ = compartment.SetValue(client_id, &value);
        }
    }

    /// Shows the engine's commit text and preedit in `context`.
    fn render(&self, context: &ITfContext) -> Result<()> {
        let (commit, preedit, client_id) = {
            let state = self.state.borrow();
            (
                state.engine.commit_text().map(str::to_owned),
                state.engine.preedit(),
                state.client_id,
            )
        };
        let state = Rc::clone(&self.state.0);
        let sink: ITfCompositionSink = self.to_interface();
        let target = context.clone();
        edit::request(
            context,
            client_id,
            TF_ES_SYNC | TF_ES_READWRITE,
            move |cookie| {
                let mut composition = state.borrow_mut().composition.take();
                if let Some(text) = commit.filter(|text| !text.is_empty()) {
                    edit::commit(cookie, &target, composition.take(), &text)?;
                }
                if !preedit.is_empty() {
                    composition = Some(edit::show(cookie, &target, composition, &sink, &preedit)?);
                } else if let Some(open) = composition.take() {
                    edit::clear(cookie, open)?;
                }
                state.borrow_mut().composition = composition;
                Ok(())
            },
        )
    }

    /// Focus moved away or the service is switched off: what the user sees stays in the
    /// document as typed, exactly once (ADR-0003), and the engine starts over.
    fn finish_composition(&self) {
        let (composition, client_id) = {
            let mut state = self.state.borrow_mut();
            state.engine.reset();
            (state.composition.take(), state.client_id)
        };
        let Some(composition) = composition else {
            return;
        };
        // SAFETY: the composition is live; its range belongs to the context to edit.
        let context = unsafe { composition.GetRange().and_then(|range| range.GetContext()) };
        if let Ok(context) = context {
            let _ = edit::request(
                &context,
                client_id,
                TF_ES_ASYNCDONTCARE | TF_ES_READWRITE,
                move |cookie| edit::finish(cookie, composition),
            );
        }
    }

    fn activate(&self, thread_mgr: &ITfThreadMgr, client_id: u32) -> Result<()> {
        {
            let mut state = self.state.borrow_mut();
            state.thread_mgr = Some(thread_mgr.clone());
            state.client_id = client_id;
        }
        let thread_sink: ITfThreadMgrEventSink = self.to_interface();
        let key_sink: ITfKeyEventSink = self.to_interface();
        let mode_sink: ITfCompartmentEventSink = self.to_interface();
        // SAFETY: all objects are live COM interfaces; cookies are stored for Deactivate.
        unsafe {
            let cookie = thread_mgr
                .cast::<ITfSource>()?
                .AdviseSink(&ITfThreadMgrEventSink::IID, &thread_sink)?;
            self.state.borrow_mut().thread_mgr_cookie = cookie;
            thread_mgr
                .cast::<ITfKeystrokeMgr>()?
                .AdviseKeyEventSink(client_id, &key_sink, true)?;
            let compartment = thread_mgr
                .GetGlobalCompartment()?
                .GetCompartment(&GUID_MODE_COMPARTMENT)?;
            let cookie = compartment
                .cast::<ITfSource>()?
                .AdviseSink(&ITfCompartmentEventSink::IID, &mode_sink)?;
            let shared = read_mode(&compartment);
            let mut state = self.state.borrow_mut();
            state.mode_cookie = cookie;
            if let Some(mode) = shared {
                state.engine.set_mode(mode);
            }
            state.mode_compartment = Some(compartment);
        }
        Ok(())
    }

    fn deactivate(&self) {
        self.finish_composition();
        let (thread_mgr, client_id, thread_cookie, compartment, mode_cookie) = {
            let mut state = self.state.borrow_mut();
            (
                state.thread_mgr.take(),
                state.client_id,
                std::mem::replace(&mut state.thread_mgr_cookie, TF_INVALID_COOKIE),
                state.mode_compartment.take(),
                std::mem::replace(&mut state.mode_cookie, TF_INVALID_COOKIE),
            )
        };
        // SAFETY: unadvises the sinks registered in `activate`; failures leave nothing to do.
        unsafe {
            if let Some(thread_mgr) = &thread_mgr {
                if let Ok(keystrokes) = thread_mgr.cast::<ITfKeystrokeMgr>() {
                    let _ = keystrokes.UnadviseKeyEventSink(client_id);
                }
                if thread_cookie != TF_INVALID_COOKIE
                    && let Ok(source) = thread_mgr.cast::<ITfSource>()
                {
                    let _ = source.UnadviseSink(thread_cookie);
                }
            }
            if let Some(compartment) = &compartment
                && mode_cookie != TF_INVALID_COOKIE
                && let Ok(source) = compartment.cast::<ITfSource>()
            {
                let _ = source.UnadviseSink(mode_cookie);
            }
        }
    }
}

impl ITfTextInputProcessor_Impl for TextService_Impl {
    fn Activate(&self, thread_mgr: Ref<ITfThreadMgr>, client_id: u32) -> Result<()> {
        self.ActivateEx(thread_mgr, client_id, 0)
    }

    fn Deactivate(&self) -> Result<()> {
        guard(|| {
            self.deactivate();
            Ok(())
        })
    }
}

impl ITfTextInputProcessorEx_Impl for TextService_Impl {
    fn ActivateEx(&self, thread_mgr: Ref<ITfThreadMgr>, client_id: u32, _flags: u32) -> Result<()> {
        guard(|| {
            let thread_mgr = thread_mgr.ok()?;
            let result = self.activate(thread_mgr, client_id);
            if result.is_err() {
                self.deactivate();
            }
            result
        })
    }
}

impl ITfThreadMgrEventSink_Impl for TextService_Impl {
    fn OnInitDocumentMgr(&self, _document: Ref<ITfDocumentMgr>) -> Result<()> {
        Ok(())
    }

    fn OnUninitDocumentMgr(&self, _document: Ref<ITfDocumentMgr>) -> Result<()> {
        Ok(())
    }

    fn OnSetFocus(
        &self,
        _focus: Ref<ITfDocumentMgr>,
        _previous: Ref<ITfDocumentMgr>,
    ) -> Result<()> {
        guard(|| {
            self.finish_composition();
            Ok(())
        })
    }

    fn OnPushContext(&self, _context: Ref<ITfContext>) -> Result<()> {
        Ok(())
    }

    fn OnPopContext(&self, _context: Ref<ITfContext>) -> Result<()> {
        Ok(())
    }
}

impl ITfKeyEventSink_Impl for TextService_Impl {
    fn OnSetFocus(&self, _foreground: BOOL) -> Result<()> {
        Ok(())
    }

    fn OnTestKeyDown(
        &self,
        _context: Ref<ITfContext>,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> Result<BOOL> {
        guard(|| {
            let event = read_key(wparam, lparam, false);
            let (wanted, changed) = self.with_engine(|engine| {
                if engine.wants_key(event) {
                    return true;
                }
                engine.process_key(event);
                false
            });
            if changed {
                self.publish_mode();
            }
            Ok(BOOL::from(wanted))
        })
    }

    fn OnKeyDown(&self, context: Ref<ITfContext>, wparam: WPARAM, lparam: LPARAM) -> Result<BOOL> {
        guard(|| {
            let event = read_key(wparam, lparam, false);
            let (handled, changed) = self.with_engine(|engine| engine.process_key(event));
            if let Some(context) = context.as_ref() {
                self.render(context)?;
            }
            if changed {
                self.publish_mode();
            }
            Ok(BOOL::from(handled))
        })
    }

    /// Releases are never consumed, so OnKeyUp is not called; a Shift release toggles the
    /// mode here.
    fn OnTestKeyUp(
        &self,
        _context: Ref<ITfContext>,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> Result<BOOL> {
        guard(|| {
            let event = read_key(wparam, lparam, true);
            let (_, changed) = self.with_engine(|engine| engine.process_key(event));
            if changed {
                self.publish_mode();
            }
            Ok(BOOL::from(false))
        })
    }

    fn OnKeyUp(&self, _context: Ref<ITfContext>, _wparam: WPARAM, _lparam: LPARAM) -> Result<BOOL> {
        Ok(BOOL::from(false))
    }

    fn OnPreservedKey(&self, _context: Ref<ITfContext>, _guid: *const GUID) -> Result<BOOL> {
        Ok(BOOL::from(false))
    }
}

impl ITfCompositionSink_Impl for TextService_Impl {
    /// The application ended the composition (e.g. a click elsewhere); its text stays as
    /// shown, so the engine only forgets it.
    fn OnCompositionTerminated(
        &self,
        _cookie: u32,
        _composition: Ref<ITfComposition>,
    ) -> Result<()> {
        guard(|| {
            let mut state = self.state.borrow_mut();
            state.composition = None;
            state.engine.reset();
            Ok(())
        })
    }
}

impl ITfCompartmentEventSink_Impl for TextService_Impl {
    fn OnChange(&self, guid: *const GUID) -> Result<()> {
        guard(|| {
            // SAFETY: TSF passes a valid GUID pointer.
            if guid.is_null() || unsafe { *guid } != GUID_MODE_COMPARTMENT {
                return Ok(());
            }
            let compartment = self.state.borrow().mode_compartment.clone();
            if let Some(mode) = compartment.as_ref().and_then(read_mode) {
                self.state.borrow_mut().engine.set_mode(mode);
            }
            Ok(())
        })
    }
}
