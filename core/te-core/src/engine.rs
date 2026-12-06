use std::sync::Arc;

use crate::convert::convert;
use crate::dict::Dictionary;
use crate::key::{Key, KeyEvent, Modifiers, ShiftSide};
use crate::log_target;
use crate::zhuyin::{self, Syllable, Symbol, Tone};

/// Input mode. There is deliberately no Zhuyin-only mode: like ASUS Smart Input, the
/// default mode decides whether the user is typing Zhuyin or English, and a lone Shift tap
/// switches to plain English and back (docs/adr/0003-smart-and-english-modes.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Smart,
    English,
}

/// Which lone Shift tap toggles [`Mode`]; a user setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShiftToggle {
    #[default]
    Both,
    Left,
    Right,
    Off,
}

impl ShiftToggle {
    fn accepts(self, side: ShiftSide) -> bool {
        matches!(
            (self, side),
            (ShiftToggle::Both, _)
                | (ShiftToggle::Left, ShiftSide::Left)
                | (ShiftToggle::Right, ShiftSide::Right)
        )
    }
}

/// What Caps Lock does (docs/adr/0003-smart-and-english-modes.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CapsLockCase {
    /// ASUS Smart Input: only the letter case changes. Zhuyin keeps working in Smart mode,
    /// and the keys of an unfinished reading show in uppercase because that is what they
    /// would commit as English. Shift+letter types lowercase English.
    #[default]
    Upper,
    /// macOS Zhuyin input methods (vChewing, McBopomofo): plain English in lowercase, or
    /// uppercase with Shift.
    Lower,
}

/// Longest Shift hold that still counts as a tap, as in Fcitx5 (vChewing uses 200 ms). Holding
/// Shift while hesitating or while clicking the mouse must not switch the mode.
pub const DEFAULT_SHIFT_TAP_TIMEOUT_MS: u32 = 250;

#[derive(Debug, Clone, Copy)]
struct Settings {
    shift_toggle: ShiftToggle,
    shift_tap_timeout_ms: u32,
    caps_lock_case: CapsLockCase,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            shift_toggle: ShiftToggle::default(),
            shift_tap_timeout_ms: DEFAULT_SHIFT_TAP_TIMEOUT_MS,
            caps_lock_case: CapsLockCase::default(),
        }
    }
}

/// A finished piece of the composition. Mode switches keep the composition, so Zhuyin and
/// English pieces can sit side by side until the user commits.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Segment {
    Zhuyin(Syllable),
    Latin(String),
}

/// Input state machine shared by all frontends: the mode and the composition buffer are
/// managed separately.
///
/// Like ASUS Smart Input, keys of an unfinished reading stay in the preedit exactly as
/// typed (`5k`), because they may still turn out to be English; their Zhuyin reading
/// (`ㄓㄜ`) is exposed separately for a hint popup. A tone key completes the reading.
///
/// Completed readings in a row convert to text through the attached [`Dictionary`] and are
/// shown and committed that way; without one they stay Zhuyin. Candidates and Zhuyin/English
/// detection come next (docs/planning/roadmap.md).
#[derive(Debug, Clone, Default)]
pub struct Engine {
    mode: Mode,
    settings: Settings,
    dictionary: Option<Arc<Dictionary>>,
    /// Shift pressed on its own so far, and when.
    pending_shift: Option<(ShiftSide, u32)>,
    segments: Vec<Segment>,
    keys: String,
    reading: Syllable,
    commit: Option<String>,
}

