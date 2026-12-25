use std::collections::BTreeMap;
use std::sync::Arc;

use crate::code_line::{CodeLine, NumberAfter};
use crate::convert::{Conversions, Fixed, Neighbours};
use crate::dict::{Before, Dictionary, START_TEXT};
use crate::english::{CaseVariants, EnglishWords, MAX_ENGLISH_CANDIDATES};
use crate::key::{HOTKEY_MODIFIERS, Hotkey, Key, KeyEvent, Modifiers, us_key};
use crate::keymap::{Action, Context, KeyTrigger, Keymap, Preset, SelectKeys, TapKey};
use crate::log_target;
use crate::punctuation::{MarkSet, PunctuationMap, PunctuationPreset};
use crate::user_dict::{END_OF_RUN, ENGLISH_CONTEXT, UserDictionary};
use crate::wordlist::WordList;
use crate::zhuyin::{Syllable, Symbol, TONES, Tone, ZhuyinLayout};

/// Input mode. There is deliberately no Zhuyin-only mode: Smart mode itself tells whether the
/// user is typing Zhuyin or English, and a lone Shift tap switches to plain English and back
/// (docs/adr/0003-smart-and-english-modes.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Smart,
    English,
}

/// Which lone Shift tap toggles [`Mode`]; a user setting, which `key.global.toggle_mode`
/// overrides (docs/adr/0035-keymap-actions-and-presets.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShiftToggle {
    #[default]
    Both,
    Left,
    Right,
    Off,
}

impl ShiftToggle {
    /// The setting as keys of `key.global.toggle_mode`.
    pub fn keys(self) -> Vec<KeyTrigger> {
        let tap = match self {
            ShiftToggle::Both => TapKey::Shift,
            ShiftToggle::Left => TapKey::ShiftLeft,
            ShiftToggle::Right => TapKey::ShiftRight,
            ShiftToggle::Off => return Vec::new(),
        };
        vec![KeyTrigger::Tap(tap)]
    }
}

/// What Caps Lock does (docs/adr/0003-smart-and-english-modes.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CapsLockCase {
    /// Only the letter case changes. Zhuyin keeps working in Smart mode, and the keys of an
    /// unfinished reading show in uppercase because that is what they would commit as
    /// English. Shift+letter types lowercase English.
    #[default]
    Upper,
    /// macOS Zhuyin input methods (vChewing, McBopomofo): plain English in lowercase, or
    /// uppercase with Shift.
    Lower,
}

/// Which words the candidate list offers for the cursor
/// (docs/adr/0035-keymap-actions-and-presets.md decision 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CandidateAnchor {
    /// Words from the syllable after the cursor, or else those ending before it, so the word
    /// just typed is one ↓ away (docs/adr/0014-candidates-and-correction.md decision 2).
    #[default]
    Auto,
    /// Words from the syllable after the cursor; at the end, from the last syllable.
    After,
    /// Words ending before the cursor; at the start, ending with the first syllable.
    Before,
}

/// Where the cursor goes when a candidate is chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CursorAfterChoose {
    #[default]
    Stay,
    AfterWord,
}

/// What a key that switches the mode does to the composition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModeSwitchComposition {
    /// Chinese and English stay side by side (docs/adr/0003-smart-and-english-modes.md).
    #[default]
    Keep,
    Commit,
    Clear,
}

/// What Space does after a key that is a bare initial, one that is no syllable on its own
/// (docs/adr/0019-split-english-before-zhuyin.md decision 8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BareInitial {
    /// The key is English: `a book`, not `ㄇbook`.
    #[default]
    English,
    /// The Zhuyin symbol, which McBopomofo's dictionary lists as a character read as itself.
    Zhuyin,
}

/// Whether choosing an English candidate or accepting a completion adds a trailing space
/// (docs/adr/0038-english-word-selection.md decision 7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EnglishAppendSpace {
    #[default]
    Off,
    /// Inserts a space automatically only when the next typed stretch turns out to be English.
    Smart,
    /// Always inserts a space right after the chosen English word.
    On,
}

/// Longest Shift hold that still counts as a tap, as in Fcitx5 (vChewing uses 200 ms). Holding
/// Shift while hesitating or while clicking the mouse must not switch the mode.
pub const DEFAULT_SHIFT_TAP_TIMEOUT_MS: u32 = 250;

#[derive(Debug, Clone)]
struct Behavior {
    shift_toggle: ShiftToggle,
    shift_tap_timeout_ms: u32,
    caps_lock_case: CapsLockCase,
    commit_on_shortcut: bool,
    commit_on_super_press: bool,
    /// The `chinese_punctuation` setting; [`Engine::half_width`] follows it when it changes.
    chinese_punctuation: bool,
    /// Marks that stay half-width while punctuation is full-width.
    half_width_marks: MarkSet,
    ctrl_punctuation: bool,
    zhuyin_layout: Arc<ZhuyinLayout>,
    punctuation_map: Arc<PunctuationMap>,
    learning: bool,
    /// Shared, so copies made by [`Engine::wants_key`] stay cheap.
    keymap: Arc<Keymap>,
    select_keys: SelectKeys,
    candidate_anchor: CandidateAnchor,
    cursor_after_choose: CursorAfterChoose,
    mode_switch_composition: ModeSwitchComposition,
    bare_initial: BareInitial,
    /// Applied by frontends: whether they show the mode and the width next to the cursor when
    /// they change.
    switch_notice: bool,
    english_candidates: bool,
    english_case_variants: CaseVariants,
    english_autocomplete: bool,
    /// Letters the English needs before it gets a completion or auto popup.
    english_min_chars: usize,
    /// Automatically opens English candidates once the stretch reaches `english_min_chars`
    /// (docs/adr/0038-english-word-selection.md decision 4).
    english_popup_auto: bool,
    english_select_append_space: EnglishAppendSpace,
    /// Chosen English candidates and completions are learned when `learning` is also on.
    english_learning: bool,
    /// A space shown between Chinese and English next to each other
    /// (docs/adr/0057-space-between-chinese-and-english.md).
    auto_space: bool,
    /// English mode also composes English words and offers candidates/completion.
    english_in_english_mode: bool,
    /// Smart mode detects English automatically and splits English before Zhuyin (ADR-0038 d8).
    smart_english: bool,
    /// Switches back to English on unmodified Esc or Ctrl+[ while idle in Code Smart mode
    /// (docs/adr/0042-code-mode.md).
    code_vim_mode: bool,
    /// Keys that open a text field for commands in a game, which then starts in English
    /// (docs/adr/0048-game-mode-minecraft.md decision 3).
    game_command_keys: Arc<[KeyTrigger]>,
}

/// `game_command_keys` unless the settings say otherwise: Minecraft's command key.
pub fn default_game_command_keys() -> Vec<KeyTrigger> {
    KeyTrigger::parse("slash").into_iter().collect()
}

impl Default for Behavior {
    fn default() -> Self {
        Self {
            shift_toggle: ShiftToggle::default(),
            shift_tap_timeout_ms: DEFAULT_SHIFT_TAP_TIMEOUT_MS,
            caps_lock_case: CapsLockCase::default(),
            commit_on_shortcut: false,
            commit_on_super_press: false,
            chinese_punctuation: true,
            half_width_marks: MarkSet::EMPTY,
            ctrl_punctuation: false,
            zhuyin_layout: Arc::new(ZhuyinLayout::STANDARD),
            punctuation_map: Arc::new(PunctuationMap::default()),
            learning: true,
            keymap: Arc::new(Keymap::preset(
                Preset::default(),
                ShiftToggle::default().keys(),
                Vec::new(),
            )),
            select_keys: SelectKeys::default(),
            candidate_anchor: CandidateAnchor::default(),
            cursor_after_choose: CursorAfterChoose::default(),
            mode_switch_composition: ModeSwitchComposition::default(),
            bare_initial: BareInitial::default(),
            switch_notice: true,
            english_candidates: true,
            english_case_variants: CaseVariants::default(),
            english_autocomplete: true,
            english_min_chars: DEFAULT_ENGLISH_MIN_CHARS,
            english_popup_auto: false,
            english_select_append_space: EnglishAppendSpace::default(),
            english_learning: true,
            auto_space: false,
            english_in_english_mode: false,
            smart_english: true,
            code_vim_mode: true,
            game_command_keys: default_game_command_keys().into(),
        }
    }
}

/// Letters the English needs before it gets a completion, unless the settings say otherwise
/// (docs/adr/0038-english-word-selection.md decision 9).
pub const DEFAULT_ENGLISH_MIN_CHARS: usize = 2;

/// The most candidates a page holds, as the default select keys 1–9 do
/// (docs/adr/0014-candidates-and-correction.md); `candidate_select_keys` may choose fewer.
pub const CANDIDATES_PER_PAGE: usize = 9;

/// One cursor stop of the composition: a completed reading or one English character. Mode
/// switches keep the composition, so Zhuyin and English sit side by side until the user
/// commits.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Unit {
    Syllable { syllable: Syllable, raw: String },
    Char(char),
}

/// `len` units from `start` shown as `text`: a candidate, and once chosen, a phrase that stays
/// as chosen while the rest of the composition converts again.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Choice {
    start: usize,
    len: usize,
    text: String,
}

#[derive(Debug, Clone)]
struct Candidate {
    choice: Choice,
    prev: Option<String>,
}

/// What a chosen candidate replaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    /// The units of the candidate's [`Choice`], fixed as a phrase.
    Chinese,
    /// The unfinished English keys at the cursor.
    EnglishKeys,
    /// English letters already in the composition: `len` units from `start`
    /// (docs/adr/0038-english-word-selection.md decision 1).
    EnglishUnits { start: usize, len: usize },
}

#[derive(Debug, Clone)]
struct CandidateList {
    items: Vec<Candidate>,
    highlighted: usize,
    /// As when the list opened: they decide the pages.
    select_keys: SelectKeys,
    target: Target,
    /// Opened automatically while typing English (ADR-0038 decision 4): Space does not page.
    auto_popup: bool,
    /// The select keys and Enter choose. In an auto popup they go on typing until a key moves
    /// into the list, which shows no highlight before: nobody asked for it, and the number row
    /// is Zhuyin too (ADR-0038 decision 4).
    entered: bool,
    /// Original English query for refreshing after Shift+Delete forgetting.
    query: String,
}

impl CandidateList {
    fn page_size(&self) -> usize {
        self.select_keys.page_size()
    }

    fn page_start(&self) -> usize {
        self.highlighted / self.page_size() * self.page_size()
    }
}

/// The page of the open candidate list that a frontend shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidatePage<'a> {
    /// Candidates on this page; the key `labels[i]`, if any, chooses `texts[i]`.
    pub texts: Vec<&'a str>,
    /// The select key of each candidate, to show before it; empty while those keys still type,
    /// in a list that opened by itself.
    pub labels: Vec<char>,
    /// Index into `texts` of the highlighted candidate, which Enter chooses; `None` while Enter
    /// still sends what was typed, in a list that opened by itself.
    pub highlighted: Option<usize>,
    pub page: usize,
    pub page_count: usize,
}

/// A stretch of the preedit: `len` units from `start` shown as `text`.
struct Piece {
    start: usize,
    len: usize,
    text: String,
    known: bool,
    /// Syllables shown as the number keys they were typed with; what follows converts from
    /// the start, as after English (docs/adr/0044-numbers-in-smart-mode.md).
    number: bool,
}

/// The composition laid out, positions in characters of `text`.
struct Layout {
    /// Without `spaces`.
    text: Vec<char>,
    caret: usize,
    /// Where a space is shown before the character there; a caret at the same place stays before
    /// the space, next to what it follows.
    spaces: Vec<usize>,
}

