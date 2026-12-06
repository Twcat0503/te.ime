//! Golden key-sequence tests: keys in, document text and preedit out.
//!
//! Key notation: plain characters are key presses (a literal space is the Space key);
//! `{enter}` `{bs}` `{esc}` `{tab}` are named keys; `{shift}` / `{rshift}` tap the left /
//! right Shift on its own, `{shift:N}` holds it for N ms first; `{shift-down}` /
//! `{shift-up}` press and release left Shift separately; `{S-x}` types `x` while holding left
//! Shift; `{C-x}` presses `x` with Control held; `{K-x}` presses `x` on the numeric keypad;
//! `{caps}` toggles Caps Lock for the keys after it; `{blur}` is focus leaving the text field
//! (another window, an input method switch, a mouse click), where the frontend ends the
//! composition with `Engine::flush`. "Document" simulates the application: committed text
//! plus the keys the engine let through.

use std::sync::{Arc, OnceLock};

use te_core::dict::{Builder, Dictionary};
use te_core::{CapsLockCase, Engine, Key, KeyEvent, Modifiers, ShiftSide};

struct Case {
    keys: &'static str,
    document: &'static str,
    preedit: &'static str,
}

#[rustfmt::skip]
const CASES: &[Case] = &[
    // Unfinished readings show the keys as typed; a tone completes the reading. Without a
    // dictionary, completed readings are shown and committed as Zhuyin
    Case { keys: "5k", document: "", preedit: "5k" },
    Case { keys: "5k4", document: "", preedit: "ㄓㄜˋ" },
    Case { keys: "5k{enter}", document: "5k", preedit: "" },
    Case { keys: "su3cl3{enter}", document: "ㄋㄧˇㄏㄠˇ", preedit: "" },
    Case { keys: "5j/ ", document: "", preedit: "ㄓㄨㄥ" },
    Case { keys: "5j/ {enter}", document: "ㄓㄨㄥ", preedit: "" },
    Case { keys: "1q8 ", document: "", preedit: "ㄆㄚ" },
    Case { keys: "su3cl{bs}{bs}", document: "", preedit: "ㄋㄧˇ" },
    Case { keys: "su3{bs}", document: "", preedit: "" },
    Case { keys: "su{esc}", document: "", preedit: "" },
    Case { keys: "su3[", document: "ㄋㄧˇ[", preedit: "" },
    Case { keys: "su33", document: "", preedit: "ㄋㄧˇ3" },
    Case { keys: "{enter}", document: "\n", preedit: "" },
    Case { keys: " ", document: " ", preedit: "" },
    Case { keys: "3", document: "3", preedit: "" },
    // Shortcuts go to the application; the composition stays
    Case { keys: "su{C-c}", document: "", preedit: "su" },
    Case { keys: "su3{C-c}", document: "", preedit: "ㄋㄧˇ" },
    // Shift+letter gives uppercase English; it joins an open composition
    Case { keys: "{S-A}", document: "A", preedit: "" },
    Case { keys: "su3{S-A}", document: "", preedit: "ㄋㄧˇA" },
    Case { keys: "su{S-A}", document: "", preedit: "suA" },
    // Lone Shift toggles Smart <-> English; the composition is kept, not committed
    Case { keys: "{shift}su3", document: "su3", preedit: "" },
    Case { keys: "{rshift}su3", document: "su3", preedit: "" },
    Case { keys: "{shift}{shift}su3", document: "", preedit: "ㄋㄧˇ" },
    Case { keys: "{shift}ab cd", document: "ab cd", preedit: "" },
    Case { keys: "su{shift}ok", document: "", preedit: "suok" },
    Case { keys: "su3{shift}a b", document: "", preedit: "ㄋㄧˇa b" },
    Case { keys: "su3{shift}ok{bs}", document: "", preedit: "ㄋㄧˇo" },
    Case { keys: "su3{shift}ok{enter}", document: "ㄋㄧˇok", preedit: "" },
    Case { keys: "su3{shift}ok{shift}cl3{enter}", document: "ㄋㄧˇokㄏㄠˇ", preedit: "" },
    // Shift held longer than the tap timeout (default 250 ms) is not a tap
    Case { keys: "{shift:250}su3", document: "su3", preedit: "" },
    Case { keys: "{shift:251}su3", document: "", preedit: "ㄋㄧˇ" },
    Case { keys: "su{rshift:1000}3", document: "", preedit: "ㄋㄧˇ" },
    // Caps Lock only uppercases (ASUS): Zhuyin keeps working in Smart mode, the keys of an
    // unfinished reading show in uppercase, and English is uppercase; the mode is unchanged
    Case { keys: "{caps}5k", document: "", preedit: "5K" },
    Case { keys: "{caps}5k4", document: "", preedit: "ㄓㄜˋ" },
    Case { keys: "{caps}5k{enter}", document: "5K", preedit: "" },
    Case { keys: "{caps}su3cl3{enter}", document: "ㄋㄧˇㄏㄠˇ", preedit: "" },
    Case { keys: "{caps}5j/ ", document: "", preedit: "ㄓㄨㄥ" },
    Case { keys: "{caps}su{caps}3", document: "", preedit: "ㄋㄧˇ" },
    Case { keys: "su3{caps}5k", document: "", preedit: "ㄋㄧˇ5K" },
    Case { keys: "{caps}5k{shift}ab", document: "", preedit: "5KAB" },
    Case { keys: "{caps}{shift}ab", document: "AB", preedit: "" },
    // ... and Shift+letter types lowercase English, in either mode
    Case { keys: "{caps}{S-A}", document: "a", preedit: "" },
    Case { keys: "{caps}5k{S-A}", document: "", preedit: "5Ka" },
    Case { keys: "su3{caps}{S-A}{S-B}", document: "", preedit: "ㄋㄧˇab" },
    Case { keys: "{caps}{shift}{S-A}b", document: "aB", preedit: "" },
    // A lone Shift still toggles the mode while Caps Lock is on
    Case { keys: "{caps}{shift}{caps}su3", document: "su3", preedit: "" },
    // Keypad keys always type their own character
    Case { keys: "{K-1}{K-/}{K-.}", document: "1/.", preedit: "" },
    Case { keys: "su3{K-1}", document: "", preedit: "ㄋㄧˇ1" },
    // Focus leaving commits the composition exactly as shown, once (never lost, as ASUS users
    // report on mouse clicks); the mode is kept and a held Shift no longer counts as a tap
    Case { keys: "5k{blur}", document: "5k", preedit: "" },
    Case { keys: "{caps}5k{blur}", document: "5K", preedit: "" },
    Case { keys: "su3cl{blur}", document: "ㄋㄧˇcl", preedit: "" },
    Case { keys: "su3{shift}ok{blur}", document: "ㄋㄧˇok", preedit: "" },
    Case { keys: "su3{blur}{blur}", document: "ㄋㄧˇ", preedit: "" },
    Case { keys: "{blur}", document: "", preedit: "" },
    Case { keys: "su3{blur}cl3", document: "ㄋㄧˇ", preedit: "ㄏㄠˇ" },
    Case { keys: "su{shift}{blur}ok", document: "suok", preedit: "" },
    Case { keys: "su{shift-down}{blur}{shift-up}cl3", document: "su", preedit: "ㄏㄠˇ" },
    Case { keys: "{shift-down}{blur}{shift-up}su3", document: "", preedit: "ㄋㄧˇ" },
];