impl Engine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Sets the mode without touching the composition (e.g. to follow a mode shared by
    /// every engine in the process).
    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
    }

    pub fn shift_toggle(&self) -> ShiftToggle {
        self.settings.shift_toggle
    }

    pub fn set_shift_toggle(&mut self, toggle: ShiftToggle) {
        self.settings.shift_toggle = toggle;
    }

    /// Longest Shift hold in milliseconds that still toggles the mode; 0 means no limit.
    /// Defaults to [`DEFAULT_SHIFT_TAP_TIMEOUT_MS`].
    pub fn set_shift_tap_timeout(&mut self, ms: u32) {
        self.settings.shift_tap_timeout_ms = ms;
    }

    pub fn set_caps_lock_case(&mut self, case: CapsLockCase) {
        self.settings.caps_lock_case = case;
    }

    /// Attaches the dictionary completed readings convert with; `None` shows them as Zhuyin.
    /// Engines can share one dictionary.
    pub fn set_dictionary(&mut self, dictionary: Option<Arc<Dictionary>>) {
        self.dictionary = dictionary;
    }

    pub fn is_composing(&self) -> bool {
        !self.keys.is_empty() || !self.segments.is_empty()
    }

    pub fn preedit(&self) -> String {
        let mut text = String::new();
        let mut run = Vec::new();
        for segment in &self.segments {
            match segment {
                Segment::Zhuyin(syllable) => run.push(syllable),
                Segment::Latin(latin) => {
                    self.render_zhuyin(&run, &mut text);
                    run.clear();
                    text.push_str(latin);
                }
            }
        }
        self.render_zhuyin(&run, &mut text);
        text.push_str(&self.keys);
        text
    }

    /// Completed readings next to each other convert together, so words can span them.
    fn render_zhuyin(&self, run: &[&Syllable], text: &mut String) {
        let codes: Option<Vec<u16>> = run.iter().map(|s| s.code()).collect();
        match (&self.dictionary, codes) {
            (Some(dictionary), Some(codes)) => {
                for phrase in convert(dictionary, &codes) {
                    text.push_str(&phrase.text);
                }
            }
            _ => {
                for syllable in run {
                    text.push_str(&syllable.to_string());
                }
            }
        }
    }

    /// Zhuyin reading of the unfinished keys at the end of the preedit; empty when none.
    pub fn reading(&self) -> String {
        self.reading.to_string()
    }

    /// Text produced by the last call to [`Engine::process_key`] or [`Engine::flush`].
    pub fn commit_text(&self) -> Option<&str> {
        self.commit.as_deref()
    }

    /// Returns `true` when the key was consumed; `false` means the application should
    /// receive it (after committing [`Engine::commit_text`], if any). Shift events are never
    /// consumed, but a lone Shift tap toggles [`Mode`].
    pub fn process_key(&mut self, event: KeyEvent) -> bool {
        self.commit = None;
        let handled = if self.track_shift(event) || event.released {
            false
        } else {
            self.dispatch(event)
        };
        log::trace!(
            target: log_target::INPUT,
            "key handled={handled} composing={}",
            self.is_composing()
        );
        handled
    }

    /// Whether [`Engine::process_key`] would consume `event` or produce commit text, without
    /// changing any state. Windows TSF asks before it delivers a key and only hands the keys
    /// answered `true` back to the input method, which must then commit before the app sees
    /// a key that is passed through.
    pub fn wants_key(&self, event: KeyEvent) -> bool {
        let mut probe = self.clone();
        probe.process_key(event) || probe.commit.is_some()
    }

    /// Moves the whole composition into the commit text exactly as [`Engine::preedit`] shows
    /// it, unfinished keys included. Frontends call it when focus leaves the text field; a
    /// Shift held across that is no longer a tap (e.g. Shift+click to extend a selection).
    pub fn flush(&mut self) -> bool {
        self.commit = None;
        self.pending_shift = None;
        if !self.is_composing() {
            return false;
        }
        let text = self.preedit();
        log::debug!(target: log_target::ENGINE, "flush segments={}", self.segments.len());
        self.clear_composition();
        self.commit = Some(text);
        true
    }

    /// Discards the composition without committing. The mode is kept.
    pub fn reset(&mut self) {
        self.commit = None;
        self.pending_shift = None;
        self.clear_composition();
    }

    /// Returns `true` for Shift events. A press arms the toggle, any other key press disarms
    /// it, and the matching release within the tap timeout toggles the mode. Ctrl / Alt /
    /// Super held at either end means a shortcut: the OS may swallow the middle key (e.g.
    /// Cmd+Shift+4 on macOS), so the tap would otherwise look lone. The timeout covers what
    /// input methods never see, such as a mouse click while Shift is held.
    fn track_shift(&mut self, event: KeyEvent) -> bool {
        let shortcut = event.modifiers.has_shortcut_modifier();
        match (event.key, event.released) {
            (Key::Shift(side), false) => {
                self.pending_shift = match self.pending_shift {
                    _ if shortcut => None,
                    // Auto-repeat sends the press again; the hold started with the first one.
                    Some((pending, pressed)) if pending == side => Some((side, pressed)),
                    _ => Some((side, event.time_ms)),
                };
                true
            }
            (Key::Shift(side), true) => {
                let armed = self.pending_shift.take();
                let tap = armed.is_some_and(|(pending, pressed)| {
                    pending == side
                        && !shortcut
                        && self.settings.shift_toggle.accepts(side)
                        && self.is_tap(pressed, event.time_ms)
                });
                if tap {
                    self.toggle_mode();
                } else {
                    log::debug!(
                        target: log_target::ENGINE,
                        "shift release kept the mode armed={} shortcut={shortcut}",
                        armed.is_some()
                    );
                }
                true
            }
            (_, false) => {
                if self.pending_shift.take().is_some() {
                    log::debug!(target: log_target::ENGINE, "lone shift cancelled by a key");
                }
                false
            }
            (_, true) => false,
        }
    }

    fn is_tap(&self, pressed_ms: u32, released_ms: u32) -> bool {
        let limit = self.settings.shift_tap_timeout_ms;
        limit == 0 || released_ms.wrapping_sub(pressed_ms) <= limit
    }

    fn toggle_mode(&mut self) {
        self.mode = match self.mode {
            Mode::Smart => Mode::English,
            Mode::English => Mode::Smart,
        };
        log::debug!(target: log_target::ENGINE, "mode={:?}", self.mode);
    }

    fn dispatch(&mut self, event: KeyEvent) -> bool {
        if event.modifiers.has_shortcut_modifier() {
            return false;
        }
        let composing = self.is_composing();
        let caps_lock = event.modifiers.contains(Modifiers::CAPS_LOCK);
        let english = self.mode == Mode::English
            || event.modifiers.contains(Modifiers::KEYPAD)
            || (caps_lock && self.settings.caps_lock_case == CapsLockCase::Lower);
        match event.key {
            Key::Char(c) if english || event.modifiers.contains(Modifiers::SHIFT) => {
                self.input_english(c, event.modifiers)
            }
            Key::Char(c) => match layout(c) {
                Some(symbol) if caps_lock => self.input_symbol(c.to_ascii_uppercase(), symbol),
                Some(symbol) => self.input_symbol(c.to_ascii_lowercase(), symbol),
                None => self.commit_and_pass_through(),
            },
            Key::Space if english => self.input_latin(' '),
            Key::Space if self.reading.has_phonetic() => {
                self.complete_reading(Tone::First);
                true
            }
            Key::Enter if composing => {
                self.flush();
                true
            }
            Key::Backspace if composing => {
                self.backspace();
                true
            }
            Key::Escape if composing => {
                self.clear_composition();
                true
            }
            Key::Modifier => false,
            _ => composing,
        }
    }

    /// A tone key with no reading to complete is just its character (e.g. a digit).
    fn input_symbol(&mut self, c: char, symbol: Symbol) -> bool {
        if let Symbol::Tone(tone) = symbol {
            if !self.reading.has_phonetic() {
                return self.input_latin(c);
            }
            self.complete_reading(tone);
            return true;
        }
        self.keys.push(c);
        self.reading.push(symbol);
        true
    }

    /// Letters typed with Caps Lock on follow the [`CapsLockCase`] setting. A lowercase letter
    /// is committed here, because applications on different platforms disagree on what Caps
    /// Lock with or without Shift types (macOS keeps Shift+letter uppercase).
    fn input_english(&mut self, c: char, modifiers: Modifiers) -> bool {
        if !modifiers.contains(Modifiers::CAPS_LOCK) || !c.is_ascii_alphabetic() {
            return self.input_latin(c);
        }
        let shift = modifiers.contains(Modifiers::SHIFT);
        let letter = match (self.settings.caps_lock_case, shift) {
            (CapsLockCase::Upper, false) | (CapsLockCase::Lower, true) => {
                return self.input_latin(c.to_ascii_uppercase());
            }
            (CapsLockCase::Upper, true) | (CapsLockCase::Lower, false) => c.to_ascii_lowercase(),
        };
        if !self.input_latin(letter) {
            self.commit = Some(letter.to_string());
        }
        true
    }

    /// English text joins the composition when one is open; otherwise the application
    /// receives the key directly.
    fn input_latin(&mut self, c: char) -> bool {
        if !self.is_composing() {
            return false;
        }
        self.close_reading();
        self.push_latin(c.encode_utf8(&mut [0; 4]));
        true
    }

    fn push_latin(&mut self, text: &str) {
        match self.segments.last_mut() {
            Some(Segment::Latin(latin)) => latin.push_str(text),
            _ => self.segments.push(Segment::Latin(text.to_owned())),
        }
    }

    fn complete_reading(&mut self, tone: Tone) {
        self.reading.push(Symbol::Tone(tone));
        self.segments
            .push(Segment::Zhuyin(std::mem::take(&mut self.reading)));
        self.keys.clear();
    }

    /// An unfinished reading interrupted by English stays as the keys that were typed.
    fn close_reading(&mut self) {
        if !self.keys.is_empty() {
            let keys = std::mem::take(&mut self.keys);
            self.reading = Syllable::default();
            self.push_latin(&keys);
        }
    }

    fn backspace(&mut self) {
        if self.keys.pop().is_some() {
            self.reading = replay(&self.keys);
            return;
        }
        match self.segments.last_mut() {
            Some(Segment::Latin(latin)) => {
                latin.pop();
                if latin.is_empty() {
                    self.segments.pop();
                }
            }
            Some(Segment::Zhuyin(_)) => {
                self.segments.pop();
            }
            None => {}
        }
    }

    fn commit_and_pass_through(&mut self) -> bool {
        self.flush();
        false
    }

    fn clear_composition(&mut self) {
        self.reading = Syllable::default();
        self.keys.clear();
        self.segments.clear();
    }
}

