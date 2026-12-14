//! The punctuation marks Smart mode types with symbol keys, and which of them the user keeps
//! half-width (docs/adr/0034-punctuation-width.md).

use crate::zhuyin::{half_width_punctuation, standard_punctuation};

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

fn index(key: char) -> Option<usize> {
    MARKS.iter().position(|mark| mark.key == key)
}

/// The key of the mark `c` names: the key's own character or the mark in either width.
pub fn key_of(c: char) -> Option<char> {
    MARKS
        .iter()
        .find(|mark| c == mark.key || c == mark.full_width || c == mark.half_width)
        .map(|mark| mark.key)
}

/// A set of the marks of [`MARKS`], by key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct MarkSet(u16);

impl MarkSet {
    pub const EMPTY: Self = Self(0);

    pub fn contains(self, key: char) -> bool {
        index(key).is_some_and(|i| self.0 & (1 << i) != 0)
    }

    /// `self` with the mark of `key` in it or not; unchanged for a key that is not a mark.
    #[must_use]
    pub fn with(self, key: char, on: bool) -> Self {
        match index(key) {
            Some(i) if on => Self(self.0 | (1 << i)),
            Some(i) => Self(self.0 & !(1 << i)),
            None => self,
        }
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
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
}
