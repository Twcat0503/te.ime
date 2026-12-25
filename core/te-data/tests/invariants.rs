//! What must hold after every key, whatever the settings and the keys before it, over random
//! settings and typing with the built-in data. A failure is cut down to the fewest steps.
//!
//! `TE_INVARIANT_ROUNDS` runs more than the few rounds of a normal test run, and
//! `TE_INVARIANT_SEED` starts elsewhere; a failure prints the seed of its round.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;

use te_core::{Engine, Key, KeyEvent, Mode, Modifiers, Platform, Settings, Side, UserDictionary};

const ROUNDS: u32 = 150;
const STEPS: usize = 60;
const SEED: u32 = 0x7e1e_2026;

/// Settings the engine reads, with values that differ in what they do. Each round changes a few.
const OPTIONS: &[(&str, &[&str])] = &[
    ("shift_toggle", &["left", "right", "off"]),
    ("shift_tap_timeout_ms", &["0", "150"]),
    ("caps_lock", &["upper", "lower"]),
    ("chinese_punctuation", &["off"]),
    ("punctuation_preset", &["standard", "mac"]),
    ("half_width_punctuation", &["， 。", "「 」 ："]),
    ("punctuation_toggle_key", &["ctrl+.", "shift+space"]),
    ("ctrl_punctuation", &["on"]),
    ("learning", &["off"]),
    ("preset", &["pc", "mac"]),
    ("zhuyin_layout", &["eten41", "ibm"]),
    ("candidate_select_keys", &["asdfghjkl", "12"]),
    ("candidate_anchor", &["after", "before"]),
    ("cursor_after_choose", &["after_word"]),
    ("mode_switch_composition", &["commit", "clear"]),
    ("code_vim_mode", &["off"]),
    ("english_candidates", &["off"]),
    ("english_autocomplete", &["off"]),
    ("english_popup_auto", &["on"]),
    ("english_min_chars", &["1", "3"]),
    ("english_case_variants", &["all", "off"]),
    ("english_select_append_space", &["smart", "on"]),
    ("english_learning", &["off"]),
    ("auto_space", &["on"]),
    ("english_in_english_mode", &["on"]),
    ("smart_english", &["off"]),
    ("bare_initial", &["zhuyin"]),
    ("key.global.toggle_code_mode", &["f7"]),
    ("key.global.toggle_mode", &["f9", "tap:ctrl_l"]),
    ("key.comp.commit", &["enter, ctrl+m"]),
    ("key.cand.next", &["down", "tab"]),
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Step {
    Key(KeyEvent),
    /// A click on a candidate.
    Choose(usize),
    /// The text field loses the focus.
    Flush,
    Reset,
    CodeMode(bool),
    Mode(Mode),
}

/// Xorshift: the same rounds on every run.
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

fn unspaced(text: &str) -> String {
    text.replace(' ', "")
}

fn press(key: Key, modifiers: Modifiers) -> KeyEvent {
    KeyEvent {
        modifiers,
        ..KeyEvent::press(key)
    }
}

/// One thing a person does, as one step or a few.
fn action(random: &mut Random) -> Vec<Step> {
    const TYPED: &[&str] = &[
        "su3", "cl3", "ji3", "5k4", "g4", "2k7", "wu0 ", "rup ", "vu;3", "y ", "u ", "1", "45",
        "3.14", "git", "hel", "iphone", "wor", "x", "i", "th", "don't", "user_id", ",", ";", "-",
        ".", "/", " ", "'", "[", "]", "\\", "=", "`",
    ];
    const LISTED: &[&str] = &[
        "su3cl3",
        "ji3g4",
        "g4",
        "u ",
        "rup wu0 ",
        "5k4g4ji3",
        "2k7g6",
        "u4wu0 y94",
        "git",
        "ap",
        "su3git",
        "y94 5j4",
        "1943",
    ];
    const IN_LIST: &[Key] = &[
        Key::Down,
        Key::Down,
        Key::Up,
        Key::Space,
        Key::Space,
        Key::PageDown,
        Key::PageUp,
        Key::Home,
        Key::End,
        Key::Tab,
    ];
    const SHIFTED: &[char] = &[
        'A', 'H', 'Z', '<', '>', ':', '"', '?', '!', '(', ')', '{', '}', '_', '~', '@',
    ];
    const NAMED: &[Key] = &[
        Key::Space,
        Key::Enter,
        Key::Backspace,
        Key::Backspace,
        Key::Delete,
        Key::Escape,
        Key::Tab,
        Key::Home,
        Key::End,
        Key::PageUp,
        Key::PageDown,
        Key::Left,
        Key::Left,
        Key::Right,
        Key::Up,
        Key::Down,
        Key::Down,
        Key::Down,
        Key::Insert,
        Key::Function(7),
        Key::Function(9),
        Key::Other,
    ];
    const HELD: &[Modifiers] = &[
        Modifiers::SHIFT,
        Modifiers::CONTROL,
        Modifiers::ALT,
        Modifiers::SUPER,
    ];
    let keys = |text: &str, modifiers| -> Vec<Step> {
        text.chars()
            .map(|c| match c {
                ' ' => Step::Key(press(Key::Space, modifiers)),
                c => Step::Key(press(Key::Char(c), modifiers)),
            })
            .collect()
    };
    match random.next(32) {
        0..=10 => keys(random.pick(TYPED), Modifiers::NONE),
        11 => keys(random.pick(TYPED), Modifiers::CAPS_LOCK),
        12 | 13 => vec![Step::Key(press(
            Key::Char(random.pick(SHIFTED)),
            Modifiers::SHIFT,
        ))],
        14..=18 => vec![Step::Key(press(random.pick(NAMED), Modifiers::NONE))],
        19 => vec![Step::Key(press(random.pick(NAMED), random.pick(HELD)))],
        20 => vec![Step::Key(press(
            Key::Char(random.pick(&['a', 'c', 'm', '.', ',', '['])),
            random.pick(HELD) | random.pick(HELD),
        ))],
        21 => vec![Step::Key(press(
            Key::Char(random.pick(&['1', '7', '.', '+'])),
            Modifiers::KEYPAD,
        ))],
        22 => {
            let key = random.pick(&[
                Key::Shift(Side::Left),
                Key::Shift(Side::Right),
                Key::Control(Side::Left),
                Key::CapsLock,
            ]);
            let release = KeyEvent {
                time_ms: random.pick(&[100, 900]),
                ..KeyEvent::release(key)
            };
            vec![Step::Key(KeyEvent::press(key)), Step::Key(release)]
        }
        23 => vec![Step::Choose(random.next(10))],
        24 => vec![random.pick(&[
            Step::Flush,
            Step::Reset,
            Step::Mode(Mode::English),
            Step::Mode(Mode::Smart),
            Step::Mode(Mode::Smart),
        ])],
        25 => vec![Step::CodeMode(random.next(2) == 0)],
        // Into the list, around in it, and mostly out with a candidate, learned by the Enter.
        26..=28 => {
            let mut steps = keys(random.pick(LISTED), Modifiers::NONE);
            let mut named = |key, modifiers| steps.push(Step::Key(press(key, modifiers)));
            for _ in 0..random.next(3) {
                named(Key::Left, Modifiers::NONE);
            }
            named(Key::Down, Modifiers::NONE);
            for _ in 0..random.next(5) {
                named(random.pick(IN_LIST), Modifiers::NONE);
            }
            match random.next(5) {
                0 => steps.push(Step::Choose(random.next(9))),
                1 => named(
                    Key::Char(random.pick(&['1', '2', '9', 'a'])),
                    Modifiers::NONE,
                ),
                2 => named(Key::Delete, Modifiers::SHIFT),
                _ => {
                    named(Key::Enter, Modifiers::NONE);
                    named(Key::Enter, Modifiers::NONE);
                }
            }
            steps
        }
        // Marks a phrase, and sometimes adds it.
        _ => {
            let mut steps = keys(random.pick(LISTED), Modifiers::NONE);
            for _ in 0..=random.next(4) {
                let key = random.pick(&[Key::Left, Key::Left, Key::Left, Key::Right]);
                steps.push(Step::Key(press(key, Modifiers::SHIFT)));
            }
            if random.next(2) == 0 {
                steps.push(Step::Key(press(Key::Enter, Modifiers::NONE)));
            }
            steps
        }
    }
}

struct Typist {
    engine: Engine,
    smart_english: bool,
    auto_space: bool,
    /// The keys of the composition while nothing but plain keys went into it.
    typed: Option<String>,
}

macro_rules! ensure {
    ($holds:expr, $($message:tt)+) => {
        if !$holds {
            return Err(format!($($message)+));
        }
    };
}

impl Typist {
    fn new(settings: &Settings, words: &Arc<UserDictionary>) -> Self {
        let mut engine = Engine::new();
        engine.set_dictionary(te_data::dictionary());
        engine.set_word_list(te_data::word_list());
        engine.set_english_words(te_data::english_words());
        engine.set_user_dictionary(Some(Arc::clone(words)));
        engine.apply_settings(settings);
        Self {
            engine,
            smart_english: settings.value("smart_english").as_deref() == Some("on"),
            auto_space: settings.value("auto_space").as_deref() == Some("on"),
            typed: Some(String::new()),
        }
    }

    fn take(&mut self, step: Step) -> Result<(), String> {
        let before = Shown::of(&self.engine);
        match step {
            Step::Key(event) => self.take_key(event, &before)?,
            Step::Choose(index) => self.take_choice(index, &before)?,
            Step::Flush => {
                let flushed = self.engine.flush();
                ensure!(flushed == before.composing, "flush returned {flushed}");
                ensure!(!self.engine.is_composing(), "flush left a composition");
                let sent = self.engine.commit_text();
                ensure!(
                    sent.is_some() == flushed
                        && sent.is_none_or(|sent| self.sends(sent, &before.preedit)),
                    "flush sent {sent:?} for {:?}",
                    before.preedit
                );
            }
            Step::Reset => {
                self.engine.reset();
                ensure!(!self.engine.is_composing(), "reset left a composition");
                ensure!(self.engine.commit_text().is_none(), "reset committed");
            }
            Step::CodeMode(on) => self.engine.set_code_mode(on),
            Step::Mode(mode) => self.engine.set_mode(mode),
        }
        self.note_typed(step);
        self.check_shown()
    }

    fn take_key(&mut self, event: KeyEvent, before: &Shown) -> Result<(), String> {
        let wanted = self.engine.wants_key(event);
        ensure!(
            *before == Shown::of(&self.engine),
            "wants_key changed what is shown"
        );
        let handled = self.engine.process_key(event);
        let commit = self.engine.commit_text().map(str::to_owned);
        ensure!(
            wanted == (handled || commit.is_some()),
            "wants_key said {wanted}, but handled={handled} commit={commit:?}"
        );
        ensure!(
            commit.as_deref() != Some(""),
            "committed an empty text, which a frontend would insert"
        );
        if event.released || event.key.is_modifier() || matches!(event.key, Key::Shift(_)) {
            ensure!(!handled, "a release or a modifier was taken");
        }
        if event.key == Key::Enter
            && event.modifiers == Modifiers::NONE
            && !event.released
            && before.composing
            && before.candidates.is_none()
            && before.selection.is_none()
        {
            ensure!(
                handled
                    && commit
                        .as_deref()
                        .is_some_and(|sent| self.sends(sent, &before.preedit)),
                "Enter sent {commit:?} for {:?}, handled={handled}",
                before.preedit
            );
        }
        if !handled && !event.released && !event.modifiers.has_shortcut_modifier() {
            let types = matches!(event.key, Key::Char(_) | Key::Space);
            ensure!(
                !types || !self.engine.is_composing(),
                "a character went to the application past the composition"
            );
        }
        Ok(())
    }

    fn take_choice(&mut self, index: usize, before: &Shown) -> Result<(), String> {
        let text = before
            .candidates
            .as_ref()
            .and_then(|page| page.texts.get(index).cloned());
        let chosen = self.engine.choose_candidate(index);
        ensure!(
            chosen == text.is_some(),
            "choosing {index} returned {chosen}"
        );
        match text {
            Some(text) => {
                let preedit = self.engine.preedit();
                ensure!(
                    preedit.contains(&text),
                    "chose {text:?}, but the composition shows {preedit:?}"
                );
                ensure!(self.engine.candidates().is_none(), "the list stayed open");
            }
            None => ensure!(
                *before == Shown::of(&self.engine),
                "choosing nothing changed what is shown"
            ),
        }
        Ok(())
    }

    /// Whether `sent` is what was shown. Unfinished keys may get their spaces only now
    /// (docs/adr/0057-space-between-chinese-and-english.md).
    fn sends(&self, sent: &str, shown: &str) -> bool {
        sent == shown
            || (self.auto_space && sent.len() > shown.len() && unspaced(sent) == unspaced(shown))
    }

    /// Follows [`Typist::typed`], or gives it up until the next composition.
    fn note_typed(&mut self, step: Step) {
        if !self.engine.is_composing() {
            self.typed = Some(String::new());
            return;
        }
        let plain = match step {
            Step::Key(event) if event.modifiers == Modifiers::NONE => match event.key {
                Key::Char(c) if c.is_ascii_alphanumeric() || ",./;-".contains(c) => Some(c),
                Key::Space => Some(' '),
                _ => None,
            },
            Step::Key(event) if event.modifiers == Modifiers::SHIFT => match event.key {
                Key::Char(c) if c.is_ascii_uppercase() => Some(c),
                _ => None,
            },
            _ => None,
        };
        self.typed = match (self.typed.take(), plain) {
            (Some(mut typed), Some(c)) if self.smart_english => {
                // Sent before this key: it starts a composition of its own.
                if self.engine.commit_text().is_some() {
                    typed.clear();
                }
                typed.push(c);
                Some(typed)
            }
            _ => None,
        };
    }

    fn check_shown(&self) -> Result<(), String> {
        let shown = Shown::of(&self.engine);
        let length = shown.preedit.chars().count();
        ensure!(
            shown.composing != shown.preedit.is_empty(),
            "composing={} with {:?} shown",
            shown.composing,
            shown.preedit
        );
        ensure!(
            shown.cursor <= length,
            "cursor {} in {:?}",
            shown.cursor,
            shown.preedit
        );
        if let Some((start, end)) = shown.selection {
            ensure!(
                start < end && end <= length,
                "selection {start}..{end} in {:?}",
                shown.preedit
            );
        }
        if !shown.composing {
            ensure!(
                shown.reading.is_empty()
                    && shown.completion.is_none()
                    && shown.candidates.is_none()
                    && shown.selection.is_none(),
                "nothing composed, but {shown:?}"
            );
        }
        if let Some(page) = &shown.candidates {
            let count = page.texts.len();
            ensure!(count > 0, "an empty candidate page");
            ensure!(
                page.texts.iter().all(|text| !text.is_empty()),
                "an empty candidate: {page:?}"
            );
            ensure!(
                page.labels.is_empty() || page.labels.len() == count,
                "labels do not match: {page:?}"
            );
            ensure!(
                page.highlighted.is_none_or(|at| at < count) && page.page < page.page_count,
                "outside of the list: {page:?}"
            );
        }
        if let Some(completion) = &shown.completion {
            ensure!(!completion.is_empty(), "an empty completion");
        }
        // A copy keeps no conversions, so it shows what the keys convert to from the start.
        let fresh = Shown::of(&self.engine.clone());
        ensure!(
            shown == fresh,
            "kept conversions show {shown:?}, new ones {fresh:?}"
        );
        if self.auto_space {
            let mut plain = self.engine.clone();
            plain.set_auto_space(false);
            let plain = Shown::of(&plain);
            let up_to = |shown: &Shown, end| -> String {
                let text: String = shown.preedit.chars().take(end).collect();
                unspaced(&text)
            };
            ensure!(
                up_to(&shown, length) == unspaced(&plain.preedit)
                    && up_to(&shown, shown.cursor) == up_to(&plain, plain.cursor)
                    && shown
                        .selection
                        .map(|(start, end)| (up_to(&shown, start), up_to(&shown, end)))
                        == plain
                            .selection
                            .map(|(start, end)| (up_to(&plain, start), up_to(&plain, end))),
                "more than spaces differ: {shown:?} and {plain:?}"
            );
        }
        if let Some(typed) = &self.typed
            && shown.composing
        {
            let raw = |mut engine: Engine| {
                engine.process_key(press(Key::Enter, Modifiers::CONTROL | Modifiers::SHIFT));
                engine.commit_text().unwrap_or_default().to_owned()
            };
            let keys = raw(self.engine.clone());
            ensure!(
                keys == *typed,
                "typed {typed:?}, but the raw keys are {keys:?}"
            );
            if shown.candidates.is_none() {
                let mut deleted = self.engine.clone();
                deleted.process_key(KeyEvent::press(Key::Backspace));
                let left = raw(deleted);
                // The last key, or a whole syllable of up to three and its tone.
                ensure!(
                    typed.starts_with(&left) && (1..=4).contains(&(typed.len() - left.len())),
                    "Backspace left {left:?} of {typed:?}"
                );
            }
        }
        self.check_leaving(&shown)
    }

    /// Whatever is shown can be sent, sent whole, or thrown away.
    fn check_leaving(&self, shown: &Shown) -> Result<(), String> {
        let mut sent = self.engine.clone();
        sent.flush();
        ensure!(!sent.is_composing(), "flush left a composition");
        let mut cleared = self.engine.clone();
        for _ in 0..3 {
            if cleared.is_composing() {
                cleared.process_key(KeyEvent::press(Key::Escape));
            }
        }
        ensure!(
            !cleared.is_composing(),
            "Esc does not clear {:?}",
            shown.preedit
        );
        let mut deleted = self.engine.clone();
        // A syllable is up to four keys; each also may need its list closed first.
        for _ in 0..200 {
            if !deleted.is_composing() {
                break;
            }
            let before = Shown::of(&deleted);
            deleted.process_key(KeyEvent::press(Key::Backspace));
            if Shown::of(&deleted) == before {
                deleted.process_key(KeyEvent::press(Key::End));
                let at_end = Shown::of(&deleted);
                deleted.process_key(KeyEvent::press(Key::Backspace));
                ensure!(
                    Shown::of(&deleted) != at_end,
                    "Backspace does nothing in {:?}",
                    at_end.preedit
                );
            }
        }
        ensure!(
            !deleted.is_composing(),
            "Backspace does not empty {:?}",
            shown.preedit
        );
        Ok(())
    }
}

/// Everything a frontend shows.
#[derive(Debug, Clone, PartialEq)]
struct Shown {
    composing: bool,
    preedit: String,
    cursor: usize,
    selection: Option<(usize, usize)>,
    reading: String,
    completion: Option<String>,
    candidates: Option<Page>,
    mode: Mode,
    code_mode: bool,
    full_width: bool,
}

#[derive(Debug, Clone, PartialEq)]
struct Page {
    texts: Vec<String>,
    labels: Vec<char>,
    highlighted: Option<usize>,
    page: usize,
    page_count: usize,
}

impl Shown {
    fn of(engine: &Engine) -> Self {
        let (preedit, cursor) = engine.preedit_with_cursor();
        Self {
            composing: engine.is_composing(),
            preedit,
            cursor,
            selection: engine.selection(),
            reading: engine.reading(),
            completion: engine.completion(),
            candidates: engine.candidates().map(|page| Page {
                texts: page.texts.iter().map(|&text| text.to_owned()).collect(),
                labels: page.labels,
                highlighted: page.highlighted,
                page: page.page,
                page_count: page.page_count,
            }),
            mode: engine.mode(),
            code_mode: engine.code_mode(),
            full_width: engine.full_width_punctuation(),
        }
    }
}

/// The settings and steps of one round.
struct Round {
    options: Vec<(&'static str, &'static str)>,
    platform: Platform,
    steps: Vec<Step>,
}

impl Round {
    fn random(seed: u32) -> Self {
        let mut random = Random(seed);
        let platform = random.pick(&[Platform::Windows, Platform::MacOs, Platform::Linux]);
        let options = (0..random.next(6))
            .map(|_| {
                let (name, values) = random.pick(OPTIONS);
                (name, random.pick(values))
            })
            .collect();
        let mut steps = Vec::new();
        while steps.len() < STEPS {
            steps.extend(action(&mut random));
        }
        let mut now = 0u32;
        for step in &mut steps {
            if let Step::Key(event) = step {
                if !event.released {
                    now = now.wrapping_add(1000);
                }
                event.time_ms = event.time_ms.wrapping_add(now);
            }
        }
        Self {
            options,
            platform,
            steps,
        }
    }

    fn fails(&self) -> Option<String> {
        let mut settings = Settings::defaults(self.platform);
        for (name, value) in &self.options {
            assert!(settings.set_value(name, value), "{name} = {value}");
        }
        let words = Folder::new();
        let mut typist = Typist::new(&settings, &words.dictionary);
        for (i, step) in self.steps.iter().enumerate() {
            let result = catch_unwind(AssertUnwindSafe(|| typist.take(*step)));
            let problem = match result {
                Ok(Ok(())) => continue,
                Ok(Err(problem)) => problem,
                Err(panic) => format!(
                    "panicked: {}",
                    panic
                        .downcast_ref::<String>()
                        .map(String::as_str)
                        .or_else(|| panic.downcast_ref::<&str>().copied())
                        .unwrap_or("?")
                ),
            };
            return Some(format!("step {i}: {problem}"));
        }
        None
    }

    /// Leaves out every step and setting the failure does without.
    fn shrink(&mut self) -> String {
        let mut problem = self.fails().expect("a failing round");
        loop {
            let mut shorter = false;
            let mut i = self.steps.len();
            while i > 0 {
                i -= 1;
                let step = self.steps.remove(i);
                match self.fails() {
                    Some(still) => {
                        problem = still;
                        shorter = true;
                    }
                    None => self.steps.insert(i, step),
                }
            }
            let mut i = self.options.len();
            while i > 0 {
                i -= 1;
                let option = self.options.remove(i);
                match self.fails() {
                    Some(still) => {
                        problem = still;
                        shorter = true;
                    }
                    None => self.options.insert(i, option),
                }
            }
            if !shorter {
                return problem;
            }
        }
    }
}

/// Words to learn into, away from the user's.
struct Folder {
    dictionary: Arc<UserDictionary>,
    path: PathBuf,
}

impl Folder {
    fn new() -> Self {
        use std::sync::atomic::{AtomicU32, Ordering};
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "te-invariants-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("user-phrases.txt"), "伊班\tㄧ ㄅㄢ\n").unwrap();
        std::fs::write(path.join("user-english.txt"), "GPT4\nk8s\n").unwrap();
        Self {
            dictionary: Arc::new(UserDictionary::open(&path, false)),
            path,
        }
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[test]
fn what_is_shown_and_sent_holds_together_whatever_is_typed() {
    let number = |name: &str, default: u32| {
        std::env::var(name).map_or(default, |text| text.parse().expect("a number"))
    };
    let rounds = number("TE_INVARIANT_ROUNDS", ROUNDS);
    let first = number("TE_INVARIANT_SEED", SEED);
    for i in 0..rounds {
        // Spread out, and never 0, which Xorshift stays at.
        let seed = first.wrapping_add(i.wrapping_mul(0x9e37_79b9)) | 1;
        let mut round = Round::random(seed);
        if round.fails().is_none() {
            continue;
        }
        let problem = round.shrink();
        let steps: Vec<String> = round.steps.iter().map(|s| format!("  {s:?}")).collect();
        panic!(
            "{problem}\nround {i}, seed {seed}, {:?} {:?}\n{}",
            round.platform,
            round.options,
            steps.join("\n")
        );
    }
}