/// macOS convention (vChewing, McBopomofo): Caps Lock types plain English in lowercase unless
/// Shift is held; the engine commits the letter itself because the application would
/// uppercase it.
#[rustfmt::skip]
const LOWERCASE_CAPS_LOCK_CASES: &[Case] = &[
    Case { keys: "{caps}su3", document: "su3", preedit: "" },
    Case { keys: "{caps}5k", document: "5k", preedit: "" },
    Case { keys: "su3{caps}ab", document: "", preedit: "ㄋㄧˇab" },
    Case { keys: "{caps}{S-A}b", document: "Ab", preedit: "" },
    Case { keys: "su3{caps}{S-A}b", document: "", preedit: "ㄋㄧˇAb" },
    Case { keys: "{caps}{shift}{caps}su3", document: "su3", preedit: "" },
];

/// With a dictionary, completed readings show and commit as the best conversion
/// (docs/adr/0011-dictionary-format-and-conversion.md) of `tests/fixtures/mini-dict.tsv`.
#[rustfmt::skip]
const DICTIONARY_CASES: &[Case] = &[
    Case { keys: "5k4", document: "", preedit: "這" },
    Case { keys: "5k3", document: "", preedit: "者" },
    Case { keys: "5k4ek7", document: "", preedit: "這個" },
    Case { keys: "gj ", document: "", preedit: "書" },
    // A longer word beats the characters that make it up, but only where it fits
    Case { keys: "gj bj4", document: "", preedit: "輸入" },
    Case { keys: "gj bj4z83", document: "", preedit: "輸入法" },
    Case { keys: "gj bj4z83{enter}", document: "輸入法", preedit: "" },
    Case { keys: "su3cl3{enter}", document: "你好", preedit: "" },
    // Unfinished keys stay as typed after the converted text
    Case { keys: "gj bj", document: "", preedit: "書bj" },
    // Backspace removes the last syllable and the rest is converted again
    Case { keys: "gj bj4{bs}", document: "", preedit: "書" },
    // A reading the dictionary does not know stays Zhuyin
    Case { keys: "5j/ ", document: "", preedit: "ㄓㄨㄥ" },
    Case { keys: "su35j/ ", document: "", preedit: "你ㄓㄨㄥ" },
    // English splits the conversion
    Case { keys: "gj {shift}ok{shift}bj4", document: "", preedit: "書ok入" },
    // Committing before a key the application receives, and focus leaving, commit the
    // conversion
    Case { keys: "su3[", document: "你[", preedit: "" },
    Case { keys: "gj bj4{blur}", document: "輸入", preedit: "" },
];

