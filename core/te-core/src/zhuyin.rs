//! Zhuyin (Bopomofo) symbols, the standard (大千) keyboard layout and syllable composition.

use std::fmt;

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
    use Symbol::{Initial, Medial, Rime};
    let symbol = match key {
        '1' => Initial('ㄅ'),
        'q' => Initial('ㄆ'),
        'a' => Initial('ㄇ'),
        'z' => Initial('ㄈ'),
        '2' => Initial('ㄉ'),
        'w' => Initial('ㄊ'),
        's' => Initial('ㄋ'),
        'x' => Initial('ㄌ'),
        'e' => Initial('ㄍ'),
        'd' => Initial('ㄎ'),
        'c' => Initial('ㄏ'),
        'r' => Initial('ㄐ'),
        'f' => Initial('ㄑ'),
        'v' => Initial('ㄒ'),
        '5' => Initial('ㄓ'),
        't' => Initial('ㄔ'),
        'g' => Initial('ㄕ'),
        'b' => Initial('ㄖ'),
        'y' => Initial('ㄗ'),
        'h' => Initial('ㄘ'),
        'n' => Initial('ㄙ'),
        'u' => Medial('ㄧ'),
        'j' => Medial('ㄨ'),
        'm' => Medial('ㄩ'),
        '8' => Rime('ㄚ'),
        'i' => Rime('ㄛ'),
        'k' => Rime('ㄜ'),
        ',' => Rime('ㄝ'),
        '9' => Rime('ㄞ'),
        'o' => Rime('ㄟ'),
        'l' => Rime('ㄠ'),
        '.' => Rime('ㄡ'),
        '0' => Rime('ㄢ'),
        'p' => Rime('ㄣ'),
        ';' => Rime('ㄤ'),
        '/' => Rime('ㄥ'),
        '-' => Rime('ㄦ'),
        '6' => Symbol::Tone(Tone::Second),
        '3' => Symbol::Tone(Tone::Third),
        '4' => Symbol::Tone(Tone::Fourth),
        '7' => Symbol::Tone(Tone::Neutral),
        _ => return None,
    };
    Some(symbol)
}

/// A Zhuyin syllable being typed. A symbol replaces whatever already occupies its slot,
/// matching the behaviour of mainstream Taiwanese IMEs.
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

    pub fn is_complete(&self) -> bool {
        self.has_phonetic() && self.tone.is_some()
    }

    pub fn push(&mut self, symbol: Symbol) {
        match symbol {
            Symbol::Initial(c) => self.initial = Some(c),
            Symbol::Medial(c) => self.medial = Some(c),
            Symbol::Rime(c) => self.rime = Some(c),
            Symbol::Tone(t) => self.tone = Some(t),
        }
    }

    /// Removes the most recently filled slot (tone → rime → medial → initial).
    pub fn pop(&mut self) -> bool {
        self.tone.take().is_some()
            || self.rime.take().is_some()
            || self.medial.take().is_some()
            || self.initial.take().is_some()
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
    fn composes_in_slot_order_regardless_of_key_order() {
        assert_eq!(syllable("su3").to_string(), "ㄋㄧˇ");
        assert_eq!(syllable("u3s").to_string(), "ㄋㄧˇ");
    }

    #[test]
    fn same_slot_replaces() {
        assert_eq!(syllable("1q").to_string(), "ㄆ");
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
    fn completeness_requires_phonetic_and_tone() {
        assert!(!syllable("3").is_complete());
        assert!(!syllable("su").is_complete());
        assert!(syllable("su3").is_complete());
    }
}
