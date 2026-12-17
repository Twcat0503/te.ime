//! The punctuation marks Smart mode types with symbol keys, presets, custom overrides,
//! modifier punctuation, and half-width selections (docs/adr/0034, 0037, 0041).

use std::collections::BTreeMap;

use crate::key::{HOTKEY_MODIFIERS, Modifiers, us_key};
use crate::keymap::{BindKey, KeyTrigger, SYMBOL_NAMES};
use crate::zhuyin::{ZhuyinLayout, half_width_punctuation, standard_punctuation};

/// One mark of [`MARKS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mark {
    /// The character a US layout reports for the key (`<` for Shift+,).
    pub key: char,
    pub full_width: char,
    pub half_width: char,
    /// The keys pressed, as settings windows show them.
    pub typed: &'static str,
}

const fn mark(key: char, typed: &'static str) -> Mark {
    let (Some(full_width), Some(half_width)) =
        (standard_punctuation(key), half_width_punctuation(key))
    else {
        panic!("not a punctuation key");
    };
    Mark {
        key,
        full_width,
        half_width,
        typed,
    }
}

/// Every mark, in the order settings list them.
pub const MARKS: [Mark; 14] = [
    mark('<', "Shift＋,"),
    mark('>', "Shift＋."),
    mark('\'', "'"),
    mark('"', "Shift＋'"),
    mark(':', "Shift＋;"),
    mark('?', "Shift＋/"),
    mark('!', "Shift＋1"),
    mark('[', "["),
    mark(']', "]"),
    mark('{', "Shift＋["),
    mark('}', "Shift＋]"),
    mark('(', "Shift＋9"),
    mark(')', "Shift＋0"),
    mark('~', "Shift＋`"),
];

/// The key of the mark `c` names: the key's own character or the mark in either width.
pub fn key_of(c: char) -> Option<char> {
    MARKS
        .iter()
        .find(|mark| c == mark.key || c == mark.full_width || c == mark.half_width)
        .map(|mark| mark.key)
}

/// A set of the marks of [`MARKS`], by key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct MarkSet(u128);

impl MarkSet {
    pub const EMPTY: Self = Self(0);

    pub fn contains(self, key: char) -> bool {
        Self::bit(key).is_some_and(|bit| (self.0 & bit) != 0)
    }

    pub fn with(self, key: char, on: bool) -> Self {
        let Some(bit) = Self::bit(key) else {
            return self;
        };
        if on {
            Self(self.0 | bit)
        } else {
            Self(self.0 & !bit)
        }
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn keys(self) -> impl Iterator<Item = char> {
        (0x21u8..=0x7Eu8)
            .map(char::from)
            .filter(move |&key| self.contains(key))
    }

    fn bit(key: char) -> Option<u128> {
        if key.is_ascii_punctuation() {
            Some(1u128 << (key as u32 - 0x20))
        } else {
            None
        }
    }

    /// Marks named one character each, as [`key_of`] reads them, between any whitespace;
    /// `None` if any character names none.
    pub fn parse(text: &str) -> Option<Self> {
        text.chars()
            .filter(|c| !c.is_whitespace())
            .try_fold(Self::EMPTY, |set, c| Some(set.with(key_of(c)?, true)))
    }

    /// As the settings file writes it: the full-width marks in [`MARKS`] order, spaced.
    pub fn to_text(self) -> String {
        let marks: Vec<String> = MARKS
            .iter()
            .filter(|mark| self.contains(mark.key))
            .map(|mark| mark.full_width.to_string())
            .collect();
        marks.join(" ")
    }
}

/// Built-in Smart-mode punctuation key tables (docs/adr/0041).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum PunctuationPreset {
    #[default]
    Standard,
    Mac,
}

impl PunctuationPreset {
    pub const ALL: [Self; 2] = [Self::Standard, Self::Mac];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Mac => "mac",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Standard => "標準（小麥／新酷音）",
            Self::Mac => "Mac 鍵盤（Apple 內建）",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "standard" => Some(Self::Standard),
            "mac" => Some(Self::Mac),
            _ => None,
        }
    }
}

/// User override for one unshifted/shifted `punct.<key>` entry.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PunctOverride {
    Disabled,
    Text {
        full_width: String,
        half_width: String,
    },
}

/// Normalized key combination (`CONTROL`/`ALT`/`SUPER` + optional `SHIFT` + base char) for `mod_punct.*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModPunctKey {
    pub modifiers: Modifiers,
    pub key: char,
}

