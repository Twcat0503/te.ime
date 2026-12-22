//! The keys each action of the input method answers to, as settings write them
//! (docs/adr/0035-keymap-actions-and-presets.md decision 4), and where a key may be bound
//! (decision 5).

use crate::engine::CANDIDATES_PER_PAGE;
use crate::key::{HOTKEY_MODIFIERS, Hotkey, HotkeyKey, Key, KeyEvent, Modifiers, Side, us_key};
use crate::settings::Platform;

/// A key as bindings name it: a character key by its unshifted US character, or a named key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BindKey {
    Char(char),
    Space,
    Enter,
    Tab,
    Escape,
    Backspace,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    Left,
    Right,
    Up,
    Down,
    /// F1 to F24.
    Function(u8),
}

/// A modifier key pressed and released with no other key in between.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapKey {
    /// Either Shift.
    Shift,
    ShiftLeft,
    ShiftRight,
    ControlLeft,
    ControlRight,
}

/// One key of a binding (`ctrl+shift+period`, `pagedown`, `tap:shift_l`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyTrigger {
    Press { key: BindKey, modifiers: Modifiers },
    Tap(TapKey),
}

/// Where an action's keys are compared (decision 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Context {
    /// Every key in Smart mode, composing or not.
    Global,
    /// While there is a composition and no candidate list.
    Composing,
    /// While the candidate list is open.
    Candidates,
}

const FUNCTION_KEYS: std::ops::RangeInclusive<u8> = 1..=24;

/// The unshifted symbol keys, written by name so that `,` never reads as the list separator
/// and `#` never as the start of a settings file comment.
pub(crate) const SYMBOL_NAMES: [(char, &str); 11] = [
    (',', "comma"),
    ('.', "period"),
    ('/', "slash"),
    (';', "semicolon"),
    ('\'', "quote"),
    ('[', "lbracket"),
    (']', "rbracket"),
    ('\\', "backslash"),
    ('`', "grave"),
    ('-', "minus"),
    ('=', "equal"),
];

/// Named keys as written, then the other spellings read as them.
const NAMED_KEYS: [(BindKey, &str); 15] = [
    (BindKey::Space, "space"),
    (BindKey::Enter, "enter"),
    (BindKey::Tab, "tab"),
    (BindKey::Escape, "escape"),
    (BindKey::Backspace, "backspace"),
    (BindKey::Delete, "delete"),
    (BindKey::Insert, "insert"),
    (BindKey::Home, "home"),
    (BindKey::End, "end"),
    (BindKey::PageUp, "pageup"),
    (BindKey::PageDown, "pagedown"),
    (BindKey::Left, "left"),
    (BindKey::Right, "right"),
    (BindKey::Up, "up"),
    (BindKey::Down, "down"),
];
const KEY_ALIASES: [(BindKey, &str); 5] = [
    (BindKey::Escape, "esc"),
    (BindKey::Delete, "del"),
    (BindKey::PageUp, "pgup"),
    (BindKey::PageDown, "pgdn"),
    (BindKey::Enter, "return"),
];

const TAP_NAMES: [(TapKey, &str); 5] = [
    (TapKey::Shift, "shift"),
    (TapKey::ShiftLeft, "shift_l"),
    (TapKey::ShiftRight, "shift_r"),
    (TapKey::ControlLeft, "ctrl_l"),
    (TapKey::ControlRight, "ctrl_r"),
];

const MODIFIER_ORDER: [(Modifiers, &str); 4] = [
    (Modifiers::CONTROL, "ctrl"),
    (Modifiers::ALT, "alt"),
    (Modifiers::SHIFT, "shift"),
    (Modifiers::SUPER, "super"),
];

impl BindKey {
    fn named(name: &str) -> Option<Self> {
        let named = NAMED_KEYS.iter().chain(&KEY_ALIASES);
        if let Some((key, _)) = named.into_iter().find(|(_, n)| *n == name) {
            return Some(*key);
        }
        if let Some((c, _)) = SYMBOL_NAMES.iter().find(|(_, n)| *n == name) {
            return Some(BindKey::Char(*c));
        }
        let number = name.strip_prefix('f')?.parse::<u8>().ok()?;
        FUNCTION_KEYS
            .contains(&number)
            .then_some(BindKey::Function(number))
    }

    fn to_text(self) -> String {
        match self {
            BindKey::Char(c) => SYMBOL_NAMES
                .iter()
                .find(|(symbol, _)| *symbol == c)
                .map_or_else(|| c.to_string(), |(_, name)| (*name).to_owned()),
            BindKey::Function(n) => format!("f{n}"),
            named => NAMED_KEYS
                .iter()
                .find(|(key, _)| *key == named)
                .map(|(_, name)| (*name).to_owned())
                .unwrap_or_default(),
        }
    }

    fn key(self) -> Key {
        match self {
            BindKey::Char(c) => Key::Char(c),
            BindKey::Space => Key::Space,
            BindKey::Enter => Key::Enter,
            BindKey::Tab => Key::Tab,
            BindKey::Escape => Key::Escape,
            BindKey::Backspace => Key::Backspace,
            BindKey::Delete => Key::Delete,
            BindKey::Insert => Key::Insert,
            BindKey::Home => Key::Home,
            BindKey::End => Key::End,
            BindKey::PageUp => Key::PageUp,
            BindKey::PageDown => Key::PageDown,
            BindKey::Left => Key::Left,
            BindKey::Right => Key::Right,
            BindKey::Up => Key::Up,
            BindKey::Down => Key::Down,
            BindKey::Function(n) => Key::Function(n),
        }
    }

    /// The key of `event` as bindings name it, with the Shift its character took added to
    /// `modifiers`; `None` for keys no binding names.
    fn of(event: KeyEvent, modifiers: &mut Modifiers) -> Option<Self> {
        Some(match event.key {
            Key::Char(c) if c.is_ascii_alphabetic() => BindKey::Char(c.to_ascii_lowercase()),
            Key::Char(c) if c.is_ascii_graphic() => {
                let (base, shifted) = us_key(c);
                if shifted {
                    *modifiers = *modifiers | Modifiers::SHIFT;
                }
                BindKey::Char(base)
            }
            Key::Space => BindKey::Space,
            Key::Enter => BindKey::Enter,
            Key::Tab => BindKey::Tab,
            Key::Escape => BindKey::Escape,
            Key::Backspace => BindKey::Backspace,
            Key::Delete => BindKey::Delete,
            Key::Home => BindKey::Home,
            Key::End => BindKey::End,
            Key::PageUp => BindKey::PageUp,
            Key::PageDown => BindKey::PageDown,
            Key::Left => BindKey::Left,
            Key::Right => BindKey::Right,
            Key::Up => BindKey::Up,
            Key::Down => BindKey::Down,
            Key::Insert => BindKey::Insert,
            Key::Function(n) if FUNCTION_KEYS.contains(&n) => BindKey::Function(n),
            _ => return None,
        })
    }
}

impl TapKey {
    /// Whether a lone press and release of `key` is this tap.
    fn accepts(self, key: Key) -> bool {
        matches!(
            (self, key),
            (TapKey::Shift, Key::Shift(_))
                | (TapKey::ShiftLeft, Key::Shift(Side::Left))
                | (TapKey::ShiftRight, Key::Shift(Side::Right))
                | (TapKey::ControlLeft, Key::Control(Side::Left))
                | (TapKey::ControlRight, Key::Control(Side::Right))
        )
    }
}

/// The legacy `punctuation_toggle_key` (docs/adr/0034-punctuation-width.md) as a binding.
impl From<Hotkey> for KeyTrigger {
    fn from(hotkey: Hotkey) -> Self {
        let key = match hotkey.key {
            HotkeyKey::Space => BindKey::Space,
            HotkeyKey::Char(c) => BindKey::Char(c),
        };
        KeyTrigger::Press {
            key,
            modifiers: hotkey.modifiers,
        }
    }
}