/// Keys → Zhuyin reading of the unfinished keys (the hint shown beside the preedit).
#[rustfmt::skip]
const READINGS: &[(&str, &str)] = &[
    ("5k", "ㄓㄜ"),
    ("5k4", ""),
    ("5kd", "ㄎㄜ"),
    ("5k{bs}", "ㄓ"),
    ("su{shift}", "ㄋㄧ"),
    ("su{shift}o", ""),
    ("{caps}5k", "ㄓㄜ"),
    ("{caps}5k{bs}", "ㄓ"),
    ("{caps}suk{bs}", "ㄋㄧ"),
    ("5k{blur}", ""),
];

fn shift(side: ShiftSide, released: bool, modifiers: Modifiers) -> KeyEvent {
    let key = Key::Shift(side);
    let event = if released {
        KeyEvent::release(key)
    } else {
        KeyEvent::press(key)
    };
    event.with_modifiers(modifiers)
}

/// Keys follow each other 10 ms apart; `{shift:N}` releases Shift N ms after pressing it.
const KEY_INTERVAL_MS: u32 = 10;

enum Step {
    Key(KeyEvent),
    Blur,
}

#[derive(Default)]
struct Timeline {
    steps: Vec<Step>,
    clock: u32,
}

impl Timeline {
    fn push(&mut self, event: KeyEvent) {
        self.push_after(KEY_INTERVAL_MS, event);
    }

    fn push_after(&mut self, ms: u32, event: KeyEvent) {
        self.clock += ms;
        self.steps.push(Step::Key(event.at(self.clock)));
    }
}

fn parse(keys: &str) -> Vec<Step> {
    let mut timeline = Timeline::default();
    let mut lock = Modifiers::NONE;
    let mut chars = keys.chars();
    while let Some(c) = chars.next() {
        if c != '{' {
            let key = if c == ' ' { Key::Space } else { Key::Char(c) };
            timeline.push(KeyEvent::press(key).with_modifiers(lock));
            continue;
        }
        let token: String = chars.by_ref().take_while(|&c| c != '}').collect();
        let (token, hold) = match token.split_once(':') {
            Some((name, ms)) => (name, ms.parse().expect("hold must be in ms")),
            None => (token.as_str(), KEY_INTERVAL_MS),
        };
        match token {
            "enter" => timeline.push(KeyEvent::press(Key::Enter).with_modifiers(lock)),
            "bs" => timeline.push(KeyEvent::press(Key::Backspace).with_modifiers(lock)),
            "esc" => timeline.push(KeyEvent::press(Key::Escape).with_modifiers(lock)),
            "tab" => timeline.push(KeyEvent::press(Key::Tab).with_modifiers(lock)),
            "caps" => {
                timeline.push(KeyEvent::press(Key::Modifier).with_modifiers(lock));
                lock = if lock.contains(Modifiers::CAPS_LOCK) {
                    Modifiers::NONE
                } else {
                    Modifiers::CAPS_LOCK
                };
                timeline.push(KeyEvent::release(Key::Modifier).with_modifiers(lock));
            }
            "shift" | "rshift" => {
                let side = if token == "shift" {
                    ShiftSide::Left
                } else {
                    ShiftSide::Right
                };
                timeline.push(shift(side, false, lock));
                timeline.push_after(hold, shift(side, true, lock));
            }
            "shift-down" => timeline.push(shift(ShiftSide::Left, false, lock)),
            "shift-up" => timeline.push(shift(ShiftSide::Left, true, lock)),
            "blur" => timeline.steps.push(Step::Blur),
            t if t.starts_with("S-") => {
                let ch = t[2..].chars().next().expect("S- needs a key");
                timeline.push(shift(ShiftSide::Left, false, lock));
                timeline
                    .push(KeyEvent::press(Key::Char(ch)).with_modifiers(Modifiers::SHIFT | lock));
                timeline.push(shift(ShiftSide::Left, true, lock));
            }
            t if t.starts_with("K-") => {
                let ch = t[2..].chars().next().expect("K- needs a key");
                timeline
                    .push(KeyEvent::press(Key::Char(ch)).with_modifiers(Modifiers::KEYPAD | lock));
            }
            t if t.starts_with("C-") => {
                let ch = t[2..].chars().next().expect("C- needs a key");
                timeline
                    .push(KeyEvent::press(Key::Char(ch)).with_modifiers(Modifiers::CONTROL | lock));
            }
            other => panic!("unknown key token {{{other}}}"),
        }
    }
    timeline.steps
}

