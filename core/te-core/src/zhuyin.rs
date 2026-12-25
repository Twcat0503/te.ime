//! Zhuyin (Bopomofo) symbols, the standard (大千) keyboard layout and syllable composition.

use std::fmt;
use std::fs;
use std::path::Path;
use std::str::FromStr;

use crate::keymap::SYMBOL_NAMES;

const INITIALS: [char; 21] = [
    'ㄅ', 'ㄆ', 'ㄇ', 'ㄈ', 'ㄉ', 'ㄊ', 'ㄋ', 'ㄌ', 'ㄍ', 'ㄎ', 'ㄏ', 'ㄐ', 'ㄑ', 'ㄒ', 'ㄓ', 'ㄔ',
    'ㄕ', 'ㄖ', 'ㄗ', 'ㄘ', 'ㄙ',
];
const MEDIALS: [char; 3] = ['ㄧ', 'ㄨ', 'ㄩ'];
const RIMES: [char; 13] = [
    'ㄚ', 'ㄛ', 'ㄜ', 'ㄝ', 'ㄞ', 'ㄟ', 'ㄠ', 'ㄡ', 'ㄢ', 'ㄣ', 'ㄤ', 'ㄥ', 'ㄦ',
];
pub(crate) const TONES: [Tone; 5] = [
    Tone::First,
    Tone::Second,
    Tone::Third,
    Tone::Fourth,
    Tone::Neutral,
];

/// 1-based position of `c` in `table`, 0 for none; `None` when `c` is not in the table.
fn slot_index(table: &[char], c: Option<char>) -> Option<u16> {
    match c {
        None => Some(0),
        Some(c) => table
            .iter()
            .position(|&t| t == c)
            .and_then(|i| u16::try_from(i + 1).ok()),
    }
}

/// Inverse of [`slot_index`]: `Ok(None)` for 0, `Err` for an index past the table.
fn slot_char(table: &[char], index: u16) -> Result<Option<char>, ()> {
    match index {
        0 => Ok(None),
        i => table.get(usize::from(i) - 1).copied().map(Some).ok_or(()),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    First,
    Second,
    Third,
    Fourth,
    Neutral,
}

impl Tone {
    pub const fn mark(self) -> &'static str {
        match self {
            Tone::First => "",
            Tone::Second => "ˊ",
            Tone::Third => "ˇ",
            Tone::Fourth => "ˋ",
            Tone::Neutral => "˙",
        }
    }

    fn from_mark(c: char) -> Option<Tone> {
        TONES[1..].iter().copied().find(|t| t.mark().starts_with(c))
    }
}

/// One keystroke's meaning in a Zhuyin layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Symbol {
    Initial(char),
    Medial(char),
    Rime(char),
    Tone(Tone),
}

/// Standard (大千) layout on US QWERTY key positions; `None` for keys outside the layout.
/// Space (first tone) is handled by the engine, not here.
pub const fn standard_layout(key: char) -> Option<Symbol> {
    if key.is_ascii_uppercase() {
        return None;
    }
    ZhuyinLayout::STANDARD.lookup(key)
}

pub const KEYMAPS_DIR: &str = "keymaps";
pub const KEYMAP_MAGIC: &str = "# te.ime keymap 1";
pub const MAX_KEYMAP_BYTES: u64 = 64 * 1024;
const CUSTOM_NAME_MAX_LEN: usize = 64;

/// Built-in 41-key Zhuyin keyboard layouts (docs/adr/0037-zhuyin-layouts-and-punctuation-maps.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BuiltInLayout {
    #[default]
    Standard,
    Eten41,
    Ibm,
}

impl BuiltInLayout {
    pub const ALL: [BuiltInLayout; 3] = [
        BuiltInLayout::Standard,
        BuiltInLayout::Eten41,
        BuiltInLayout::Ibm,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            BuiltInLayout::Standard => "standard",
            BuiltInLayout::Eten41 => "eten41",
            BuiltInLayout::Ibm => "ibm",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            BuiltInLayout::Standard => "大千（預設）",
            BuiltInLayout::Eten41 => "倚天 41 鍵",
            BuiltInLayout::Ibm => "IBM",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        let lower = name.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|kind| kind.name() == lower)
    }
}

/// Configured Zhuyin layout: a built-in 41-key table or `custom:<name>` in `keymaps/<name>.ini`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ZhuyinLayoutSpec {
    #[default]
    Standard,
    Eten41,
    Ibm,
    Custom(String),
}

impl ZhuyinLayoutSpec {
    pub fn parse(text: &str) -> Option<Self> {
        let trimmed = text.trim();
        if let Some(builtin) = BuiltInLayout::named(trimmed) {
            return Some(match builtin {
                BuiltInLayout::Standard => Self::Standard,
                BuiltInLayout::Eten41 => Self::Eten41,
                BuiltInLayout::Ibm => Self::Ibm,
            });
        }
        let prefix = trimmed.get(.."custom:".len())?;
        if !prefix.eq_ignore_ascii_case("custom:") {
            return None;
        }
        let name = trimmed["custom:".len()..].trim();
        valid_custom_name(name).then(|| Self::Custom(name.to_owned()))
    }