impl KeyTrigger {
    /// One key as settings write it, any case: `tap:` and a modifier key, or modifiers
    /// (`ctrl`/`control`, `alt`/`option`, `shift`, `super`/`win`/`cmd`/`command`) joined by `+`
    /// to a named key, `f1`–`f24`, a symbol key's name, a letter or digit, or a printable symbol
    /// (a shifted one takes Shift: `ctrl+>` is `ctrl+shift+period`). `None` for anything else.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim().to_ascii_lowercase();
        if let Some(name) = text.strip_prefix("tap:") {
            return TAP_NAMES
                .iter()
                .find(|(_, n)| *n == name.trim())
                .map(|(tap, _)| KeyTrigger::Tap(*tap));
        }
        let mut rest = text.as_str();
        let mut modifiers = Modifiers::NONE;
        while let Some((name, after)) = rest.split_once('+')
            && !after.is_empty()
        {
            let modifier = match name.trim() {
                "ctrl" | "control" => Modifiers::CONTROL,
                "alt" | "option" => Modifiers::ALT,
                "shift" => Modifiers::SHIFT,
                "super" | "win" | "cmd" | "command" => Modifiers::SUPER,
                _ => break,
            };
            modifiers = modifiers | modifier;
            rest = after;
        }
        let rest = rest.trim();
        let key = match BindKey::named(rest) {
            Some(key) => key,
            None => {
                let mut chars = rest.chars();
                let (Some(c), None) = (chars.next(), chars.next()) else {
                    return None;
                };
                if !c.is_ascii_graphic() {
                    return None;
                }
                let (base, shifted) = us_key(c);
                if shifted {
                    modifiers = modifiers | Modifiers::SHIFT;
                }
                BindKey::Char(base)
            }
        };
        Some(KeyTrigger::Press { key, modifiers })
    }

    /// As the settings file writes it: modifiers in the order `ctrl`, `alt`, `shift`, `super`,
    /// then the key, with symbol keys by name.
    pub fn to_text(self) -> String {
        match self {
            KeyTrigger::Tap(tap) => {
                let name = TAP_NAMES
                    .iter()
                    .find(|(t, _)| *t == tap)
                    .map_or("", |(_, name)| *name);
                format!("tap:{name}")
            }
            KeyTrigger::Press { key, modifiers } => {
                let mut parts: Vec<String> = MODIFIER_ORDER
                    .iter()
                    .filter(|(modifier, _)| modifiers.contains(*modifier))
                    .map(|(_, name)| (*name).to_owned())
                    .collect();
                parts.push(key.to_text());
                parts.join("+")
            }
        }
    }

    /// Whether `event` presses this key, whichever character the frontend reported for it.
    /// Caps Lock does not matter; releases and taps never match here, and neither do the keypad's
    /// characters, which always type themselves (its Enter is Enter).
    pub fn matches(self, event: KeyEvent) -> bool {
        let KeyTrigger::Press { key, modifiers } = self else {
            return false;
        };
        if event.released
            || (event.modifiers.contains(Modifiers::KEYPAD) && matches!(event.key, Key::Char(_)))
        {
            return false;
        }
        let mut pressed = Modifiers::from_bits_truncate(event.modifiers.bits() & HOTKEY_MODIFIERS);
        BindKey::of(event, &mut pressed) == Some(key) && pressed == modifiers
    }

    /// Whether a lone tap of `key` (pressed and released with nothing in between) is this.
    pub fn tapped_by(self, key: Key) -> bool {
        matches!(self, KeyTrigger::Tap(tap) if tap.accepts(key))
    }

    /// A press of this key as a frontend reports it; `None` for a tap.
    pub fn event(self) -> Option<KeyEvent> {
        match self {
            KeyTrigger::Press { key, modifiers } => {
                Some(KeyEvent::press(key.key()).with_modifiers(modifiers))
            }
            KeyTrigger::Tap(_) => None,
        }
    }

    /// Whether one key press or tap is both: equal, or a tap of either Shift and of one side.
    pub fn overlaps(self, other: KeyTrigger) -> bool {
        let one_side = |tap: TapKey| matches!(tap, TapKey::ShiftLeft | TapKey::ShiftRight);
        self == other
            || matches!(
                (self, other),
                (KeyTrigger::Tap(TapKey::Shift), KeyTrigger::Tap(side))
                    | (KeyTrigger::Tap(side), KeyTrigger::Tap(TapKey::Shift)) if one_side(side)
            )
    }

    /// What is left of this key when another action takes `taken`: a tap of either Shift keeps
    /// the other side.
    pub fn without(self, taken: KeyTrigger) -> Option<KeyTrigger> {
        match (self, taken) {
            (KeyTrigger::Tap(TapKey::Shift), KeyTrigger::Tap(TapKey::ShiftLeft)) => {
                Some(KeyTrigger::Tap(TapKey::ShiftRight))
            }
            (KeyTrigger::Tap(TapKey::Shift), KeyTrigger::Tap(TapKey::ShiftRight)) => {
                Some(KeyTrigger::Tap(TapKey::ShiftLeft))
            }
            _ => (!self.overlaps(taken)).then_some(self),
        }
    }

    /// How settings windows show the key: `Ctrl＋Shift＋.` on Windows (`Win` for Super) and
    /// Linux (`Super`), `⌃⇧.` on macOS, a tap as `單按左 Shift`
    /// (docs/adr/0036-settings-tabs-and-shortcut-recording.md decision 2).
    pub fn label(self, platform: Platform) -> String {
        let mac = platform == Platform::MacOs;
        let (key, modifiers) = match self {
            KeyTrigger::Tap(tap) => {
                let control = if mac { "Control" } else { "Ctrl" };
                return match tap {
                    TapKey::Shift => "單按 Shift".to_owned(),
                    TapKey::ShiftLeft => "單按左 Shift".to_owned(),
                    TapKey::ShiftRight => "單按右 Shift".to_owned(),
                    TapKey::ControlLeft => format!("單按左 {control}"),
                    TapKey::ControlRight => format!("單按右 {control}"),
                };
            }
            KeyTrigger::Press { key, modifiers } => (key, modifiers),
        };
        let names: [&str; 4] = match platform {
            Platform::MacOs => ["⌃", "⌥", "⇧", "⌘"],
            Platform::Windows => ["Ctrl", "Alt", "Shift", "Win"],
            Platform::Linux => ["Ctrl", "Alt", "Shift", "Super"],
        };
        let mut parts: Vec<String> = MODIFIER_ORDER
            .iter()
            .zip(names)
            .filter(|((modifier, _), _)| modifiers.contains(*modifier))
            .map(|(_, name)| name.to_owned())
            .collect();
        parts.push(match key {
            BindKey::Char(c) => c.to_ascii_uppercase().to_string(),
            BindKey::Function(n) => format!("F{n}"),
            BindKey::Space => "Space".to_owned(),
            BindKey::Enter => if mac { "↩" } else { "Enter" }.to_owned(),
            BindKey::Tab => if mac { "⇥" } else { "Tab" }.to_owned(),
            BindKey::Escape => if mac { "⎋" } else { "Esc" }.to_owned(),
            BindKey::Backspace => if mac { "⌫" } else { "Backspace" }.to_owned(),
            BindKey::Delete => if mac { "⌦" } else { "Delete" }.to_owned(),
            BindKey::Insert => "Insert".to_owned(),
            BindKey::Home => if mac { "↖" } else { "Home" }.to_owned(),
            BindKey::End => if mac { "↘" } else { "End" }.to_owned(),
            BindKey::PageUp => if mac { "⇞" } else { "PageUp" }.to_owned(),
            BindKey::PageDown => if mac { "⇟" } else { "PageDown" }.to_owned(),
            BindKey::Left => "←".to_owned(),
            BindKey::Right => "→".to_owned(),
            BindKey::Up => "↑".to_owned(),
            BindKey::Down => "↓".to_owned(),
        });
        parts.join(if mac { "" } else { "＋" })
    }

    /// Whether this key may be bound to an action of `context` (decision 5): global keys never
    /// take a key applications need alone, and composing keys never take a key that types.
    pub fn allowed_in(self, context: Context) -> bool {
        let (key, modifiers) = match self {
            KeyTrigger::Tap(_) => return context == Context::Global,
            KeyTrigger::Press { key, modifiers } => (key, modifiers),
        };
        let shortcut = modifiers.has_shortcut_modifier();
        let types = matches!(key, BindKey::Char(_) | BindKey::Space);
        match context {
            Context::Global => {
                shortcut
                    || matches!(key, BindKey::Function(_))
                    || (modifiers == Modifiers::SHIFT && !matches!(key, BindKey::Char(_)))
            }
            Context::Composing => shortcut || !types,
            Context::Candidates => true,
        }
    }
}