/// Input state machine shared by all frontends: the mode and the composition buffer are
/// managed separately.
///
/// Keys of an unfinished reading stay in the preedit exactly as typed (`5k`), because they may still turn out to be English; their Zhuyin reading
/// (`ㄓㄜ`) is exposed separately for a hint popup. A tone key completes the reading. In
/// Smart mode the keys must follow the slot order and start a reading the dictionary knows;
/// the first key that cannot makes them English, until Space
/// (docs/adr/0017-smart-english-detection.md).
///
/// Completed readings in a row convert to text through the attached [`Dictionary`] and are
/// shown and committed that way; without one they stay Zhuyin. A cursor moves through the
/// composition, and ↓ lists candidates for the word at the cursor; a chosen candidate stays
/// fixed (docs/adr/0014-candidates-and-correction.md). Which key does what outside typing is
/// the [`Keymap`]'s (docs/adr/0035-keymap-actions-and-presets.md).
///
/// In Smart mode Shift+symbols and the symbol keys outside the layout type Chinese
/// punctuation (docs/adr/0020-chinese-punctuation.md).
#[derive(Debug, Clone, Default)]
pub struct Engine {
    mode: Mode,
    behavior: Behavior,
    /// Smart mode types every mark half-width, by the setting or the toggle key
    /// (docs/adr/0034-punctuation-width.md).
    half_width: bool,
    /// Developer Code mode overlay (docs/adr/0042-code-mode.md).
    code_mode: bool,
    /// Game mode overlay (docs/adr/0048-game-mode-minecraft.md).
    game_mode: bool,
    /// The application has no text field taking typing now, as the frontend reports it.
    no_text_field: bool,
    /// The last key pressed in the game, kept only in memory: it decides the mode of the next
    /// text field (decision 3).
    game_last_key: Option<KeyEvent>,
    dictionary: Option<Arc<Dictionary>>,
    user_dictionary: Option<Arc<UserDictionary>>,
    word_list: Option<Arc<WordList>>,
    english_words: Option<Arc<EnglishWords>>,
    /// A copy that only answers [`Engine::wants_key`]: it must not learn.
    probe: bool,
    /// How many times [`Engine::recover`] started this engine over.
    failures: u8,
    conversions: Conversions,
    /// Shift or Control pressed on its own so far, and when: a lone tap of it may be bound.
    pending_tap: Option<(Key, u32)>,
    units: Vec<Unit>,
    /// Between units, `0..=units.len()`; unfinished keys sit here.
    cursor: usize,
    /// Anchor unit when marking a phrase in-place with Shift+Left/Right.
    mark: Option<usize>,
    /// Sorted by `start`, never overlapping, each inside one run of syllables.
    choices: Vec<Choice>,
    /// Chosen English words still present in `units`, learned on commit (ADR-0038 decision 6).
    english_choices: Vec<Choice>,
    /// Cursor position after an English selection waiting for `EnglishAppendSpace::Smart`.
    pending_space_at: Option<usize>,
    candidates: Option<CandidateList>,
    keys: String,
    reading: Syllable,
    /// Deferred ASCII letter tone key while a longer English word may still follow (ADR-0041).
    pending_tone: Option<Tone>,
    /// `keys` are English: one of them cannot continue a reading, or was typed with Shift.
    english: bool,
    /// Positions in `keys` (in characters) of the letters typed with Shift; while one is left,
    /// the keys stay English whatever Backspace removes.
    shifted: Vec<usize>,
    commit: Option<String>,
    /// The last characters the application received from this engine or by keys it let
    /// through, while nothing is composed, nearest first; cleared when any other key may have
    /// moved the caret. The next composition starts after them
    /// (docs/adr/0044-numbers-in-smart-mode.md); enough of them to tell a number from the end
    /// of English like `win10` (docs/adr/0045-number-word-pairs.md).
    text_before: [Option<char>; TEXT_BEFORE],
    /// The single quotes in the text before the composition.
    single_quote: SingleQuote,
    /// The line of code the same text ends.
    code_line: CodeLine,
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
        self.behavior.shift_toggle
    }

    /// Binds `key.global.toggle_mode` to the taps of `toggle`.
    pub fn set_shift_toggle(&mut self, toggle: ShiftToggle) {
        self.behavior.shift_toggle = toggle;
        Arc::make_mut(&mut self.behavior.keymap).set(Action::ToggleMode, toggle.keys());
    }

    /// Longest Shift hold in milliseconds that still toggles the mode; 0 means no limit.
    /// Defaults to [`DEFAULT_SHIFT_TAP_TIMEOUT_MS`].
    pub fn set_shift_tap_timeout(&mut self, ms: u32) {
        self.behavior.shift_tap_timeout_ms = ms;
    }

    pub fn set_caps_lock_case(&mut self, case: CapsLockCase) {
        self.behavior.caps_lock_case = case;
    }

    /// Commits the composition as shown before a Ctrl / Alt / Super shortcut goes to the
    /// application, instead of keeping it (the default). Windows needs it: applications such
    /// as Notepad end an open composition themselves on a shortcut and drop the key.
    pub fn set_commit_on_shortcut(&mut self, commit: bool) {
        self.behavior.commit_on_shortcut = commit;
    }

    /// Commits the composition as shown as soon as Super (Command) goes down, before the
    /// shortcut key arrives, instead of keeping it (the default). macOS needs it: while there is
    /// marked text, applications hand a shortcut such as Command+A to the input method and do
    /// not run it once the input method commits, so committing at the key would lose it.
    pub fn set_commit_on_super_press(&mut self, commit: bool) {
        self.behavior.commit_on_super_press = commit;
    }

    /// Smart mode types full-width punctuation with Shift+symbols and `'` `[` `]` (the default);
    /// off, half-width (docs/adr/0020-chinese-punctuation.md,
    /// docs/adr/0034-punctuation-width.md). The current width follows only a change of the
    /// setting, so one switched with the toggle key outlasts settings applied again unchanged.
    pub fn set_chinese_punctuation(&mut self, on: bool) {
        if self.behavior.chinese_punctuation != on {
            self.behavior.chinese_punctuation = on;
            self.half_width = !on;
        }
    }

    /// Whether Smart mode types full-width punctuation now.
    pub fn full_width_punctuation(&self) -> bool {
        !self.half_width
    }

    /// Sets the current width of punctuation, e.g. to follow a width shared by every engine;
    /// the composition is kept.
    pub fn set_full_width_punctuation(&mut self, on: bool) {
        self.half_width = !on;
    }

    /// Marks typed half-width even while punctuation is full-width.
    pub fn set_half_width_punctuation(&mut self, marks: MarkSet) {
        self.behavior.half_width_marks = marks;
    }

    /// The key that switches the width of punctuation in Smart mode; `None` (the default) for
    /// none.
    pub fn set_punctuation_toggle_key(&mut self, key: Option<Hotkey>) {
        let keys = key.map(KeyTrigger::from).into_iter().collect();
        Arc::make_mut(&mut self.behavior.keymap).set(Action::TogglePunctuation, keys);
    }

    /// The keys of every action, the global ones included: they replace what
    /// [`Engine::set_shift_toggle`] and [`Engine::set_punctuation_toggle_key`] set.
    pub fn set_keymap(&mut self, keymap: Arc<Keymap>) {
        self.behavior.keymap = keymap;
    }

    /// Smart mode types Chinese punctuation with modifier combos (e.g. Ctrl punctuation or
    /// `mod_punct.*` overrides); `set_punctuation_map` replaces this table when applying full
    /// settings.
    pub fn set_ctrl_punctuation(&mut self, on: bool) {
        self.behavior.ctrl_punctuation = on;
        let layout = Arc::clone(&self.behavior.zhuyin_layout);
        self.behavior.punctuation_map = Arc::new(PunctuationMap::new(
            &layout,
            PunctuationPreset::Standard,
            &BTreeMap::new(),
            &BTreeMap::new(),
            on,
        ));
    }

    /// Sets the active 41-key Zhuyin layout; changing layouts clears any open composition
    /// (docs/adr/0037-zhuyin-layouts-and-punctuation-maps.md).
    pub fn set_zhuyin_layout(&mut self, layout: Arc<ZhuyinLayout>) {
        if *self.behavior.zhuyin_layout != *layout {
            self.behavior.zhuyin_layout = Arc::clone(&layout);
            self.clear_composition();
            self.behavior.punctuation_map = Arc::new(PunctuationMap::new(
                &layout,
                PunctuationPreset::Standard,
                &BTreeMap::new(),
                &BTreeMap::new(),
                self.behavior.ctrl_punctuation,
            ));
        }
    }

    /// Sets the resolved Smart-mode punctuation table (`punctuation_preset`, `punct.*`, `mod_punct.*`).
    pub fn set_punctuation_map(&mut self, map: Arc<PunctuationMap>) {
        self.behavior.punctuation_map = map;
    }

    /// Attaches the dictionary completed readings convert with; `None` shows them as Zhuyin.
    /// Engines can share one dictionary.
    pub fn set_dictionary(&mut self, dictionary: Option<Arc<Dictionary>>) {
        self.dictionary = dictionary;
    }

    /// Words the user chose or wrote down, consulted before the dictionary; candidates chosen
    /// in a composition are learned into it when it commits
    /// (docs/adr/0025-user-dictionary-and-learning.md). Engines of a process share one.
    pub fn set_user_dictionary(&mut self, user_dictionary: Option<Arc<UserDictionary>>) {
        self.user_dictionary = user_dictionary;
    }

    /// Off, chosen candidates are no longer learned; words already learned are still used
    /// (the `learning` setting, docs/adr/0025-user-dictionary-and-learning.md).
    pub fn set_learning(&mut self, on: bool) {
        self.behavior.learning = on;
    }

    pub fn learning(&self) -> bool {
        self.behavior.learning
    }

    /// The keys that choose candidates, which also set how many a page holds. A list already
    /// open keeps its keys.
    pub fn set_candidate_select_keys(&mut self, keys: SelectKeys) {
        self.behavior.select_keys = keys;
    }

    pub fn set_candidate_anchor(&mut self, anchor: CandidateAnchor) {
        self.behavior.candidate_anchor = anchor;
    }

    pub fn set_cursor_after_choose(&mut self, cursor: CursorAfterChoose) {
        self.behavior.cursor_after_choose = cursor;
    }

    /// What `key.global.toggle_mode` does to the composition. [`Engine::set_mode`] never
    /// touches it.
    pub fn set_mode_switch_composition(&mut self, composition: ModeSwitchComposition) {
        self.behavior.mode_switch_composition = composition;
    }

    /// No setting chooses it yet; one may later.
    pub fn set_bare_initial(&mut self, bare_initial: BareInitial) {
        self.behavior.bare_initial = bare_initial;
    }

    /// Frontends show the mode and the punctuation width next to the cursor when a key changes
    /// them only while this is on; the taskbar and menus show them regardless.
    pub fn set_switch_notice(&mut self, on: bool) {
        self.behavior.switch_notice = on;
    }

    pub fn switch_notice(&self) -> bool {
        self.behavior.switch_notice
    }

    /// Attaches the English words that end English typed without a space before Zhuyin
    /// (`iPhone拍`, docs/adr/0019-split-english-before-zhuyin.md); `None` never splits.
    /// Engines can share one list.
    pub fn set_word_list(&mut self, word_list: Option<Arc<WordList>>) {
        self.word_list = word_list;
    }

    /// Attaches the English words ↓ lists for English in the composition
    /// (docs/adr/0038-english-word-selection.md); `None` lists none. Engines can share one.
    pub fn set_english_words(&mut self, english_words: Option<Arc<EnglishWords>>) {
        self.english_words = english_words;
    }

    /// Off, ↓ lists nothing for English, and still leaves it as it is.
    pub fn set_english_candidates(&mut self, on: bool) {
        self.behavior.english_candidates = on;
    }

    pub fn set_english_case_variants(&mut self, variants: CaseVariants) {
        self.behavior.english_case_variants = variants;
    }

    /// Off, English gets no completion and Tab does what it did without one.
    pub fn set_english_autocomplete(&mut self, on: bool) {
        self.behavior.english_autocomplete = on;
    }

    /// Letters the English needs before it gets a completion; at least 1.
    pub fn set_english_min_chars(&mut self, letters: usize) {
        self.behavior.english_min_chars = letters.max(1);
    }

    pub fn set_english_popup_auto(&mut self, on: bool) {
        self.behavior.english_popup_auto = on;
    }

    pub fn set_english_select_append_space(&mut self, append: EnglishAppendSpace) {
        self.behavior.english_select_append_space = append;
    }

    pub fn set_english_learning(&mut self, on: bool) {
        self.behavior.english_learning = on;
    }

    /// Whether the composition puts a space between Chinese and the English or digits next to it
    /// (docs/adr/0057-space-between-chinese-and-english.md).
    pub fn set_auto_space(&mut self, on: bool) {
        self.behavior.auto_space = on;
    }

    pub fn set_english_in_english_mode(&mut self, on: bool) {
        self.behavior.english_in_english_mode = on;
    }

    pub fn set_smart_english(&mut self, on: bool) {
        self.behavior.smart_english = on;
    }

    pub fn code_mode(&self) -> bool {
        self.code_mode
    }

    /// Enables or disables developer Code mode without clearing composition or changing Mode.
    pub fn set_code_mode(&mut self, on: bool) {
        self.code_mode = on;
    }

    pub fn code_vim_mode(&self) -> bool {
        self.behavior.code_vim_mode
    }

    pub fn set_code_vim_mode(&mut self, on: bool) {
        self.behavior.code_vim_mode = on;
    }

    pub fn game_mode(&self) -> bool {
        self.game_mode
    }

    /// Turns game mode on or off for the focused application; the mode and the composition
    /// stay.
    pub fn set_game_mode(&mut self, on: bool) {
        if self.game_mode != on {
            self.game_mode = on;
            self.game_last_key = None;
            log::debug!(target: log_target::ENGINE, "game_mode={on}");
        }
    }

    pub fn set_game_command_keys(&mut self, keys: Vec<KeyTrigger>) {
        self.behavior.game_command_keys = keys.into();
    }

    /// The frontend reports whether the focused application has a text field taking typing,
    /// before each key or when it learns of a change. In game mode, a text field that goes away
    /// takes the composition with it, and one that comes back starts in English when a command
    /// key opened it, otherwise in Smart mode (decision 3). The opener is the last key pressed
    /// in the game or one of `opening`: a game that keeps its keys from the input method shows
    /// none in play, so the frontend reports with the text field the key whose release told it
    /// and the keys still held then. Returns whether the mode changed.
    pub fn set_text_field(&mut self, present: bool, opening: &[KeyEvent]) -> bool {
        let was_in_game = self.in_game();
        self.no_text_field = !present;
        if !self.game_mode || was_in_game != present {
            return false;
        }
        if !present {
            if self.is_composing() {
                self.reset();
            }
            return false;
        }
        let last = self.game_last_key.take();
        let command = last
            .iter()
            .chain(opening)
            .any(|&event| self.is_game_command(event));
        let mode = if command { Mode::English } else { Mode::Smart };
        log::debug!(target: log_target::ENGINE, "game text field opened mode={mode:?}");
        let changed = self.mode != mode;
        self.mode = mode;
        changed
    }

    /// Whether `event`, pressed or released, opens a game's commands. Shift is the game's
    /// (crouching), so a command key pressed with it counts all the same.
    fn is_game_command(&self, event: KeyEvent) -> bool {
        let pressed = KeyEvent {
            released: false,
            ..event
        };
        let unshifted = KeyEvent {
            key: match pressed.key {
                Key::Char(c) => Key::Char(us_key(c).0),
                key => key,
            },
            modifiers: Modifiers::from_bits_truncate(
                pressed.modifiers.bits() & !Modifiers::SHIFT.bits(),
            ),
            ..pressed
        };
        self.behavior
            .game_command_keys
            .iter()
            .any(|key| key.matches(pressed) || key.matches(unshifted))
    }

    /// In a game outside its text fields: every key belongs to the game.
    pub fn in_game(&self) -> bool {
        self.game_mode && self.no_text_field
    }

    /// The word Tab would put in place of the English at the cursor, longer than it, shown in
    /// the hint popup while [`Engine::reading`] is empty (docs/adr/0038-english-word-selection.md
    /// decision 3): the English being typed, or English in the composition right before the
    /// cursor, in Smart mode with no candidate list open and no phrase being marked.
    pub fn completion(&self) -> Option<String> {
        self.completion_target().map(|(text, _)| text)
    }

    pub fn is_composing(&self) -> bool {
        !self.keys.is_empty() || !self.units.is_empty()
    }

    /// The composition as shown: converted text, English, and the unfinished keys at the
    /// cursor.
    pub fn preedit(&self) -> String {
        self.render(false).0
    }

    /// Caret position in [`Engine::preedit`], in characters (Unicode scalar values): after the
    /// unfinished keys at the cursor.
    pub fn cursor(&self) -> usize {
        self.render(false).1
    }

    /// Both [`Engine::preedit`] and [`Engine::cursor`] in one conversion pass.
    pub fn preedit_with_cursor(&self) -> (String, usize) {
        self.render(false)
    }

    /// Selected range in [`Engine::preedit`], in characters, while marking a phrase in-place
    /// with Shift+Left/Right (docs/adr/0033-context-override-and-decay-learning.md).
    pub fn selection(&self) -> Option<(usize, usize)> {
        if !self.keys.is_empty() {
            return None;
        }
        let mark = self.mark?;
        let (start_unit, end_unit) = if mark < self.cursor {
            (mark, self.cursor)
        } else if self.cursor < mark {
            (self.cursor, mark)
        } else {
            return None;
        };
        let pieces = self.pieces();
        let preedit_offset = |target_unit: usize| -> usize {
            let mut chars = 0;
            for piece in &pieces {
                let piece_end = piece.start + piece.len;
                let piece_chars = piece.text.chars().count();
                if target_unit <= piece.start {
                    return chars;
                }
                if target_unit < piece_end {
                    let split = if piece_chars == piece.len {
                        target_unit - piece.start
                    } else {
                        piece_chars
                    };
                    return chars + split;
                }
                chars += piece_chars;
            }
            chars
        };
        let spaces = self.lay_out(&pieces, false).spaces;
        let start = preedit_offset(start_unit);
        let start = start + spaces.iter().filter(|&&space| space <= start).count();
        let end = preedit_offset(end_unit);
        let end = end + spaces.iter().filter(|&&space| space < end).count();
        (start < end).then_some((start, end))
    }

    /// The open candidate page, or `None` when no candidate list is open.
    pub fn candidates(&self) -> Option<CandidatePage<'_>> {
        let list = self.candidates.as_ref()?;
        let start = list.page_start();
        let end = (start + list.page_size()).min(list.items.len());
        Some(CandidatePage {
            texts: list.items[start..end]
                .iter()
                .map(|c| c.choice.text.as_str())
                .collect(),
            labels: (0..end - start)
                .filter(|_| list.entered)
                .filter_map(|i| list.select_keys.label(i))
                .collect(),
            highlighted: list.entered.then_some(list.highlighted - start),
            page: start / list.page_size(),
            page_count: list.items.len().div_ceil(list.page_size()),
        })
    }

    /// Chooses the candidate at `index` on the open page, as its digit key does (e.g. for a
    /// mouse click). Returns false and changes nothing if no list is open or the page has no
    /// such candidate.
    pub fn choose_candidate(&mut self, index: usize) -> bool {
        self.commit = None;
        self.choose_on_page(index)
    }

    /// The text shown and the caret in it, with the spaces of [`Engine::set_auto_space`].
    fn render(&self, committing: bool) -> (String, usize) {
        let Layout {
            text,
            caret,
            spaces,
        } = self.lay_out(&self.pieces(), committing);
        let mut shown = String::with_capacity(text.len() + spaces.len());
        let mut next = spaces.iter().copied().peekable();
        for (at, c) in text.into_iter().enumerate() {
            if next.next_if_eq(&at).is_some() {
                shown.push(' ');
            }
            shown.push(c);
        }
        // The caret is an end of the marked phrase, which leaves the space out.
        let phrase_follows = self.mark.is_some_and(|mark| self.cursor < mark);
        let before = |space: usize| space < caret || (space == caret && phrase_follows);
        let caret = caret + spaces.iter().filter(|&&space| before(space)).count();
        (shown, caret)
    }

    fn lay_out(&self, pieces: &[Piece], committing: bool) -> Layout {
        let mut text: Vec<char> = Vec::new();
        let mut edges = Vec::new();
        let mut keys = None;
        for piece in pieces {
            edges.push(text.len());
            let end = piece.start + piece.len;
            if keys.is_none() && self.cursor < end {
                let shown: Vec<char> = piece.text.chars().collect();
                // A word whose characters do not match its syllables one to one keeps the
                // cursor after it.
                let split = if self.cursor <= piece.start {
                    0
                } else if shown.len() == piece.len {
                    self.cursor - piece.start
                } else {
                    shown.len()
                };
                text.extend(&shown[..split]);
                let start = text.len();
                text.extend(self.keys.chars());
                keys = Some(start..text.len());
                text.extend(&shown[split..]);
            } else {
                text.extend(piece.text.chars());
            }
        }
        let keys = keys.unwrap_or_else(|| {
            let start = text.len();
            text.extend(self.keys.chars());
            start..text.len()
        });
        let caret = keys.end;
        if !self.behavior.auto_space || self.code_mode {
            edges.clear();
        } else if !keys.is_empty() {
            // Keys that may still become Chinese would make the text jump with each syllable.
            edges.retain(|edge| !(keys.start..=keys.end).contains(edge));
            if self.english || committing {
                edges.extend([keys.start, keys.end]);
                edges.sort_unstable();
            }
        }
        edges.retain(|&at| {
            at > 0 && at < text.len() && is_chinese_beside_english(text[at - 1], text[at])
        });
        Layout {
            text,
            caret,
            spaces: edges,
        }
    }

    fn pieces(&self) -> Vec<Piece> {
        let mut pieces = Vec::new();
        let mut i = 0;
        while i < self.units.len() {
            match &self.units[i] {
                Unit::Char(c) => {
                    pieces.push(Piece {
                        start: i,
                        len: 1,
                        text: c.to_string(),
                        known: false,
                        number: false,
                    });
                    i += 1;
                }
                Unit::Syllable { .. } => {
                    let (_, end) = self.run_bounds(i);
                    self.convert_run(i, end, &mut pieces);
                    i = end;
                }
            }
        }
        pieces
    }

    /// Completed readings next to each other convert together, so words can span them; the
    /// ones typed as a number show their keys and split the run. A number on either side is a
    /// word beside the syllables (docs/adr/0045-number-word-pairs.md).
    fn convert_run(&self, start: usize, end: usize, pieces: &mut Vec<Piece>) {
        let outer = self.numbers_beside(start, end);
        let mut at = start;
        for number in self.numbers_in_run(start, end, outer) {
            if at < number.start {
                let neighbours = Neighbours {
                    number_before: at > start || outer.number_before,
                    number_after: true,
                    english_before: at == start && outer.english_before,
                };
                self.convert_syllables(at, number.start, neighbours, pieces);
            }
            for i in number.clone() {
                pieces.push(Piece {
                    start: i,
                    len: 1,
                    text: digit_keys(&self.units[i]).unwrap_or_default().to_owned(),
                    known: false,
                    number: true,
                });
            }
            at = number.end;
        }
        if at < end {
            let neighbours = Neighbours {
                number_before: at > start || outer.number_before,
                number_after: outer.number_after,
                english_before: at == start && outer.english_before,
            };
            self.convert_syllables(at, end, neighbours, pieces);
        }
    }

    /// Whether a number comes right before unit `start` and right after unit `end - 1`, and
    /// English right before unit `start`.
    fn numbers_beside(&self, start: usize, end: usize) -> Neighbours {
        Neighbours {
            number_before: self.number_before(start),
            number_after: ends_with_number(
                self.cursor_keys(end, false)
                    .chain(self.units[end..].iter().map(unit_char)),
            ),
            english_before: self.english_before(start),
        }
    }

    /// Whether a number comes right before unit `at`, typed or in what the composition started
    /// after.
    fn number_before(&self, at: usize) -> bool {
        ends_with_number(self.chars_before(at))
    }

    /// Whether English comes right before unit `at`, as [`Self::number_before`].
    fn english_before(&self, at: usize) -> bool {
        ends_with_english(self.chars_before(at))
    }

    /// What comes before unit `at`, nearest first: unfinished keys, units, then what the
    /// composition started after.
    fn chars_before(&self, at: usize) -> impl Iterator<Item = char> + '_ {
        self.cursor_keys(at, true)
            .chain(self.units[..at].iter().rev().map(unit_char))
            .chain(self.text_before.iter().flatten().copied())
    }

    /// The word before a word starting the run at unit `run_start`, for the user's words in
    /// context (docs/adr/0046-learned-words-after-english.md).
    fn run_start_text(&self, run_start: usize) -> &'static str {
        if self.english_before(run_start) {
            ENGLISH_CONTEXT
        } else {
            START_TEXT
        }
    }

    /// The unfinished keys when the cursor is at unit `at`, as [`Self::typed_keys`], nearest
    /// to unit `at` first when `backwards`.
    fn cursor_keys(&self, at: usize, backwards: bool) -> impl Iterator<Item = char> + '_ {
        let keys: Vec<char> = if self.cursor == at {
            self.typed_keys().collect()
        } else {
            Vec::new()
        };
        let keys = if backwards {
            keys.into_iter().rev().collect()
        } else {
            keys
        };
        keys.into_iter()
    }

    /// Stretches of syllables in `start..end` typed with number keys that are a number
    /// (docs/adr/0044-numbers-in-smart-mode.md): next to a digit, or set apart from Chinese
    /// on both sides without forming a word with it. A chosen candidate keeps its syllables.
    fn numbers_in_run(
        &self,
        start: usize,
        end: usize,
        outer: Neighbours,
    ) -> Vec<std::ops::Range<usize>> {
        let mut numbers = Vec::new();
        if !self.behavior.smart_english {
            return numbers;
        }
        let mut converted: Option<Vec<Piece>> = None;
        let mut i = start;
        while i < end {
            if digit_keys(&self.units[i]).is_none() {
                i += 1;
                continue;
            }
            let a = i;
            while i < end && digit_keys(&self.units[i]).is_some() {
                i += 1;
            }
            let b = i;
            if self
                .choices
                .iter()
                .any(|c| c.start < b && a < c.start + c.len)
            {
                continue;
            }
            let (left, left_far) = self.char_before(a);
            let (right, right_far) = self.char_after(b);
            let touches = |near: Option<char>, far: Option<char>| match near {
                Some(c) if c.is_ascii_digit() => true,
                Some(c) if NUMBER_JOINERS.contains(c) => far.is_some_and(|f| f.is_ascii_digit()),
                _ => false,
            };
            if touches(left, left_far) || touches(right, right_far) {
                numbers.push(a..b);
                continue;
            }
            // Space after the last syllable sets it apart too, unless keys still on their way
            // to Chinese follow and may form a word with it.
            let apart = |c: char| c != READING && !is_han(c);
            let ends_in_space = digit_keys(&self.units[b - 1]).is_some_and(|k| k.ends_with(' '));
            let apart_right = match right {
                Some(c) => apart(c) || (ends_in_space && c != READING),
                None => ends_in_space,
            };
            if !left.is_some_and(apart) || !apart_right {
                continue;
            }
            let pieces = converted.get_or_insert_with(|| {
                let mut pieces = Vec::new();
                self.convert_syllables(start, end, outer, &mut pieces);
                pieces
            });
            let crosses = |at: usize| pieces.iter().any(|p| p.start < at && at < p.start + p.len);
            let one_word = pieces
                .iter()
                .any(|p| p.start == a && p.len == b - a && p.len > 1 && p.known);
            if !crosses(a) && !crosses(b) && !one_word {
                numbers.push(a..b);
            }
        }
        numbers
    }

    /// The character just before unit `at` and the one before that, as typed: unfinished
    /// keys at the cursor, a unit's text, or what the composition started after. A syllable
    /// is [`SYLLABLE`], an unfinished reading [`READING`].
    fn char_before(&self, at: usize) -> (Option<char>, Option<char>) {
        let mut chars = Vec::new();
        if self.cursor == at {
            chars.extend(self.typed_keys().rev().take(2));
        }
        let mut i = at;
        while chars.len() < 2 && i > 0 {
            i -= 1;
            match &self.units[i] {
                Unit::Char(c) => chars.push(*c),
                Unit::Syllable { .. } => chars.push(SYLLABLE),
            }
        }
        if i == 0 {
            chars.extend(self.text_before.iter().flatten());
        }
        (chars.first().copied(), chars.get(1).copied())
    }

    /// The character just after unit `at - 1` and the one after that, as [`Self::char_before`].
    fn char_after(&self, at: usize) -> (Option<char>, Option<char>) {
        let mut chars = Vec::new();
        if self.cursor == at {
            chars.extend(self.typed_keys().take(2));
        }
        let mut i = at;
        while chars.len() < 2 && i < self.units.len() {
            match &self.units[i] {
                Unit::Char(c) => chars.push(*c),
                Unit::Syllable { .. } => chars.push(SYLLABLE),
            }
            i += 1;
        }
        (chars.first().copied(), chars.get(1).copied())
    }

    /// The unfinished keys as text next to a syllable: themselves when they are English or
    /// digits that commit as typed, otherwise [`READING`].
    fn typed_keys(&self) -> impl DoubleEndedIterator<Item = char> + '_ {
        let reading = !self.english && !self.keys.chars().all(|c| c.is_ascii_digit());
        let (keys, mark) = if reading {
            ("", Some(READING))
        } else {
            (self.keys.as_str(), None)
        };
        keys.chars().chain(mark)
    }

    fn convert_syllables(
        &self,
        start: usize,
        end: usize,
        neighbours: Neighbours,
        pieces: &mut Vec<Piece>,
    ) {
        let syllables: Vec<&Syllable> = self.units[start..end]
            .iter()
            .filter_map(|unit| match unit {
                Unit::Syllable { syllable, .. } => Some(syllable),
                Unit::Char(_) => None,
            })
            .collect();
        let codes: Option<Vec<u16>> = syllables.iter().map(|s| s.code()).collect();
        match (&self.dictionary, codes) {
            (Some(dictionary), Some(codes)) => {
                let fixed: Vec<Fixed<'_>> = self
                    .choices
                    .iter()
                    .filter(|c| c.start >= start && c.start + c.len <= end)
                    .map(|c| Fixed {
                        start: c.start - start,
                        len: c.len,
                        text: &c.text,
                    })
                    .collect();
                let phrases = self.conversions.convert(
                    dictionary,
                    self.user_dictionary.as_ref(),
                    &codes,
                    &fixed,
                    neighbours,
                );
                for phrase in phrases {
                    let at = start + phrase.start;
                    let number = self.typed_number(at, phrase.len).as_deref() == Some(&phrase.text);
                    pieces.push(Piece {
                        start: at,
                        len: phrase.len,
                        text: phrase.text,
                        known: phrase.known && !number,
                        number,
                    });
                }
            }
            _ => {
                for (offset, syllable) in syllables.iter().enumerate() {
                    pieces.push(Piece {
                        start: start + offset,
                        len: 1,
                        text: syllable.to_string(),
                        known: false,
                        number: false,
                    });
                }
            }
        }
    }

    /// The run of syllables around unit `i`, as `start..end`.
    fn run_bounds(&self, i: usize) -> (usize, usize) {
        let is_syllable = |unit: &Unit| matches!(unit, Unit::Syllable { .. });
        let start = self.units[..i]
            .iter()
            .rposition(|u| !is_syllable(u))
            .map_or(0, |p| p + 1);
        let end = self.units[i..]
            .iter()
            .position(|u| !is_syllable(u))
            .map_or(self.units.len(), |p| i + p);
        (start, end)
    }

    /// Zhuyin reading of the unfinished keys at the end of the preedit; empty when none. In
    /// English keys it is the reading a tone key would split off after a word or a number
    /// (`ㄆㄞ` for `iphoneq9`), when that takes two keys or more
    /// (docs/adr/0021-zhuyin-after-english.md).
    pub fn reading(&self) -> String {
        if self.english {
            return self
                .split_hint()
                .map_or_else(String::new, |syllable| syllable.to_string());
        }
        if let Some(tone) = self.pending_tone {
            let mut s = self.reading.clone();
            s.push(Symbol::Tone(tone));
            return s.to_string();
        }
        self.reading.to_string()
    }

    /// Text produced by the last call to [`Engine::process_key`] or [`Engine::flush`].
    pub fn commit_text(&self) -> Option<&str> {
        self.commit.as_deref()
    }

    /// Returns `true` when the key was consumed; `false` means the application should
    /// receive it (after committing [`Engine::commit_text`], if any). Modifier key events are
    /// never consumed, but a lone Shift or Ctrl tap may run a global action, such as toggling
    /// [`Mode`].
    pub fn process_key(&mut self, event: KeyEvent) -> bool {
        self.commit = None;
        if self.gave_up() {
            return false;
        }
        if self.in_game() {
            // Shift and Control crouch and sprint: no tap of them runs anything (decision 2).
            self.pending_tap = None;
            if !event.released && !event.key.is_modifier() && !matches!(event.key, Key::Shift(_)) {
                self.game_last_key = Some(event);
            }
            return false;
        }
        let handled = if self.track_taps(event) || event.released {
            false
        } else {
            let handled = self.dispatch(event);
            if !event.key.is_modifier() {
                self.note_text_before(event, handled);
            }
            handled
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
        probe.probe = true;
        probe.conversions = self.conversions.share();
        probe.process_key(event) || probe.commit.is_some()
    }

    /// Moves the whole composition into the commit text exactly as [`Engine::preedit`] shows
    /// it, unfinished keys included; only [`Engine::set_auto_space`] may add a space next to
    /// those. Frontends call it when focus leaves the text field; a Shift held across that is no
    /// longer a tap (e.g. Shift+click to extend a selection).
    pub fn flush(&mut self) -> bool {
        self.commit = None;
        self.pending_tap = None;
        self.flush_pending_tone();
        if !self.is_composing() {
            self.forget_text_before();
            return false;
        }
        let (text, _) = self.render(true);
        log::debug!(target: log_target::ENGINE, "flush units={}", self.units.len());
        self.learn_choices();
        self.clear_composition();
        self.forget_text_before();
        self.commit = Some(text);
        true
    }

    /// Discards the composition without committing. The mode is kept.
    pub fn reset(&mut self) {
        self.commit = None;
        self.pending_tap = None;
        self.forget_text_before();
        self.clear_composition();
    }

    /// Starts over after a panic while this engine worked, which may have left the composition
    /// half changed: the composition is dropped and the key belongs to the application. The
    /// mode, the settings and the learned words are kept. After [`MAX_FAILURES`] times the
    /// engine only lets keys through (docs/adr/0053-crash-policy.md).
    pub fn recover(&mut self) {
        self.reset();
        self.conversions = Conversions::default();
        self.game_last_key = None;
        if self.gave_up() {
            return;
        }
        self.failures += 1;
        if self.gave_up() {
            log::error!(target: log_target::ENGINE, "keys pass through after {MAX_FAILURES} panics");
        }
    }

    /// Whether [`Engine::recover`] was needed so often that the engine takes no more keys.
    pub fn gave_up(&self) -> bool {
        self.failures >= MAX_FAILURES
    }

    fn forget_text_before(&mut self) {
        self.text_before = [None; TEXT_BEFORE];
        self.single_quote = SingleQuote::None;
        self.code_line = CodeLine::default();
    }

    /// Keeps [`Engine::text_before`] while nothing is composed: a composition keeps what it
    /// started after.
    fn note_text_before(&mut self, event: KeyEvent, handled: bool) {
        if self.is_composing() {
            return;
        }
        let typed = match event.key {
            _ if handled || event.modifiers.has_shortcut_modifier() => None,
            Key::Char(c) => Some(c),
            Key::Space => Some(' '),
            Key::Backspace if self.code_mode && self.text_before[0].is_some() => {
                let deleted = self.text_before[0].take();
                self.text_before.rotate_left(1);
                self.single_quote = SingleQuote::None;
                if let Some(c) = deleted {
                    self.code_line.delete(&self.text_before, c);
                }
                return;
            }
            key => {
                let code_line = self.code_line.after_key(key);
                self.forget_text_before();
                self.code_line = code_line;
                return;
            }
        };
        if typed.is_none() && self.commit.is_none() {
            if !handled {
                let code_line = self.code_line.after_key(event.key);
                self.forget_text_before();
                self.code_line = code_line;
            }
            return;
        }
        for c in self.commit.as_deref().unwrap_or("").chars().chain(typed) {
            self.single_quote = self.single_quote.after(self.text_before[0], c);
            self.code_line.note(&self.text_before, c);
            self.text_before.rotate_right(1);
            self.text_before[0] = Some(c);
        }
    }

    /// Returns `true` for Shift events, which are never consumed. A press of Shift or Control
    /// arms a tap, any other key press disarms it, and the matching release within the tap
    /// timeout runs the global action bound to that tap (docs/adr/0035-keymap-actions-and-presets.md).
    /// Another modifier held at either end means a shortcut: the OS may swallow the middle key
    /// (e.g. Cmd+Shift+4 on macOS), so the tap would otherwise look lone. The timeout covers
    /// what input methods never see, such as a mouse click while Shift is held.
    fn track_taps(&mut self, event: KeyEvent) -> bool {
        let own = match event.key {
            Key::Shift(_) => Modifiers::SHIFT,
            Key::Control(_) => Modifiers::CONTROL,
            _ => Modifiers::NONE,
        };
        // Platforms differ on whether a modifier key's own event reports it held.
        let shortcut = event.modifiers.bits() & HOTKEY_MODIFIERS & !own.bits() != 0;
        match (own != Modifiers::NONE, event.released) {
            (true, false) => {
                self.pending_tap = match self.pending_tap {
                    _ if shortcut => None,
                    // Auto-repeat sends the press again; the hold started with the first one.
                    Some((pending, pressed)) if pending == event.key => Some((pending, pressed)),
                    _ => Some((event.key, event.time_ms)),
                };
            }
            (true, true) => {
                let armed = self.pending_tap.take();
                let tapped = armed.is_some_and(|(pending, pressed)| {
                    pending == event.key && !shortcut && self.is_tap(pressed, event.time_ms)
                });
                let action = if tapped {
                    self.behavior
                        .keymap
                        .find_tap(event.key, |action| self.usable(action))
                } else {
                    None
                };
                match action {
                    Some(action) => self.run_global(action),
                    None => log::debug!(
                        target: log_target::ENGINE,
                        "modifier release ran nothing armed={} tapped={tapped} shortcut={shortcut}",
                        armed.is_some()
                    ),
                }
            }
            (false, false) => {
                if self.pending_tap.take().is_some() {
                    log::debug!(target: log_target::ENGINE, "lone tap cancelled by a key");
                }
            }
            (false, true) => {}
        }
        matches!(event.key, Key::Shift(_))
    }

    fn is_tap(&self, pressed_ms: u32, released_ms: u32) -> bool {
        let limit = self.behavior.shift_tap_timeout_ms;
        limit == 0 || released_ms.wrapping_sub(pressed_ms) <= limit
    }

    fn toggle_mode(&mut self) {
        self.mode = match self.mode {
            Mode::Smart => Mode::English,
            Mode::English => Mode::Smart,
        };
        log::debug!(target: log_target::ENGINE, "mode={:?}", self.mode);
    }

    /// Whether `action` can run now; its key goes on to the next action or to typing otherwise.
    fn usable(&self, action: Action) -> bool {
        match action {
            Action::TogglePunctuation => self.mode == Mode::Smart,
            Action::AddPhrase => self.mark.is_some(),
            Action::AcceptCompletion => self.completion_target().is_some(),
            _ => true,
        }
    }

    fn run_global(&mut self, action: Action) {
        match action {
            Action::ToggleMode => {
                match self.behavior.mode_switch_composition {
                    ModeSwitchComposition::Keep => {}
                    ModeSwitchComposition::Commit => {
                        self.flush_in_place();
                    }
                    ModeSwitchComposition::Clear => self.clear_composition(),
                }
                self.toggle_mode();
            }
            Action::TogglePunctuation => {
                self.half_width = !self.half_width;
                log::debug!(target: log_target::ENGINE, "half-width punctuation={}", self.half_width);
            }
            Action::ToggleCodeMode => {
                self.code_mode = !self.code_mode;
                log::debug!(target: log_target::ENGINE, "code_mode={}", self.code_mode);
            }
            Action::ToggleGameMode => self.set_game_mode(!self.game_mode),
            _ => {}
        }
    }

    /// Keys are compared with the bound actions first: global ones, those of the candidate list
    /// while it is open, and those of the composition while there is one; the rest type.
    fn dispatch(&mut self, event: KeyEvent) -> bool {
        // Before shortcuts and the candidate list: the user chose these keys for them.
        if let Some(action) = self
            .behavior
            .keymap
            .find(Context::Global, event, |action| self.usable(action))
        {
            self.run_global(action);
            return true;
        }
        if let Some(handled) = self.candidate_key(event) {
            return handled;
        }
        if self.is_composing()
            && let Some(action) = self
                .behavior
                .keymap
                .find(Context::Composing, event, |action| self.usable(action))
        {
            if !matches!(
                action,
                Action::Backspace | Action::Cancel | Action::CommitRaw
            ) {
                self.flush_pending_tone();
            }
            self.run_composing(action);
            if action == Action::Backspace {
                self.sync_auto_english_popup();
            }
            return true;
        }
        if self.code_mode
            && self.behavior.code_vim_mode
            && self.mode == Mode::Smart
            && !self.is_composing()
            && self.candidates.is_none()
            && event.key == Key::Escape
            && !event.modifiers.has_shortcut_modifier()
            && !event.modifiers.contains(Modifiers::SHIFT)
        {
            self.mode = Mode::English;
            log::debug!(target: log_target::ENGINE, "code vim escape -> English");
            return false;
        }
        if event.modifiers.has_shortcut_modifier() {
            if let Some(mark) = self.mod_punctuation(event).map(str::to_owned) {
                self.flush_pending_tone();
                self.candidates = None;
                return self.input_punctuation(&mark);
            }
            let ctrl_only = event.modifiers.bits() & HOTKEY_MODIFIERS == Modifiers::CONTROL.bits();
            if self.code_mode
                && self.behavior.code_vim_mode
                && self.mode == Mode::Smart
                && !self.is_composing()
                && self.candidates.is_none()
                && ctrl_only
                && matches!(event.key, Key::Char('['))
            {
                self.mode = Mode::English;
                log::debug!(target: log_target::ENGINE, "code vim ctrl+[ -> English");
                return false;
            }
            let commit = if event.key.is_modifier() {
                self.behavior.commit_on_super_press && event.modifiers.contains(Modifiers::SUPER)
            } else {
                self.behavior.commit_on_shortcut
            };
            if commit {
                self.flush_in_place();
            }
            return false;
        }
        if event.key.is_modifier() {
            return false;
        }
        let caps_lock = event.modifiers.contains(Modifiers::CAPS_LOCK);
        let english_mode_composing =
            self.compose_english_in_english_mode() && !event.modifiers.contains(Modifiers::KEYPAD);
        let literal = (self.mode == Mode::English && !english_mode_composing)
            || event.modifiers.contains(Modifiers::KEYPAD)
            || (caps_lock && self.behavior.caps_lock_case == CapsLockCase::Lower);
        // Keys as shown: Caps Lock shows them in uppercase, as English would commit them.
        let shown = |c: char| {
            if caps_lock {
                c.to_ascii_uppercase()
            } else {
                c.to_ascii_lowercase()
            }
        };
        if self.pending_tone.is_some() {
            if let Key::Char(c) = event.key
                && !literal
                && !event.modifiers.contains(Modifiers::SHIFT)
                && c.is_ascii_alphabetic()
                && self.word_list.as_deref().is_some_and(|w| {
                    w.has_prefix(&format!("{}{}", self.keys, c.to_ascii_lowercase()))
                })
            {
                self.pending_tone = None;
                self.keys.push(shown(c));
                self.become_english();
                self.mark = None;
                self.sync_auto_english_popup();
                return true;
            }
            self.flush_pending_tone();
        }
        let composing = self.is_composing();
        let handled = match event.key {
            Key::Char(c) if english_mode_composing => {
                self.input_english_mode_char(c, event.modifiers)
            }
            Key::Space if english_mode_composing => self.commit_with(' '),
            Key::Char(c) if literal => self.input_english(c, event.modifiers),
            Key::Char(c) if self.follows_letter_names(c) => {
                self.commit_raw();
                false
            }
            Key::Char(c) if event.modifiers.contains(Modifiers::SHIFT) => {
                self.input_shifted(c, event.modifiers)
            }
            Key::Char(c) if self.english => {
                self.mark = None;
                if self.code_mode {
                    if c == '>' && (self.keys.ends_with('-') || self.keys.ends_with('=')) {
                        self.keys.push('>');
                        return true;
                    }
                    if c == '/' && self.keys == "/" && !self.has_chinese_syllable() {
                        return self.commit_and_pass_through();
                    }
                    if self.passes_to_editor(c) {
                        return self.commit_and_pass_through();
                    }
                    let keep_token =
                        (c.is_ascii_alphanumeric() || c == '_') && self.in_code_token();
                    if !keep_token
                        && let Some(Symbol::Tone(tone)) = self.layout(c)
                        && self.split_english(tone, Some(c))
                    {
                        return true;
                    }
                    self.keys.push(shown(c));
                    return true;
                }
                if self.behavior.smart_english
                    && let Some(Symbol::Tone(tone)) = self.layout(c)
                    && self.split_english(tone, Some(c))
                {
                    return true;
                }
                self.keys.push(shown(c));
                true
            }
            Key::Char(c) => {
                self.mark = None;
                if self.code_mode && c == '/' && self.keys == "/" && !self.has_chinese_syllable() {
                    return self.commit_and_pass_through();
                }
                let punct = self.punctuation(c).map(str::to_owned);
                match (self.layout(c), punct.as_deref()) {
                    (Some(symbol), _) => self.input_symbol(shown(c), symbol),
                    // After unfinished keys it belongs to a word (`i'm`), not to Chinese text.
                    (None, Some(_)) if !self.keys.is_empty() && self.behavior.smart_english => {
                        self.keys.push(c);
                        self.become_english();
                        true
                    }
                    (None, _) if !self.keys.is_empty() && !self.behavior.smart_english => true,
                    (None, Some(mark)) if mark != c.encode_utf8(&mut [0; 4]) => {
                        self.input_punctuation(mark)
                    }
                    (None, _)
                        if self.code_mode
                            && !self.keys.is_empty()
                            && !self.closes_single_quote(c)
                            && matches!(c, '\'' | '_' | '$' | '@' | '-' | '/') =>
                    {
                        self.keys.push(c);
                        self.become_english();
                        true
                    }
                    // An IDE may act on the key itself (docs/adr/0042-code-mode.md).
                    (None, _) if self.code_mode => self.commit_and_pass_through(),
                    (None, _) => self.commit_with(c),
                }
            }
            Key::Space if literal => self.input_latin(' '),
            Key::Space if composing => self.input_space(),
            // A key no action takes is still the composition's while there is one.
            _ => composing,
        };
        if handled {
            self.mark = None;
            self.sync_auto_english_popup();
        }
        handled
    }

    /// An action of the composition. The cursor, the mark and the candidates wait until the
    /// unfinished reading is typed or deleted.
    fn run_composing(&mut self, action: Action) {
        // A shortcut bound here ends the list as any key the list does not take.
        self.candidates = None;
        // → at the end of the composition has nowhere to move, so it accepts the completion.
        let at_end = action == Action::Right && self.cursor == self.units.len();
        if (action == Action::AcceptCompletion || at_end) && self.accept_completion() {
            self.mark = None;
            return;
        }
        self.pending_space_at = None;
        // English is settled, so unlike an unfinished reading it does not hold the cursor back;
        // ↓ lists candidates for the English as typed, so it keeps the keys
        // (docs/adr/0038-english-word-selection.md decision 1).
        if self.english
            && matches!(
                action,
                Action::Left
                    | Action::Right
                    | Action::MarkLeft
                    | Action::MarkRight
                    | Action::Delete
                    | Action::Home
                    | Action::End
            )
        {
            self.close_reading();
        }
        if !matches!(
            action,
            Action::AddPhrase | Action::Cancel | Action::MarkLeft | Action::MarkRight
        ) {
            self.mark = None;
        }
        let editable = self.keys.is_empty();
        let last = self.units.len();
        match action {
            Action::Commit => {
                self.flush_in_place();
            }
            Action::CommitRaw => {
                self.commit_raw();
            }
            Action::AddPhrase => {
                self.add_marked_phrase();
                self.mark = None;
            }
            Action::Cancel => {
                if self.mark.take().is_none() {
                    self.clear_composition();
                }
            }
            Action::Backspace => self.backspace(),
            Action::Delete if editable => self.delete_at_cursor(),
            Action::Home if editable => self.cursor = 0,
            Action::End if editable => self.cursor = last,
            Action::Left if editable => self.cursor = self.cursor.saturating_sub(1),
            Action::Right if editable => self.cursor = (self.cursor + 1).min(last),
            Action::MarkLeft if editable => self.extend_mark(self.cursor.saturating_sub(1)),
            Action::MarkRight if editable => self.extend_mark((self.cursor + 1).min(last)),
            Action::OpenCandidates => self.open_candidates(),
            _ => {}
        }
    }

    /// Moves the cursor to `to`, marking from where the mark started; back there, no mark.
    fn extend_mark(&mut self, to: usize) {
        let anchor = *self.mark.get_or_insert(self.cursor);
        self.cursor = to;
        if self.cursor == anchor {
            self.mark = None;
        }
    }

    /// Keys while the candidate list is open; `None` when there is no list or the key is not
    /// the list's: then the list closes, except for a shortcut, and the key is handled as usual.
    fn candidate_key(&mut self, event: KeyEvent) -> Option<bool> {
        let list = self.candidates.as_mut()?;
        // Auto-opened English candidates do not hijack Space for paging (ADR-0038 decision 4).
        if list.auto_popup
            && event.key == Key::Space
            && !event.modifiers.contains(Modifiers::SHIFT)
            && !event.modifiers.has_shortcut_modifier()
        {
            self.candidates = None;
            return None;
        }
        let last = list.items.len().saturating_sub(1);
        let start = list.page_start();
        let size = list.page_size();
        let action = self
            .behavior
            .keymap
            .find(Context::Candidates, event, |_| true);
        // Nor Backspace: the popup opens again at the next letter, so closing it first would
        // take two presses for every letter.
        let deletes = matches!(action, None | Some(Action::CandidateClose))
            && self
                .behavior
                .keymap
                .find(Context::Composing, event, |_| true)
                == Some(Action::Backspace);
        // Nor Enter, until a key moves into the list: it sends what was typed.
        let sends = !list.entered && action == Some(Action::CandidateChoose);
        if list.auto_popup && (deletes || sends) {
            self.candidates = None;
            return None;
        }
        let entering = !list.entered;
        if matches!(
            action,
            Some(
                Action::CandidateNext
                    | Action::CandidatePrevious
                    | Action::CandidateFirst
                    | Action::CandidateLast
                    | Action::CandidatePageNext
                    | Action::CandidatePagePrevious
            )
        ) {
            list.entered = true;
        }
        let select_keys = list.entered.then_some(list.select_keys);
        match action {
            // The first ↓ only shows the highlight, as when ↓ opens the list.
            Some(Action::CandidateNext) if entering => {}
            Some(Action::CandidateNext) => list.highlighted = (list.highlighted + 1).min(last),
            Some(Action::CandidatePrevious) => {
                list.highlighted = list.highlighted.saturating_sub(1);
            }
            Some(Action::CandidateFirst) => list.highlighted = 0,
            Some(Action::CandidateLast) => list.highlighted = last,
            Some(Action::CandidatePageNext) => {
                let next = start + size;
                list.highlighted = if next > last { 0 } else { next };
            }
            Some(Action::CandidatePagePrevious) => {
                list.highlighted = if start >= size {
                    start - size
                } else {
                    last / size * size
                };
            }
            Some(Action::CandidateChoose) => {
                let chosen = list.highlighted;
                self.choose(chosen);
            }
            Some(Action::CandidateClose) => self.candidates = None,
            // Nothing is highlighted yet.
            Some(Action::CandidateForget) if entering => {}
            Some(Action::CandidateForget) => self.forget_highlighted_candidate(),
            _ => {
                // Shift, the keypad and shortcuts make a select key type rather than choose.
                let modifiers = event.modifiers;
                let typed = modifiers.contains(Modifiers::KEYPAD)
                    || modifiers.contains(Modifiers::SHIFT)
                    || modifiers.has_shortcut_modifier();
                let chosen = match event.key {
                    Key::Char(c) if !typed => select_keys.and_then(|keys| keys.index_of(c)),
                    _ => None,
                };
                match chosen {
                    Some(index) => {
                        self.choose_on_page(index);
                    }
                    None => {
                        if !modifiers.has_shortcut_modifier() {
                            self.candidates = None;
                        }
                        return None;
                    }
                }
            }
        }
        Some(true)
    }

    /// Lists candidates for the cursor: for English being typed, or English the cursor is in or
    /// right after, English words (docs/adr/0038-english-word-selection.md); otherwise the
    /// Chinese words of [`Engine::open_chinese_candidates`]. A syllable after the cursor comes
    /// first unless [`CandidateAnchor::Before`], as it does for Chinese. Unfinished Zhuyin keys
    /// list nothing.
    fn open_candidates(&mut self) {
        if !self.keys.is_empty() {
            if self.english && self.behavior.english_candidates {
                let keys = self.keys.clone();
                self.open_english_candidates(&keys, Target::EnglishKeys, false);
            }
            return;
        }
        let syllable_after = matches!(self.units.get(self.cursor), Some(Unit::Syllable { .. }));
        let english_first =
            self.behavior.candidate_anchor == CandidateAnchor::Before || !syllable_after;
        if english_first
            && self.behavior.english_candidates
            && let Some((start, end)) = self.english_run()
        {
            let text = self.letters(start, end);
            let target = Target::EnglishUnits {
                start,
                len: end - start,
            };
            self.open_english_candidates(&text, target, false);
            return;
        }
        self.open_chinese_candidates();
    }

    /// The letters and apostrophes in the composition around the cursor, as `start..end`, when
    /// the unit before the cursor is one: the cursor is in or right after English.
    fn english_run(&self) -> Option<(usize, usize)> {
        let is_english = |i: usize| match self.units.get(i) {
            Some(Unit::Char(c)) => c.is_ascii_alphabetic() || *c == '\'',
            _ => false,
        };
        let before = self.cursor.checked_sub(1).filter(|&i| is_english(i))?;
        let start = (0..=before)
            .rev()
            .take_while(|&i| is_english(i))
            .last()
            .unwrap_or(before);
        let end = (self.cursor..self.units.len())
            .take_while(|&i| is_english(i))
            .last()
            .map_or(self.cursor, |i| i + 1);
        Some((start, end))
    }

    /// The characters of the units `start..end`, which [`Engine::english_run`] found.
    fn letters(&self, start: usize, end: usize) -> String {
        self.units[start..end]
            .iter()
            .filter_map(|unit| match unit {
                Unit::Char(c) => Some(*c),
                Unit::Syllable { .. } => None,
            })
            .collect()
    }

    fn user_english_matches(&self, input: &str, include_decayed: bool) -> Vec<String> {
        let Some(user) = self.user_dictionary.as_deref() else {
            return Vec::new();
        };
        if !crate::english::is_term(input) {
            return Vec::new();
        }
        let prefix = crate::english::key_string(input);
        user.words().english_matches(&prefix, include_decayed)
    }

    fn pack_english_matches(&self, input: &str) -> Vec<String> {
        let Some(user) = self.user_dictionary.as_deref() else {
            return Vec::new();
        };
        if !crate::english::is_term(input) {
            return Vec::new();
        }
        let prefix = crate::english::key_string(input);
        user.words().pack_english_matches(&prefix)
    }

    /// Lists the English words for `text`; with none, nothing changes.
    fn open_english_candidates(&mut self, text: &str, target: Target, auto_popup: bool) {
        let user_words = self.user_english_matches(text, true);
        let pack_words = self.pack_english_matches(text);
        let texts = match self.english_words.as_deref() {
            Some(words) => words.candidates_with_user_and_pack(
                text,
                self.behavior.english_case_variants,
                &user_words,
                &pack_words,
                MAX_ENGLISH_CANDIDATES,
            ),
            None => {
                let mut out = Vec::new();
                for word in user_words.into_iter().chain(pack_words) {
                    if out.len() >= MAX_ENGLISH_CANDIDATES {
                        break;
                    }
                    if !out.contains(&word) {
                        out.push(word);
                    }
                }
                out
            }
        };
        if texts.is_empty() {
            return;
        }
        let highlighted = texts.iter().position(|t| t == text).unwrap_or(0);
        let (start, len) = match target {
            Target::EnglishUnits { start, len } => (start, len),
            Target::Chinese | Target::EnglishKeys => (self.cursor, 0),
        };
        let items = texts
            .into_iter()
            .map(|text| Candidate {
                choice: Choice { start, len, text },
                prev: None,
            })
            .collect::<Vec<_>>();
        log::debug!(target: log_target::ENGINE, "English candidates count={}", items.len());
        self.candidates = Some(CandidateList {
            items,
            highlighted,
            select_keys: self.behavior.select_keys,
            target,
            auto_popup,
            entered: !auto_popup,
            query: text.to_owned(),
        });
    }

    fn sync_auto_english_popup(&mut self) {
        if !self.behavior.english_popup_auto
            || !self.behavior.english_candidates
            || self.code_mode
            || self.mark.is_some()
            || self.candidates.is_some()
            || !self.english
            || self.keys.is_empty()
            || !self.reading().is_empty()
            || !(self.mode == Mode::Smart || self.compose_english_in_english_mode())
        {
            return;
        }
        if self.keys.chars().count() < self.behavior.english_min_chars {
            return;
        }
        let keys = self.keys.clone();
        self.open_english_candidates(&keys, Target::EnglishKeys, true);
    }

    /// Lists the words that start or end at `at`, a syllable boundary by the cursor that
    /// [`CandidateAnchor`] picks, longest first; the current conversion is highlighted.
    fn open_chinese_candidates(&mut self) {
        let Some(dictionary) = self.dictionary.as_deref() else {
            return;
        };
        let syllable_at = |i: usize| matches!(self.units.get(i), Some(Unit::Syllable { .. }));
        let after = syllable_at(self.cursor);
        let before = self.cursor > 0 && syllable_at(self.cursor - 1);
        // Words from `at` onwards, or else words ending at `at`.
        let (at, forward) = match (self.behavior.candidate_anchor, after, before) {
            (CandidateAnchor::Auto | CandidateAnchor::After, true, _) => (self.cursor, true),
            (CandidateAnchor::Auto | CandidateAnchor::Before, _, true) => (self.cursor, false),
            (CandidateAnchor::After, false, true) => (self.cursor - 1, true),
            (CandidateAnchor::Before, true, false) => (self.cursor + 1, false),
            _ => return,
        };
        let (run_start, run_end) = if forward {
            self.run_bounds(at)
        } else {
            self.run_bounds(at - 1)
        };
        let codes: Option<Vec<u16>> = self.units[run_start..run_end]
            .iter()
            .map(|unit| match unit {
                Unit::Syllable { syllable, .. } => syllable.code(),
                Unit::Char(_) => None,
            })
            .collect();
        let Some(codes) = codes else {
            return;
        };
        let room = if forward {
            run_end - at
        } else {
            at - run_start
        };
        // The current pieces and the word before each candidate convert, which reads the user's
        // words: they come before the lock below, which must not be taken twice.
        let pieces = self.pieces();
        let longest = dictionary.max_syllables().max(
            self.user_dictionary
                .as_deref()
                .map_or(0, |user| user.words().max_syllables()),
        );
        let lens: Vec<usize> = (1..=room.min(longest)).rev().collect();
        let prev_words: Vec<Option<String>> = lens
            .iter()
            .map(|&len| {
                let start = if forward { at } else { at - len };
                self.left_context_word(start, run_start, &codes, &pieces)
            })
            .collect();
        let mut items: Vec<Candidate> = Vec::new();
        {
            let user = self.user_dictionary.as_deref().map(UserDictionary::words);
            for (&len, prev_word) in lens.iter().zip(prev_words) {
                let start = if forward { at } else { at - len };
                let reading = &codes[start - run_start..start - run_start + len];
                let first = items.len();
                let context_texts = prev_word
                    .as_deref()
                    .into_iter()
                    .flat_map(|prev| {
                        user.iter()
                            .flat_map(move |u| u.lookup_in_context(prev, reading))
                    })
                    .map(|w| w.text.as_str());
                let user_texts = user
                    .iter()
                    .flat_map(|u| u.lookup(reading))
                    .map(|w| w.text.as_str());
                let after_number = if start == run_start {
                    self.number_before(run_start)
                } else {
                    pieces.iter().any(|p| p.number && p.start + p.len == start)
                };
                let dict_texts = ranked_dictionary_texts(
                    dictionary,
                    reading,
                    prev_word.as_deref(),
                    after_number,
                );
                let pack_texts = user
                    .iter()
                    .flat_map(|u| u.pack_lookup(reading))
                    .map(String::as_str);
                // The keys as typed, so a number turned Chinese and Chinese shown as a number
                // can both be changed here (docs/adr/0044-numbers-in-smart-mode.md).
                let number = self.typed_number(start, len);
                let texts = number
                    .as_deref()
                    .filter(|_| self.behavior.smart_english)
                    .into_iter()
                    .chain(context_texts)
                    .chain(user_texts)
                    .chain(dict_texts)
                    .chain(pack_texts);
                for text in texts {
                    if items[first..].iter().all(|item| item.choice.text != text) {
                        items.push(Candidate {
                            choice: Choice {
                                start,
                                len,
                                text: text.to_owned(),
                            },
                            prev: prev_word.clone(),
                        });
                    }
                }
            }
        }
        if items.is_empty() {
            return;
        }
        let highlighted = items
            .iter()
            .position(|item| {
                pieces.iter().any(|p| {
                    p.start == item.choice.start
                        && p.len == item.choice.len
                        && p.text == item.choice.text
                })
            })
            .unwrap_or(0);
        log::debug!(target: log_target::ENGINE, "candidates count={}", items.len());
        self.candidates = Some(CandidateList {
            items,
            highlighted,
            select_keys: self.behavior.select_keys,
            target: Target::Chinese,
            auto_popup: false,
            entered: true,
            query: String::new(),
        });
    }

    fn forget_highlighted_candidate(&mut self) {
        let Some(list) = self.candidates.take() else {
            return;
        };
        let Some(candidate) = list.items.get(list.highlighted) else {
            return;
        };
        if self.probe {
            self.candidates = Some(list);
            return;
        }
        let choice = &candidate.choice;
        if list.target != Target::Chinese {
            let forgotten = self
                .user_dictionary
                .as_deref()
                .is_some_and(|user| user.forget_english_word(&choice.text));
            if forgotten {
                self.english_choices.retain(|c| c.text != choice.text);
                self.open_english_candidates(&list.query, list.target, list.auto_popup);
                if let Some(reopened) = &mut self.candidates {
                    reopened.entered = list.entered;
                }
            } else {
                self.candidates = Some(list);
            }
            return;
        }
        let Some(codes) = self.syllable_codes(choice.start, choice.start + choice.len) else {
            self.candidates = Some(list);
            return;
        };
        // Both found before either is forgotten, as forgetting changes how the composition
        // converts.
        let taught = self.taught_word(choice);
        let forgotten = self.user_dictionary.as_deref().is_some_and(|user| {
            let word = taught.as_ref().is_some_and(|(word, prev)| {
                self.syllable_codes(word.start, word.start + word.len)
                    .is_some_and(|codes| user.forget_word(prev.as_deref(), &codes, &word.text))
            });
            user.forget_word(candidate.prev.as_deref(), &codes, &choice.text) || word
        });
        if forgotten {
            self.choices.retain(|c| {
                !(c.start == choice.start && c.len == choice.len && c.text == choice.text)
            });
            self.open_chinese_candidates();
        } else {
            self.candidates = Some(list);
        }
    }

    fn add_marked_phrase(&mut self) {
        if self.probe {
            return;
        }
        let Some(mark) = self.mark else {
            return;
        };
        let (start, end) = if mark < self.cursor {
            (mark, self.cursor)
        } else {
            (self.cursor, mark)
        };
        if start >= end || end > self.units.len() {
            return;
        }
        let Some(codes) = self.syllable_codes(start, end) else {
            return;
        };
        let pieces = self.pieces();
        let Some(text) = phrase_text_for_span(&pieces, start, end) else {
            return;
        };
        if let Some(user) = self.user_dictionary.as_deref() {
            user.add_custom(&codes, &text);
        }
    }

    fn syllable_codes(&self, start: usize, end: usize) -> Option<Vec<u16>> {
        let len = end.checked_sub(start)?;
        let codes: Option<Vec<u16>> = self
            .units
            .get(start..end)?
            .iter()
            .map(|unit| match unit {
                Unit::Syllable { syllable, .. } => syllable.code(),
                Unit::Char(_) => None,
            })
            .collect();
        codes.filter(|c| c.len() == len && !c.is_empty())
    }

    fn left_context_word(
        &self,
        start: usize,
        run_start: usize,
        codes: &[u16],
        pieces: &[Piece],
    ) -> Option<String> {
        if start == run_start {
            return Some(self.run_start_text(run_start).to_owned());
        }
        if let Some(piece) = pieces.iter().find(|p| p.start + p.len == start) {
            if piece.number {
                return Some(START_TEXT.to_owned());
            }
            return piece.known.then(|| piece.text.clone());
        }
        let prefix_len = start - run_start;
        let prefix_fixed: Vec<Fixed<'_>> = self
            .choices
            .iter()
            .filter(|c| c.start >= run_start && c.start + c.len <= start)
            .map(|c| Fixed {
                start: c.start - run_start,
                len: c.len,
                text: &c.text,
            })
            .collect();
        let neighbours = Neighbours {
            english_before: self.english_before(run_start),
            ..Neighbours::default()
        };
        self.conversions
            .convert(
                self.dictionary.as_ref()?,
                self.user_dictionary.as_ref(),
                &codes[..prefix_len],
                &prefix_fixed,
                neighbours,
            )
            .into_iter()
            .last()
            .filter(|p| p.known)
            .map(|p| p.text)
    }

    /// Chooses candidate `index` of the open page; false if the page has no such candidate.
    fn choose_on_page(&mut self, index: usize) -> bool {
        let Some(list) = &self.candidates else {
            return false;
        };
        if index >= list.page_size() || list.page_start() + index >= list.items.len() {
            return false;
        }
        let chosen = list.page_start() + index;
        self.choose(chosen);
        true
    }

    /// Fixes candidate `index` of the open list in place of the choices it overlaps and closes
    /// the list.
    fn choose(&mut self, index: usize) {
        let Some((target, candidate)) = self
            .candidates
            .take()
            .and_then(|list| Some((list.target, list.items.into_iter().nth(index)?)))
        else {
            return;
        };
        let choice = candidate.choice;
        if target != Target::Chinese {
            self.put_english(target, &choice.text);
            return;
        }
        let end = choice.start + choice.len;
        self.choices
            .retain(|c| c.start + c.len <= choice.start || end <= c.start);
        let at = self.choices.partition_point(|c| c.start < choice.start);
        self.choices.insert(at, choice);
        if self.behavior.cursor_after_choose == CursorAfterChoose::AfterWord {
            self.cursor = end;
        }
    }

    /// Puts the English word `text` in place of `target`'s English, settled: keys typed next
    /// start afresh (docs/adr/0038-english-word-selection.md decision 7).
    fn put_english(&mut self, target: Target, text: &str) {
        self.pending_space_at = None;
        let word_len = text.chars().count();
        let start = match target {
            Target::Chinese => return,
            Target::EnglishKeys => {
                let start = self.cursor;
                self.keys.clear();
                self.reading = Syllable::default();
                self.english = false;
                self.shifted.clear();
                self.push_latin(text);
                start
            }
            Target::EnglishUnits { start, len } => {
                self.replace_english(start, len, text);
                start
            }
        };
        let end = start + word_len;
        self.english_choices
            .retain(|c| c.start + c.len <= start || end <= c.start);
        let at = self.english_choices.partition_point(|c| c.start < start);
        self.english_choices.insert(
            at,
            Choice {
                start,
                len: word_len,
                text: text.to_owned(),
            },
        );
        let at_word_end = self.cursor == end;
        let next_is_space = self.units.get(self.cursor) == Some(&Unit::Char(' '));
        if at_word_end && !next_is_space {
            match self.behavior.english_select_append_space {
                EnglishAppendSpace::Off => {}
                EnglishAppendSpace::On => self.push_latin(" "),
                EnglishAppendSpace::Smart => self.pending_space_at = Some(self.cursor),
            }
        }
    }

    fn compose_english_in_english_mode(&self) -> bool {
        self.mode == Mode::English && self.behavior.english_in_english_mode && !self.code_mode
    }

    /// The completion and the English it replaces; see [`Engine::completion`].
    fn completion_target(&self) -> Option<(String, Target)> {
        if !self.behavior.english_autocomplete
            || self.code_mode
            || !(self.mode == Mode::Smart || self.compose_english_in_english_mode())
            || self.candidates.is_some()
            || self.mark.is_some()
        {
            return None;
        }
        let (input, target) = if self.keys.is_empty() {
            let (start, end) = self.english_run()?;
            // Not in the middle of the English, whose rest would be left over.
            if end != self.cursor {
                return None;
            }
            let target = Target::EnglishUnits {
                start,
                len: end - start,
            };
            (self.letters(start, end), target)
        } else if self.english {
            (self.keys.clone(), Target::EnglishKeys)
        } else {
            return None;
        };
        let letters = input.chars().count();
        if letters < self.behavior.english_min_chars || !self.reading().is_empty() {
            return None;
        }
        let user_words = self.user_english_matches(&input, false);
        let pack_words = self.pack_english_matches(&input);
        let first = match self.english_words.as_deref() {
            Some(words) => words.first_with_user_and_pack(
                &input,
                self.behavior.english_case_variants,
                &user_words,
                &pack_words,
            )?,
            None => user_words.into_iter().chain(pack_words).next()?,
        };
        (first.chars().count() > letters).then_some((first, target))
    }

    /// Returns false, changing nothing, when there is no completion.
    fn accept_completion(&mut self) -> bool {
        let Some((text, target)) = self.completion_target() else {
            return false;
        };
        log::debug!(target: log_target::ENGINE, "completion accepted");
        self.put_english(target, &text);
        true
    }

    /// Puts `text` in place of `len` English units from `start`. Like a chosen Chinese word, the
    /// cursor stays where it was in the stretch, or goes after the word.
    fn replace_english(&mut self, start: usize, len: usize, text: &str) {
        let end = start + len;
        if end > self.units.len() {
            return;
        }
        let offset = self.cursor.saturating_sub(start);
        for _ in 0..len {
            self.delete_unit(start);
        }
        self.cursor = start;
        self.push_latin(text);
        if offset < len && self.behavior.cursor_after_choose == CursorAfterChoose::Stay {
            self.cursor = start + offset.min(text.chars().count());
        }
    }

    fn layout(&self, c: char) -> Option<Symbol> {
        self.behavior.zhuyin_layout.lookup(c)
    }

    fn flush_pending_tone(&mut self) -> bool {
        let Some(tone) = self.pending_tone.take() else {
            return false;
        };
        self.complete_reading(tone);
        true
    }

    /// Replaces the raw key of the same phonetic slot when `smart_english = off`, preserving
    /// initial → medial → rime order so the preedit reflects the active reading slots.
    fn replace_slot_key(&mut self, c: char, symbol: Symbol) {
        let mut init = None;
        let mut med = None;
        let mut rime = None;
        for existing in self.keys.chars() {
            match self.layout(existing) {
                Some(Symbol::Initial(_)) => init = Some(existing),
                Some(Symbol::Medial(_)) => med = Some(existing),
                Some(Symbol::Rime(_)) => rime = Some(existing),
                _ => {}
            }
        }
        match symbol {
            Symbol::Initial(_) => init = Some(c),
            Symbol::Medial(_) => med = Some(c),
            Symbol::Rime(_) => rime = Some(c),
            Symbol::Tone(_) => {}
        }
        self.keys.clear();
        if let Some(k) = init {
            self.keys.push(k);
        }
        if let Some(k) = med {
            self.keys.push(k);
        }
        if let Some(k) = rime {
            self.keys.push(k);
        }
    }

    /// A Zhuyin key in Smart mode. A tone key with no reading to complete is just its
    /// character (e.g. a digit). A key that cannot continue the reading makes the keys English
    /// when `smart_english` is on; when off, phonetic keys replace the same slot and invalid
    /// completed readings clear (as in McBopomofo and libchewing; ADR-0038 decision 8).
    fn input_symbol(&mut self, c: char, symbol: Symbol) -> bool {
        if !self.behavior.smart_english {
            if let Symbol::Tone(tone) = symbol {
                if !self.reading.has_phonetic() {
                    return self.input_latin(c);
                }
                if self.completes(tone) {
                    self.keys.push(c);
                    self.complete_reading(tone);
                } else {
                    self.keys.clear();
                    self.reading = Syllable::default();
                    self.pending_tone = None;
                }
                return true;
            }
            self.replace_slot_key(c, symbol);
            self.reading.push(symbol);
            return true;
        }
        if self.code_mode && c.is_ascii_alphanumeric() && self.after_apostrophe() {
            self.single_quote = SingleQuote::Open;
            self.keys.push(c);
            self.become_english();
            return true;
        }
        if let Symbol::Tone(tone) = symbol {
            if !self.reading.has_phonetic() {
                return self.input_latin(c);
            }
            if self.starts_abbreviation(c) || self.is_code_number(c) {
                self.keys.push(c);
                self.become_english();
                return true;
            }
            if self.completes(tone) {
                if c.is_ascii_alphabetic()
                    && self.word_list.as_deref().is_some_and(|w| {
                        w.has_longer_prefix(&format!("{}{}", self.keys, c.to_ascii_lowercase()))
                    })
                {
                    self.keys.push(c);
                    self.pending_tone = Some(tone);
                    return true;
                }
                self.keys.push(c);
                self.complete_reading(tone);
                return true;
            }
            self.become_english();
            if self.split_english(tone, Some(c)) {
                return true;
            }
        } else if let Some(reading) = self
            .reading
            .extended(symbol)
            .filter(|reading| self.can_become_known(reading))
        {
            if self.code_mode && self.in_code_token() {
                self.keys.push(c);
                self.become_english();
                return true;
            }
            self.keys.push(c);
            self.reading = reading;
            return true;
        }
        self.keys.push(c);
        self.become_english();
        true
    }

    /// Space completes a first-tone reading, unless it is a bare initial that is English.
    /// Otherwise it is a space: with no Chinese in the composition, everything is committed with
    /// the space; otherwise the space joins the composition at the cursor.
    fn input_space(&mut self) -> bool {
        self.pending_space_at = None;
        if self.typed_letter_names().is_some_and(|(_, next)| {
            matches!(next.as_str(), "-" | "/") || KEYWORDS_AFTER_NAME.contains(&next.as_str())
        }) {
            self.commit_raw();
            self.commit.get_or_insert_default().push(' ');
            return true;
        }
        if !self.keys.is_empty() && !self.english {
            if !self.behavior.smart_english {
                if self.completes(Tone::First) {
                    self.keys.push(' ');
                    self.complete_reading(Tone::First);
                } else {
                    self.keys.clear();
                    self.reading = Syllable::default();
                    self.pending_tone = None;
                }
                return true;
            }
            let english = (self.behavior.bare_initial == BareInitial::English
                && self.reading.is_bare_initial())
                || (self.code_mode && (self.is_lone_symbol_key() || self.is_letter_name()))
                || self.is_code_number_before_space();
            if !english && !self.keys_are_abbreviation() && self.completes(Tone::First) {
                self.keys.push(' ');
                self.complete_reading(Tone::First);
                return true;
            }
            self.become_english();
        }
        if self.behavior.smart_english
            && !self.keys.is_empty()
            && self.split_english(Tone::First, None)
        {
            return true;
        }
        if !self.has_chinese_text() {
            return self.commit_with(' ');
        }
        self.close_reading();
        self.push_latin(" ");
        true
    }

    /// Shift+character in Smart mode. A letter is English and so are the keys it joins, with
    /// or without a composition open: it starts one, so Zhuyin can follow a capitalized word
    /// (docs/adr/0021-zhuyin-after-english.md). A symbol is Chinese punctuation even after
    /// English: there Shift+, would be `<`, which Chinese text after `OK` never wants
    /// (docs/adr/0020-chinese-punctuation.md).
    fn input_shifted(&mut self, c: char, modifiers: Modifiers) -> bool {
        // A colon after a digit is part of a time or a ratio
        // (docs/adr/0044-numbers-in-smart-mode.md).
        if c == ':' && self.behavior.smart_english && self.after_digit() {
            if self.english {
                self.keys.push(c);
                return true;
            }
            return self.input_english(c, modifiers);
        }
        // A half-width mark that is the key's own character goes as English does, so an
        // application still receives the key itself where nothing is composed.
        if let Some(mark) = self
            .punctuation(c)
            .filter(|&mark| mark != c.encode_utf8(&mut [0; 4]))
            .map(str::to_owned)
        {
            return self.input_punctuation(&mark);
        }
        if self.code_mode {
            if c == '>' && self.english && (self.keys.ends_with('-') || self.keys.ends_with('=')) {
                self.keys.push('>');
                return true;
            }
            if c == ':' && !self.keys.is_empty() && !self.has_chinese_syllable() {
                self.keys.push(':');
                self.become_english();
                return true;
            }
            if self.passes_to_editor(c)
                || (!c.is_ascii_alphabetic()
                    && !self.has_chinese_syllable()
                    && self.keys.is_empty())
            {
                return self.commit_and_pass_through();
            }
            if matches!(c, '_' | '$' | '@') {
                self.keys.push(c);
                self.become_english();
                return true;
            }
        }
        if !c.is_ascii_alphabetic() {
            return self.input_english(c, modifiers);
        }
        // Caps Lock with Shift types lowercase.
        let letter = if modifiers.contains(Modifiers::CAPS_LOCK) {
            c.to_ascii_lowercase()
        } else {
            c
        };
        self.shifted.push(self.keys.chars().count());
        self.keys.push(letter);
        self.become_english();
        true
    }

    /// The mark the punctuation key `c` types in Smart mode: full-width, or half-width while
    /// punctuation is or the user keeps this mark so (docs/adr/0034-punctuation-width.md).
    fn punctuation(&self, c: char) -> Option<&str> {
        if self.code_mode {
            return None;
        }
        self.behavior
            .punctuation_map
            .lookup(c, !self.half_width, self.behavior.half_width_marks)
    }

    /// Modified key that types punctuation instead of being a shortcut: Smart mode, not on the
    /// numeric keypad (ADR-0037, ADR-0041).
    fn mod_punctuation(&self, event: KeyEvent) -> Option<&str> {
        if self.mode != Mode::Smart || event.modifiers.contains(Modifiers::KEYPAD) {
            return None;
        }
        let Key::Char(c) = event.key else {
            return None;
        };
        self.behavior.punctuation_map.lookup_mod(c, event.modifiers)
    }

    /// Punctuation joins an open composition at the cursor, after the unfinished keys as typed,
    /// and splits the conversion like a space; with nothing composed it is committed, since
    /// there is nothing to convert.
    fn input_punctuation(&mut self, text: &str) -> bool {
        self.pending_space_at = None;
        if self.is_composing() {
            self.close_reading();
            for c in text.chars() {
                self.insert(Unit::Char(c));
            }
        } else {
            self.commit = Some(text.to_owned());
        }
        true
    }

    fn become_english(&mut self) {
        if self.pending_space_at == Some(self.cursor)
            && self
                .keys
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic())
        {
            self.pending_space_at = None;
            self.insert(Unit::Char(' '));
        }
        self.english = true;
        self.reading = Syllable::default();
        self.pending_tone = None;
    }

    /// Composing English words in English mode (`english_in_english_mode = on`, ADR-0038 d7).
    fn input_english_mode_char(&mut self, c: char, modifiers: Modifiers) -> bool {
        let caps = modifiers.contains(Modifiers::CAPS_LOCK);
        let shift = modifiers.contains(Modifiers::SHIFT);
        if c.is_ascii_alphabetic() {
            let letter = if caps {
                match (self.behavior.caps_lock_case, shift) {
                    (CapsLockCase::Upper, false) | (CapsLockCase::Lower, true) => {
                        c.to_ascii_uppercase()
                    }
                    (CapsLockCase::Upper, true) | (CapsLockCase::Lower, false) => {
                        c.to_ascii_lowercase()
                    }
                }
            } else if shift {
                c.to_ascii_uppercase()
            } else {
                c.to_ascii_lowercase()
            };
            if shift {
                self.shifted.push(self.keys.chars().count());
            }
            self.keys.push(letter);
            self.become_english();
            return true;
        }
        if c == '\'' && !shift && self.english && !self.keys.is_empty() {
            self.keys.push('\'');
            return true;
        }
        self.commit_with(c)
    }

    /// Whether a syllable is one the dictionary or one of the user's words has
    /// (docs/adr/0026-forgetting-and-the-shared-folder.md); `None` without a dictionary. The
    /// closure holds the user dictionary's read lock, so nothing it is passed to may take it.
    fn known_syllables(&self) -> Option<impl Fn(u16) -> bool + '_> {
        let dictionary = self.dictionary.as_deref()?;
        let user = self.user_dictionary.as_deref().map(UserDictionary::words);
        Some(move |code| {
            dictionary.knows_syllable(code) || user.as_ref().is_some_and(|u| u.knows_syllable(code))
        })
    }

    /// Whether the reading with `tone` is one to convert: one the dictionary or a user word
    /// knows, or any without a dictionary.
    fn completes(&self, tone: Tone) -> bool {
        let Some(known) = self.known_syllables() else {
            return true;
        };
        let mut syllable = self.reading.clone();
        syllable.push(Symbol::Tone(tone));
        syllable.code().is_some_and(known)
    }

    fn can_become_known(&self, reading: &Syllable) -> bool {
        self.known_syllables()
            .is_none_or(|known| reading.completable(known))
    }

    /// Whether the unfinished keys and then `next` are, or start, an English word with digits
    /// that the user or a data pack listed, which makes `next` English however it would read
    /// (docs/adr/0047-developer-abbreviations-with-digits.md). Code mode keeps identifiers its
    /// own way.
    fn starts_abbreviation(&self, next: char) -> bool {
        if self.code_mode || self.keys.is_empty() {
            return false;
        }
        let Some(user) = self.user_dictionary.as_deref() else {
            return false;
        };
        let mut typed = self.keys.to_ascii_lowercase();
        typed.push(next.to_ascii_lowercase());
        user.words().starts_abbreviation(&typed)
    }

    /// Whether the unfinished keys are such a word, which Space leaves whole.
    fn keys_are_abbreviation(&self) -> bool {
        !self.code_mode
            && self.user_dictionary.as_deref().is_some_and(|user| {
                user.words()
                    .is_abbreviation(&self.keys.to_ascii_lowercase())
            })
    }

    /// The numbers of keys from the start that are an English word the user or a data pack
    /// listed, of those a split may end a word at and of all the keys. Found before the split
    /// takes the user words' read lock, which the same thread may not take twice.
    fn user_word_ends(&self) -> Vec<usize> {
        let Some(user) = self.user_dictionary.as_deref() else {
            return Vec::new();
        };
        let keys: Vec<char> = self.keys.chars().map(|c| c.to_ascii_lowercase()).collect();
        let words = user.words();
        split_ends(keys.len())
            .chain([keys.len()])
            .filter(|&at| {
                let word: String = keys[..at].iter().collect();
                words.lists_english(&word) && !(self.code_mode && words.is_abbreviation(&word))
            })
            .collect()
    }

    /// English typed without a space before Zhuyin: when `keys` end in a syllable after a
    /// listed word or a number, the word joins the composition and the syllable completes
    /// with `tone`, typed by a tone key or by Space. There is no undo: Backspace deletes the
    /// syllable like any converted one, and Zhuyin typed after the word is read afresh
    /// (docs/adr/0021-zhuyin-after-english.md).
    fn split_english(&mut self, tone: Tone, tone_key: Option<char>) -> bool {
        if tone_key.is_some_and(|k| self.starts_abbreviation(k)) {
            return false;
        }
        let allow_word = !tone_key.is_some_and(|k| k.is_ascii_alphabetic());
        let Some((at, syllable)) = self.split_point(tone, allow_word) else {
            return false;
        };
        let keys = std::mem::take(&mut self.keys);
        let word: String = keys.chars().take(at).collect();
        let mut raw: String = keys.chars().skip(at).collect();
        raw.push(tone_key.unwrap_or(' '));
        self.shifted.clear();
        self.push_latin(&word);
        self.insert(Unit::Syllable { syllable, raw });
        self.reading = Syllable::default();
        self.pending_tone = None;
        self.english = false;
        true
    }

    /// Where `keys` end in a syllable with `tone` after a listed word or a number, and the
    /// syllable (docs/adr/0019-split-english-before-zhuyin.md).
    fn split_point(&self, tone: Tone, allow_word: bool) -> Option<(usize, Syllable)> {
        let user_words = self.user_word_ends();
        let known = self.known_syllables()?;
        let layout = &self.behavior.zhuyin_layout;
        self.find_split(allow_word, &user_words, |tail| {
            let syllable = split_syllable(layout, tail, Some(tone))?;
            let code = syllable.code().filter(|&code| known(code))?;
            Some((syllable, self.syllable_count(code)))
        })
    }

    /// How often the dictionary saw the characters of the syllable `code`.
    fn syllable_count(&self, code: u16) -> u64 {
        self.dictionary.as_deref().map_or(0, |dictionary| {
            let counts = dictionary.lookup(&[code]).map(|e| u64::from(e.count));
            counts.sum()
        })
    }

    /// The syllable a tone key would split off `keys`, without its tone, for the reading hint
    /// (docs/adr/0021-zhuyin-after-english.md). It searches as the split does, with the tone
    /// left open: where words end in several places, the commonest syllable of any tone decides.
    fn split_hint(&self) -> Option<Syllable> {
        if !self.behavior.smart_english {
            return None;
        }
        // With one key the hint would show in the middle of most English words.
        const MIN_KEYS: usize = 2;
        let user_words = self.user_word_ends();
        let known = self.known_syllables()?;
        let layout = &self.behavior.zhuyin_layout;
        let (at, syllable) = self.find_split(true, &user_words, |tail| {
            let syllable = split_syllable(layout, tail, None).filter(|s| s.completable(&known))?;
            let count = TONES
                .into_iter()
                .filter_map(|tone| split_syllable(layout, tail, Some(tone))?.code())
                .map(|code| self.syllable_count(code))
                .max();
            Some((syllable, count.unwrap_or(0)))
        })?;
        // A short tail is no hint, not a reason to try a shorter word with a longer tail:
        // `catsu3` splits as `cats` and one key, so `catsu` shows nothing.
        (self.keys.chars().count() - at >= MIN_KEYS).then_some(syllable)
    }

    /// Where `keys` split into a listed word or a number and a tail that `tail_syllable`
    /// accepts, with the syllable it returns. Where words of several lengths do, the highest
    /// count that comes with the syllable wins, then the longest word; after a number the longest
    /// tail does. A word may also be one that the user or a data pack listed, which `user_words`
    /// gives as numbers of keys from [`Engine::user_word_ends`]. Not when `keys` are a word
    /// themselves, or a letter typed with Shift is in the tail. The split and its reading hint
    /// both search here.
    fn find_split(
        &self,
        allow_word: bool,
        user_words: &[usize],
        tail_syllable: impl Fn(&[char]) -> Option<(Syllable, u64)>,
    ) -> Option<(usize, Syllable)> {
        if self.code_mode
            && (!self.keys.chars().all(|c| c.is_ascii_alphabetic())
                || self.shifted.iter().any(|&p| p > 0))
        {
            return None;
        }
        let words = self.word_list.as_deref()?;
        let keys: Vec<char> = self.keys.chars().collect();
        if words.contains(&self.keys) || user_words.contains(&keys.len()) {
            return None;
        }
        let shifted_end = self.shifted.last().map_or(0, |&at| at + 1);
        let mut after_word: Option<(usize, Syllable, u64)> = None;
        let mut after_number = None;
        for at in split_ends(keys.len()).rev() {
            if at < shifted_end {
                break;
            }
            let (word, tail) = keys.split_at(at);
            let is_number = word.iter().all(char::is_ascii_digit);
            let is_word = allow_word
                && !is_number
                && word.len() >= 2
                && (user_words.contains(&at) || words.contains(&word.iter().collect::<String>()));
            if !is_number && !is_word {
                continue;
            }
            let Some((syllable, count)) = tail_syllable(tail) else {
                continue;
            };
            if is_number {
                after_number = Some((at, syllable));
            } else if after_word.as_ref().is_none_or(|(.., most)| count > *most) {
                after_word = Some((at, syllable, count));
            }
        }
        after_word
            .map(|(at, syllable, _)| (at, syllable))
            .or(after_number)
    }

    /// Reads `keys` again from the start, as after Backspace.
    fn reparse(&mut self) {
        self.reading = Syllable::default();
        self.pending_tone = None;
        self.english = false;
        if self.compose_english_in_english_mode() || !self.shifted.is_empty() {
            if !self.keys.is_empty() {
                self.become_english();
            }
            return;
        }
        if !self.behavior.smart_english {
            for c in self.keys.chars() {
                if let Some(symbol) = self.layout(c) {
                    self.reading.push(symbol);
                }
            }
            return;
        }
        for c in self.keys.chars() {
            let next = self
                .layout(c)
                .and_then(|symbol| self.reading.extended(symbol))
                .filter(|reading| self.can_become_known(reading));
            match next {
                Some(reading) => self.reading = reading,
                None => {
                    self.become_english();
                    return;
                }
            }
        }
    }

    /// Letters typed with Caps Lock on follow the [`CapsLockCase`] setting. A lowercase letter
    /// is committed here, because applications on different platforms disagree on what Caps
    /// Lock with or without Shift types (macOS keeps Shift+letter uppercase).
    fn input_english(&mut self, c: char, modifiers: Modifiers) -> bool {
        if !modifiers.contains(Modifiers::CAPS_LOCK) || !c.is_ascii_alphabetic() {
            return self.input_latin(c);
        }
        let shift = modifiers.contains(Modifiers::SHIFT);
        let letter = match (self.behavior.caps_lock_case, shift) {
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
        for c in text.chars() {
            self.insert(Unit::Char(c));
        }
    }

    fn complete_reading(&mut self, tone: Tone) {
        self.pending_space_at = None;
        self.reading.push(Symbol::Tone(tone));
        let syllable = std::mem::take(&mut self.reading);
        let raw = std::mem::take(&mut self.keys);
        self.insert(Unit::Syllable { syllable, raw });
        self.pending_tone = None;
        self.english = false;
        self.shifted.clear();
    }

    /// Inserts at the cursor. A chosen word the unit lands inside is no longer fixed.
    fn insert(&mut self, unit: Unit) {
        let at = self.cursor;
        shift_choices_on_insert(&mut self.choices, at);
        shift_choices_on_insert(&mut self.english_choices, at);
        self.units.insert(at, unit);
        self.cursor += 1;
    }

    /// Deletes the unit at `at`, releasing any fixed choice covering it and shifting later ones.
    fn delete_unit(&mut self, at: usize) {
        shift_choices_on_delete(&mut self.choices, at);
        shift_choices_on_delete(&mut self.english_choices, at);
        self.units.remove(at);
    }

    /// Deletes the unit before the cursor, and the choice it belonged to.
    fn delete_before_cursor(&mut self) {
        let Some(at) = self.cursor.checked_sub(1) else {
            return;
        };
        self.delete_unit(at);
        self.cursor = at;
    }

    /// Deletes the unit at the cursor, and the choice it belonged to.
    fn delete_at_cursor(&mut self) {
        if self.cursor >= self.units.len() {
            return;
        }
        self.settle_number(self.cursor);
        self.delete_unit(self.cursor);
    }

    /// Unfinished keys interrupted by English, or English that is settled, stay as the keys
    /// that were typed.
    fn close_reading(&mut self) {
        if !self.keys.is_empty() {
            let keys = std::mem::take(&mut self.keys);
            self.push_latin(&keys);
        }
        self.reading = Syllable::default();
        self.pending_tone = None;
        self.english = false;
        self.shifted.clear();
    }

    fn backspace(&mut self) {
        if let Some(at) = self.cursor.checked_sub(1) {
            self.settle_number(at);
        }
        if self.keys.pop().is_some() {
            let left = self.keys.chars().count();
            if self.shifted.last().is_some_and(|&at| at >= left) {
                self.shifted.pop();
            }
            self.reparse();
            return;
        }
        self.delete_before_cursor();
    }

    /// The dictionary word `choice` corrected a part of: the longer word that converts over it
    /// without that choice, when what is committed there is a word of the same reading
    /// (docs/adr/0049-learned-words-in-context.md).
    fn whole_word(&self, choice: &Choice, committed: &[Piece]) -> Option<Choice> {
        let dictionary = self.dictionary.as_ref()?;
        let mut without = self.clone();
        without.choices.retain(|c| c.start != choice.start);
        let end = choice.start + choice.len;
        let word = without.pieces().into_iter().find(|p| {
            p.known && p.len > choice.len && p.start <= choice.start && end <= p.start + p.len
        })?;
        let text = phrase_text_for_span(committed, word.start, word.start + word.len)?;
        let codes = self.syllable_codes(word.start, word.start + word.len)?;
        dictionary
            .lookup(&codes)
            .any(|entry| entry.text == text)
            .then_some(Choice {
                start: word.start,
                len: word.len,
                text,
            })
    }

    /// The longer word that puts `choice` where it is without being chosen here, and the word
    /// before it: what [`Self::whole_word`] taught when the character was corrected, so
    /// forgetting the character has to forget it too.
    fn taught_word(&self, choice: &Choice) -> Option<(Choice, Option<String>)> {
        let end = choice.start + choice.len;
        let mut without = self.clone();
        without
            .choices
            .retain(|c| c.start + c.len <= choice.start || end <= c.start);
        let pieces = without.pieces();
        let word = pieces.iter().find(|p| {
            p.known && p.len > choice.len && p.start <= choice.start && end <= p.start + p.len
        })?;
        let same = phrase_text_for_span(&pieces, choice.start, end)? == choice.text;
        same.then(|| {
            let prev = without.learned_prev(word.start, &pieces);
            let word = Choice {
                start: word.start,
                len: word.len,
                text: word.text.clone(),
            };
            (word, prev)
        })
    }

    /// The word before the one at unit `start`, as the user's words remember it.
    fn learned_prev(&self, start: usize, pieces: &[Piece]) -> Option<String> {
        let (run_start, _) = self.run_bounds(start);
        if start == run_start {
            return Some(self.run_start_text(run_start).to_owned());
        }
        let before = pieces.iter().find(|p| p.start + p.len == start)?;
        if before.number {
            Some(START_TEXT.to_owned())
        } else {
            before.known.then(|| before.text.clone())
        }
    }

    /// What comes after the word ending before unit `end`: the first character of the next word
    /// of its run, or the end of the run; `None` before a number or a syllable without a word.
    fn learned_next(&self, end: usize, pieces: &[Piece]) -> Option<String> {
        let (_, run_end) = self.run_bounds(end - 1);
        let Some(next) = pieces
            .iter()
            .find(|p| p.start <= end && end < p.start + p.len)
        else {
            return Some(END_OF_RUN.to_owned());
        };
        if next.number {
            None
        } else if end == run_end {
            Some(END_OF_RUN.to_owned())
        } else if next.known {
            next.text.chars().nth(end - next.start).map(String::from)
        } else {
            None
        }
    }

    /// Records every candidate chosen in the composition about to commit.
    fn learn_choices(&self) {
        let Some(user) = self.user_dictionary.as_deref() else {
            return;
        };
        if self.probe || !self.behavior.learning {
            return;
        }
        if !self.choices.is_empty() {
            let pieces = self.pieces();
            // All found before any is learned, as learning changes how the composition converts.
            let chosen: Vec<(Choice, bool)> = self
                .choices
                .iter()
                .filter(|c| self.typed_number(c.start, c.len).as_deref() != Some(&c.text))
                .map(|choice| {
                    match self
                        .whole_word(choice, &pieces)
                        .filter(|word| self.learned_prev(word.start, &pieces).is_some())
                    {
                        Some(word) => (word, true),
                        None => (choice.clone(), false),
                    }
                })
                .collect();
            for (choice, whole) in chosen {
                let end = choice.start + choice.len;
                let Some(codes) = self.syllable_codes(choice.start, end) else {
                    continue;
                };
                let prev = self.learned_prev(choice.start, &pieces);
                // Chosen right after English: kept to there, so the start keeps its own word
                // (docs/adr/0046-learned-words-after-english.md).
                let context_only = whole || prev.as_deref() == Some(ENGLISH_CONTEXT);
                user.learn_choice(
                    prev.as_deref(),
                    self.learned_next(end, &pieces).as_deref(),
                    &codes,
                    &choice.text,
                    context_only,
                );
            }
            log::debug!(target: log_target::ENGINE, "learned count={}", self.choices.len());
        }
        if self.behavior.english_learning && !self.english_choices.is_empty() {
            for choice in &self.english_choices {
                user.learn_english(&choice.text);
            }
            log::debug!(
                target: log_target::ENGINE,
                "learned_english count={}",
                self.english_choices.len()
            );
        }
    }

    /// Commits the composition with `c`, the key that ended it, as its last character; with
    /// nothing composed the application types the key itself. Handing the key back after a
    /// commit loses it in IMM32 applications: Windows has already replaced the key by the time
    /// the engine declines it (docs/issues/0022-english-commit-key-lost-in-imm-apps.md).
    fn commit_with(&mut self, c: char) -> bool {
        // Not left to `flush`, which forgets the text before the composition even without one.
        if !self.is_composing() {
            return false;
        }
        self.flush_in_line();
        self.commit.get_or_insert_default().push(c);
        true
    }

    /// Whether the symbol `c` ends the composition and goes to the editor in Code mode. With
    /// Chinese in it only closing halves do: an editor skips the one it added when it gets the
    /// key itself (docs/issues/0026-code-mode-closing-pair.md), while other symbols leave the
    /// words open to change.
    fn passes_to_editor(&self, c: char) -> bool {
        matches!(c, '"' | ')' | ']' | '}')
            || self.closes_single_quote(c)
            || (is_code_passthrough_punct(c) && !self.has_chinese_syllable())
    }

    /// Whether `c` is a single quote that closes a string. Without an open one, a quote after
    /// letters belongs to a word (`don't`).
    fn closes_single_quote(&self, c: char) -> bool {
        c == '\'' && self.single_quote == SingleQuote::Open && self.layout(c).is_none()
    }

    /// Whether the composition would start after a letter and the quote
    /// [`Engine::closes_single_quote`] let through: it was the apostrophe of a word (`'don't`).
    fn after_apostrophe(&self) -> bool {
        !self.is_composing()
            && self.single_quote == SingleQuote::JustClosed
            && self.text_before[1].is_some_and(|c| c.is_ascii_alphabetic())
    }

    /// Whether the unfinished reading is a single symbol key, as in `a[0], b`. Chinese text
    /// keeps the initials that are syllables of their own, which some layouts have on these
    /// keys (docs/issues/0027-code-mode-symbol-keys-as-zhuyin.md).
    fn is_lone_symbol_key(&self) -> bool {
        self.keys.len() == 1
            && self.keys.chars().all(|c| c.is_ascii_punctuation())
            && (!self.reading.has_initial() || !self.has_chinese_syllable())
    }

    /// Whether the unfinished reading is a name of one letter: `i`, or `y` and `n;` after
    /// `x, ` and `i < `. Chinese text starts with the readings of some letters, so those need
    /// an operand before them (docs/issues/0027-code-mode-symbol-keys-as-zhuyin.md).
    fn is_letter_name(&self) -> bool {
        if !self.units.is_empty() || self.in_comment() {
            return false;
        }
        let mut keys = self.keys.chars();
        match (keys.next(), keys.as_str()) {
            (Some(c), "") if c.is_ascii_alphabetic() => {
                let after_chinese = self
                    .text_before
                    .iter()
                    .flatten()
                    .find(|&&c| c != ' ')
                    .is_some_and(|c| !c.is_ascii());
                (!self.reading.starts_common_words() && !after_chinese)
                    || self.after_short_operand()
            }
            (Some(c), "," | ";") if c.is_ascii_alphanumeric() => self.after_short_operand(),
            _ => false,
        }
    }

    /// Whether the text before the composition has a comment opener.
    fn in_comment(&self) -> bool {
        self.text_before.contains(&Some('#'))
            || self
                .text_before
                .windows(2)
                .any(|pair| pair == [Some('/'), Some('/')])
    }

    /// Whether the text before the composition ends with a name of one letter and a comma
    /// (`x, `), or with one or a closing bracket and an operator between spaces (`i < `,
    /// `f(a) + `). Longer names are left out, since text such as `title = ` goes on in Chinese
    /// as well.
    fn after_short_operand(&self) -> bool {
        let before: String = self.text_before.iter().map_while(|&c| c).collect();
        if !before.is_ascii() {
            return false;
        }
        let Some(before) = before.strip_prefix(' ') else {
            return false;
        };
        let (operand, bracket) = match (before.strip_prefix(','), before.split_once(' ')) {
            (Some(operand), _) => (operand, false),
            (None, Some((operator, operand)))
                if OPERATORS
                    .iter()
                    .any(|o| o.chars().rev().eq(operator.chars())) =>
            {
                (operand, true)
            }
            _ => return false,
        };
        let mut operand = operand.chars();
        match operand.next() {
            Some(')' | ']') => bracket,
            Some(c) if c.is_ascii_lowercase() => operand
                .next()
                .is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_'),
            _ => false,
        }
    }

    /// Whether the unfinished keys and `next`, a key that would complete a reading, are a number
    /// of code (docs/issues/0029-code-mode-number-after-operator.md).
    fn is_code_number(&self, next: char) -> bool {
        // A tone key of another kind (IBM) shows that the keys are Zhuyin.
        if !self.code_mode || !self.units.is_empty() || !next.is_ascii_digit() {
            return false;
        }
        let keys = format!("{}{next}", self.keys);
        match (keys.chars().next(), self.text_before[0]) {
            // `=` is a Zhuyin key in ETen: `x>=2`.
            (Some('='), Some(_)) if self.code_line.takes_equals(&self.text_before) => {
                is_digits(&keys[1..])
            }
            // The mark before the number is itself still a Zhuyin key: `f(x)-4`, `("a",4)`. An
            // initial, as `,` is in ETen, more often starts a word there.
            (Some(mark @ ('-' | '=' | ',')), Some(c @ (')' | ']' | '}' | '"' | '\'')))
                if is_digits(&keys[1..]) && !self.reading.has_initial() =>
            {
                !self.code_line.is_text() && (mark == ',' || matches!(c, ')' | ']'))
            }
            // The first digits went to the application: `x = 3-4`, `f(3,4)`.
            (_, Some(c)) if c.is_ascii_digit() => {
                keys.chars()
                    .all(|c| c.is_ascii_digit() || matches!(c, '-' | '.' | '/' | ',' | ';'))
                    && self.number_after().is_some()
            }
            (Some(c), _) if c.is_ascii_digit() || matches!(c, '-' | '.') => {
                self.number_after().is_some_and(|after| after.takes(&keys))
            }
            _ => false,
        }
    }

    /// Whether the unfinished keys are the end of a number of code that Space would make a
    /// syllable of the first tone: `x = 5; `, and in ETen `x = 1.0 `. Digits alone show as a
    /// number already, unless they start a word (docs/adr/0044-numbers-in-smart-mode.md).
    fn is_code_number_before_space(&self) -> bool {
        if !self.code_mode || !self.units.is_empty() {
            return false;
        }
        if let Some(number) = self.keys.strip_suffix(';') {
            return is_digits(number)
                && matches!(
                    self.number_after(),
                    Some(NumberAfter::Operator | NumberAfter::ArrayBracket)
                );
        }
        self.text_before[0].is_some_and(|c| c.is_ascii_digit())
            && self
                .keys
                .strip_prefix('.')
                .is_some_and(|decimals| !decimals.is_empty() && is_digits(decimals))
            && self.number_after().is_some()
    }

    /// What a number is expected after where the composition starts, maybe with the first
    /// digits of it, or with numbers and semicolons (`[94;84`), already typed.
    fn number_after(&self) -> Option<NumberAfter> {
        let before: String = self.text_before.iter().map_while(|&c| c).collect();
        let before =
            before.trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | '_' | ';'));
        self.code_line.number_after(before)
    }

    /// When the keys of the whole composition may be names of one letter, some of them read as
    /// syllables (`n `, `m, n `): how many, and what follows them and a space. `None` where a
    /// chosen character or a moved cursor shows that it is Chinese text.
    fn typed_letter_names(&self) -> Option<(usize, String)> {
        if !self.code_mode
            || !self.behavior.smart_english
            || !self.choices.is_empty()
            || self.cursor != self.units.len()
            || !self.has_chinese_syllable()
        {
            return None;
        }
        let raw = self.raw_text();
        let mut names = 0;
        let mut rest = raw.as_str();
        loop {
            rest = rest.strip_prefix(|c: char| c.is_ascii_alphabetic())?;
            names += 1;
            match rest.strip_prefix(", ") {
                Some(next) => rest = next,
                None if rest.is_empty() => return Some((names, String::new())),
                None => return Some((names, rest.strip_prefix(' ')?.to_owned())),
            }
        }
    }

    /// Whether `c` shows that the syllables were names of one letter, being an operator or the
    /// end of a list of them: `y =`, `n !=`, `n -=`, `(u, v)`. The other half of a pair around
    /// a character does not: `**一**`, `<b>一</b>`.
    fn follows_letter_names(&self, c: char) -> bool {
        let opener = if c == '<' { '>' } else { c };
        self.text_before[0] != Some(opener)
            && self
                .typed_letter_names()
                .is_some_and(|(names, next)| match next.as_str() {
                    "" => {
                        matches!(c, '=' | '+' | '*' | '%' | '<' | '>' | '&' | '|' | '^')
                            || (names > 1 && matches!(c, ')' | ']' | '}'))
                    }
                    "!" | "-" | "/" => c == '=',
                    _ => false,
                })
    }

    /// Commits the composition and hands the key back, for keys the application acts on
    /// itself, such as the brackets an IDE closes (docs/adr/0042-code-mode.md).
    fn commit_and_pass_through(&mut self) -> bool {
        self.flush_in_line();
        false
    }

    /// [`Engine::flush`] for a key that leaves the caret after the text.
    fn flush_in_place(&mut self) {
        let code_line = self.code_line;
        self.flush();
        self.code_line = code_line;
    }

    /// [`Engine::flush`] for a key that types on after the text, inside the same quotes.
    fn flush_in_line(&mut self) {
        let (text_before, single_quote) = (self.text_before, self.single_quote);
        self.flush_in_place();
        self.single_quote = single_quote;
        if self.code_mode {
            self.text_before = text_before;
        }
    }

    /// Commits every unit and unfinished key in the composition using its original typed ASCII
    /// keys without Zhuyin conversion and without learning (docs/adr/0042-code-mode.md).
    fn commit_raw(&mut self) {
        if !self.is_composing() {
            return;
        }
        let text = self.raw_text();
        self.clear_composition();
        self.commit = Some(text);
    }

    /// The composition as the keys that typed it.
    fn raw_text(&self) -> String {
        let mut text = String::new();
        for unit in &self.units {
            match unit {
                Unit::Syllable { raw, .. } => text.push_str(raw),
                Unit::Char(c) => text.push(*c),
            }
        }
        text.push_str(&self.keys);
        text
    }

    /// The number keys `len` syllables from `start` were typed with, Space included, when
    /// they all were (docs/adr/0044-numbers-in-smart-mode.md).
    fn typed_number(&self, start: usize, len: usize) -> Option<String> {
        self.units
            .get(start..start + len)?
            .iter()
            .map(digit_keys)
            .collect::<Option<String>>()
    }

    /// Turns the number shown at unit `at`, by the rules or as a chosen candidate, into the
    /// characters it shows, so that deleting edits it as text: `1945` loses its `5`, not `194`
    /// turning back into 拜 (docs/adr/0044-numbers-in-smart-mode.md).
    fn settle_number(&mut self, at: usize) {
        if self.units.get(at).and_then(digit_keys).is_none() {
            return;
        }
        let Some(span) = self
            .pieces()
            .into_iter()
            .find(|p| p.number && p.start <= at && at < p.start + p.len)
            .map(|p| p.start..p.start + p.len)
        else {
            return;
        };
        let texts: Vec<String> = span
            .clone()
            .map(|i| digit_keys(&self.units[i]).unwrap_or_default().to_owned())
            .collect();
        let cursor = self.cursor;
        let shown = |end: usize| -> usize {
            texts[..end - span.start]
                .iter()
                .map(|t| t.chars().count())
                .sum()
        };
        let moved = if cursor <= span.start {
            cursor
        } else if cursor >= span.end {
            cursor - span.len() + shown(span.end)
        } else {
            span.start + shown(cursor)
        };
        for _ in span.clone() {
            self.delete_unit(span.start);
        }
        self.cursor = span.start;
        for c in texts.concat().chars() {
            self.insert(Unit::Char(c));
        }
        self.cursor = moved;
    }

    /// Whether a syllable in the composition converts to Chinese rather than standing for a
    /// number (docs/adr/0044-numbers-in-smart-mode.md).
    fn has_chinese_text(&self) -> bool {
        let mut i = 0;
        while i < self.units.len() {
            if matches!(self.units[i], Unit::Char(_)) {
                i += 1;
                continue;
            }
            let (_, end) = self.run_bounds(i);
            let outer = self.numbers_beside(i, end);
            let numbers: usize = self
                .numbers_in_run(i, end, outer)
                .iter()
                .map(|r| r.len())
                .sum();
            if numbers < end - i {
                return true;
            }
            i = end;
        }
        false
    }

    /// Whether the character before the cursor is a digit.
    fn after_digit(&self) -> bool {
        self.char_before(self.cursor)
            .0
            .is_some_and(|c| c.is_ascii_digit())
    }

    fn has_chinese_syllable(&self) -> bool {
        self.units
            .iter()
            .any(|u| matches!(u, Unit::Syllable { .. }))
    }

    /// Whether `self.keys` currently ends inside an English/code token rather than unfinished
    /// Zhuyin keys or after a comment opener (`//`, `#`), whitespace, or delimiter.
    fn in_code_token(&self) -> bool {
        if !self.english {
            return false;
        }
        let mut rev = self.keys.chars().rev();
        let Some(last) = rev.next() else {
            return false;
        };
        if last.is_ascii_alphanumeric() || matches!(last, '_' | '$' | '@') {
            return true;
        }
        match last {
            '.' => rev
                .next()
                .is_some_and(|p| p.is_ascii_alphanumeric() || p == '_'),
            '/' => rev
                .next()
                .is_some_and(|p| p.is_ascii_alphanumeric() || matches!(p, '_' | ':' | '.')),
            ':' => {
                self.keys.ends_with("::")
                    || rev
                        .next()
                        .is_some_and(|p| p.is_ascii_alphanumeric() || p == '_')
            }
            '-' => {
                self.keys.ends_with("--")
                    || rev
                        .next()
                        .is_some_and(|p| p.is_ascii_alphanumeric() || p == '_')
            }
            '>' => self.keys.ends_with("->") || self.keys.ends_with("=>"),
            '\'' => rev.next().is_some_and(|p| p.is_ascii_alphabetic()),
            _ => false,
        }
    }

    fn clear_composition(&mut self) {
        self.reading = Syllable::default();
        self.pending_tone = None;
        self.keys.clear();
        self.english = false;
        self.shifted.clear();
        self.units.clear();
        self.cursor = 0;
        self.mark = None;
        self.choices.clear();
        self.english_choices.clear();
        self.pending_space_at = None;
        self.candidates = None;
    }
}