    pub fn to_text(&self) -> String {
        match self {
            Self::Standard => BuiltInLayout::Standard.name().to_owned(),
            Self::Eten41 => BuiltInLayout::Eten41.name().to_owned(),
            Self::Ibm => BuiltInLayout::Ibm.name().to_owned(),
            Self::Custom(name) => format!("custom:{name}"),
        }
    }

    pub fn custom_name(&self) -> Option<&str> {
        match self {
            Self::Custom(name) => Some(name),
            _ => None,
        }
    }
}

pub fn valid_custom_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= CUSTOM_NAME_MAX_LEN
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CustomLayoutError {
    TooLarge,
    Io,
    BadMagic,
    BadLine,
    BadKey,
    BadSymbol,
    DuplicateKey,
    DuplicateSymbol,
    Incomplete,
}

/// 41-key Zhuyin layout table over unshifted US QWERTY ASCII characters (`' '..='~'`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZhuyinLayout {
    table: [Option<Symbol>; 95],
    has_letter_tone: bool,
}

impl Default for ZhuyinLayout {
    fn default() -> Self {
        Self::STANDARD
    }
}

const STANDARD_PAIRS: [(char, Symbol); 41] = [
    ('1', Symbol::Initial('ㄅ')),
    ('q', Symbol::Initial('ㄆ')),
    ('a', Symbol::Initial('ㄇ')),
    ('z', Symbol::Initial('ㄈ')),
    ('2', Symbol::Initial('ㄉ')),
    ('w', Symbol::Initial('ㄊ')),
    ('s', Symbol::Initial('ㄋ')),
    ('x', Symbol::Initial('ㄌ')),
    ('e', Symbol::Initial('ㄍ')),
    ('d', Symbol::Initial('ㄎ')),
    ('c', Symbol::Initial('ㄏ')),
    ('r', Symbol::Initial('ㄐ')),
    ('f', Symbol::Initial('ㄑ')),
    ('v', Symbol::Initial('ㄒ')),
    ('5', Symbol::Initial('ㄓ')),
    ('t', Symbol::Initial('ㄔ')),
    ('g', Symbol::Initial('ㄕ')),
    ('b', Symbol::Initial('ㄖ')),
    ('y', Symbol::Initial('ㄗ')),
    ('h', Symbol::Initial('ㄘ')),
    ('n', Symbol::Initial('ㄙ')),
    ('u', Symbol::Medial('ㄧ')),
    ('j', Symbol::Medial('ㄨ')),
    ('m', Symbol::Medial('ㄩ')),
    ('8', Symbol::Rime('ㄚ')),
    ('i', Symbol::Rime('ㄛ')),
    ('k', Symbol::Rime('ㄜ')),
    (',', Symbol::Rime('ㄝ')),
    ('9', Symbol::Rime('ㄞ')),
    ('o', Symbol::Rime('ㄟ')),
    ('l', Symbol::Rime('ㄠ')),
    ('.', Symbol::Rime('ㄡ')),
    ('0', Symbol::Rime('ㄢ')),
    ('p', Symbol::Rime('ㄣ')),
    (';', Symbol::Rime('ㄤ')),
    ('/', Symbol::Rime('ㄥ')),
    ('-', Symbol::Rime('ㄦ')),
    ('6', Symbol::Tone(Tone::Second)),
    ('3', Symbol::Tone(Tone::Third)),
    ('4', Symbol::Tone(Tone::Fourth)),
    ('7', Symbol::Tone(Tone::Neutral)),
];

const ETEN41_PAIRS: [(char, Symbol); 41] = [
    ('b', Symbol::Initial('ㄅ')),
    ('p', Symbol::Initial('ㄆ')),
    ('m', Symbol::Initial('ㄇ')),
    ('f', Symbol::Initial('ㄈ')),
    ('d', Symbol::Initial('ㄉ')),
    ('t', Symbol::Initial('ㄊ')),
    ('n', Symbol::Initial('ㄋ')),
    ('l', Symbol::Initial('ㄌ')),
    ('v', Symbol::Initial('ㄍ')),
    ('k', Symbol::Initial('ㄎ')),
    ('h', Symbol::Initial('ㄏ')),
    ('g', Symbol::Initial('ㄐ')),
    ('7', Symbol::Initial('ㄑ')),
    ('c', Symbol::Initial('ㄒ')),
    (',', Symbol::Initial('ㄓ')),
    ('.', Symbol::Initial('ㄔ')),
    ('/', Symbol::Initial('ㄕ')),
    ('j', Symbol::Initial('ㄖ')),
    (';', Symbol::Initial('ㄗ')),
    ('\'', Symbol::Initial('ㄘ')),
    ('s', Symbol::Initial('ㄙ')),
    ('e', Symbol::Medial('ㄧ')),
    ('x', Symbol::Medial('ㄨ')),
    ('u', Symbol::Medial('ㄩ')),
    ('a', Symbol::Rime('ㄚ')),
    ('o', Symbol::Rime('ㄛ')),
    ('r', Symbol::Rime('ㄜ')),
    ('w', Symbol::Rime('ㄝ')),
    ('i', Symbol::Rime('ㄞ')),
    ('q', Symbol::Rime('ㄟ')),
    ('z', Symbol::Rime('ㄠ')),
    ('y', Symbol::Rime('ㄡ')),
    ('8', Symbol::Rime('ㄢ')),
    ('9', Symbol::Rime('ㄣ')),
    ('0', Symbol::Rime('ㄤ')),
    ('-', Symbol::Rime('ㄥ')),
    ('=', Symbol::Rime('ㄦ')),
    ('2', Symbol::Tone(Tone::Second)),
    ('3', Symbol::Tone(Tone::Third)),
    ('4', Symbol::Tone(Tone::Fourth)),
    ('1', Symbol::Tone(Tone::Neutral)),
];