/// The keys of one action as settings write them: separated by commas, `none` or nothing for
/// no key. A comma key is written `comma`; `ctrl+,` is still read when a comma follows it.
/// `None` when any key cannot be read. Repeats are dropped.
pub fn parse_list(text: &str) -> Option<Vec<KeyTrigger>> {
    let text = text.trim();
    if text.is_empty() || text.eq_ignore_ascii_case("none") {
        return Some(Vec::new());
    }
    let mut keys: Vec<KeyTrigger> = Vec::new();
    let mut items = text.split(',');
    while let Some(item) = items.next() {
        let key = if item.trim_end().ends_with('+') {
            // `ctrl+,` split at its own comma: the next item is the empty rest.
            let rest = items.next()?;
            if !rest.trim().is_empty() {
                return None;
            }
            KeyTrigger::parse(&format!("{},", item.trim()))?
        } else {
            KeyTrigger::parse(item)?
        };
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    Some(keys)
}

/// What a key can be bound to (decision 3), in the order of [`ACTIONS`]. Typing keys (Zhuyin,
/// symbols, digits, Space as the first tone) belong to the keyboard layout instead
/// (docs/adr/0037-zhuyin-layouts-and-punctuation-maps.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    ToggleMode,
    TogglePunctuation,
    ToggleCodeMode,
    ToggleGameMode,
    /// Takes the key only while a phrase is marked; otherwise the key goes on to [`Action::Commit`].
    AddPhrase,
    Commit,
    CommitRaw,
    Cancel,
    Backspace,
    Delete,
    Home,
    End,
    Left,
    Right,
    MarkLeft,
    MarkRight,
    OpenCandidates,
    /// Takes the key only while English at the cursor has a completion
    /// (docs/adr/0038-english-word-selection.md decision 3).
    AcceptCompletion,
    CandidateNext,
    CandidatePrevious,
    CandidateFirst,
    CandidateLast,
    CandidatePageNext,
    CandidatePagePrevious,
    CandidateChoose,
    CandidateClose,
    CandidateForget,
}

const ACTION_COUNT: usize = 27;

struct Entry {
    action: Action,
    /// The setting's name.
    name: &'static str,
    context: Context,
    /// The keys of [`Preset::Pc`]; the global actions take theirs from `shift_toggle` and
    /// `punctuation_toggle_key`.
    keys: &'static [&'static str],
    /// What the action does, for the settings file and settings windows.
    label: &'static str,
}

/// Every action, where one key is bound to several of a context the first usable one wins
/// (docs/adr/0039-keymap-default-preset-and-shift.md decision 3).
#[rustfmt::skip]
const ACTIONS: [Entry; ACTION_COUNT] = [
    Entry { action: Action::ToggleMode, name: "key.global.toggle_mode", context: Context::Global, keys: &[], label: "切換中英" },
    Entry { action: Action::TogglePunctuation, name: "key.global.toggle_punctuation", context: Context::Global, keys: &[], label: "切換全形／半形" },
    Entry { action: Action::ToggleCodeMode, name: "key.global.toggle_code_mode", context: Context::Global, keys: &[], label: "切換 Code 模式" },
    Entry { action: Action::ToggleGameMode, name: "key.global.toggle_game_mode", context: Context::Global, keys: &[], label: "切換遊戲模式" },
    // Before Commit: while a phrase is marked, the same Enter adds it.
    Entry { action: Action::AddPhrase, name: "key.comp.add_phrase", context: Context::Composing, keys: &["enter"], label: "加入自訂詞" },
    Entry { action: Action::Commit, name: "key.comp.commit", context: Context::Composing, keys: &["enter"], label: "送出" },
    Entry { action: Action::CommitRaw, name: "key.comp.commit_raw", context: Context::Composing, keys: &["ctrl+shift+enter"], label: "送出原始按鍵" },
    Entry { action: Action::Cancel, name: "key.comp.cancel", context: Context::Composing, keys: &["escape"], label: "清除標記或組字" },
    Entry { action: Action::Backspace, name: "key.comp.backspace", context: Context::Composing, keys: &["backspace"], label: "刪除前一個字" },
    Entry { action: Action::Delete, name: "key.comp.delete", context: Context::Composing, keys: &["delete"], label: "刪除後一個字" },
    Entry { action: Action::Home, name: "key.comp.home", context: Context::Composing, keys: &["home"], label: "游標到開頭" },
    Entry { action: Action::End, name: "key.comp.end", context: Context::Composing, keys: &["end"], label: "游標到結尾" },
    Entry { action: Action::Left, name: "key.comp.left", context: Context::Composing, keys: &["left"], label: "游標左移" },
    Entry { action: Action::Right, name: "key.comp.right", context: Context::Composing, keys: &["right"], label: "游標右移" },
    Entry { action: Action::MarkLeft, name: "key.comp.mark_left", context: Context::Composing, keys: &["shift+left"], label: "往左標記" },
    Entry { action: Action::MarkRight, name: "key.comp.mark_right", context: Context::Composing, keys: &["shift+right"], label: "往右標記" },
    Entry { action: Action::OpenCandidates, name: "key.comp.open_candidates", context: Context::Composing, keys: &["down"], label: "開啟候選窗" },
    Entry { action: Action::AcceptCompletion, name: "key.comp.accept_completion", context: Context::Composing, keys: &["tab"], label: "接受補全" },
    Entry { action: Action::CandidateNext, name: "key.cand.next", context: Context::Candidates, keys: &["down", "right"], label: "下一個候選" },
    Entry { action: Action::CandidatePrevious, name: "key.cand.prev", context: Context::Candidates, keys: &["up", "left"], label: "上一個候選" },
    Entry { action: Action::CandidateFirst, name: "key.cand.first", context: Context::Candidates, keys: &["home"], label: "第一個候選" },
    Entry { action: Action::CandidateLast, name: "key.cand.last", context: Context::Candidates, keys: &["end"], label: "最後一個候選" },
    Entry { action: Action::CandidatePageNext, name: "key.cand.page_next", context: Context::Candidates, keys: &["space", "pagedown"], label: "下一頁" },
    Entry { action: Action::CandidatePagePrevious, name: "key.cand.page_prev", context: Context::Candidates, keys: &["shift+space", "pageup"], label: "上一頁" },
    Entry { action: Action::CandidateChoose, name: "key.cand.commit", context: Context::Candidates, keys: &["enter"], label: "選擇反白的候選" },
    Entry { action: Action::CandidateClose, name: "key.cand.cancel", context: Context::Candidates, keys: &["escape", "backspace", "delete"], label: "關閉候選窗" },
    Entry { action: Action::CandidateForget, name: "key.cand.forget", context: Context::Candidates, keys: &["shift+delete"], label: "忘掉反白的詞" },
];

impl Action {
    pub const ALL: [Action; ACTION_COUNT] = {
        let mut all = [Action::ToggleMode; ACTION_COUNT];
        let mut i = 0;
        while i < ACTION_COUNT {
            all[i] = ACTIONS[i].action;
            i += 1;
        }
        all
    };