/// Panics an engine starts over after; from the last one on it only lets keys through
/// (docs/adr/0053-crash-policy.md).
const MAX_FAILURES: u8 = 3;

/// Marks between digits that keep them one number: `3:30`, `1.5`, `1,000`, `12/25`, `2-1`.
const NUMBER_JOINERS: &str = ":.,/-";

/// Operators a name of one letter may follow in Code mode. `|` is left out, since it also
/// separates the cells of a Markdown table.
const OPERATORS: &[&str] = &[
    "=", "+", "-", "*", "/", "%", "<", ">", "&", "^", "==", "!=", "<=", ">=", "&&", "||", "+=",
    "-=", "*=", "/=", "%=", ":=", "=>", "->", "**", "===", "!==",
];

/// Words that follow a name of one letter in Code mode: `for n in`, `return n if`.
const KEYWORDS_AFTER_NAME: &[&str] = &["in", "of", "if", "else", "and", "or", "is", "not"];

/// Characters kept of what a composition starts after.
const TEXT_BEFORE: usize = 16;

/// Where typed text stands in a single-quoted string of code.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum SingleQuote {
    #[default]
    None,
    Open,
    /// A letter next makes it an apostrophe (`'don't`), so the string is still open.
    JustClosed,
}

impl SingleQuote {
    fn after(self, previous: Option<char>, c: char) -> Self {
        match (self, c) {
            (Self::Open, '\'') => Self::JustClosed,
            // After a letter or a digit it is an apostrophe or a prefixed string (`b'a'`),
            // whose opening quote was committed as text.
            (_, '\'') if !previous.is_some_and(|p| p.is_ascii_alphanumeric()) => Self::Open,
            (Self::JustClosed, c) if c.is_ascii_alphabetic() => Self::Open,
            (Self::Open, _) => Self::Open,
            _ => Self::None,
        }
    }
}