const IBM_PAIRS: [(char, Symbol); 41] = [
    ('1', Symbol::Initial('ㄅ')),
    ('2', Symbol::Initial('ㄆ')),
    ('3', Symbol::Initial('ㄇ')),
    ('4', Symbol::Initial('ㄈ')),
    ('5', Symbol::Initial('ㄉ')),
    ('6', Symbol::Initial('ㄊ')),
    ('7', Symbol::Initial('ㄋ')),
    ('8', Symbol::Initial('ㄌ')),
    ('9', Symbol::Initial('ㄍ')),
    ('0', Symbol::Initial('ㄎ')),
    ('-', Symbol::Initial('ㄏ')),
    ('q', Symbol::Initial('ㄐ')),
    ('w', Symbol::Initial('ㄑ')),
    ('e', Symbol::Initial('ㄒ')),
    ('r', Symbol::Initial('ㄓ')),
    ('t', Symbol::Initial('ㄔ')),
    ('y', Symbol::Initial('ㄕ')),
    ('u', Symbol::Initial('ㄖ')),
    ('i', Symbol::Initial('ㄗ')),
    ('o', Symbol::Initial('ㄘ')),
    ('p', Symbol::Initial('ㄙ')),
    ('a', Symbol::Medial('ㄧ')),
    ('s', Symbol::Medial('ㄨ')),
    ('d', Symbol::Medial('ㄩ')),
    ('f', Symbol::Rime('ㄚ')),
    ('g', Symbol::Rime('ㄛ')),
    ('h', Symbol::Rime('ㄜ')),
    ('j', Symbol::Rime('ㄝ')),
    ('k', Symbol::Rime('ㄞ')),
    ('l', Symbol::Rime('ㄟ')),
    (';', Symbol::Rime('ㄠ')),
    ('z', Symbol::Rime('ㄡ')),
    ('x', Symbol::Rime('ㄢ')),
    ('c', Symbol::Rime('ㄣ')),
    ('v', Symbol::Rime('ㄤ')),
    ('b', Symbol::Rime('ㄥ')),
    ('n', Symbol::Rime('ㄦ')),
    ('m', Symbol::Tone(Tone::Second)),
    (',', Symbol::Tone(Tone::Third)),
    ('.', Symbol::Tone(Tone::Fourth)),
    ('/', Symbol::Tone(Tone::Neutral)),
];

impl ZhuyinLayout {
    pub const STANDARD: Self = Self::from_pairs(&STANDARD_PAIRS);
    pub const ETEN41: Self = Self::from_pairs(&ETEN41_PAIRS);
    pub const IBM: Self = Self::from_pairs(&IBM_PAIRS);

    const fn from_pairs(pairs: &[(char, Symbol); 41]) -> Self {
        let mut table = [None; 95];
        let mut has_letter_tone = false;
        let mut i = 0;
        while i < pairs.len() {
            let (key, symbol) = pairs[i];
            let byte = key as u32;
            if byte < 0x20 || byte > 0x7e {
                panic!("key outside printable ASCII");
            }
            let slot = (byte - 0x20) as usize;
            if table[slot].is_some() {
                panic!("duplicate key in layout");
            }
            table[slot] = Some(symbol);
            if matches!(symbol, Symbol::Tone(_)) && key.is_ascii_alphabetic() {
                has_letter_tone = true;
            }
            i += 1;
        }
        Self {
            table,
            has_letter_tone,
        }
    }

    pub fn builtin(kind: BuiltInLayout) -> Self {
        match kind {
            BuiltInLayout::Standard => Self::STANDARD,
            BuiltInLayout::Eten41 => Self::ETEN41,
            BuiltInLayout::Ibm => Self::IBM,
        }
    }

    /// Maps a character key (case-insensitive for ASCII letters) to its Zhuyin symbol.
    pub const fn lookup(&self, key: char) -> Option<Symbol> {
        if !key.is_ascii() {
            return None;
        }
        let lower = key.to_ascii_lowercase();
        let byte = lower as u8;
        if byte < 0x20 || byte > 0x7e {
            return None;
        }
        self.table[(byte - 0x20) as usize]
    }