impl ModPunctKey {
    pub fn new(modifiers: Modifiers, key: char) -> Option<Self> {
        let mods = Modifiers::from_bits_truncate(modifiers.bits() & HOTKEY_MODIFIERS);
        if !mods.has_shortcut_modifier() {
            return None;
        }
        let (base, shifted) = us_key(key);
        let base = base.to_ascii_lowercase();
        if !base.is_ascii_graphic() {
            return None;
        }
        let shifted = shifted || key.is_ascii_uppercase();
        let mods = if shifted {
            mods | Modifiers::SHIFT
        } else {
            mods
        };
        Some(Self {
            modifiers: mods,
            key: base,
        })
    }

    pub fn parse(text: &str) -> Option<Self> {
        let KeyTrigger::Press {
            key: BindKey::Char(c),
            modifiers,
        } = KeyTrigger::parse(text)?
        else {
            return None;
        };
        Self::new(modifiers, c)
    }

    pub fn to_text(self) -> String {
        KeyTrigger::Press {
            key: BindKey::Char(self.key),
            modifiers: self.modifiers,
        }
        .to_text()
    }

    pub fn from_event(key: char, modifiers: Modifiers) -> Option<Self> {
        Self::new(modifiers, key)
    }
}

/// User override for one `mod_punct.<combo>` entry.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ModPunctOverride {
    Disabled,
    Text(String),
}

/// One active Smart-mode punctuation key exposed to settings and runtime lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PunctMark {
    pub key: char,
    pub full_width: String,
    pub half_width: String,
    pub typed: String,
}

/// Resolved Smart-mode punctuation tables for the active Zhuyin layout, preset, and overrides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PunctuationMap {
    marks: Vec<PunctMark>,
    by_key: BTreeMap<char, usize>,
    mod_marks: BTreeMap<ModPunctKey, String>,
}

impl Default for PunctuationMap {
    fn default() -> Self {
        Self::new(
            &ZhuyinLayout::STANDARD,
            PunctuationPreset::Standard,
            &BTreeMap::new(),
            &BTreeMap::new(),
            false,
        )
    }
}

impl PunctuationMap {
    pub fn new(
        layout: &ZhuyinLayout,
        preset: PunctuationPreset,
        punct_overrides: &BTreeMap<char, PunctOverride>,
        mod_punct_overrides: &BTreeMap<ModPunctKey, ModPunctOverride>,
        ctrl_punctuation: bool,
    ) -> Self {
        let mut marks = Vec::new();
        let mut order: Vec<(char, String, String)> = Vec::new();

        match preset {
            PunctuationPreset::Standard => {
                for m in MARKS {
                    order.push((m.key, m.full_width.to_string(), m.half_width.to_string()));
                }
            }
            PunctuationPreset::Mac => {
                for m in MARKS {
                    if matches!(m.key, '\'' | '"') {
                        continue;
                    }
                    if m.key == '<' {
                        order.push(('<', "，".to_owned(), ",".to_owned()));
                        order.push(('>', "。".to_owned(), ".".to_owned()));
                        order.push(('\\', "、".to_owned(), "\\".to_owned()));
                        continue;
                    }
                    if m.key == '>' {
                        continue;
                    }
                    order.push((m.key, m.full_width.to_string(), m.half_width.to_string()));
                }
            }
        }

        let mut custom_keys: Vec<char> = punct_overrides
            .keys()
            .copied()
            .filter(|k| !order.iter().any(|(existing, _, _)| existing == k))
            .collect();
        custom_keys.sort_unstable();
        for key in custom_keys {
            order.push((key, key.to_string(), key.to_string()));
        }

        for (key, default_full, default_half) in order {
            if layout.uses_key(key) {
                continue;
            }
            let (full_width, half_width) = match punct_overrides.get(&key) {
                Some(PunctOverride::Disabled) => continue,
                Some(PunctOverride::Text {
                    full_width,
                    half_width,
                }) => (full_width.clone(), half_width.clone()),
                None => {
                    if default_full == key.to_string() && default_half == key.to_string() {
                        continue;
                    }
                    (default_full, default_half)
                }
            };
            marks.push(PunctMark {
                key,
                full_width,
                half_width,
                typed: typed_label(key),
            });
        }

        let by_key = marks.iter().enumerate().map(|(i, m)| (m.key, i)).collect();

        let mut mod_marks = BTreeMap::new();
        if preset == PunctuationPreset::Mac {
            for (spec, text) in [
                ("alt+semicolon", "；"),
                ("alt+minus", "—"),
                ("alt+shift+comma", "《"),
                ("alt+shift+period", "》"),
            ] {
                if let Some(k) = ModPunctKey::parse(spec) {
                    mod_marks.insert(k, text.to_owned());
                }
            }
        }
        if ctrl_punctuation {
            for (spec, text) in [
                ("ctrl+comma", "，"),
                ("ctrl+period", "。"),
                ("ctrl+quote", "、"),
                ("ctrl+semicolon", "；"),
                ("ctrl+slash", "？"),
                ("ctrl+shift+1", "！"),
            ] {
                if let Some(k) = ModPunctKey::parse(spec) {
                    mod_marks.insert(k, text.to_owned());
                }
            }
        }
        for (key, ov) in mod_punct_overrides {
            match ov {
                ModPunctOverride::Disabled => {
                    mod_marks.remove(key);
                }
                ModPunctOverride::Text(text) => {
                    mod_marks.insert(*key, text.clone());
                }
            }
        }

        Self {
            marks,
            by_key,
            mod_marks,
        }
    }

