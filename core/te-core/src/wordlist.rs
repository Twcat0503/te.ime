//! English word list that tells where English typed without a space ends and Zhuyin starts
//! (docs/adr/0019-split-english-before-zhuyin.md).

use std::borrow::Cow;
use std::cmp::Ordering;
use std::fmt;

/// English words in lowercase ASCII letters, one per line, sorted and unique; lookups ignore
/// case. The text is searched in place, so an embedded list costs no memory per process.
#[derive(Clone)]
pub struct WordList {
    text: Cow<'static, str>,
    len: usize,
}

/// The first line of a stored word list that is not a lowercase word after the one before
/// it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordListError {
    pub line: usize,
}

impl fmt::Display for WordListError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "word list line {}: not a lowercase word after the previous line",
            self.line
        )
    }
}

impl std::error::Error for WordListError {}

impl WordList {
    /// Keeps the lines that are only ASCII letters, in lowercase; other lines (comments,
    /// words with an apostrophe or an accent) are skipped.
    pub fn from_text(text: &str) -> Self {
        let mut words: Vec<String> = text
            .lines()
            .map(str::trim)
            .filter(|w| !w.is_empty() && w.bytes().all(|b| b.is_ascii_alphabetic()))
            .map(str::to_ascii_lowercase)
            .collect();
        words.sort_unstable();
        words.dedup();
        let len = words.len();
        let mut stored = String::with_capacity(words.iter().map(|w| w.len() + 1).sum());
        for word in &words {
            stored.push_str(word);
            stored.push('\n');
        }
        Self {
            text: Cow::Owned(stored),
            len,
        }
    }

    /// A list already in the stored form, such as one generated at build time: every line a
    /// lowercase word ending in `\n`, sorted and unique.
    pub fn from_static(text: &'static str) -> Result<Self, WordListError> {
        let mut previous: Option<&str> = None;
        let mut len = 0;
        for (i, word) in text.split_inclusive('\n').enumerate() {
            let in_order = word
                .strip_suffix('\n')
                .filter(|w| !w.is_empty() && w.bytes().all(|b| b.is_ascii_lowercase()))
                .filter(|w| previous.is_none_or(|p| p < *w));
            let Some(word) = in_order else {
                return Err(WordListError { line: i + 1 });
            };
            previous = Some(word);
            len += 1;
        }
        Ok(Self {
            text: Cow::Borrowed(text),
            len,
        })
    }

    /// The stored form, which [`WordList::from_static`] accepts: lowercase words, sorted and
    /// unique, each ending in `\n`.
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Whether `word` is listed, ignoring ASCII case.
    pub fn contains(&self, word: &str) -> bool {
        self.first_with_prefix(word)
            .is_some_and(|(line, _)| line.len() == word.len())
    }

    /// Whether any listed word starts with `prefix`, ignoring ASCII case.
    pub fn has_prefix(&self, prefix: &str) -> bool {
        self.first_with_prefix(prefix)
            .is_some_and(|(line, _)| !line.is_empty())
    }

    /// Whether any listed word starts with `prefix` and has at least one more letter, ignoring
    /// ASCII case.
    pub fn has_longer_prefix(&self, prefix: &str) -> bool {
        let Some((line, next_start)) = self.first_with_prefix(prefix) else {
            return false;
        };
        if line.len() > prefix.len() {
            return true;
        }
        // `line` is an exact match; since words are sorted and unique, any longer extension sits
        // on the very next line.
        let text = self.text.as_bytes();
        if next_start >= text.len() {
            return false;
        }
        let next_end = next_start
            + text[next_start..]
                .iter()
                .position(|&b| b == b'\n')
                .unwrap_or(text.len() - next_start);
        let next = &text[next_start..next_end];
        next.len() > prefix.len() && starts_with_ignore_ascii_case(next, prefix)
    }