    /// Whether `key` (an unshifted US printable key) is mapped by this layout.
    pub const fn uses_key(&self, key: char) -> bool {
        self.lookup(key).is_some()
    }

    /// Whether any tone key is an ASCII letter (such as `m` in IBM).
    pub const fn has_letter_tone(&self) -> bool {
        self.has_letter_tone
    }

    /// Parses a custom keymap file (`docs/adr/0037-zhuyin-layouts-and-punctuation-maps.md`
    /// decision 2): `# te.ime keymap 1`, then `<key> = <symbol>`, covering all 37 symbols + 4
    /// tones with no duplicates.
    pub fn parse_custom(text: &str) -> Result<Self, CustomLayoutError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut lines = text.lines();
        let Some(first) = lines.next() else {
            return Err(CustomLayoutError::BadMagic);
        };
        if first.trim() != KEYMAP_MAGIC {
            return Err(CustomLayoutError::BadMagic);
        }
        let mut table = [None; 95];
        let mut seen_symbols: Vec<Symbol> = Vec::with_capacity(41);
        let mut has_letter_tone = false;

        for raw in lines {
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let content = trimmed.split('#').next().unwrap_or_default();
            let Some((raw_key, raw_val)) = content.split_once('=') else {
                return Err(CustomLayoutError::BadLine);
            };
            let key = parse_custom_key(raw_key).ok_or(CustomLayoutError::BadKey)?;
            let symbol = parse_custom_symbol(raw_val).ok_or(CustomLayoutError::BadSymbol)?;
            let slot = (key as u8 - 0x20) as usize;
            if table[slot].is_some() {
                return Err(CustomLayoutError::DuplicateKey);
            }
            if seen_symbols.contains(&symbol) {
                return Err(CustomLayoutError::DuplicateSymbol);
            }
            table[slot] = Some(symbol);
            seen_symbols.push(symbol);
            if matches!(symbol, Symbol::Tone(_)) && key.is_ascii_alphabetic() {
                has_letter_tone = true;
            }
        }
        if seen_symbols.len() != 41 {
            return Err(CustomLayoutError::Incomplete);
        }
        Ok(Self {
            table,
            has_letter_tone,
        })
    }

    pub fn load_custom(dir: &Path, name: &str) -> Result<Self, CustomLayoutError> {
        if !valid_custom_name(name) {
            return Err(CustomLayoutError::BadKey);
        }
        let path = dir.join(KEYMAPS_DIR).join(format!("{name}.ini"));
        let meta = fs::metadata(&path).map_err(|_| CustomLayoutError::Io)?;
        if meta.len() > MAX_KEYMAP_BYTES {
            return Err(CustomLayoutError::TooLarge);
        }
        let bytes = fs::read(&path).map_err(|_| CustomLayoutError::Io)?;
        Self::parse_custom(&String::from_utf8_lossy(&bytes))
    }

    /// Sorted names of `<dir>/keymaps/*.ini` whose stem passes [`valid_custom_name`].
    pub fn list_custom_layouts(dir: &Path) -> Vec<String> {
        let Ok(entries) = fs::read_dir(dir.join(KEYMAPS_DIR)) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("ini") {
                    return None;
                }
                let stem = path.file_stem()?.to_str()?;
                valid_custom_name(stem).then(|| stem.to_owned())
            })
            .collect();
        names.sort();
        names.dedup();
        names
    }
}

fn parse_custom_key(raw: &str) -> Option<char> {
    let name = raw.trim().to_ascii_lowercase();
    if let Some((c, _)) = SYMBOL_NAMES.iter().find(|(_, n)| *n == name) {
        return Some(*c);
    }
    let mut chars = name.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return None;
    };
    if c.is_ascii_lowercase() || c.is_ascii_digit() || SYMBOL_NAMES.iter().any(|(sym, _)| *sym == c)
    {
        Some(c)
    } else {
        None
    }
}

fn parse_custom_symbol(raw: &str) -> Option<Symbol> {
    let mut chars = raw.trim().chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return None;
    };
    if INITIALS.contains(&c) {
        Some(Symbol::Initial(c))
    } else if MEDIALS.contains(&c) {
        Some(Symbol::Medial(c))
    } else if RIMES.contains(&c) {
        Some(Symbol::Rime(c))
    } else {
        Tone::from_mark(c).map(Symbol::Tone)
    }
}

/// Chinese punctuation of the standard layout, by the character a US layout types (Shift+,
/// is `<`), as in McBopomofo and libchewing. Only punctuation: `@ # $ % & * + =` stay ASCII
/// because Smart mode mixes in email addresses, prices and code
/// (docs/adr/0020-chinese-punctuation.md).
pub const fn standard_punctuation(key: char) -> Option<char> {
    let punctuation = match key {
        '<' => '，',
        '>' => '。',
        '\'' => '、',
        '"' => '；',
        ':' => '：',
        '?' => '？',
        '!' => '！',
        '[' => '「',
        ']' => '」',
        '{' => '『',
        '}' => '』',
        '(' => '（',
        ')' => '）',
        '~' => '～',
        _ => return None,
    };
    Some(punctuation)
}