    pub fn marks(&self) -> &[PunctMark] {
        &self.marks
    }

    pub fn mark(&self, key: char) -> Option<&PunctMark> {
        self.by_key.get(&key).map(|&i| &self.marks[i])
    }

    pub fn lookup(&self, key: char, chinese: bool, half_width: MarkSet) -> Option<&str> {
        let mark = self.mark(key)?;
        if !chinese || half_width.contains(key) {
            Some(mark.half_width.as_str())
        } else {
            Some(mark.full_width.as_str())
        }
    }

    pub fn lookup_mod(&self, key: char, modifiers: Modifiers) -> Option<&str> {
        let mod_key = ModPunctKey::from_event(key, modifiers)?;
        self.mod_marks.get(&mod_key).map(String::as_str)
    }

    pub fn mod_keys(&self) -> impl Iterator<Item = ModPunctKey> + '_ {
        self.mod_marks.keys().copied()
    }

    /// Parses space/unspaced tokens matching active `full_width` (preferred), `half_width`, or key char.
    /// Returns `None` if any non-whitespace token names no active mark.
    pub fn parse_half_width(&self, text: &str) -> Option<MarkSet> {
        let mut set = MarkSet::EMPTY;
        for token in text.split_whitespace() {
            if let Some(key) = self.find_key_by_token(token) {
                set = set.with(key, true);
                continue;
            }
            for c in token.chars() {
                let mut buf = [0u8; 4];
                let s = c.encode_utf8(&mut buf);
                set = set.with(self.find_key_by_token(s)?, true);
            }
        }
        Some(set)
    }

    pub fn format_half_width(&self, set: MarkSet) -> String {
        let tokens: Vec<&str> = self
            .marks
            .iter()
            .filter(|m| set.contains(m.key))
            .map(|m| m.full_width.as_str())
            .collect();
        tokens.join(" ")
    }

    fn find_key_by_token(&self, token: &str) -> Option<char> {
        self.marks
            .iter()
            .find(|m| m.full_width == token)
            .or_else(|| self.marks.iter().find(|m| m.half_width == token))
            .or_else(|| {
                let mut chars = token.chars();
                let c = chars.next()?;
                chars.next().is_none().then(|| self.mark(c)).flatten()
            })
            .map(|m| m.key)
    }
}

pub fn parse_punct_key(text: &str) -> Option<char> {
    let normalized = text.trim().to_ascii_lowercase();
    if normalized.is_empty() {
        return None;
    }
    let mut chars = normalized.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        // Direct single ASCII punctuation character (`=`, `'`, `"`, etc. — note `=` needs named `equal` in INI keys).
        if c.is_ascii_punctuation() {
            return Some(text.trim().chars().next().unwrap_or(c));
        }
        return None;
    }
    let (shifted, key_part) = match normalized.strip_prefix("shift+") {
        Some(rest) => (true, rest),
        None => (false, normalized.as_str()),
    };
    let unshifted = if let Some(&(ch, _)) = SYMBOL_NAMES.iter().find(|(_, name)| *name == key_part)
    {
        ch
    } else {
        let mut rest = key_part.chars();
        let ch = rest.next()?;
        if rest.next().is_some() || !shifted || !ch.is_ascii_digit() {
            return None;
        }
        ch
    };
    if !shifted {
        return Some(unshifted);
    }
    shifted_us_char(unshifted)
}

pub fn format_punct_key(key: char) -> String {
    if let Some(&(_, name)) = SYMBOL_NAMES.iter().find(|(ch, _)| *ch == key) {
        return name.to_owned();
    }
    if let Some((base, true)) = normalize_char(key) {
        if let Some(&(_, name)) = SYMBOL_NAMES.iter().find(|(ch, _)| *ch == base) {
            return format!("shift+{name}");
        }
        if base.is_ascii_digit() {
            return format!("shift+{base}");
        }
    }
    key.to_string()
}