/// A syllable next to a number, in [`Engine::char_before`] and [`Engine::char_after`].
const SYLLABLE: char = '中';
/// Unfinished keys that are a reading: Chinese still to come.
const READING: char = '\u{E000}';

fn is_digits(keys: &str) -> bool {
    keys.chars().all(|c| c.is_ascii_digit())
}

/// The keys of a syllable typed with number keys only (`194` 拜, `10` and Space 班), Space
/// included.
fn digit_keys(unit: &Unit) -> Option<&str> {
    let Unit::Syllable { raw, .. } = unit else {
        return None;
    };
    let keys = raw.strip_suffix(' ').unwrap_or(raw);
    (!keys.is_empty() && keys.chars().all(|c| c.is_ascii_digit())).then_some(raw.as_str())
}

/// A unit as text next to a number, as in [`Engine::char_before`].
fn unit_char(unit: &Unit) -> char {
    match unit {
        Unit::Char(c) => *c,
        Unit::Syllable { .. } => SYLLABLE,
    }
}

/// Whether `chars`, nearest first, start with a number, maybe after spaces: digits, maybe
/// joined by [`NUMBER_JOINERS`], that are not part of English such as `win10` or `A4`.
fn ends_with_number(chars: impl Iterator<Item = char>) -> bool {
    let digit = |c: char| c.is_ascii_digit() || ('０'..='９').contains(&c);
    let mut chars = chars.skip_while(|&c| c == ' ' || c == '\u{3000}');
    if !chars.next().is_some_and(digit) {
        return false;
    }
    chars
        .find(|&c| !digit(c) && !NUMBER_JOINERS.contains(c))
        .is_none_or(|c| !c.is_ascii_alphabetic())
}