    fn entry(self) -> &'static Entry {
        &ACTIONS[self as usize]
    }

    /// The setting's name, e.g. `key.cand.page_next`.
    pub fn name(self) -> &'static str {
        self.entry().name
    }

    /// The action of a setting's name, any case.
    pub fn named(name: &str) -> Option<Self> {
        ACTIONS
            .iter()
            .find(|entry| entry.name.eq_ignore_ascii_case(name))
            .map(|entry| entry.action)
    }

    pub fn context(self) -> Context {
        self.entry().context
    }

    /// What the action does, in the words of the settings windows.
    pub fn label(self) -> &'static str {
        self.entry().label
    }

    /// Without a key for these the composition or the list could not be left (decision 7).
    pub fn required(self) -> bool {
        matches!(
            self,
            Action::Commit
                | Action::Cancel
                | Action::Backspace
                | Action::CandidateChoose
                | Action::CandidateClose
        )
    }

    /// Whether these keys can be this action's: each one allowed in its context, and at least
    /// one for a required action (decisions 5 and 7).
    pub fn takes(self, keys: &[KeyTrigger]) -> bool {
        keys.iter().all(|key| key.allowed_in(self.context()))
            && !(self.required() && keys.is_empty())
    }

    /// The taps settings windows offer in a menu to an action whose context takes them, as
    /// recording may not get them when the framework or te.ime itself answers to them first.
    pub fn taps(self) -> Vec<KeyTrigger> {
        if self.context() != Context::Global {
            return Vec::new();
        }
        TapKey::ALL.into_iter().map(KeyTrigger::Tap).collect()
    }
}

/// The keys [`Preset::Mac`] adds after those of [`Preset::Pc`] for the same action: macOS text
/// fields take these Control keys for the arrows, Home, End, ⌫, ⌦ and Page Down (Apple Support
/// 102650; McBopomofo and vChewing take them while composing), and ⇧⌫ joins ⇧⌦ because Mac
/// keyboards label Backspace "delete" (docs/adr/0040-mac-keyboard-preset.md decision 2).
const MAC_KEYS: [(Action, &[&str]); 14] = [
    (Action::Backspace, &["ctrl+h"]),
    (Action::Delete, &["ctrl+d"]),
    (Action::Home, &["ctrl+a"]),
    (Action::End, &["ctrl+e"]),
    (Action::Left, &["ctrl+b"]),
    (Action::Right, &["ctrl+f"]),
    (Action::OpenCandidates, &["ctrl+n"]),
    (Action::CandidateNext, &["ctrl+n", "ctrl+f"]),
    (Action::CandidatePrevious, &["ctrl+p", "ctrl+b"]),
    (Action::CandidateFirst, &["ctrl+a"]),
    (Action::CandidateLast, &["ctrl+e"]),
    (Action::CandidatePageNext, &["ctrl+v"]),
    (Action::CandidateClose, &["ctrl+h", "ctrl+d"]),
    (Action::CandidateForget, &["shift+backspace"]),
];

/// Built-in keys the `key.*` settings go over
/// (docs/adr/0039-keymap-default-preset-and-shift.md decision 1,
/// docs/adr/0040-mac-keyboard-preset.md decision 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Preset {
    /// The keys of a PC keyboard, which te.ime has always had.
    #[default]
    Pc,
    /// Every key of [`Preset::Pc`] and the Control keys of macOS text fields.
    Mac,
}

impl Preset {
    pub const ALL: [Preset; 2] = [Preset::Pc, Preset::Mac];

    pub fn name(self) -> &'static str {
        match self {
            Preset::Pc => "pc",
            Preset::Mac => "mac",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|preset| preset.name().eq_ignore_ascii_case(name.trim()))
    }

    /// What settings windows call it.
    pub fn label(self) -> &'static str {
        match self {
            Preset::Pc => "PC",
            Preset::Mac => "Mac",
        }
    }

    /// The keys of `action`: the table's, then for [`Preset::Mac`] the ones of [`MAC_KEYS`].
    fn keys(self, action: Action) -> Vec<KeyTrigger> {
        let extra: &[&str] = match self {
            Preset::Pc => &[],
            Preset::Mac => MAC_KEYS
                .iter()
                .find(|(mac_action, _)| *mac_action == action)
                .map_or(&[], |(_, keys)| *keys),
        };
        action
            .entry()
            .keys
            .iter()
            .chain(extra)
            .map(|key| KeyTrigger::parse(key).expect("preset keys parse"))
            .collect()
    }
}

/// The keys the settings give actions in place of the preset's: the `key.*` lines.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bindings([Option<Vec<KeyTrigger>>; ACTION_COUNT]);

impl Bindings {
    pub fn get(&self, action: Action) -> Option<&[KeyTrigger]> {
        self.0[action as usize].as_deref()
    }

    pub fn set(&mut self, action: Action, keys: Vec<KeyTrigger>) {
        self.0[action as usize] = Some(keys);
    }

    /// Back to the preset's keys.
    pub fn clear(&mut self, action: Action) {
        self.0[action as usize] = None;
    }
}

/// The keys of every action. A named key held with Shift alone also presses the action bound
/// to the key without Shift, unless an action of the same context takes it with Shift: so
/// Shift+Enter still commits while Shift+Left marks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keymap {
    keys: [Vec<KeyTrigger>; ACTION_COUNT],
}

impl Keymap {
    /// The keys of `preset`, with the given keys for the two global actions.
    pub fn preset(
        preset: Preset,
        toggle_mode: Vec<KeyTrigger>,
        toggle_punctuation: Vec<KeyTrigger>,
    ) -> Self {
        let mut keymap = Self {
            keys: Action::ALL.map(|action| preset.keys(action)),
        };
        keymap.set(Action::ToggleMode, toggle_mode);
        keymap.set(Action::TogglePunctuation, toggle_punctuation);
        keymap
    }

    pub fn keys(&self, action: Action) -> &[KeyTrigger] {
        &self.keys[action as usize]
    }

    pub fn set(&mut self, action: Action, keys: Vec<KeyTrigger>) {
        self.keys[action as usize] = keys;
    }

    /// The first action of `context` in table order that `event` presses and `usable` accepts.
    pub fn find(
        &self,
        context: Context,
        event: KeyEvent,
        usable: impl Fn(Action) -> bool,
    ) -> Option<Action> {
        self.find_key(context, event, usable)
            .map(|(action, _)| action)
    }

    /// [`Keymap::find`] with the key of the action that `event` pressed.
    pub fn find_key(
        &self,
        context: Context,
        event: KeyEvent,
        usable: impl Fn(Action) -> bool,
    ) -> Option<(Action, KeyTrigger)> {
        let in_context = |event: KeyEvent| {
            Action::ALL
                .into_iter()
                .filter(|action| action.context() == context)
                .find_map(|action| {
                    let key = *self.keys(action).iter().find(|key| key.matches(event))?;
                    usable(action).then_some((action, key))
                })
        };
        if let Some(found) = in_context(event) {
            return Some(found);
        }
        let held = event.modifiers.bits() & HOTKEY_MODIFIERS;
        let named = !matches!(event.key, Key::Char(_));
        if held != Modifiers::SHIFT.bits() || !named {
            return None;
        }
        let unshifted =
            Modifiers::from_bits_truncate(event.modifiers.bits() & !Modifiers::SHIFT.bits());
        in_context(event.with_modifiers(unshifted))
    }

    /// The first global action bound to a lone tap of `key` that `usable` accepts.
    pub fn find_tap(&self, key: Key, usable: impl Fn(Action) -> bool) -> Option<Action> {
        Action::ALL.into_iter().find(|&action| {
            action.context() == Context::Global
                && self
                    .keys(action)
                    .iter()
                    .any(|trigger| trigger.tapped_by(key))
                && usable(action)
        })
    }
}