pub fn parse_punct_override(raw: &str, key: char) -> Option<PunctOverride> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.eq_ignore_ascii_case("none") {
        return Some(PunctOverride::Disabled);
    }
    if let Some((full, half)) = trimmed.split_once('|') {
        let full = full.trim();
        let half = half.trim();
        if full.is_empty() || half.is_empty() || has_control(full) || has_control(half) {
            return None;
        }
        return Some(PunctOverride::Text {
            full_width: full.to_owned(),
            half_width: half.to_owned(),
        });
    }
    if has_control(trimmed) {
        return None;
    }
    Some(PunctOverride::Text {
        full_width: trimmed.to_owned(),
        half_width: key.to_string(),
    })
}

pub fn format_punct_override(ov: &PunctOverride, key: char) -> String {
    match ov {
        PunctOverride::Disabled => "none".to_owned(),
        PunctOverride::Text {
            full_width,
            half_width,
        } => {
            if *half_width == key.to_string() {
                full_width.clone()
            } else {
                format!("{full_width}|{half_width}")
            }
        }
    }
}

pub fn parse_mod_punct_override(raw: &str) -> Option<ModPunctOverride> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || has_control(trimmed) {
        return None;
    }
    if trimmed.eq_ignore_ascii_case("none") {
        Some(ModPunctOverride::Disabled)
    } else {
        Some(ModPunctOverride::Text(trimmed.to_owned()))
    }
}

pub fn format_mod_punct_override(ov: &ModPunctOverride) -> &str {
    match ov {
        ModPunctOverride::Disabled => "none",
        ModPunctOverride::Text(text) => text.as_str(),
    }
}

fn has_control(s: &str) -> bool {
    s.chars().any(char::is_control)
}

fn normalize_char(c: char) -> Option<(char, bool)> {
    if !c.is_ascii_graphic() {
        return None;
    }
    unshifted_us_char(c)
}

fn unshifted_us_char(c: char) -> Option<(char, bool)> {
    let pair = match c {
        '<' => (',', true),
        '>' => ('.', true),
        '?' => ('/', true),
        ':' => (';', true),
        '"' => ('\'', true),
        '|' => ('\\', true),
        '{' => ('[', true),
        '}' => (']', true),
        '_' => ('-', true),
        '+' => ('=', true),
        '~' => ('`', true),
        '!' => ('1', true),
        '@' => ('2', true),
        '#' => ('3', true),
        '$' => ('4', true),
        '%' => ('5', true),
        '^' => ('6', true),
        '&' => ('7', true),
        '*' => ('8', true),
        '(' => ('9', true),
        ')' => ('0', true),
        _ if c.is_ascii_lowercase() || c.is_ascii_digit() => (c, false),
        _ if c.is_ascii_uppercase() => (c.to_ascii_lowercase(), true),
        _ if SYMBOL_NAMES.iter().any(|(ch, _)| *ch == c) => (c, false),
        _ => return None,
    };
    Some(pair)
}

fn shifted_us_char(unshifted: char) -> Option<char> {
    Some(match unshifted {
        ',' => '<',
        '.' => '>',
        '/' => '?',
        ';' => ':',
        '\'' => '"',
        '\\' => '|',
        '[' => '{',
        ']' => '}',
        '-' => '_',
        '=' => '+',
        '`' => '~',
        '1' => '!',
        '2' => '@',
        '3' => '#',
        '4' => '$',
        '5' => '%',
        '6' => '^',
        '7' => '&',
        '8' => '*',
        '9' => '(',
        '0' => ')',
        _ => return None,
    })
}

