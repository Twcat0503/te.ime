//! `Settings::applies` against the engine: a setting it calls idle changes nothing that is typed,
//! whatever its value, over random settings and keys with the built-in data.

use std::path::PathBuf;
use std::sync::Arc;

use te_core::{Engine, Key, KeyEvent, Modifiers, Platform, Settings, Side, UserDictionary};

/// Settings that can be idle, with values that differ in what they do.
const IDLE: &[(&str, &[&str])] = &[
    ("shift_toggle", &["both", "left", "right", "off"]),
    ("punctuation_toggle_key", &["none", "shift+space", "ctrl+."]),
    ("shift_tap_timeout_ms", &["0", "150", "400"]),
    ("bare_initial", &["english", "zhuyin"]),
    ("english_popup_auto", &["on", "off"]),
    ("english_min_chars", &["1", "2", "3", "5"]),
    ("english_case_variants", &["canonical", "all", "off"]),
    ("english_select_append_space", &["off", "on", "smart"]),
    ("english_learning", &["on", "off"]),
];

/// The settings the idle ones depend on, and some that change what the engine goes through.
const OTHERS: &[(&str, &[&str])] = &[
    ("key.global.toggle_mode", &["", "f9", "none", "tap:ctrl_l"]),
    ("key.global.toggle_punctuation", &["", "", "f8"]),
    ("learning", &["on", "off"]),
    ("smart_english", &["on", "off"]),
    ("english_candidates", &["on", "off"]),
    ("english_autocomplete", &["on", "off"]),
    ("english_in_english_mode", &["on", "off"]),
    ("auto_space", &["on", "off"]),
    ("chinese_punctuation", &["on", "off"]),
];

/// Xorshift: the same settings and keys on every run.
struct Random(u32);

impl Random {
    fn next(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as usize % below
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.next(from.len())]
    }
}

/// An engine with words of its own to learn into.
struct Typist {
    engine: Engine,
    dir: PathBuf,
}

impl Typist {
    fn new(settings: &Settings, name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("te-applies-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut engine = Engine::new();
        engine.set_dictionary(te_data::dictionary());
        engine.set_word_list(te_data::word_list());
        engine.set_english_words(te_data::english_words());
        engine.set_user_dictionary(Some(Arc::new(UserDictionary::open(&dir, false))));
        engine.apply_settings(settings);
        Self { engine, dir }
    }

    /// Everything a frontend shows after `event`.
    fn type_key(&mut self, event: KeyEvent) -> String {
        let handled = self.engine.process_key(event);
        let candidates = self.engine.candidates().map(|page| format!("{page:?}"));
        format!(
            "{handled} {:?} {:?} {:?} {:?} {:?} {} {candidates:?}",
            self.engine.commit_text(),
            self.engine.preedit_with_cursor(),
            self.engine.reading(),
            self.engine.completion(),
            self.engine.mode(),
            self.engine.full_width_punctuation(),
        )
    }
}

impl Drop for Typist {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// One thing a person does: a word, a syllable, a named key, a shortcut, a modifier tapped
/// alone, a lone Zhuyin initial, or an English word picked from the list and committed.
fn stroke(random: &mut Random, time_ms: &mut u32) -> Vec<KeyEvent> {
    const WORDS: &[&str] = &[
        "hel", "git", "wor", "iph", "OK", "th", "d", "su3", "cl3", "2k7", ",",
    ];
    const KEYS: &[Key] = &[
        Key::Space,
        Key::Down,
        Key::Tab,
        Key::Enter,
        Key::Enter,
        Key::Escape,
        Key::Backspace,
        Key::Left,
        Key::Function(8),
        Key::Function(9),
    ];
    const TAPS: &[Key] = &[
        Key::Shift(Side::Left),
        Key::Shift(Side::Right),
        Key::Control(Side::Left),
    ];
    *time_ms += 1000;
    let mut events = match random.next(12) {
        0..=3 => random
            .pick(WORDS)
            .chars()
            .map(|c| {
                let mut event = KeyEvent::press(Key::Char(c));
                if c.is_ascii_uppercase() {
                    event.modifiers = Modifiers::SHIFT;
                }
                event
            })
            .collect(),
        4..=6 => vec![KeyEvent::press(random.pick(KEYS))],
        7 => vec![random.pick(&[
            KeyEvent {
                modifiers: Modifiers::CONTROL,
                ..KeyEvent::press(Key::Char('.'))
            },
            KeyEvent {
                modifiers: Modifiers::SHIFT,
                ..KeyEvent::press(Key::Space)
            },
        ])],
        8 => [Key::Enter, Key::Char(random.pick(&['a', 's'])), Key::Space]
            .map(KeyEvent::press)
            .to_vec(),
        9 | 10 => {
            let [first, second] = random.pick(&[['g', 'i'], ['w', 'o']]);
            [
                Key::Enter,
                Key::Char(first),
                Key::Char(second),
                Key::Down,
                Key::Down,
                Key::Enter,
                Key::Enter,
                Key::Char(first),
                Key::Char(second),
            ]
            .map(KeyEvent::press)
            .to_vec()
        }
        _ => {
            let key = random.pick(TAPS);
            let mut release = KeyEvent::press(key);
            release.released = true;
            release.time_ms = random.pick(&[100, 300, 900]);
            vec![KeyEvent::press(key), release]
        }
    };
    for event in &mut events {
        event.time_ms += *time_ms;
    }
    events
}

#[test]
fn an_idle_setting_changes_nothing() {
    let mut random = Random(0x7e1e_2026);
    for &(key, values) in IDLE {
        let mut compared = 0;
        while compared < 12 {
            let mut settings = Settings::defaults(Platform::Linux);
            for &(name, values) in IDLE.iter().chain(OTHERS) {
                let value = random.pick(values);
                if !value.is_empty() {
                    assert!(settings.set_value(name, value), "{name} = {value}");
                }
            }
            if settings.applies(key) {
                continue;
            }
            compared += 1;
            let mut other = settings.clone();
            while other == settings {
                assert!(other.set_value(key, random.pick(values)));
            }
            let mut typists = [
                Typist::new(&settings, &format!("{key}-a")),
                Typist::new(&other, &format!("{key}-b")),
            ];
            let mut time_ms = 0;
            let mut events = Vec::new();
            for _ in 0..60 {
                for event in stroke(&mut random, &mut time_ms) {
                    events.push(event);
                    let [a, b] = typists.each_mut().map(|typist| typist.type_key(event));
                    assert_eq!(a, b, "{key} after {events:?} with {settings:?}");
                }
            }
        }
    }
}