    fn first_with_prefix(&self, prefix: &str) -> Option<(&[u8], usize)> {
        if prefix.is_empty() || !prefix.bytes().all(|b| b.is_ascii_alphabetic()) {
            return None;
        }
        let text = self.text.as_bytes();
        let (mut low, mut high) = (0, text.len());
        while low < high {
            let middle = low + (high - low) / 2;
            let start = text[low..middle]
                .iter()
                .rposition(|&b| b == b'\n')
                .map_or(low, |i| low + i + 1);
            let end = start
                + text[start..]
                    .iter()
                    .position(|&b| b == b'\n')
                    .unwrap_or(text.len() - start);
            let line = &text[start..end];
            if line
                .iter()
                .copied()
                .cmp(prefix.bytes().map(|b| b.to_ascii_lowercase()))
                == Ordering::Less
            {
                low = end + 1;
            } else {
                high = start;
            }
        }
        if low >= text.len() {
            return None;
        }
        let end = low
            + text[low..]
                .iter()
                .position(|&b| b == b'\n')
                .unwrap_or(text.len() - low);
        let line = &text[low..end];
        starts_with_ignore_ascii_case(line, prefix).then_some((line, end + 1))
    }
}

fn starts_with_ignore_ascii_case(line: &[u8], prefix: &str) -> bool {
    line.len() >= prefix.len()
        && line[..prefix.len()]
            .iter()
            .zip(prefix.bytes())
            .all(|(&a, b)| a == b.to_ascii_lowercase())
}

impl fmt::Debug for WordList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WordList").field("len", &self.len).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_text_keeps_lowercase_letters_sorted_and_unique() {
        let list =
            WordList::from_text("# comment\nWorld\nhello\n\nworld\ndon't\ncafé\n  iPhone \n");
        assert_eq!(list.len(), 3);
        assert_eq!(list.text(), "hello\niphone\nworld\n");
    }

    #[test]
    fn contains_ignores_case_and_finds_every_word() {
        let words = ["a", "ab", "abc", "b", "iphone", "zebra", "zz"];
        let list = WordList::from_text(&words.join("\n"));
        for word in words {
            assert!(list.contains(word), "{word}");
            assert!(list.contains(&word.to_ascii_uppercase()), "{word}");
        }
        for word in [
            "", "aa", "abd", "c", "iphon", "iphones", "zzz", "a b", "ab'",
        ] {
            assert!(!list.contains(word), "{word}");
        }
        assert!(!WordList::from_text("").contains("a"));
    }

    #[test]
    fn from_static_accepts_only_the_stored_form() {
        let list = WordList::from_static("cat\ncats\ndog\n").expect("stored form");
        assert_eq!(list.len(), 3);
        assert!(list.contains("Cats"));
        assert!(WordList::from_static("").expect("empty").is_empty());
        for (text, line) in [
            ("dog\ncat\n", 2),
            ("cat\ncat\n", 2),
            ("cat\nDog\n", 2),
            ("cat\n\ndog\n", 2),
            ("cat\ndog", 2),
            ("it's\n", 1),
        ] {
            assert_eq!(
                WordList::from_static(text).unwrap_err(),
                WordListError { line },
                "{text:?}"
            );
        }
    }

    #[test]
    fn prefix_queries_distinguish_exact_from_longer_words() {
        let list = WordList::from_text("am\namazing\nrm\nsmall\n");
        assert!(list.has_prefix("am"));
        assert!(list.has_prefix("AM"));
        assert!(list.has_longer_prefix("am"));
        assert!(list.has_prefix("sm"));
        assert!(list.has_longer_prefix("sm"));
        assert!(list.has_prefix("rm"));
        assert!(!list.has_longer_prefix("rm"));
        assert!(!list.has_prefix(""));
        assert!(!list.has_prefix("zz"));
        assert!(!list.has_longer_prefix("small"));
        assert!(!list.has_prefix("a1"));
        assert!(!WordList::from_text("").has_prefix("a"));
    }
}