fn typed_label(key: char) -> String {
    if let Some(mark) = MARKS.iter().find(|m| m.key == key) {
        return mark.typed.to_owned();
    }
    match normalize_char(key) {
        Some((base, true)) => format!("Shift＋{}", base),
        _ => key.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_punctuation_key_is_a_mark_once() {
        let keys: Vec<char> = (' '..='~')
            .filter(|&c| standard_punctuation(c).is_some())
            .collect();
        assert_eq!(keys.len(), MARKS.len());
        for key in keys {
            assert_eq!(MARKS.iter().filter(|mark| mark.key == key).count(), 1);
        }
    }

    #[test]
    fn half_width_is_the_key_except_comma_period_and_semicolon() {
        let changed: Vec<(char, char)> = MARKS
            .iter()
            .filter(|mark| mark.half_width != mark.key)
            .map(|mark| (mark.key, mark.half_width))
            .collect();
        assert_eq!(changed, [('<', ','), ('>', '.'), ('"', ';')]);
    }

    #[test]
    fn every_character_names_one_mark() {
        for mark in MARKS {
            for c in [mark.key, mark.full_width, mark.half_width] {
                assert_eq!(key_of(c), Some(mark.key), "{c}");
            }
        }
        assert_eq!(key_of('@'), None);
        assert_eq!(key_of('a'), None);
    }

    #[test]
    fn sets_read_any_form_and_write_full_width_marks() {
        let set = MarkSet::parse(" （ ) ~ , ").unwrap();
        for key in ['(', ')', '~', '<'] {
            assert!(set.contains(key), "{key}");
        }
        assert!(!set.contains('>'));
        assert_eq!(set.to_text(), "， （ ） ～");
        assert_eq!(MarkSet::parse(&set.to_text()), Some(set));
        assert_eq!(MarkSet::parse(""), Some(MarkSet::EMPTY));
        assert_eq!(MarkSet::EMPTY.to_text(), "");
        assert_eq!(MarkSet::parse("( @"), None);
    }

    #[test]
    fn marks_go_in_and_out() {
        let set = MarkSet::EMPTY
            .with('[', true)
            .with(']', true)
            .with('[', false);
        assert!(!set.contains('[') && set.contains(']'));
        assert_eq!(set.with('a', true), set);
        assert!(set.with(']', false).is_empty());
    }

    #[test]
    fn mac_preset_and_overrides_work_with_layout_protection() {
        let mac = PunctuationMap::new(
            &ZhuyinLayout::STANDARD,
            PunctuationPreset::Mac,
            &BTreeMap::new(),
            &BTreeMap::new(),
            false,
        );
        assert_eq!(mac.lookup('\\', true, MarkSet::EMPTY), Some("、"));
        assert_eq!(mac.lookup('\\', false, MarkSet::EMPTY), Some("\\"));
        assert_eq!(mac.lookup('\'', true, MarkSet::EMPTY), None);
        assert_eq!(mac.lookup('"', true, MarkSet::EMPTY), None);
        assert_eq!(mac.lookup_mod(';', Modifiers::ALT), Some("；"));
        assert_eq!(mac.lookup_mod('-', Modifiers::ALT), Some("—"));
        assert_eq!(
            mac.lookup_mod(',', Modifiers::ALT | Modifiers::SHIFT),
            Some("《")
        );
        assert_eq!(
            mac.lookup_mod('<', Modifiers::ALT | Modifiers::SHIFT),
            Some("《")
        );

        let hw = mac.parse_half_width("、 ，").unwrap();
        assert_eq!(mac.lookup('\\', true, hw), Some("\\"));
        assert_eq!(mac.lookup('<', true, hw), Some(","));
        assert_eq!(mac.format_half_width(hw), "， 、");

        let mut punct_ov = BTreeMap::new();
        punct_ov.insert(
            '\'',
            PunctOverride::Text {
                full_width: "、".to_owned(),
                half_width: "'".to_owned(),
            },
        );
        punct_ov.insert(
            '_',
            PunctOverride::Text {
                full_width: "……".to_owned(),
                half_width: "_".to_owned(),
            },
        );
        let eten = PunctuationMap::new(
            &ZhuyinLayout::ETEN41,
            PunctuationPreset::Standard,
            &punct_ov,
            &BTreeMap::new(),
            true,
        );
        // ETen41 uses `'` as ㄘ, so neither Standard's `'` nor `punct.quote` takes it over.
        assert_eq!(eten.lookup('\'', true, MarkSet::EMPTY), None);
        assert_eq!(eten.lookup('_', true, MarkSet::EMPTY), Some("……"));
        assert_eq!(eten.lookup('_', false, MarkSet::EMPTY), Some("_"));
        assert_eq!(
            eten.lookup_mod('1', Modifiers::CONTROL | Modifiers::SHIFT),
            Some("！")
        );
        assert_eq!(eten.lookup_mod('!', Modifiers::CONTROL), Some("！"));
        assert_eq!(eten.lookup_mod('1', Modifiers::CONTROL), None);
        assert_eq!(
            mac.parse_half_width("（） ~"),
            Some(
                MarkSet::EMPTY
                    .with('(', true)
                    .with(')', true)
                    .with('~', true)
            )
        );
        assert_eq!(
            parse_punct_key("shift+backslash").map(format_punct_key),
            Some("shift+backslash".to_owned())
        );
    }
}