/// Whether `chars`, nearest first, start with English, maybe after spaces: letters and digits
/// with a letter among them, so `win10` is English and `10` is not.
fn ends_with_english(chars: impl Iterator<Item = char>) -> bool {
    chars
        .skip_while(|&c| c == ' ' || c == '\u{3000}')
        .take_while(char::is_ascii_alphanumeric)
        .any(|c| c.is_ascii_alphabetic())
}

/// Whether text set with spaces between Chinese and English has one between `a` and `b`.
fn is_chinese_beside_english(a: char, b: char) -> bool {
    (is_han(a) && b.is_ascii_alphanumeric()) || (a.is_ascii_alphanumeric() && is_han(b))
}

/// CJK ideographs, the text a syllable converts to.
fn is_han(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{20000}'..='\u{3FFFF}')
}

fn shift_choices_on_insert(choices: &mut Vec<Choice>, at: usize) {
    choices.retain(|c| !(c.start < at && at < c.start + c.len));
    for choice in choices {
        if choice.start >= at {
            choice.start += 1;
        }
    }
}

fn shift_choices_on_delete(choices: &mut Vec<Choice>, at: usize) {
    choices.retain(|c| !(c.start <= at && at < c.start + c.len));
    for choice in choices {
        if choice.start > at {
            choice.start -= 1;
        }
    }
}