/// The application side: Caps Lock uppercases letters typed without Shift.
fn typed_by_app(c: char, modifiers: Modifiers) -> char {
    if modifiers.contains(Modifiers::CAPS_LOCK) && !modifiers.contains(Modifiers::SHIFT) {
        c.to_ascii_uppercase()
    } else {
        c
    }
}

fn run(keys: &str) -> (String, Engine) {
    run_on(Engine::new(), keys)
}

fn run_on(mut engine: Engine, keys: &str) -> (String, Engine) {
    let mut document = String::new();
    for step in parse(keys) {
        let event = match step {
            Step::Key(event) => event,
            Step::Blur => {
                engine.flush();
                if let Some(text) = engine.commit_text() {
                    document.push_str(text);
                }
                continue;
            }
        };
        let handled = engine.process_key(event);
        if let Some(text) = engine.commit_text() {
            document.push_str(text);
        }
        if handled || event.released || event.modifiers.has_shortcut_modifier() {
            continue;
        }
        match event.key {
            Key::Char(c) => document.push(typed_by_app(c, event.modifiers)),
            Key::Space => document.push(' '),
            Key::Enter => document.push('\n'),
            _ => {}
        }
    }
    (document, engine)
}

fn check(cases: &[Case], new_engine: fn() -> Engine) {
    for case in cases {
        let (document, engine) = run_on(new_engine(), case.keys);
        assert_eq!(
            (document.as_str(), engine.preedit().as_str()),
            (case.document, case.preedit),
            "keys: {}",
            case.keys
        );
    }
}

#[test]
fn golden_key_sequences() {
    check(CASES, Engine::new);
}

fn lowercase_caps_lock_engine() -> Engine {
    let mut engine = Engine::new();
    engine.set_caps_lock_case(CapsLockCase::Lower);
    engine
}

#[test]
fn golden_lowercase_caps_lock() {
    check(LOWERCASE_CAPS_LOCK_CASES, lowercase_caps_lock_engine);
}

fn dictionary_engine() -> Engine {
    static DICTIONARY: OnceLock<Arc<Dictionary>> = OnceLock::new();
    let dictionary = DICTIONARY.get_or_init(|| {
        let mut builder = Builder::new();
        builder
            .add_source(include_str!("fixtures/mini-dict.tsv"))
            .expect("fixture parses");
        let bytes = builder.build().expect("fixture builds");
        Arc::new(Dictionary::from_bytes(bytes).expect("fixture loads"))
    });
    let mut engine = Engine::new();
    engine.set_dictionary(Some(Arc::clone(dictionary)));
    engine
}

#[test]
fn golden_dictionary_conversion() {
    check(DICTIONARY_CASES, dictionary_engine);
}

#[test]
fn golden_readings() {
    for &(keys, reading) in READINGS {
        let (_, engine) = run(keys);
        assert_eq!(engine.reading(), reading, "keys: {keys}");
    }
}

/// Some frameworks commit the visible preedit themselves when focus leaves (IBus
/// `PREEDIT_COMMIT`), others leave it to `Engine::flush`; both must commit the same text.
fn check_focus_out(cases: &[Case], new_engine: fn() -> Engine) {
    for case in cases {
        let (_, mut engine) = run_on(new_engine(), case.keys);
        let shown = engine.preedit();
        assert_eq!(engine.flush(), !shown.is_empty(), "keys: {}", case.keys);
        let committed = engine.commit_text().unwrap_or("");
        assert_eq!(committed, shown, "keys: {}", case.keys);
        assert_eq!(
            (engine.preedit().as_str(), engine.reading().as_str()),
            ("", ""),
            "keys: {}",
            case.keys
        );
    }
}

#[test]
fn focus_out_commits_what_is_shown() {
    check_focus_out(CASES, Engine::new);
    check_focus_out(LOWERCASE_CAPS_LOCK_CASES, lowercase_caps_lock_engine);
    check_focus_out(DICTIONARY_CASES, dictionary_engine);
}
