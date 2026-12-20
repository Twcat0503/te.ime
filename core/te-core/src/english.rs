//! English words with their case and apostrophes, for the candidates of an English stretch
//! (docs/adr/0038-english-word-selection.md).

use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::fmt;

/// The most candidates an English stretch lists: five pages of nine.
pub const MAX_ENGLISH_CANDIDATES: usize = 45;

/// The most tiers [`EnglishWords::from_tiers`] takes: a tier is stored as one digit.
pub const MAX_TIERS: usize = 10;

/// How candidates follow letter case (the `english_case_variants` setting).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CaseVariants {
    /// The word list's spelling (`iphone` gives `iPhone`), capitalized or in capitals when the
    /// input is.
    #[default]
    Canonical,
    /// Also the capitalized and all-capitals forms of a listed input.
    All,
    /// Only the case of the input; apostrophes still come from the word list.
    Off,
}

/// Words sorted by their key — the letters in lowercase, apostrophes left out — so that the
/// words a typed stretch starts are next to each other. Each word has a tier, 0 for the most
/// common, from the list it first appears in. Stored as one line per word, the tier digit
/// then the word, sorted by key, tier and word; the text is searched in place, so an embedded
/// list costs no memory per process.
#[derive(Clone)]
pub struct EnglishWords {
    text: Cow<'static, str>,
    len: usize,
}

/// The first line of a stored list that is not a tier and a word after the line before it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnglishWordsError {
    pub line: usize,
}

impl fmt::Display for EnglishWordsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "English word list line {}: not a tier and a word after the previous line",
            self.line
        )
    }
}

impl std::error::Error for EnglishWordsError {}

impl EnglishWords {
    /// Word lists from the most common words to the least, such as SCOWL's sizes: a word gets
    /// the tier of the first list it is in. Only words of ASCII letters and apostrophes are
    /// kept (no accents: they cannot be typed). Lists past [`MAX_TIERS`] are ignored.
    pub fn from_tiers(tiers: &[&str]) -> Self {
        let mut tier_of: HashMap<&str, u8> = HashMap::new();
        for (tier, text) in (0u8..).zip(tiers.iter().take(MAX_TIERS)) {
            for word in text.lines().map(str::trim).filter(|w| is_word(w)) {
                tier_of.entry(word).or_insert(tier);
            }
        }
        let mut words: Vec<(u8, &str)> = tier_of.into_iter().map(|(w, t)| (t, w)).collect();
        words.sort_unstable_by(|a, b| line_order(*a, *b));
        let mut text = String::with_capacity(words.iter().map(|(_, w)| w.len() + 2).sum());
        for (tier, word) in &words {
            text.push(char::from(b'0' + tier));
            text.push_str(word);
            text.push('\n');
        }
        Self {
            text: Cow::Owned(text),
            len: words.len(),
        }
    }

    /// A list already in the stored form, such as one generated at build time.
    pub fn from_stored(text: impl Into<Cow<'static, str>>) -> Result<Self, EnglishWordsError> {
        let text = text.into();
        let mut previous: Option<(u8, &str)> = None;
        let mut len = 0;
        for (i, line) in text.split_inclusive('\n').enumerate() {
            let entry = line
                .strip_suffix('\n')
                .and_then(parse_line)
                .filter(|&entry| previous.is_none_or(|p| line_order(p, entry) == Ordering::Less));
            let Some(entry) = entry else {
                return Err(EnglishWordsError { line: i + 1 });
            };
            previous = Some(entry);
            len += 1;
        }
        Ok(Self { text, len })
    }

    /// The stored form, which [`EnglishWords::from_stored`] accepts.
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The candidates for `input`, a typed stretch of letters and apostrophes, at most `max`:
    /// listed spellings of `input` itself, then longer words it starts, then with
    /// [`CaseVariants::All`] the capitalized (where the first is all lowercase) and all-capitals
    /// forms of the first. Empty when `input` has any other character or no letter.
    pub fn candidates(&self, input: &str, variants: CaseVariants, max: usize) -> Vec<String> {
        self.candidates_with_user(input, variants, &[], max)
    }