/// The keys that choose the candidates of the open page, one each, so a page holds as many
/// candidates as there are keys (docs/adr/0035-keymap-actions-and-presets.md decision 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectKeys {
    /// ASCII digits and lowercase letters, no repeats; `len` of them are used.
    keys: [u8; CANDIDATES_PER_PAGE],
    len: u8,
}

impl Default for SelectKeys {
    fn default() -> Self {
        Self {
            keys: *b"123456789",
            len: CANDIDATES_PER_PAGE as u8,
        }
    }
}

impl SelectKeys {
    /// 1 to [`CANDIDATES_PER_PAGE`] different letters or digits written together, any case:
    /// `asdfghjkl`. `None` for anything else.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        if text.is_empty() || text.len() > CANDIDATES_PER_PAGE {
            return None;
        }
        let mut keys = [0; CANDIDATES_PER_PAGE];
        for (i, byte) in text.bytes().enumerate() {
            let key = byte.to_ascii_lowercase();
            if !key.is_ascii_alphanumeric() || keys[..i].contains(&key) {
                return None;
            }
            keys[i] = key;
        }
        Some(Self {
            keys,
            len: text.len() as u8,
        })
    }

    /// How many candidates a page holds.
    pub fn page_size(self) -> usize {
        usize::from(self.len)
    }

    pub fn to_text(self) -> String {
        self.keys[..self.page_size()]
            .iter()
            .map(|&key| char::from(key))
            .collect()
    }

    /// The key that chooses candidate `index` of a page.
    pub fn label(self, index: usize) -> Option<char> {
        self.keys[..self.page_size()]
            .get(index)
            .map(|&key| char::from(key))
    }

    /// Which candidate of a page `c` chooses; a letter in either case, as Caps Lock may report
    /// it.
    pub fn index_of(self, c: char) -> Option<usize> {
        let c = u8::try_from(c).ok()?.to_ascii_lowercase();
        self.keys[..self.page_size()]
            .iter()
            .position(|&key| key == c)
    }
}

/// `keys` as settings windows show them, joined by `、`; `無` for no key.
pub fn list_label(keys: &[KeyTrigger], platform: Platform) -> String {
    if keys.is_empty() {
        return "無".to_owned();
    }
    keys.iter()
        .map(|key| key.label(platform))
        .collect::<Vec<_>>()
        .join("、")
}

/// `keys` as [`parse_list`] reads them back; `none` for no key.
pub fn list_to_text(keys: &[KeyTrigger]) -> String {
    if keys.is_empty() {
        return "none".to_owned();
    }
    keys.iter()
        .map(|key| key.to_text())
        .collect::<Vec<_>>()
        .join(", ")
}

/// What a recording has so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recorded {
    /// No key yet, or only modifiers held.
    Waiting,
    Key(KeyTrigger),
    /// A key no binding can name: Caps Lock, Alt or Super alone, a keypad character.
    Unnamed,
}

/// Turns the key events of one recording into the key typing reports
/// (docs/adr/0036-settings-tabs-and-shortcut-recording.md decision 3): the first key pressed,
/// with the modifiers held, or a modifier key pressed and released with no other key between.
#[derive(Debug, Clone, Copy, Default)]
pub struct Recorder {
    /// The modifier key held with no other key so far.
    lone: Option<Key>,
}

impl Recorder {
    pub fn feed(&mut self, event: KeyEvent) -> Recorded {
        if let Some(own) = modifier_flag(event.key) {
            if event.released {
                return match self.lone.take() {
                    Some(key) if key == event.key => TapKey::of(key)
                        .map_or(Recorded::Unnamed, |tap| Recorded::Key(KeyTrigger::Tap(tap))),
                    _ => Recorded::Waiting,
                };
            }
            let others = event.modifiers.bits() & HOTKEY_MODIFIERS & !own.bits();
            self.lone = match self.lone {
                // A held key repeats.
                Some(key) if key == event.key => Some(key),
                None if others == 0 => Some(event.key),
                _ => None,
            };
            return Recorded::Waiting;
        }
        if event.released {
            return Recorded::Waiting;
        }
        self.lone = None;
        if event.modifiers.contains(Modifiers::KEYPAD) && matches!(event.key, Key::Char(_)) {
            return Recorded::Unnamed;
        }
        let mut modifiers =
            Modifiers::from_bits_truncate(event.modifiers.bits() & HOTKEY_MODIFIERS);
        match BindKey::of(event, &mut modifiers) {
            Some(key) => Recorded::Key(KeyTrigger::Press { key, modifiers }),
            None => Recorded::Unnamed,
        }
    }
}

fn modifier_flag(key: Key) -> Option<Modifiers> {
    match key {
        Key::Shift(_) => Some(Modifiers::SHIFT),
        Key::Control(_) => Some(Modifiers::CONTROL),
        Key::Alt(_) => Some(Modifiers::ALT),
        Key::Super(_) => Some(Modifiers::SUPER),
        _ => None,
    }
}

impl TapKey {
    fn of(key: Key) -> Option<Self> {
        match key {
            Key::Shift(Side::Left) => Some(TapKey::ShiftLeft),
            Key::Shift(Side::Right) => Some(TapKey::ShiftRight),
            Key::Control(Side::Left) => Some(TapKey::ControlLeft),
            Key::Control(Side::Right) => Some(TapKey::ControlRight),
            _ => None,
        }
    }