/// The half-width form of the punctuation `key` types (docs/adr/0034-punctuation-width.md):
/// the key's own character, except that Shift+, Shift+. and Shift+' type the comma, period and
/// semicolon, whose own keys are Zhuyin keys.
pub const fn half_width_punctuation(key: char) -> Option<char> {
    match key {
        '<' => Some(','),
        '>' => Some('.'),
        '"' => Some(';'),
        _ if standard_punctuation(key).is_some() => Some(key),
        _ => None,
    }
}

/// Chinese punctuation typed with Control held (requirement F-10), as McBopomofo's
/// `_ctrl_punctuation_` (docs/adr/0023-user-settings.md). `shift` tells whether Shift is held:
/// Windows and Linux report Control+Shift+1 as `!`, macOS as `1`.
pub const fn ctrl_punctuation(key: char, shift: bool) -> Option<char> {
    let punctuation = match (key, shift) {
        (',', false) => '，',
        ('.', false) => '。',
        ('\'', false) => '、',
        (';', false) => '；',
        ('/', false) => '？',
        ('!', _) | ('1', true) => '！',
        _ => return None,
    };
    Some(punctuation)
}

/// A Zhuyin syllable: initial, medial, rime and tone slots.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Syllable {
    initial: Option<char>,
    medial: Option<char>,
    rime: Option<char>,
    tone: Option<Tone>,
}

impl Syllable {
    pub fn is_empty(&self) -> bool {
        self.initial.is_none()
            && self.medial.is_none()
            && self.rime.is_none()
            && self.tone.is_none()
    }

    pub fn has_phonetic(&self) -> bool {
        self.initial.is_some() || self.medial.is_some() || self.rime.is_some()
    }

    pub fn has_initial(&self) -> bool {
        self.initial.is_some()
    }

    pub fn is_complete(&self) -> bool {
        self.has_phonetic() && self.tone.is_some()
    }

    /// An initial on its own that is not a syllable: all but ㄓㄔㄕㄖㄗㄘㄙ need a medial or a
    /// rime. McBopomofo lists every Zhuyin symbol as a character read as itself, so a
    /// dictionary built from it knows these as well.
    pub fn is_bare_initial(&self) -> bool {
        self.medial.is_none()
            && self.rime.is_none()
            && self
                .initial
                .is_some_and(|c| !matches!(c, 'ㄓ' | 'ㄔ' | 'ㄕ' | 'ㄖ' | 'ㄗ' | 'ㄘ' | 'ㄙ'))
    }

    /// Whether it is a single symbol that common words start with in the first tone: 之前,
    /// 吃飯, 失敗, 資料, 思考, 一個, 安裝.
    pub fn starts_common_words(&self) -> bool {
        matches!(
            (self.initial, self.medial, self.rime),
            (Some('ㄓ' | 'ㄔ' | 'ㄕ' | 'ㄗ' | 'ㄙ'), None, None)
                | (None, Some('ㄧ'), None)
                | (None, None, Some('ㄢ'))
        )
    }

    /// Puts `symbol` in its slot, replacing whatever is there.
    pub fn push(&mut self, symbol: Symbol) {
        match symbol {
            Symbol::Initial(c) => self.initial = Some(c),
            Symbol::Medial(c) => self.medial = Some(c),
            Symbol::Rime(c) => self.rime = Some(c),
            Symbol::Tone(t) => self.tone = Some(t),
        }
    }

    /// The syllable with the initial, medial or rime `symbol` typed next, in that order; `None`
    /// when its slot or a later one is already filled, or for a tone. Smart mode composes this
    /// way, so a key that cannot continue the reading shows the keys are English
    /// (docs/adr/0017-smart-english-detection.md).
    pub fn extended(&self, symbol: Symbol) -> Option<Self> {
        let later_filled = match symbol {
            Symbol::Initial(_) => self.initial.is_some() || self.medial.is_some(),
            Symbol::Medial(_) => self.medial.is_some(),
            Symbol::Rime(_) => false,
            Symbol::Tone(_) => return None,
        };
        if later_filled || self.rime.is_some() || self.tone.is_some() {
            return None;
        }
        let mut next = self.clone();
        next.push(symbol);
        Some(next)
    }