    /// Like [`EnglishWords::candidates`], placing `user_words` (learned and custom English words
    /// matching the input prefix, ADR-0038 decision 2 tier 1) before the built-in word list.
    pub fn candidates_with_user(
        &self,
        input: &str,
        variants: CaseVariants,
        user_words: &[String],
        max: usize,
    ) -> Vec<String> {
        self.candidates_with_user_and_pack(input, variants, user_words, &[], max)
    }

    /// Like [`EnglishWords::candidates_with_user`], also appending data-pack English words
    /// (`pack_words`, ADR-0043) after built-in words of the same match class (exact before longer)
    /// without overriding user or built-in words.
    pub fn candidates_with_user_and_pack(
        &self,
        input: &str,
        variants: CaseVariants,
        user_words: &[String],
        pack_words: &[String],
        max: usize,
    ) -> Vec<String> {
        if !is_term(input) {
            return Vec::new();
        }
        let key: Vec<u8> = word_key(input).collect();
        let style = Style::of(input);
        let render = |word: &str| style.render(word, input, variants);
        let mut exact = Vec::new();
        let mut longer = Vec::new();
        for (tier, word) in self.prefixed(&key) {
            let len = word_key(word).count();
            if len == key.len() {
                exact.push((tier, word));
            } else if !word.ends_with("'s") {
                // Possessives (and `it's`-like contractions) are only offered for their own key.
                longer.push((tier, len, word));
            }
        }
        let mut pack_exact = Vec::new();
        let mut pack_longer = Vec::new();
        for word in pack_words {
            if !is_term(word) {
                continue;
            }
            let mut wkey = word_key(word);
            if !key.iter().all(|&b| wkey.next() == Some(b)) {
                continue;
            }
            if wkey.next().is_none() {
                pack_exact.push(render(word));
            } else if !word.ends_with("'s") {
                pack_longer.push(render(word));
            }
        }
        let mut exact: Vec<(u8, String, &str)> = exact
            .into_iter()
            .map(|(tier, word)| (tier, render(word), word))
            .collect();
        exact.sort_by(|a, b| {
            exact_order(a.0, &a.1, a.2, input).cmp(&exact_order(b.0, &b.1, b.2, input))
        });
        let mut out: Vec<String> = Vec::new();
        let push = |out: &mut Vec<String>, text: String| {
            if out.len() < max && !out.contains(&text) {
                out.push(text);
            }
        };
        for word in user_words {
            push(&mut out, word.clone());
        }
        for (_, text, _) in &exact {
            push(&mut out, text.clone());
        }
        for text in &pack_exact {
            push(&mut out, text.clone());
        }
        let primary_exact = exact
            .first()
            .map(|(_, text, _)| text.as_str())
            .or_else(|| pack_exact.first().map(String::as_str));
        let case_forms: Vec<String> = match (variants, primary_exact) {
            // `iPhone` capitalized would be `IPhone`, which no one means.
            (CaseVariants::All, Some(text)) if has_upper(text) => {
                vec![text.to_ascii_uppercase()]
            }
            (CaseVariants::All, Some(text)) => {
                vec![capitalized(text), text.to_ascii_uppercase()]
            }
            _ => Vec::new(),
        };
        // The case forms come last but still get a place when the longer words would fill it.
        let room = max.saturating_sub(out.len() + case_forms.len());
        let before = out.len();
        // A single letter starts ten thousand words and only `room` of them are shown, so the
        // first ones are picked out a page at a time instead of sorting them all; another page
        // is picked only when some rendered the same as a word already listed.
        let mut rest = longer.as_mut_slice();
        while out.len() - before < room && !rest.is_empty() {
            let page = (room - (out.len() - before)).min(rest.len());
            if page < rest.len() {
                rest.select_nth_unstable_by(page - 1, |&a, &b| longer_order(a, b));
            }
            let (head, tail) = rest.split_at_mut(page);
            head.sort_unstable_by(|&a, &b| longer_order(a, b));
            for &(_, _, word) in head.iter() {
                push(&mut out, render(word));
            }
            rest = tail;
        }
        for text in pack_longer {
            if out.len() - before >= room {
                break;
            }
            push(&mut out, text);
        }
        for text in case_forms {
            push(&mut out, text);
        }
        out
    }