/// Caps Lock changes the character a frontend reports (Linux keysyms become uppercase), not
/// the key position, so the layout is looked up case-insensitively. Shift+letter never
/// gets here: it is English.
fn layout(c: char) -> Option<Symbol> {
    zhuyin::standard_layout(c.to_ascii_lowercase())
}

fn replay(keys: &str) -> Syllable {
    let mut syllable = Syllable::default();
    for symbol in keys.chars().filter_map(layout) {
        syllable.push(symbol);
    }
    syllable
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(engine: &mut Engine, keys: &str) {
        for c in keys.chars() {
            engine.process_key(KeyEvent::press(Key::Char(c)));
        }
    }

    fn tap_shift(engine: &mut Engine, side: ShiftSide) {
        assert!(!engine.process_key(KeyEvent::press(Key::Shift(side))));
        assert!(!engine.process_key(KeyEvent::release(Key::Shift(side))));
    }

    #[test]
    fn release_events_are_ignored() {
        let mut engine = Engine::new();
        assert!(!engine.process_key(KeyEvent::release(Key::Char('s'))));
        assert!(!engine.is_composing());
    }

    #[test]
    fn flush_does_not_repeat_previous_commit() {
        let mut engine = Engine::new();
        press(&mut engine, "su3");
        assert!(!engine.process_key(KeyEvent::press(Key::Char('['))));
        assert_eq!(engine.commit_text(), Some("ㄋㄧˇ"));
        assert!(!engine.flush());
        assert_eq!(engine.commit_text(), None);
    }

    #[test]
    fn wants_key_predicts_process_key_without_changing_state() {
        let mut engine = Engine::new();
        assert!(engine.wants_key(KeyEvent::press(Key::Char('j'))));
        assert!(!engine.wants_key(KeyEvent::press(Key::Enter)));

        engine.process_key(KeyEvent::press(Key::Shift(ShiftSide::Left)));
        assert!(engine.wants_key(KeyEvent::press(Key::Char('j'))));
        engine.process_key(KeyEvent::release(Key::Shift(ShiftSide::Left)));
        assert_eq!(engine.mode(), Mode::English);
        assert!(!engine.wants_key(KeyEvent::press(Key::Char('a'))));

        engine.set_mode(Mode::Smart);
        press(&mut engine, "su3");
        // Not consumed, but the composition has to be committed before the app gets the key.
        assert!(engine.wants_key(KeyEvent::press(Key::Char('['))));
        assert_eq!(engine.preedit(), "ㄋㄧˇ");
        assert_eq!(engine.commit_text(), None);
    }

    #[test]
    fn reset_discards_composition_but_keeps_mode() {
        let mut engine = Engine::new();
        tap_shift(&mut engine, ShiftSide::Left);
        press(&mut engine, "su3c");
        engine.reset();
        assert!(!engine.is_composing());
        assert_eq!(engine.commit_text(), None);
        assert_eq!(engine.mode(), Mode::English);
    }

    #[test]
    fn lone_shift_tap_toggles_mode() {
        let mut engine = Engine::new();
        assert_eq!(engine.mode(), Mode::Smart);
        tap_shift(&mut engine, ShiftSide::Left);
        assert_eq!(engine.mode(), Mode::English);
        tap_shift(&mut engine, ShiftSide::Right);
        assert_eq!(engine.mode(), Mode::Smart);
    }

    #[test]
    fn shift_used_as_modifier_does_not_toggle() {
        let mut engine = Engine::new();
        engine.process_key(KeyEvent::press(Key::Shift(ShiftSide::Left)));
        engine.process_key(KeyEvent::press(Key::Char('A')).with_modifiers(Modifiers::SHIFT));
        engine.process_key(KeyEvent::release(Key::Shift(ShiftSide::Left)));
        assert_eq!(engine.mode(), Mode::Smart);
    }

    #[test]
    fn shift_with_shortcut_modifier_does_not_toggle() {
        let mut engine = Engine::new();
        let shift = Key::Shift(ShiftSide::Left);
        for held in [Modifiers::CONTROL, Modifiers::ALT, Modifiers::SUPER] {
            engine.process_key(KeyEvent::press(shift).with_modifiers(held));
            engine.process_key(KeyEvent::release(shift).with_modifiers(held));
            assert_eq!(engine.mode(), Mode::Smart, "held from the start: {held:?}");

            engine.process_key(KeyEvent::press(shift));
            engine.process_key(KeyEvent::release(shift).with_modifiers(held));
            assert_eq!(engine.mode(), Mode::Smart, "held at release: {held:?}");
        }
    }

    fn hold_shift(engine: &mut Engine, pressed: u32, released: u32) {
        let shift = Key::Shift(ShiftSide::Left);
        engine.process_key(KeyEvent::press(shift).at(pressed));
        engine.process_key(KeyEvent::release(shift).at(released));
    }

    #[test]
    fn shift_held_past_timeout_does_not_toggle() {
        let mut engine = Engine::new();
        hold_shift(&mut engine, 1_000, 1_000 + DEFAULT_SHIFT_TAP_TIMEOUT_MS + 1);
        assert_eq!(engine.mode(), Mode::Smart);
        hold_shift(&mut engine, 5_000, 5_000 + DEFAULT_SHIFT_TAP_TIMEOUT_MS);
        assert_eq!(engine.mode(), Mode::English);
    }

    #[test]
    fn shift_timeout_survives_clock_wraparound() {
        let mut engine = Engine::new();
        hold_shift(&mut engine, u32::MAX - 10, 100);
        assert_eq!(engine.mode(), Mode::English);
        hold_shift(&mut engine, u32::MAX - 10, 1_000);
        assert_eq!(engine.mode(), Mode::English);
    }

    #[test]
    fn shift_auto_repeat_keeps_first_press_time() {
        let mut engine = Engine::new();
        let shift = Key::Shift(ShiftSide::Left);
        for time in [0, 200, 400, 600] {
            engine.process_key(KeyEvent::press(shift).at(time));
        }
        engine.process_key(KeyEvent::release(shift).at(610));
        assert_eq!(engine.mode(), Mode::Smart);
    }

    #[test]
    fn zero_shift_timeout_means_no_limit() {
        let mut engine = Engine::new();
        engine.set_shift_tap_timeout(0);
        hold_shift(&mut engine, 0, 60_000);
        assert_eq!(engine.mode(), Mode::English);
    }

    #[test]
    fn modifier_key_disarms_shift_and_is_never_consumed() {
        let mut engine = Engine::new();
        press(&mut engine, "su");
        let shift = Key::Shift(ShiftSide::Left);
        engine.process_key(KeyEvent::press(shift));
        assert!(!engine.process_key(KeyEvent::press(Key::Modifier)));
        engine.process_key(KeyEvent::release(shift));
        assert_eq!(engine.mode(), Mode::Smart);
        assert_eq!(engine.preedit(), "su");
    }

    #[test]
    fn unfinished_reading_shows_keys_with_zhuyin_hint() {
        let mut engine = Engine::new();
        press(&mut engine, "5k");
        assert_eq!(
            (engine.preedit().as_str(), engine.reading().as_str()),
            ("5k", "ㄓㄜ")
        );
        engine.process_key(KeyEvent::press(Key::Backspace));
        assert_eq!(
            (engine.preedit().as_str(), engine.reading().as_str()),
            ("5", "ㄓ")
        );
        press(&mut engine, "k4");
        assert_eq!(
            (engine.preedit().as_str(), engine.reading().as_str()),
            ("ㄓㄜˋ", "")
        );
    }

    #[test]
    fn set_mode_keeps_composition() {
        let mut engine = Engine::new();
        press(&mut engine, "su");
        engine.set_mode(Mode::English);
        press(&mut engine, "ok");
        assert_eq!(engine.preedit(), "suok");
    }

    #[test]
    fn caps_lock_keeps_zhuyin_and_shows_keys_in_uppercase() {
        // Linux frontends report uppercase characters while Caps Lock is on; macOS may not.
        for keys in ["5k", "5K"] {
            let mut engine = Engine::new();
            for c in keys.chars() {
                let key = KeyEvent::press(Key::Char(c)).with_modifiers(Modifiers::CAPS_LOCK);
                assert!(engine.process_key(key));
            }
            assert_eq!(
                (engine.preedit().as_str(), engine.reading().as_str()),
                ("5K", "ㄓㄜ"),
                "keys: {keys}"
            );
            assert_eq!(engine.mode(), Mode::Smart);
        }
    }

    #[test]
    fn lowercase_caps_lock_commits_letters_itself() {
        let mut engine = Engine::new();
        engine.set_caps_lock_case(CapsLockCase::Lower);
        let caps = |c| KeyEvent::press(Key::Char(c)).with_modifiers(Modifiers::CAPS_LOCK);
        assert!(engine.process_key(caps('A')));
        assert_eq!(engine.commit_text(), Some("a"));
        assert!(!engine.process_key(caps('1')));
        assert_eq!(engine.commit_text(), None);

        let shifted = caps('A').with_modifiers(Modifiers::CAPS_LOCK | Modifiers::SHIFT);
        assert!(!engine.process_key(shifted));
        assert_eq!(engine.commit_text(), None);
    }

    #[test]
    fn shift_toggle_setting_limits_sides() {
        let mut engine = Engine::new();
        engine.set_shift_toggle(ShiftToggle::Left);
        tap_shift(&mut engine, ShiftSide::Right);
        assert_eq!(engine.mode(), Mode::Smart);
        tap_shift(&mut engine, ShiftSide::Left);
        assert_eq!(engine.mode(), Mode::English);

        engine.set_shift_toggle(ShiftToggle::Off);
        tap_shift(&mut engine, ShiftSide::Left);
        assert_eq!(engine.mode(), Mode::English);
    }

    #[test]
    fn mode_switch_keeps_composition() {
        let mut engine = Engine::new();
        press(&mut engine, "su");
        tap_shift(&mut engine, ShiftSide::Left);
        assert_eq!(engine.commit_text(), None);
        press(&mut engine, "ok");
        assert_eq!(engine.preedit(), "suok");
    }
}