fn is_code_passthrough_punct(c: char) -> bool {
    matches!(
        c,
        '(' | ')'
            | '['
            | ']'
            | '{'
            | '}'
            | '<'
            | '>'
            | '"'
            | '?'
            | '!'
            | '+'
            | '*'
            | '|'
            | '&'
            | '^'
            | '%'
            | '#'
            | '~'
            | '='
            | ';'
            | ','
            | '`'
            | '\\'
    )
}

fn phrase_text_for_span(pieces: &[Piece], start: usize, end: usize) -> Option<String> {
    let mut text = String::new();
    let mut covered = start;
    for piece in pieces {
        let piece_end = piece.start + piece.len;
        if piece_end <= covered {
            continue;
        }
        if piece.start > covered || piece.number {
            return None;
        }
        let overlap_end = piece_end.min(end);
        if covered == piece.start && overlap_end == piece_end {
            text.push_str(&piece.text);
        } else {
            let chars: Vec<char> = piece.text.chars().collect();
            if chars.len() != piece.len {
                return None;
            }
            text.extend(&chars[covered - piece.start..overlap_end - piece.start]);
        }
        covered = overlap_end;
        if covered == end {
            return (!text.is_empty()).then_some(text);
        }
    }
    None
}

/// Built-in dictionary entries for `reading`, ranked by bigram score after `prev_word` when the
/// dictionary has pairs and `prev_word` is known (docs/adr/0032-editing-keys-and-candidate-navigation.md),
/// or after a number when `after_number` and the dictionary counts them
/// (docs/adr/0045-number-word-pairs.md).
fn ranked_dictionary_texts<'a>(
    dictionary: &'a Dictionary,
    reading: &[u16],
    prev_word: Option<&str>,
    after_number: bool,
) -> Vec<&'a str> {
    let context = if dictionary.has_pairs() {
        prev_word.and_then(|word| {
            if word == START_TEXT {
                after_number
                    .then(|| dictionary.context(Before::Number))
                    .flatten()
                    .or_else(|| dictionary.context(Before::Start))
            } else {
                match dictionary.word_of(word) {
                    Some(id) => dictionary.context(Before::Word(id)),
                    None => dictionary.context(Before::Start),
                }
            }
        })
    } else {
        None
    };
    let Some(context) = context else {
        return dictionary.lookup(reading).map(|entry| entry.text).collect();
    };
    let mut ranked: Vec<(&'a str, f64)> = dictionary
        .lookup(reading)
        .map(|entry| {
            let base = dictionary.score(entry.count);
            let score = entry.word.map_or(base, |word| {
                dictionary.pair_score(&context, dictionary.paired(word), base)
            });
            (entry.text, score)
        })
        .collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
    ranked.into_iter().map(|(text, _)| text).collect()
}