    /// The first of [`EnglishWords::candidates`], found without listing the rest: the completion
    /// asked for on every key (docs/adr/0038-english-word-selection.md decisions 3 and 11).
    pub fn first(&self, input: &str, variants: CaseVariants) -> Option<String> {
        self.first_with_user_and_pack(input, variants, &[], &[])
    }

    /// Like [`EnglishWords::first`], preferring the first matching user word when present.
    pub fn first_with_user(
        &self,
        input: &str,
        variants: CaseVariants,
        user_words: &[String],
    ) -> Option<String> {
        self.first_with_user_and_pack(input, variants, user_words, &[])
    }

    /// Like [`EnglishWords::first_with_user`], falling back to data-pack English words
    /// (`pack_words`, ADR-0043) in the same order as [`EnglishWords::candidates_with_user_and_pack`].
    pub fn first_with_user_and_pack(
        &self,
        input: &str,
        variants: CaseVariants,
        user_words: &[String],
        pack_words: &[String],
    ) -> Option<String> {
        if !is_term(input) {
            return None;
        }
        if let Some(first) = user_words.first() {
            return Some(first.clone());
        }
        let key: Vec<u8> = word_key(input).collect();
        let style = Style::of(input);
        let mut exact: Option<(u8, String, &str)> = None;
        let mut longer: Option<(u8, usize, &str)> = None;
        for (tier, word) in self.prefixed(&key) {
            let len = word_key(word).count();
            if len == key.len() {
                let text = style.render(word, input, variants);
                let better = exact
                    .as_ref()
                    .is_none_or(|(best_tier, best_text, best_word)| {
                        exact_order(tier, &text, word, input)
                            < exact_order(*best_tier, best_text, best_word, input)
                    });
                if better {
                    exact = Some((tier, text, word));
                }
            } else if exact.is_some() {
                // Stored order puts every spelling of the input before the longer words.
                break;
            } else if !word.ends_with("'s")
                && longer.is_none_or(|best| longer_order((tier, len, word), best) == Ordering::Less)
            {
                longer = Some((tier, len, word));
            }
        }
        if let Some((_, text, _)) = exact {
            return Some(text);
        }
        let mut pack_longer: Option<String> = None;
        for word in pack_words {
            if !is_term(word) {
                continue;
            }
            let mut wkey = word_key(word);
            if !key.iter().all(|&b| wkey.next() == Some(b)) {
                continue;
            }
            if wkey.next().is_none() {
                return Some(style.render(word, input, variants));
            }
            if pack_longer.is_none() && !word.ends_with("'s") {
                pack_longer = Some(style.render(word, input, variants));
            }
        }
        if let Some((_, _, word)) = longer {
            return Some(style.render(word, input, variants));
        }
        pack_longer
    }

    /// Words whose key starts with `prefix`, in stored order (so those whose key is `prefix`
    /// come first).
    fn prefixed<'a>(&'a self, prefix: &'a [u8]) -> impl Iterator<Item = (u8, &'a str)> + 'a {
        self.text[self.lower_bound(prefix)..]
            .lines()
            .filter_map(parse_line)
            .take_while(move |(_, word)| {
                let mut key = word_key(word);
                prefix.iter().all(|&b| key.next() == Some(b))
            })
    }

    /// Byte offset of the first line whose key is not less than `prefix`.
    fn lower_bound(&self, prefix: &[u8]) -> usize {
        let text = self.text.as_bytes();
        // `low` and `high` are always at the start of a line (or the end).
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
            let word = &self.text[(start + 1).min(end)..end];
            if word_key(word).cmp(prefix.iter().copied()) == Ordering::Less {
                low = end + 1;
            } else {
                high = start;
            }
        }
        low.min(text.len())
    }
}