    /// Every tap, for keys that recording cannot get, as when the framework takes them first.
    pub const ALL: [TapKey; 5] = [
        TapKey::Shift,
        TapKey::ShiftLeft,
        TapKey::ShiftRight,
        TapKey::ControlLeft,
        TapKey::ControlRight,
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(key: &str) -> Option<String> {
        KeyTrigger::parse(key).map(KeyTrigger::to_text)
    }

    fn press(key: Key, modifiers: Modifiers) -> KeyEvent {
        KeyEvent::press(key).with_modifiers(modifiers)
    }

    #[test]
    fn keys_read_and_write_in_one_form() {
        for (written, expected) in [
            ("ctrl+.", "ctrl+period"),
            ("Ctrl+>", "ctrl+shift+period"),
            ("control+shift+.", "ctrl+shift+period"),
            ("ctrl++", "ctrl+shift+equal"),
            ("shift+3", "shift+3"),
            ("#", "shift+3"),
            ("super+alt+ctrl+A", "ctrl+alt+super+a"),
            ("cmd+option+k", "alt+super+k"),
            ("shift+space", "shift+space"),
            ("PgDn", "pagedown"),
            ("esc", "escape"),
            ("F5", "f5"),
            ("f24", "f24"),
            ("comma", "comma"),
            ("ctrl+comma", "ctrl+comma"),
            ("minus", "minus"),
            ("=", "equal"),
            ("a", "a"),
            ("tap:Shift_L", "tap:shift_l"),
            ("tap:ctrl_r", "tap:ctrl_r"),
        ] {
            assert_eq!(text(written).as_deref(), Some(expected), "{written}");
            assert_eq!(text(expected).as_deref(), Some(expected), "{expected}");
        }
        for wrong in [
            "",
            "ctrl+",
            "ctrl+abc",
            "f0",
            "f25",
            "tap:alt_l",
            "tap:caps_lock",
            "hyper+a",
            "é",
        ] {
            assert_eq!(KeyTrigger::parse(wrong), None, "{wrong:?}");
        }
    }

    #[test]
    fn keys_match_whatever_character_the_frontend_reported() {
        let ctrl_shift_period = KeyTrigger::parse("ctrl+shift+period").unwrap();
        let both = Modifiers::CONTROL | Modifiers::SHIFT;
        // Windows and Linux report the shifted character, macOS the key's own
        assert!(ctrl_shift_period.matches(press(Key::Char('>'), both)));
        assert!(ctrl_shift_period.matches(press(Key::Char('.'), both)));
        assert!(!ctrl_shift_period.matches(press(Key::Char('.'), Modifiers::CONTROL)));
        let page = KeyTrigger::parse("pagedown").unwrap();
        assert!(page.matches(press(Key::PageDown, Modifiers::NONE)));
        assert!(page.matches(press(Key::PageDown, Modifiers::CAPS_LOCK)));
        assert!(!page.matches(press(Key::PageDown, Modifiers::SHIFT)));
        assert!(!page.matches(KeyEvent::release(Key::PageDown)));
        let shift_space = KeyTrigger::parse("shift+space").unwrap();
        assert!(shift_space.matches(press(Key::Space, Modifiers::SHIFT)));
        assert!(!shift_space.matches(press(Key::Space, Modifiers::NONE)));
        let a = KeyTrigger::parse("a").unwrap();
        assert!(a.matches(press(Key::Char('A'), Modifiers::CAPS_LOCK)));
        assert!(!a.matches(press(Key::Char('A'), Modifiers::SHIFT)));
        let digit = KeyTrigger::parse("1").unwrap();
        assert!(!digit.matches(press(Key::Char('1'), Modifiers::KEYPAD)));
        let enter = KeyTrigger::parse("enter").unwrap();
        assert!(enter.matches(press(Key::Enter, Modifiers::KEYPAD)));
        let f5 = KeyTrigger::parse("f5").unwrap();
        assert!(f5.matches(press(Key::Function(5), Modifiers::NONE)));
        assert!(!f5.matches(press(Key::Function(6), Modifiers::NONE)));
        assert!(
            KeyTrigger::parse("insert")
                .unwrap()
                .matches(press(Key::Insert, Modifiers::NONE))
        );
        // Frontends may send any number; only F1–F24 are keys
        assert!(!f5.matches(press(Key::Function(0), Modifiers::NONE)));
        assert!(
            !KeyTrigger::parse("tap:shift")
                .unwrap()
                .matches(press(Key::Space, Modifiers::NONE))
        );
    }

    #[test]
    fn taps_are_lone_modifier_keys() {
        let tap = |text: &str, key| KeyTrigger::parse(text).unwrap().tapped_by(key);
        assert!(tap("tap:shift", Key::Shift(Side::Left)));
        assert!(tap("tap:shift", Key::Shift(Side::Right)));
        assert!(tap("tap:shift_l", Key::Shift(Side::Left)));
        assert!(!tap("tap:shift_l", Key::Shift(Side::Right)));
        assert!(tap("tap:shift_r", Key::Shift(Side::Right)));
        assert!(tap("tap:ctrl_l", Key::Control(Side::Left)));
        assert!(!tap("tap:ctrl_l", Key::Control(Side::Right)));
        assert!(tap("tap:ctrl_r", Key::Control(Side::Right)));
        assert!(!tap("tap:ctrl_r", Key::Shift(Side::Right)));
        assert!(!tap("tap:shift", Key::Modifier));
        assert!(!tap("ctrl+a", Key::Control(Side::Left)));
        let keymap = Keymap::preset(
            Preset::Pc,
            vec![KeyTrigger::parse("tap:shift_r").unwrap()],
            vec![KeyTrigger::parse("tap:ctrl_r").unwrap()],
        );
        assert_eq!(
            keymap.find_tap(Key::Shift(Side::Right), |_| true),
            Some(Action::ToggleMode)
        );
        assert_eq!(keymap.find_tap(Key::Shift(Side::Left), |_| true), None);
        assert_eq!(
            keymap.find_tap(Key::Control(Side::Right), |_| true),
            Some(Action::TogglePunctuation)
        );
        assert_eq!(
            keymap.find_tap(Key::Control(Side::Right), |a| a
                != Action::TogglePunctuation),
            None
        );
    }

    #[test]
    fn select_keys_are_one_to_nine_letters_or_digits() {
        assert_eq!(SelectKeys::default().to_text(), "123456789");
        assert_eq!(SelectKeys::default().page_size(), CANDIDATES_PER_PAGE);
        let keys = SelectKeys::parse(" ASdf ").unwrap();
        assert_eq!((keys.to_text().as_str(), keys.page_size()), ("asdf", 4));
        assert_eq!((keys.label(1), keys.label(4)), (Some('s'), None));
        assert_eq!(keys.index_of('D'), Some(2));
        assert_eq!(keys.index_of('1'), None);
        assert_eq!(keys.index_of('意'), None);
        for bad in ["", "aa", "aA", "1234567890", "a-b", "a b", "ㄅ"] {
            assert_eq!(SelectKeys::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_legacy_toggle_key_is_a_binding() {
        for text in ["ctrl+.", "ctrl+shift+.", "shift+space", "alt+super+p"] {
            let hotkey = Hotkey::parse(text).unwrap();
            let trigger = KeyTrigger::from(hotkey);
            assert_eq!(KeyTrigger::parse(text), Some(trigger), "{text}");
        }
    }

    #[test]
    fn lists_are_separated_by_commas() {
        let keys = |text| parse_list(text).map(|keys| list_to_text(&keys));
        assert_eq!(keys("space, pagedown").as_deref(), Some("space, pagedown"));
        assert_eq!(keys("ctrl+,, Enter").as_deref(), Some("ctrl+comma, enter"));
        assert_eq!(keys("ctrl+,").as_deref(), Some("ctrl+comma"));
        assert_eq!(keys("down, right, down").as_deref(), Some("down, right"));
        assert_eq!(keys("none").as_deref(), Some("none"));
        assert_eq!(keys("").as_deref(), Some("none"));
        assert_eq!(keys("space, sideways"), None);
        assert_eq!(keys("ctrl+, enter"), None);
    }

    #[test]
    fn actions_have_settings_names_and_preset_keys_their_context_allows() {
        for preset in Preset::ALL {
            let keymap = Keymap::preset(preset, Vec::new(), Vec::new());
            for (i, action) in Action::ALL.into_iter().enumerate() {
                assert_eq!(action as usize, i, "{}", action.name());
                assert_eq!(Action::named(action.name()), Some(action));
                assert!(action.name().starts_with("key."));
                assert!(!action.label().is_empty());
                assert!(
                    action.takes(keymap.keys(action)),
                    "{} {}",
                    preset.name(),
                    action.name()
                );
            }
        }
        assert_eq!(
            Action::named("key.cand.PAGE_next"),
            Some(Action::CandidatePageNext)
        );
        assert_eq!(Action::named("cand.page_next"), None);
        assert_eq!(Action::named("key.cand.nope"), None);
    }

    #[test]
    fn presets_are_found_by_their_names() {
        assert_eq!(Preset::ALL, [Preset::Pc, Preset::Mac]);
        assert_eq!(Preset::default(), Preset::Pc);
        assert_eq!(
            Preset::ALL.map(|preset| (preset.name(), preset.label())),
            [("pc", "PC"), ("mac", "Mac")]
        );
        assert_eq!(Preset::named("PC"), Some(Preset::Pc));
        assert_eq!(Preset::named(" mac "), Some(Preset::Mac));
        // No alias for the names the first preset had (docs/adr/0040-mac-keyboard-preset.md
        // decision 1)
        for name in ["default", "asus", "", "pc mac"] {
            assert_eq!(Preset::named(name), None, "{name:?}");
        }
    }

    /// The extra keys of docs/adr/0040-mac-keyboard-preset.md decision 2, by the action's
    /// setting name, written out again so a slip in [`MAC_KEYS`] shows.
    const MAC_EXTRAS: [(&str, &str); 14] = [
        ("key.comp.backspace", "ctrl+h"),
        ("key.comp.delete", "ctrl+d"),
        ("key.comp.home", "ctrl+a"),
        ("key.comp.end", "ctrl+e"),
        ("key.comp.left", "ctrl+b"),
        ("key.comp.right", "ctrl+f"),
        ("key.comp.open_candidates", "ctrl+n"),
        ("key.cand.next", "ctrl+n, ctrl+f"),
        ("key.cand.prev", "ctrl+p, ctrl+b"),
        ("key.cand.first", "ctrl+a"),
        ("key.cand.last", "ctrl+e"),
        ("key.cand.page_next", "ctrl+v"),
        ("key.cand.cancel", "ctrl+h, ctrl+d"),
        ("key.cand.forget", "shift+backspace"),
    ];

    #[test]
    fn mac_keys_are_the_pc_keys_and_then_the_extras() {
        for (name, _) in MAC_EXTRAS {
            assert!(Action::named(name).is_some(), "{name}");
        }
        for action in Action::ALL {
            let mut expected = Preset::Pc.keys(action);
            if let Some((_, extra)) = MAC_EXTRAS.iter().find(|(name, _)| *name == action.name()) {
                expected.extend(parse_list(extra).unwrap());
            }
            assert_eq!(Preset::Mac.keys(action), expected, "{}", action.name());
        }
        // The global actions take their keys from the settings, in either preset
        assert!(Preset::Mac.keys(Action::ToggleMode).is_empty());
        assert!(Preset::Mac.keys(Action::TogglePunctuation).is_empty());
    }

    #[test]
    fn mac_keys_suit_their_actions_and_never_repeat() {
        for action in Action::ALL {
            let keys = Preset::Mac.keys(action);
            for (i, key) in keys.iter().enumerate() {
                let text = key.to_text();
                assert!(key.allowed_in(action.context()), "{} {text}", action.name());
                assert!(
                    !keys[..i].contains(key),
                    "{} has {text} twice",
                    action.name()
                );
            }
        }
    }

    #[test]
    fn the_mac_keymap_finds_the_control_keys_in_each_context() {
        let mac = Keymap::preset(Preset::Mac, Vec::new(), Vec::new());
        let pc = Keymap::preset(Preset::Pc, Vec::new(), Vec::new());
        let ctrl = |c| press(Key::Char(c), Modifiers::CONTROL);
        let find = |keymap: &Keymap, context, event| keymap.find(context, event, |_| true);
        let (composing, candidates) = (Context::Composing, Context::Candidates);
        assert_eq!(find(&mac, composing, ctrl('a')), Some(Action::Home));
        assert_eq!(
            find(&mac, candidates, ctrl('a')),
            Some(Action::CandidateFirst)
        );
        assert_eq!(
            find(&mac, composing, ctrl('n')),
            Some(Action::OpenCandidates)
        );
        assert_eq!(
            find(&mac, candidates, ctrl('n')),
            Some(Action::CandidateNext)
        );
        assert_eq!(
            find(&mac, candidates, ctrl('v')),
            Some(Action::CandidatePageNext)
        );
        assert_eq!(find(&mac, composing, ctrl('v')), None);
        assert_eq!(find(&mac, Context::Global, ctrl('a')), None);
        // Other Control keys, and Control with Shift, stay the application's
        assert_eq!(find(&mac, composing, ctrl('c')), None);
        let ctrl_shift = Modifiers::CONTROL | Modifiers::SHIFT;
        assert_eq!(
            find(&mac, composing, press(Key::Char('a'), ctrl_shift)),
            None
        );
        // Shift+Backspace forgets in the list and is Backspace in the composition
        let shift_backspace = press(Key::Backspace, Modifiers::SHIFT);
        assert_eq!(
            find(&mac, candidates, shift_backspace),
            Some(Action::CandidateForget)
        );
        assert_eq!(
            find(&mac, composing, shift_backspace),
            Some(Action::Backspace)
        );
        // None of it under `pc`, where Shift+Backspace is the Backspace that closes the list
        assert_eq!(find(&pc, composing, ctrl('a')), None);
        assert_eq!(find(&pc, candidates, ctrl('n')), None);
        assert_eq!(
            find(&pc, candidates, shift_backspace),
            Some(Action::CandidateClose)
        );
    }

    #[test]
    fn actions_take_keys_their_context_allows_and_required_ones_need_one() {
        let keys = |text| parse_list(text).unwrap();
        assert!(Action::Commit.takes(&keys("enter, ctrl+m, f2")));
        assert!(!Action::Commit.takes(&keys("none")));
        assert!(!Action::Commit.takes(&keys("enter, a")));
        assert!(Action::Home.takes(&keys("none")));
        assert!(Action::CandidatePageNext.takes(&keys("minus")));
        assert!(!Action::CandidateClose.takes(&keys("")));
        assert!(Action::ToggleMode.takes(&keys("tap:ctrl_r, f5")));
        assert!(!Action::ToggleMode.takes(&keys("space")));
        assert!(Action::TogglePunctuation.takes(&keys("none")));
        let mut bindings = Bindings::default();
        assert_eq!(bindings.get(Action::Home), None);
        bindings.set(Action::Home, Vec::new());
        assert_eq!(bindings.get(Action::Home), Some(&[][..]));
        bindings.clear(Action::Home);
        assert_eq!(bindings, Bindings::default());
    }

    #[test]
    fn pc_keys_are_the_keys_the_engine_had() {
        let keymap = Keymap::preset(Preset::Pc, Vec::new(), Vec::new());
        let find = |context, key, modifiers| keymap.find(context, press(key, modifiers), |_| true);
        let unmarked = |context, key, modifiers| {
            keymap.find(context, press(key, modifiers), |a| a != Action::AddPhrase)
        };
        let (none, shift) = (Modifiers::NONE, Modifiers::SHIFT);
        assert_eq!(
            find(Context::Composing, Key::Enter, none),
            Some(Action::AddPhrase)
        );
        assert_eq!(
            unmarked(Context::Composing, Key::Enter, none),
            Some(Action::Commit)
        );
        // A named key with Shift falls back to the key without, unless Shift has its own action
        assert_eq!(
            unmarked(Context::Composing, Key::Enter, shift),
            Some(Action::Commit)
        );
        assert_eq!(
            find(Context::Composing, Key::Left, shift),
            Some(Action::MarkLeft)
        );
        assert_eq!(
            find(Context::Composing, Key::Left, none),
            Some(Action::Left)
        );
        assert_eq!(
            find(Context::Composing, Key::Delete, shift),
            Some(Action::Delete)
        );
        assert_eq!(
            find(Context::Composing, Key::Down, shift),
            Some(Action::OpenCandidates)
        );
        assert_eq!(
            find(Context::Candidates, Key::Space, shift),
            Some(Action::CandidatePagePrevious)
        );
        assert_eq!(
            find(Context::Candidates, Key::PageDown, shift),
            Some(Action::CandidatePageNext)
        );
        assert_eq!(
            find(Context::Candidates, Key::Delete, shift),
            Some(Action::CandidateForget)
        );
        assert_eq!(
            find(Context::Candidates, Key::Delete, none),
            Some(Action::CandidateClose)
        );
        assert_eq!(
            find(Context::Candidates, Key::Left, none),
            Some(Action::CandidatePrevious)
        );
        assert_eq!(
            find(Context::Candidates, Key::Enter, Modifiers::KEYPAD),
            Some(Action::CandidateChoose)
        );
        assert_eq!(
            find(Context::Composing, Key::Tab, none),
            Some(Action::AcceptCompletion)
        );
        // Keys no action takes, and characters, which Shift changes
        assert_eq!(find(Context::Composing, Key::Up, none), None);
        assert_eq!(find(Context::Candidates, Key::Char('a'), shift), None);
        assert_eq!(
            find(Context::Composing, Key::Enter, Modifiers::CONTROL),
            None
        );
    }

    #[test]
    fn bound_keys_replace_the_defaults() {
        let mut keymap = Keymap::preset(
            Preset::Pc,
            vec![KeyTrigger::parse("tap:shift_r").unwrap()],
            vec![KeyTrigger::parse("ctrl+period").unwrap()],
        );
        keymap.set(
            Action::CandidatePageNext,
            parse_list("minus, pagedown").unwrap(),
        );
        let find = |context, key, modifiers| keymap.find(context, press(key, modifiers), |_| true);
        assert_eq!(
            find(Context::Candidates, Key::Char('-'), Modifiers::NONE),
            Some(Action::CandidatePageNext)
        );
        assert_eq!(find(Context::Candidates, Key::Space, Modifiers::NONE), None);
        assert_eq!(
            find(Context::Global, Key::Char('.'), Modifiers::CONTROL),
            Some(Action::TogglePunctuation)
        );
        assert_eq!(list_to_text(keymap.keys(Action::ToggleMode)), "tap:shift_r");
    }

    #[test]
    fn each_context_takes_only_keys_that_leave_typing_alone() {
        let allowed = |key: &str, context| KeyTrigger::parse(key).unwrap().allowed_in(context);
        for key in [
            "ctrl+a",
            "alt+shift+comma",
            "f5",
            "shift+space",
            "shift+f2",
            "tap:shift_l",
        ] {
            assert!(allowed(key, Context::Global), "{key}");
        }
        for key in ["a", "shift+a", "left", "enter", "space", "minus"] {
            assert!(!allowed(key, Context::Global), "{key}");
        }
        for key in ["enter", "shift+enter", "left", "f2", "ctrl+a", "insert"] {
            assert!(allowed(key, Context::Composing), "{key}");
        }
        for key in [
            "a",
            "shift+a",
            "1",
            "minus",
            "space",
            "shift+space",
            "tap:shift",
        ] {
            assert!(!allowed(key, Context::Composing), "{key}");
        }
        for key in ["minus", "h", "space", "shift+space", "pagedown"] {
            assert!(allowed(key, Context::Candidates), "{key}");
        }
        assert!(!allowed("tap:ctrl_l", Context::Candidates));
    }

    #[test]
    fn keys_are_labelled_as_each_platform_shows_shortcuts() {
        let label = |text: &str, platform| KeyTrigger::parse(text).unwrap().label(platform);
        assert_eq!(
            label("ctrl+shift+period", Platform::Windows),
            "Ctrl＋Shift＋."
        );
        assert_eq!(label("ctrl+shift+period", Platform::MacOs), "⌃⇧.");
        assert_eq!(label("super+alt+a", Platform::Windows), "Alt＋Win＋A");
        assert_eq!(label("super+alt+a", Platform::Linux), "Alt＋Super＋A");
        assert_eq!(label("super+alt+a", Platform::MacOs), "⌥⌘A");
        assert_eq!(
            label("shift+pagedown", Platform::Windows),
            "Shift＋PageDown"
        );
        assert_eq!(label("shift+pagedown", Platform::MacOs), "⇧⇟");
        assert_eq!(label("escape", Platform::Linux), "Esc");
        assert_eq!(label("ctrl+f12", Platform::MacOs), "⌃F12");
        assert_eq!(label("down", Platform::Windows), "↓");
        assert_eq!(label("tap:shift_r", Platform::MacOs), "單按右 Shift");
        assert_eq!(label("tap:ctrl_l", Platform::MacOs), "單按左 Control");
        assert_eq!(label("tap:ctrl_l", Platform::Windows), "單按左 Ctrl");
        assert_eq!(
            list_label(&parse_list("space, pagedown").unwrap(), Platform::Windows),
            "Space、PageDown"
        );
        assert_eq!(list_label(&[], Platform::Windows), "無");
    }

    fn record(events: &[KeyEvent]) -> Vec<Recorded> {
        let mut recorder = Recorder::default();
        events.iter().map(|&event| recorder.feed(event)).collect()
    }

    fn release(key: Key, modifiers: Modifiers) -> KeyEvent {
        KeyEvent::release(key).with_modifiers(modifiers)
    }

    fn recorded(text: &str) -> Recorded {
        Recorded::Key(KeyTrigger::parse(text).unwrap())
    }

    #[test]
    fn recording_takes_the_first_key_with_the_modifiers_held() {
        let (ctrl, shift) = (Modifiers::CONTROL, Modifiers::SHIFT);
        let steps = record(&[
            press(Key::Control(Side::Left), ctrl),
            press(Key::Shift(Side::Left), ctrl | shift),
            press(Key::Char('>'), ctrl | shift),
        ]);
        assert_eq!(
            steps,
            [
                Recorded::Waiting,
                Recorded::Waiting,
                recorded("ctrl+shift+period")
            ]
        );
        let alt = Modifiers::ALT;
        assert_eq!(
            record(&[
                press(Key::Alt(Side::Left), alt),
                press(Key::Function(4), alt)
            ])[1],
            recorded("alt+f4")
        );
        // Caps Lock does not count; Shift turns a letter into its capital.
        let caps = Modifiers::CAPS_LOCK;
        assert_eq!(record(&[press(Key::Char('A'), caps)])[0], recorded("a"));
        assert_eq!(
            record(&[press(Key::Char('A'), shift)])[0],
            recorded("shift+a")
        );
        for (key, text) in [
            (Key::Escape, "escape"),
            (Key::Enter, "enter"),
            (Key::Tab, "tab"),
            (Key::Backspace, "backspace"),
            (Key::Function(24), "f24"),
        ] {
            assert_eq!(record(&[press(key, Modifiers::NONE)])[0], recorded(text));
        }
        let super_key = Modifiers::SUPER;
        assert_eq!(
            record(&[press(Key::Char('.'), super_key)])[0],
            recorded("super+period")
        );
    }

    #[test]
    fn a_modifier_pressed_and_released_alone_is_a_tap() {
        let shift = Modifiers::SHIFT;
        let right = Key::Shift(Side::Right);
        let steps = record(&[
            press(right, shift),
            // Held down, the key repeats.
            press(right, shift),
            release(right, Modifiers::NONE),
        ]);
        assert_eq!(
            steps,
            [
                Recorded::Waiting,
                Recorded::Waiting,
                recorded("tap:shift_r")
            ]
        );
        let ctrl = Key::Control(Side::Left);
        assert_eq!(
            record(&[
                press(ctrl, Modifiers::CONTROL),
                release(ctrl, Modifiers::NONE)
            ])[1],
            recorded("tap:ctrl_l")
        );
        // Two modifiers together are no tap; recording goes on.
        let both = record(&[
            press(ctrl, Modifiers::CONTROL),
            press(right, Modifiers::CONTROL | shift),
            release(right, Modifiers::CONTROL),
            release(ctrl, Modifiers::NONE),
        ]);
        assert!(
            both.iter().all(|step| *step == Recorded::Waiting),
            "{both:?}"
        );
        // A modifier pressed while another is held starts no tap either.
        let held = record(&[
            press(right, Modifiers::CONTROL | shift),
            release(right, Modifiers::CONTROL),
        ]);
        assert_eq!(held[1], Recorded::Waiting);
        // Alt and Super alone have no tap to bind.
        let alt = Key::Alt(Side::Left);
        assert_eq!(
            record(&[press(alt, Modifiers::ALT), release(alt, Modifiers::NONE)])[1],
            Recorded::Unnamed
        );
    }

    #[test]
    fn keys_no_binding_names_are_unnamed() {
        assert_eq!(
            record(&[press(Key::CapsLock, Modifiers::NONE)])[0],
            Recorded::Unnamed
        );
        assert_eq!(
            record(&[press(Key::Char('1'), Modifiers::KEYPAD)])[0],
            Recorded::Unnamed
        );
        assert_eq!(
            record(&[press(Key::Other, Modifiers::NONE)])[0],
            Recorded::Unnamed
        );
        // Releases of other keys change nothing.
        assert_eq!(
            record(&[release(Key::Char('a'), Modifiers::NONE)])[0],
            Recorded::Waiting
        );
        // Each tap reads back as written.
        for tap in TapKey::ALL {
            let key = KeyTrigger::Tap(tap);
            assert_eq!(KeyTrigger::parse(&key.to_text()), Some(key));
        }
    }
}