    /// Whether typing on can reach a complete syllable that `known` accepts: the filled slots
    /// stay as they are, the slots after the last filled one are free, and any tone follows.
    pub fn completable(&self, known: impl Fn(u16) -> bool) -> bool {
        if self.tone.is_some() {
            return self.code().is_some_and(known);
        }
        let filled = [
            self.initial.is_some(),
            self.medial.is_some(),
            self.rime.is_some(),
        ];
        let last = filled.iter().rposition(|&f| f);
        let free = |slot: usize| last.is_none_or(|last| slot > last);
        let choices =
            |slot: usize, own: Option<char>, table: &'static [char]| -> Vec<Option<char>> {
                if free(slot) {
                    std::iter::once(None)
                        .chain(table.iter().copied().map(Some))
                        .collect()
                } else {
                    vec![own]
                }
            };
        let initials = choices(0, self.initial, &INITIALS);
        let medials = choices(1, self.medial, &MEDIALS);
        let rimes = choices(2, self.rime, &RIMES);
        initials.iter().any(|&initial| {
            medials.iter().any(|&medial| {
                rimes.iter().any(|&rime| {
                    TONES.iter().any(|&tone| {
                        let syllable = Self {
                            initial,
                            medial,
                            rime,
                            tone: Some(tone),
                        };
                        syllable.code().is_some_and(&known)
                    })
                })
            })
        })
    }

    /// Removes the most recently filled slot (tone → rime → medial → initial).
    pub fn pop(&mut self) -> bool {
        self.tone.take().is_some()
            || self.rime.take().is_some()
            || self.medial.take().is_some()
            || self.initial.take().is_some()
    }

    /// Compact code of a complete syllable, as stored in dictionaries
    /// (docs/adr/0011-dictionary-format-and-conversion.md): `initial << 9 | medial << 7 |
    /// rime << 3 | tone`, each slot 1-based with 0 for empty. `None` when incomplete.
    pub fn code(&self) -> Option<u16> {
        if !self.is_complete() {
            return None;
        }
        let tone = TONES.iter().position(|&t| Some(t) == self.tone)?;
        let tone = u16::try_from(tone + 1).ok()?;
        Some(
            (slot_index(&INITIALS, self.initial)? << 9)
                | (slot_index(&MEDIALS, self.medial)? << 7)
                | (slot_index(&RIMES, self.rime)? << 3)
                | tone,
        )
    }

    /// Inverse of [`Syllable::code`]; `None` for codes no complete syllable has.
    pub fn from_code(code: u16) -> Option<Self> {
        let tone = code & 0b111;
        let syllable = Self {
            initial: slot_char(&INITIALS, (code >> 9) & 0b1_1111).ok()?,
            medial: slot_char(&MEDIALS, (code >> 7) & 0b11).ok()?,
            rime: slot_char(&RIMES, (code >> 3) & 0b1111).ok()?,
            tone: Some(*TONES.get(usize::from(tone).checked_sub(1)?)?),
        };
        (code >> 14 == 0 && syllable.has_phonetic()).then_some(syllable)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParseSyllableError;

impl fmt::Display for ParseSyllableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not a Zhuyin syllable")
    }
}

impl std::error::Error for ParseSyllableError {}

/// Parses a complete syllable as dictionaries write it: symbols in initial, medial, rime
/// order, the first tone unmarked, and the neutral tone mark either before (as in CNS11643
/// and the Ministry of Education's dictionaries) or after the symbols.
impl FromStr for Syllable {
    type Err = ParseSyllableError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut chars = s.chars().peekable();
        let mut syllable = Syllable::default();
        if chars.next_if_eq(&'˙').is_some() {
            syllable.tone = Some(Tone::Neutral);
        }
        syllable.initial = chars.next_if(|c| INITIALS.contains(c));
        syllable.medial = chars.next_if(|c| MEDIALS.contains(c));
        syllable.rime = chars.next_if(|c| RIMES.contains(c));
        if syllable.tone.is_none() {
            let mark = chars.next_if(|&c| Tone::from_mark(c).is_some());
            syllable.tone = Some(mark.and_then(Tone::from_mark).unwrap_or(Tone::First));
        }
        if chars.next().is_some() || !syllable.has_phonetic() {
            return Err(ParseSyllableError);
        }
        Ok(syllable)
    }
}