impl fmt::Debug for EnglishWords {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EnglishWords")
            .field("len", &self.len)
            .finish()
    }
}

/// The case of a typed stretch, which longer words follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Style {
    Lower,
    /// The first letter uppercase (a single uppercase letter too).
    Capitalized,
    /// Two letters or more, all uppercase.
    Upper,
}

impl Style {
    fn of(input: &str) -> Self {
        let mut letters = input.chars().filter(char::is_ascii_alphabetic);
        let first_upper = letters.next().is_some_and(|c| c.is_ascii_uppercase());
        let rest: Vec<char> = letters.collect();
        match (first_upper, rest.is_empty()) {
            (true, false) if rest.iter().all(char::is_ascii_uppercase) => Style::Upper,
            (true, _) => Style::Capitalized,
            (false, _) => Style::Lower,
        }
    }

    fn render(self, word: &str, input: &str, variants: CaseVariants) -> String {
        match variants {
            CaseVariants::Canonical | CaseVariants::All => self.canonical(word),
            CaseVariants::Off => self.plain(word, input),
        }
    }

    /// The listed spelling: kept in lowercase input, capitalized only where it is all
    /// lowercase (`iPhone` and `CIA` stay), in capitals for capitals.
    fn canonical(self, word: &str) -> String {
        match self {
            Style::Lower => word.to_owned(),
            Style::Capitalized if has_upper(word) => word.to_owned(),
            Style::Capitalized => capitalized(word),
            Style::Upper => word.to_ascii_uppercase(),
        }
    }

    /// The word in the input's case: each typed letter as it was typed (`iPhone`, `McD`), the
    /// letters after them in capitals for capitals and in lowercase otherwise.
    fn plain(self, word: &str, input: &str) -> String {
        let mut typed = input.chars().filter(char::is_ascii_alphabetic);
        word.chars()
            .map(|c| {
                if !c.is_ascii_alphabetic() {
                    return c;
                }
                match typed.next() {
                    Some(t) if t.is_ascii_uppercase() => c.to_ascii_uppercase(),
                    Some(_) => c.to_ascii_lowercase(),
                    None if self == Style::Upper => c.to_ascii_uppercase(),
                    None => c.to_ascii_lowercase(),
                }
            })
            .collect()
    }
}

/// Listed spellings of the input: commoner first, then the one as typed, then without capitals.
fn exact_order<'a>(tier: u8, text: &str, word: &'a str, input: &str) -> (u8, bool, bool, &'a str) {
    (tier, text != input, has_upper(word), word)
}

/// Longer words, each with the length of its key: commoner first, then shorter, by key, then
/// without capitals.
fn longer_order(a: (u8, usize, &str), b: (u8, usize, &str)) -> Ordering {
    (a.0, a.1)
        .cmp(&(b.0, b.1))
        .then_with(|| word_key(a.2).cmp(word_key(b.2)))
        .then_with(|| (has_upper(a.2), a.2).cmp(&(has_upper(b.2), b.2)))
}

fn capitalized(word: &str) -> String {
    let mut out = String::with_capacity(word.len());
    let mut done = false;
    for c in word.chars() {
        if !done && c.is_ascii_alphabetic() {
            out.push(c.to_ascii_uppercase());
            done = true;
        } else {
            out.push(c);
        }
    }
    out
}

fn has_upper(word: &str) -> bool {
    word.bytes().any(|b| b.is_ascii_uppercase())
}