/// Where `len` keys may split into a word and the keys of one syllable without its tone: at most
/// three keys from the end, and never before the first key.
fn split_ends(len: usize) -> std::ops::Range<usize> {
    len.saturating_sub(3).max(1)..len
}

/// `keys` as one syllable where English splits from Zhuyin: typed in order, not digit keys
/// alone (`win10`), not a bare initial, and a single key only with a tone key, not Space
/// (`jpg`). `tone` is `None` while it is not typed yet, as in the reading hint.
fn split_syllable(layout: &ZhuyinLayout, keys: &[char], tone: Option<Tone>) -> Option<Syllable> {
    if keys.iter().all(char::is_ascii_digit) || (keys.len() == 1 && tone == Some(Tone::First)) {
        return None;
    }
    let mut syllable = Syllable::default();
    for &c in keys {
        syllable = syllable.extended(layout.lookup(c)?)?;
    }
    if syllable.is_bare_initial() {
        return None;
    }
    if let Some(tone) = tone {
        syllable.push(Symbol::Tone(tone));
    }
    Some(syllable)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key::Side;

    fn press(engine: &mut Engine, keys: &str) {
        for c in keys.chars() {
            engine.process_key(KeyEvent::press(Key::Char(c)));
        }
    }

    fn tap_shift(engine: &mut Engine, side: Side) {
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
        assert!(engine.process_key(KeyEvent::press(Key::Char('='))));
        assert_eq!(engine.commit_text(), Some("ㄋㄧˇ="));
        assert!(!engine.flush());
        assert_eq!(engine.commit_text(), None);
    }

    #[test]
    fn wants_key_predicts_process_key_without_changing_state() {
        let mut engine = Engine::new();
        assert!(engine.wants_key(KeyEvent::press(Key::Char('j'))));
        assert!(!engine.wants_key(KeyEvent::press(Key::Enter)));

        engine.process_key(KeyEvent::press(Key::Shift(Side::Left)));
        assert!(engine.wants_key(KeyEvent::press(Key::Char('j'))));
        engine.process_key(KeyEvent::release(Key::Shift(Side::Left)));
        assert_eq!(engine.mode(), Mode::English);
        assert!(!engine.wants_key(KeyEvent::press(Key::Char('a'))));

        engine.set_mode(Mode::Smart);
        press(&mut engine, "su3");
        // Not consumed, but the composition has to be committed before the app gets the key.
        assert!(engine.wants_key(KeyEvent::press(Key::Char('='))));
        assert_eq!(engine.preedit(), "ㄋㄧˇ");
        assert_eq!(engine.commit_text(), None);
    }

    #[test]
    fn reset_discards_composition_but_keeps_mode() {
        let mut engine = Engine::new();
        tap_shift(&mut engine, Side::Left);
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
        tap_shift(&mut engine, Side::Left);
        assert_eq!(engine.mode(), Mode::English);
        tap_shift(&mut engine, Side::Right);
        assert_eq!(engine.mode(), Mode::Smart);
    }

    #[test]
    fn shift_used_as_modifier_does_not_toggle() {
        let mut engine = Engine::new();
        engine.process_key(KeyEvent::press(Key::Shift(Side::Left)));
        engine.process_key(KeyEvent::press(Key::Char('A')).with_modifiers(Modifiers::SHIFT));
        engine.process_key(KeyEvent::release(Key::Shift(Side::Left)));
        assert_eq!(engine.mode(), Mode::Smart);
    }

    #[test]
    fn shift_with_shortcut_modifier_does_not_toggle() {
        let mut engine = Engine::new();
        let shift = Key::Shift(Side::Left);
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
        let shift = Key::Shift(Side::Left);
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
        let shift = Key::Shift(Side::Left);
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
        let shift = Key::Shift(Side::Left);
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
        tap_shift(&mut engine, Side::Right);
        assert_eq!(engine.mode(), Mode::Smart);
        tap_shift(&mut engine, Side::Left);
        assert_eq!(engine.mode(), Mode::English);

        engine.set_shift_toggle(ShiftToggle::Off);
        tap_shift(&mut engine, Side::Left);
        assert_eq!(engine.mode(), Mode::English);
    }

    /// ㄊㄚ, completed with the Space key (first tone).
    fn type_ta(engine: &mut Engine) {
        press(engine, "w8");
        engine.process_key(KeyEvent::press(Key::Space));
    }

    fn homophones() -> Engine {
        let mut builder = crate::dict::Builder::new();
        builder
            .add_source(
                "他	ㄊㄚ	80
她	ㄊㄚ	60
它	ㄊㄚ	20
",
            )
            .unwrap();
        let dictionary = Dictionary::from_bytes(builder.build().unwrap()).unwrap();
        let mut engine = Engine::new();
        engine.set_dictionary(Some(Arc::new(dictionary)));
        engine
    }

    #[test]
    fn choose_candidate_picks_on_the_open_page() {
        let mut engine = homophones();
        assert!(!engine.choose_candidate(0));
        assert_eq!(engine.candidates(), None);

        type_ta(&mut engine);
        engine.process_key(KeyEvent::press(Key::Down));
        assert_eq!(
            engine.candidates(),
            Some(CandidatePage {
                texts: vec!["他", "她", "它"],
                labels: vec!['1', '2', '3'],
                highlighted: Some(0),
                page: 0,
                page_count: 1,
            })
        );
        for bad in [3, CANDIDATES_PER_PAGE, usize::MAX] {
            assert!(!engine.choose_candidate(bad));
            assert!(engine.candidates().is_some());
        }
        assert!(engine.choose_candidate(2));
        assert_eq!(engine.candidates(), None);
        assert_eq!((engine.preedit().as_str(), engine.cursor()), ("它", 1));
        assert_eq!(engine.commit_text(), None);
    }

    #[test]
    fn wants_key_leaves_the_candidate_list_alone() {
        let mut engine = homophones();
        type_ta(&mut engine);
        engine.process_key(KeyEvent::press(Key::Down));
        assert!(engine.wants_key(KeyEvent::press(Key::Char('2'))));
        assert!(engine.wants_key(KeyEvent::press(Key::Char('a'))));
        assert!(
            !engine.wants_key(KeyEvent::press(Key::Char('c')).with_modifiers(Modifiers::CONTROL))
        );
        assert_eq!(engine.candidates().and_then(|p| p.highlighted), Some(0));
        assert_eq!(engine.preedit(), "他");
    }

    #[test]
    fn flush_and_reset_close_the_candidate_list() {
        let mut engine = homophones();
        type_ta(&mut engine);
        engine.process_key(KeyEvent::press(Key::Down));
        assert!(engine.flush());
        assert_eq!(engine.commit_text(), Some("他"));
        assert_eq!(engine.candidates(), None);

        type_ta(&mut engine);
        engine.process_key(KeyEvent::press(Key::Down));
        engine.reset();
        assert_eq!(engine.candidates(), None);
        assert_eq!(engine.cursor(), 0);
    }

    #[test]
    fn mode_switch_keeps_composition() {
        let mut engine = Engine::new();
        press(&mut engine, "su");
        tap_shift(&mut engine, Side::Left);
        assert_eq!(engine.commit_text(), None);
        press(&mut engine, "ok");
        assert_eq!(engine.preedit(), "suok");
    }

    #[test]
    fn preedit_with_cursor_matches_separate_calls() {
        let mut engine = homophones();
        assert_eq!(engine.preedit_with_cursor(), (String::new(), 0));

        type_ta(&mut engine);
        type_ta(&mut engine);
        assert_eq!(
            engine.preedit_with_cursor(),
            (engine.preedit(), engine.cursor())
        );

        engine.process_key(KeyEvent::press(Key::Left));
        press(&mut engine, "su");
        assert_eq!(
            engine.preedit_with_cursor(),
            (engine.preedit(), engine.cursor())
        );
    }

    #[test]
    fn the_width_follows_the_setting_only_when_it_changes() {
        let toggle = KeyEvent::press(Key::Char('.')).with_modifiers(Modifiers::CONTROL);
        let mut engine = Engine::new();
        engine.set_punctuation_toggle_key(Hotkey::parse("ctrl+."));
        assert!(engine.full_width_punctuation());
        assert!(engine.wants_key(toggle));
        assert!(engine.full_width_punctuation());
        assert!(engine.process_key(toggle));
        assert!(!engine.full_width_punctuation());
        // Settings applied again unchanged keep the width the key chose
        engine.set_chinese_punctuation(true);
        assert!(!engine.full_width_punctuation());
        engine.set_chinese_punctuation(false);
        assert!(!engine.full_width_punctuation());
        engine.process_key(toggle);
        engine.set_chinese_punctuation(false);
        assert!(engine.full_width_punctuation());
        engine.set_chinese_punctuation(true);
        assert!(engine.full_width_punctuation());
        engine.set_full_width_punctuation(false);
        assert!(!engine.full_width_punctuation());
        // English mode leaves the key to the application
        engine.set_mode(Mode::English);
        assert!(!engine.process_key(toggle));
        assert!(!engine.full_width_punctuation());
    }

    #[test]
    fn editing_and_paging_keys_pass_through_when_idle() {
        let mut engine = homophones();
        for key in [Key::Delete, Key::Home, Key::End, Key::PageUp, Key::PageDown] {
            assert!(!engine.process_key(KeyEvent::press(key)), "{key:?}");
            assert!(!engine.is_composing());
            assert_eq!(engine.commit_text(), None);
        }
        type_ta(&mut engine);
        for key in [Key::PageUp, Key::PageDown] {
            assert!(engine.process_key(KeyEvent::press(key)), "{key:?}");
            assert_eq!(engine.candidates(), None);
        }
    }
}