impl fmt::Display for Syllable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for c in [self.initial, self.medial, self.rime].into_iter().flatten() {
            write!(f, "{c}")?;
        }
        if let Some(tone) = self.tone {
            f.write_str(tone.mark())?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn syllable(keys: &str) -> Syllable {
        let mut s = Syllable::default();
        for k in keys.chars() {
            s.push(standard_layout(k).expect("key in layout"));
        }
        s
    }

    #[test]
    fn layout_covers_all_37_symbols_and_4_tones() {
        let keys = "1qaz2wsxedcrfv5tgbyhnujm8ik,9ol.0p;/-6347";
        assert_eq!(keys.chars().count(), 41);
        assert!(keys.chars().all(|k| standard_layout(k).is_some()));
        assert_eq!(standard_layout('['), None);
        assert_eq!(standard_layout('A'), None);
    }

    #[test]
    fn builtin_layouts_cover_all_41_symbols() {
        for (kind, expected_keys) in [
            (
                BuiltInLayout::Standard,
                "1qaz2wsxedcrfv5tgbyhnujm8ik,9ol.0p;/-6347",
            ),
            (
                BuiltInLayout::Eten41,
                "bpmfdtnlvkhg7c,./j;'sexuaorwiqzy890-=2341",
            ),
            (
                BuiltInLayout::Ibm,
                "1234567890-qwertyuiopasdfghjkl;zxcvbnm,./",
            ),
        ] {
            let layout = ZhuyinLayout::builtin(kind);
            assert_eq!(expected_keys.chars().count(), 41);
            let mut seen = std::collections::HashSet::new();
            for k in expected_keys.chars() {
                let sym = layout.lookup(k).unwrap_or_else(|| panic!("{kind:?} {k}"));
                let label = match sym {
                    Symbol::Initial(c) | Symbol::Medial(c) | Symbol::Rime(c) => c.to_string(),
                    Symbol::Tone(t) => t.mark().to_owned(),
                };
                assert!(seen.insert(label), "duplicate symbol in {kind:?}");
                assert_eq!(layout.lookup(k.to_ascii_uppercase()), Some(sym));
            }
            assert_eq!(seen.len(), 41);
        }
        assert!(!ZhuyinLayout::STANDARD.has_letter_tone());
        assert!(!ZhuyinLayout::ETEN41.has_letter_tone());
        assert!(ZhuyinLayout::IBM.has_letter_tone());
        assert_eq!(
            ZhuyinLayout::ETEN41.lookup('\''),
            Some(Symbol::Initial('ㄘ'))
        );
        assert_eq!(ZhuyinLayout::ETEN41.lookup('='), Some(Symbol::Rime('ㄦ')));
        assert_eq!(
            ZhuyinLayout::IBM.lookup('m'),
            Some(Symbol::Tone(Tone::Second))
        );
    }

    #[test]
    fn custom_layouts_validate_magic_completeness_and_duplicates() {
        let mut lines = vec![KEYMAP_MAGIC.to_owned()];
        for (k, sym) in ETEN41_PAIRS {
            let key_name = SYMBOL_NAMES
                .iter()
                .find(|(c, _)| *c == k)
                .map_or_else(|| k.to_string(), |(_, n)| (*n).to_owned());
            let sym_text = match sym {
                Symbol::Initial(c) | Symbol::Medial(c) | Symbol::Rime(c) => c.to_string(),
                Symbol::Tone(t) => t.mark().to_owned(),
            };
            lines.push(format!("{key_name} = {sym_text}"));
        }
        let parsed = ZhuyinLayout::parse_custom(&lines.join("\n")).expect("valid custom");
        assert_eq!(parsed, ZhuyinLayout::ETEN41);

        assert_eq!(
            ZhuyinLayout::parse_custom("b = ㄅ\n"),
            Err(CustomLayoutError::BadMagic)
        );
        assert_eq!(
            ZhuyinLayout::parse_custom(&format!("{KEYMAP_MAGIC}\nb = ㄅ\n")),
            Err(CustomLayoutError::Incomplete)
        );
        assert_eq!(
            ZhuyinLayout::parse_custom(&format!("{KEYMAP_MAGIC}\nspace = ㄅ\n")),
            Err(CustomLayoutError::BadKey)
        );
        assert_eq!(
            ZhuyinLayout::parse_custom(&format!("{KEYMAP_MAGIC}\nb = ㄅ\nb = ㄆ\n")),
            Err(CustomLayoutError::DuplicateKey)
        );
        assert_eq!(
            ZhuyinLayout::parse_custom(&format!("{KEYMAP_MAGIC}\nb = ㄅ\np = ㄅ\n")),
            Err(CustomLayoutError::DuplicateSymbol)
        );
    }

    #[test]
    fn punctuation_keys_are_not_zhuyin_keys() {
        let keys = "<>'\":?![]{}()~";
        for key in keys.chars() {
            assert!(standard_punctuation(key).is_some(), "{key}");
            assert_eq!(standard_layout(key), None, "{key}");
        }
        let count = (' '..='~')
            .filter(|&c| standard_punctuation(c).is_some())
            .count();
        assert_eq!(count, keys.len());
    }

    #[test]
    fn ctrl_punctuation_keys_are_unshifted_except_the_exclamation_mark() {
        assert_eq!(ctrl_punctuation(',', false), Some('，'));
        assert_eq!(ctrl_punctuation(',', true), None);
        assert_eq!(ctrl_punctuation('!', true), Some('！'));
        assert_eq!(ctrl_punctuation('1', true), Some('！'));
        assert_eq!(ctrl_punctuation('1', false), None);
        assert_eq!(ctrl_punctuation('[', false), None);
    }

    #[test]
    fn composes_in_slot_order_regardless_of_key_order() {
        assert_eq!(syllable("su3").to_string(), "ㄋㄧˇ");
        assert_eq!(syllable("u3s").to_string(), "ㄋㄧˇ");
    }

    #[test]
    fn same_slot_replaces() {
        assert_eq!(syllable("1q").to_string(), "ㄆ");
    }

    #[test]
    fn bare_initials_are_not_syllables() {
        for keys in ["1", "q", "a", "e", "r", "v"] {
            assert!(syllable(keys).is_bare_initial(), "{keys}");
        }
        for keys in [
            "", "5", "t", "g", "b", "y", "h", "n", "u", "8", "1u", "a8", "ru",
        ] {
            assert!(!syllable(keys).is_bare_initial(), "{keys}");
        }
    }

    #[test]
    fn extended_follows_typing_order() {
        let next = |keys: &str, key: char| {
            syllable(keys)
                .extended(standard_layout(key).unwrap())
                .map(|s| s.to_string())
        };
        assert_eq!(next("", 's'), Some("ㄋ".into()));
        assert_eq!(next("s", 'u'), Some("ㄋㄧ".into()));
        assert_eq!(next("u", 'p'), Some("ㄧㄣ".into()));
        assert_eq!(next("5", 'k'), Some("ㄓㄜ".into()));
        assert_eq!(next("1", 'q'), None);
        assert_eq!(next("u", 's'), None);
        assert_eq!(next("8", 'u'), None);
        assert_eq!(next("5k", 'd'), None);
        assert_eq!(next("5k", 'o'), None);
        assert_eq!(next("5", '4'), None);
        assert_eq!(next("5k4", 'o'), None);
    }

    #[test]
    fn completable_checks_the_free_slots() {
        let known = ["ㄓㄜˋ", "ㄧㄣ"].map(|s| s.parse::<Syllable>().unwrap().code().unwrap());
        let known = |code| known.contains(&code);
        assert!(syllable("5").completable(known));
        assert!(syllable("5k").completable(known));
        assert!(syllable("u").completable(known));
        assert!(syllable("up").completable(known));
        assert!(syllable("5k4").completable(known));
        assert!(!syllable("5k3").completable(known));
        assert!(!syllable("5j").completable(known));
        assert!(!syllable("su").completable(known));
        assert!(!syllable("k").completable(known));
        assert!(Syllable::default().completable(known));
        assert!(!Syllable::default().completable(|_| false));
    }

    #[test]
    fn pop_removes_latest_slot() {
        let mut s = syllable("cl3");
        assert!(s.pop());
        assert_eq!(s.to_string(), "ㄏㄠ");
        assert!(s.pop() && s.pop());
        assert!(s.is_empty());
        assert!(!s.pop());
    }

    #[test]
    fn code_round_trips_every_complete_syllable() {
        let mut seen = std::collections::HashSet::new();
        for initial in std::iter::once(None).chain(INITIALS.map(Some)) {
            for medial in std::iter::once(None).chain(MEDIALS.map(Some)) {
                for rime in std::iter::once(None).chain(RIMES.map(Some)) {
                    for tone in TONES {
                        let s = Syllable {
                            initial,
                            medial,
                            rime,
                            tone: Some(tone),
                        };
                        let Some(code) = s.code() else {
                            assert!(!s.has_phonetic());
                            continue;
                        };
                        assert!(seen.insert(code), "duplicate code {code}");
                        assert_eq!(Syllable::from_code(code), Some(s));
                    }
                }
            }
        }
        assert_eq!(seen.len(), (22 * 4 * 14 - 1) * 5);
    }

    #[test]
    fn invalid_codes_and_incomplete_syllables_have_no_code() {
        assert_eq!(syllable("su").code(), None);
        assert_eq!(Syllable::from_code(0), None);
        assert_eq!(Syllable::from_code(1), None);
        assert_eq!(Syllable::from_code(22 << 9 | 1), None);
        assert_eq!(Syllable::from_code(14 << 3 | 1), None);
        assert_eq!(Syllable::from_code(1 << 3 | 6), None);
        assert_eq!(Syllable::from_code(1 << 14 | 1 << 3 | 1), None);
    }

    #[test]
    fn parses_dictionary_notation() {
        let parse = |s: &str| s.parse::<Syllable>().map(|s| s.to_string());
        assert_eq!(parse("ㄓㄜˋ"), Ok("ㄓㄜˋ".into()));
        let mut first_tone = syllable("gj");
        first_tone.push(Symbol::Tone(Tone::First));
        assert_eq!("ㄕㄨ".parse::<Syllable>(), Ok(first_tone));
        assert_eq!(parse("˙ㄍㄜ"), Ok("ㄍㄜ˙".into()));
        assert_eq!(parse("ㄍㄜ˙"), Ok("ㄍㄜ˙".into()));
        assert_eq!(parse("ㄦˊ"), Ok("ㄦˊ".into()));
        for bad in [
            "",
            "ˋ",
            "˙",
            "ㄜㄓ",
            "ㄓㄜˋˋ",
            "˙ㄍㄜ˙",
            "ㄓㄜ4",
            "a",
            "ㄓ ㄜ",
        ] {
            assert_eq!(bad.parse::<Syllable>(), Err(ParseSyllableError), "{bad:?}");
        }
    }

    #[test]
    fn completeness_requires_phonetic_and_tone() {
        assert!(!syllable("3").is_complete());
        assert!(!syllable("su").is_complete());
        assert!(syllable("su3").is_complete());
    }
}