/// ASCII letters and apostrophes, with at least one letter.
pub(crate) fn is_word(word: &str) -> bool {
    word.bytes().all(|b| b.is_ascii_alphabetic() || b == b'\'')
        && word.bytes().any(|b| b.is_ascii_alphabetic())
}

/// ASCII letters and digits with at least one of each, such as `gpt4`: only the user and data
/// packs list these (docs/adr/0047-developer-abbreviations-with-digits.md).
pub(crate) fn is_abbreviation(word: &str) -> bool {
    word.bytes().all(|b| b.is_ascii_alphanumeric())
        && word.bytes().any(|b| b.is_ascii_alphabetic())
        && word.bytes().any(|b| b.is_ascii_digit())
}

/// A word or an abbreviation: what English candidates and completions are found for.
pub(crate) fn is_term(word: &str) -> bool {
    is_word(word) || is_abbreviation(word)
}

/// Comparison key of an English word: ASCII letters lowercased, apostrophes removed.
pub(crate) fn key_string(word: &str) -> String {
    word_key(word).map(char::from).collect()
}

fn word_key(word: &str) -> impl Iterator<Item = u8> + Clone + '_ {
    word.bytes()
        .filter(|&b| b != b'\'')
        .map(|b| b.to_ascii_lowercase())
}

fn line_order(a: (u8, &str), b: (u8, &str)) -> Ordering {
    word_key(a.1)
        .cmp(word_key(b.1))
        .then(a.0.cmp(&b.0))
        .then(a.1.cmp(b.1))
}

fn parse_line(line: &str) -> Option<(u8, &str)> {
    let digit = *line.as_bytes().first()?;
    if !digit.is_ascii_digit() {
        return None;
    }
    // The digit is one byte, so the word starts on a character boundary.
    let word = &line[1..];
    is_word(word).then_some((digit - b'0', word))
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMMON: &str = "a\napp\napple\napply\ncat\ncats\ncat's\nCIA\ndon't\nhello\niPhone\n\
                          iPhone's\nit's\nits\ncafé\n# not-a-word\n";
    const RARER: &str = "app\napples\napplication\nhellos\nwindow\nwindows\nWindows\n";

    fn words() -> EnglishWords {
        EnglishWords::from_tiers(&[COMMON, RARER])
    }

    fn candidates(input: &str, variants: CaseVariants) -> String {
        words()
            .candidates(input, variants, MAX_ENGLISH_CANDIDATES)
            .join(" ")
    }

    #[test]
    fn first_is_the_first_candidate() {
        let list = words();
        let mut inputs = vec!["", "x", "win10", "jpg", "dOnt", "aPP", "McD"];
        let prefixes: Vec<String> = list
            .text()
            .lines()
            .flat_map(|line| {
                let word = &line[1..];
                (1..=word.len()).map(move |end| word[..end].to_owned())
            })
            .collect();
        let styled: Vec<String> = prefixes
            .iter()
            .flat_map(|p| {
                [
                    p.to_ascii_lowercase(),
                    capitalized(p),
                    p.to_ascii_uppercase(),
                ]
            })
            .collect();
        inputs.extend(styled.iter().map(String::as_str));
        for input in inputs {
            for variants in [
                CaseVariants::Canonical,
                CaseVariants::All,
                CaseVariants::Off,
            ] {
                assert_eq!(
                    list.first(input, variants),
                    list.candidates(input, variants, 1).into_iter().next(),
                    "{input} {variants:?}"
                );
            }
        }
        assert_eq!(
            list.first("appl", CaseVariants::Canonical).as_deref(),
            Some("apple")
        );
        assert_eq!(
            list.first("cat", CaseVariants::Canonical).as_deref(),
            Some("cat")
        );
    }

    #[test]
    fn stores_words_by_key_with_the_first_tier() {
        let list = words();
        assert_eq!(list.len(), 20);
        assert!(
            list.text()
                .starts_with("0a\n0app\n0apple\n1apples\n1application\n0apply\n")
        );
        assert!(list.text().contains("0cat\n0cat's\n0cats\n"));
        assert!(list.text().contains("0don't\n"));
        assert!(list.text().contains("1window\n1Windows\n1windows\n"));
        assert!(!list.text().contains("caf") && !list.text().contains('#'));
        let again = EnglishWords::from_stored(list.text().to_owned()).expect("stored form");
        assert_eq!(again.len(), list.len());
    }

    #[test]
    fn from_stored_accepts_only_the_stored_form() {
        assert!(EnglishWords::from_stored("").expect("empty").is_empty());
        for (text, line) in [
            ("0cat\n0ant\n", 2),
            ("0cat\n0cat\n", 2),
            ("1cat\n0cat\n", 2),
            ("0cat\ncats\n", 2),
            ("0cat\n0ca t\n", 2),
            ("0cat", 1),
            ("0'\n", 1),
            ("0café\n", 1),
        ] {
            assert_eq!(
                EnglishWords::from_stored(text).unwrap_err(),
                EnglishWordsError { line },
                "{text:?}"
            );
        }
    }

    #[test]
    fn listed_spellings_come_first() {
        let canonical = CaseVariants::Canonical;
        assert_eq!(candidates("iphone", canonical), "iPhone");
        assert_eq!(candidates("iphones", canonical), "iPhone's");
        assert_eq!(candidates("cia", canonical), "CIA");
        assert_eq!(candidates("dont", canonical), "don't");
        assert_eq!(candidates("its", canonical), "its it's");
        assert_eq!(candidates("it's", canonical), "it's its");
        assert_eq!(candidates("jpg", canonical), "");
        assert_eq!(candidates("win10", canonical), "");
        assert_eq!(candidates("''", canonical), "");
        assert_eq!(candidates("", canonical), "");
    }

    #[test]
    fn longer_words_follow_the_case_typed() {
        let canonical = CaseVariants::Canonical;
        assert_eq!(
            candidates("app", canonical),
            "app apple apply apples application"
        );
        assert_eq!(
            candidates("App", canonical),
            "App Apple Apply Apples Application"
        );
        assert_eq!(
            candidates("APP", canonical),
            "APP APPLE APPLY APPLES APPLICATION"
        );
        assert_eq!(candidates("win", canonical), "window windows Windows");
        assert_eq!(candidates("Win", canonical), "Window Windows");
        assert_eq!(candidates("Iph", canonical), "iPhone");
        assert_eq!(
            candidates("A", canonical),
            "A App Apple Apply Apples Application"
        );
        // A possessive is offered only for its own key
        assert_eq!(candidates("cat", canonical), "cat cats");
    }

    #[test]
    fn case_variants() {
        assert_eq!(
            candidates("hello", CaseVariants::All),
            "hello hellos Hello HELLO"
        );
        assert_eq!(candidates("cia", CaseVariants::All), "CIA");
        assert_eq!(candidates("iphone", CaseVariants::All), "iPhone IPHONE");
        assert_eq!(candidates("iphone", CaseVariants::Off), "iphone");
        assert_eq!(candidates("Cia", CaseVariants::Off), "Cia");
        assert_eq!(candidates("dont", CaseVariants::Off), "don't");
        assert_eq!(candidates("WIN", CaseVariants::Off), "WINDOW WINDOWS");
        // Letters typed in mixed case keep it, one by one
        assert_eq!(candidates("iPhone", CaseVariants::Off), "iPhone");
        assert_eq!(candidates("iPh", CaseVariants::Off), "iPhone");
        assert_eq!(
            candidates("aPP", CaseVariants::Off),
            "aPP aPPle aPPly aPPles aPPlication"
        );
        assert_eq!(candidates("dOnt", CaseVariants::Off), "dOn't");
    }

    #[test]
    fn at_most_max_and_case_forms_keep_their_place() {
        let mut common = String::from("ab\n");
        for i in 0u8..60 {
            let (x, y) = (char::from(b'a' + i / 26), char::from(b'a' + i % 26));
            common.push_str(&format!("ab{x}{y}\n"));
        }
        let list = EnglishWords::from_tiers(&[&common]);
        let all = list.candidates("ab", CaseVariants::All, MAX_ENGLISH_CANDIDATES);
        assert_eq!(all.len(), MAX_ENGLISH_CANDIDATES);
        assert_eq!(all[0], "ab");
        assert_eq!(all[1], "abaa");
        assert_eq!(&all[MAX_ENGLISH_CANDIDATES - 2..], ["Ab", "AB"]);
        let canonical = list.candidates("ab", CaseVariants::Canonical, 9);
        assert_eq!(canonical.len(), 9);
        assert_eq!(canonical[8], "abah");
    }

    #[test]
    fn longer_words_alike_once_rendered_take_one_place() {
        let list = EnglishWords::from_tiers(&["wa\nWa\nwb\nWb\nwc\nWc\nwd\n"]);
        let canonical = CaseVariants::Canonical;
        assert_eq!(list.candidates("W", canonical, 3), ["Wa", "Wb", "Wc"]);
        assert_eq!(list.candidates("W", canonical, 9), ["Wa", "Wb", "Wc", "Wd"]);
        assert_eq!(list.candidates("w", CaseVariants::Off, 2), ["wa", "wb"]);
        let user = ["Wb".to_owned()];
        assert_eq!(
            list.candidates_with_user("W", canonical, &user, 3),
            ["Wb", "Wa", "Wc"]
        );
    }

    #[test]
    fn first_matches_candidates_with_pack_words() {
        let list = words();
        let pack: Vec<String> = ["kubectl", "Kubernetes", "appwrite", "app"]
            .into_iter()
            .map(String::from)
            .collect();
        for input in ["app", "appl", "appw", "kube", "kubectl", "kuber", "KUBE"] {
            for variants in [
                CaseVariants::Canonical,
                CaseVariants::All,
                CaseVariants::Off,
            ] {
                assert_eq!(
                    list.first_with_user_and_pack(input, variants, &[], &pack),
                    list.candidates_with_user_and_pack(input, variants, &[], &pack, 1)
                        .into_iter()
                        .next(),
                    "{input} {variants:?}"
                );
            }
        }
        assert_eq!(
            list.candidates_with_user_and_pack("app", CaseVariants::Canonical, &[], &pack, 10),
            ["app", "apple", "apply", "apples", "application", "appwrite"]
        );
    }

    /// docs/adr/0047-developer-abbreviations-with-digits.md.
    #[test]
    fn abbreviations_have_letters_and_digits_and_are_candidates_when_listed() {
        for word in ["gpt4", "K8s", "h264", "2fa", "win10"] {
            assert!(is_abbreviation(word) && is_term(word), "{word}");
        }
        for word in ["gpt", "2024", "gp't4", "gpt-4", "", "ｇpt4"] {
            assert!(!is_abbreviation(word), "{word}");
        }
        assert!(is_term("don't") && !is_term("2024"));

        let list = words();
        let pack: Vec<String> = ["gpt4", "gpt4o", "GPT3"]
            .into_iter()
            .map(String::from)
            .collect();
        let shown = |input: &str| {
            list.candidates_with_user_and_pack(input, CaseVariants::Canonical, &[], &pack, 10)
        };
        assert_eq!(shown("gpt"), ["gpt4", "gpt4o", "GPT3"]);
        assert_eq!(shown("gpt4"), ["gpt4", "gpt4o"]);
        assert!(shown("2024").is_empty());
        assert!(list.candidates("win10", CaseVariants::All, 10).is_empty());
        assert_eq!(
            list.first_with_user_and_pack("gpt4", CaseVariants::Canonical, &[], &pack),
            Some("gpt4".to_owned())
        );
    }
}
