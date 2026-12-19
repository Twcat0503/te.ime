//! Word pairs counted from text, for converting in context (docs/adr/0031-word-bigram.md): each
//! line is split into the dictionary's words by their counts, and neighbouring words are
//! counted, the start of the line being a word of its own. `<NUM>` starting or ending a line is
//! a number next to its first or last word (docs/adr/0045-number-word-pairs.md). The output is
//! what [`te_core::dict::Builder::add_pairs`] reads.

use std::collections::HashMap;
use std::fmt::{self, Write as _};

use te_core::dict::{Builder, NUMBER_TEXT, START_TEXT, pair_text};

/// Score of a character no word covers when splitting: far below any word, so text splits
/// into words wherever it can.
const UNKNOWN_CHARACTER: f64 = -1e6;

/// Counts of the pairs in the lines added so far.
pub struct Counter {
    ids: HashMap<String, u32>,
    /// Word texts by number; the start of a line and a number are the two after the last word.
    texts: Vec<String>,
    /// ln of each word's probability, its counts over all its readings plus one, over the
    /// dictionary's denominator.
    scores: Vec<f64>,
    /// The word each word's pairs are counted as ([`pair_text`]).
    paired: Vec<u32>,
    longest: usize,
    /// Per word: how often it came before another word or a number.
    before: Vec<u64>,
    pairs: HashMap<(u32, u32), u32>,
    /// How often any word came right before a number.
    numbers: u64,
    pub lines: u64,
    pub characters: u64,
    pub words: u64,
}

impl fmt::Debug for Counter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Counter")
            .field("words", &self.ids.len())
            .field("pairs", &self.pairs.len())
            .field("lines", &self.lines)
            .finish()
    }
}

/// What [`Counter::write`] kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Written {
    pub contexts: usize,
    pub pairs: usize,
    pub kept: usize,
    /// Words right before a number.
    pub numbers: u64,
}

impl fmt::Display for Written {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} words before others, {} of {} pairs kept, {} words before a number",
            self.contexts, self.kept, self.pairs, self.numbers
        )
    }
}

impl Counter {
    /// Splits text into the words of `builder`'s source.
    pub fn new(builder: &Builder) -> Self {
        let counts = builder.word_counts();
        let denominator = builder.denominator() as f64;
        let mut counter = Self {
            ids: HashMap::with_capacity(counts.len()),
            texts: Vec::with_capacity(counts.len() + 2),
            scores: Vec::with_capacity(counts.len()),
            paired: Vec::with_capacity(counts.len()),
            longest: 1,
            before: vec![0; counts.len() + 2],
            pairs: HashMap::new(),
            numbers: 0,
            lines: 0,
            characters: 0,
            words: 0,
        };
        for (text, count) in counts {
            let id = u32::try_from(counter.texts.len()).expect("fewer words than u32::MAX");
            counter.ids.insert(text.to_owned(), id);
            counter.texts.push(text.to_owned());
            counter.scores.push(((count + 1) as f64 / denominator).ln());
            counter.longest = counter.longest.max(text.chars().count());
        }
        for text in &counter.texts {
            let own = counter.ids[text];
            let paired = counter.ids.get(pair_text(text).as_ref()).copied();
            counter.paired.push(paired.unwrap_or(own));
        }
        counter.texts.push(START_TEXT.to_owned());
        counter.texts.push(NUMBER_TEXT.to_owned());
        counter
    }

    fn start(&self) -> u32 {
        u32::try_from(self.texts.len() - 2).expect("fewer words than u32::MAX")
    }

    fn number(&self) -> u32 {
        u32::try_from(self.texts.len() - 1).expect("fewer words than u32::MAX")
    }

    /// Counts the pairs of one line of text.
    pub fn add_line(&mut self, line: &str) {
        let (number_before, line) = match line.strip_prefix(NUMBER_TEXT) {
            Some(rest) => (true, rest),
            None => (false, line),
        };
        let (number_after, line) = match line.strip_suffix(NUMBER_TEXT) {
            Some(rest) => (true, rest),
            None => (false, line),
        };
        let chars: Vec<char> = line.chars().collect();
        if chars.is_empty() {
            return;
        }
        self.lines += 1;
        self.characters += chars.len() as u64;
        let mut before = Some(if number_before {
            self.number()
        } else {
            self.start()
        });
        for word in self.split(&chars) {
            let word = word.map(|w| self.paired[w as usize]);
            if let (Some(left), Some(right)) = (before, word) {
                self.add_pair(left, right);
            }
            if word.is_some() {
                self.words += 1;
            }
            before = word;
        }
        if number_after && let Some(left) = before {
            self.add_pair(left, self.number());
            self.numbers += 1;
        }
    }

    fn add_pair(&mut self, left: u32, right: u32) {
        *self.pairs.entry((left, right)).or_insert(0) += 1;
        self.before[left as usize] += 1;
    }

    /// The most probable split of `chars` into words; `None` for a character no word covers.
    fn split(&self, chars: &[char]) -> Vec<Option<u32>> {
        let n = chars.len();
        // best[i]: score, start and word of the best split of chars[..i] that ends with a word.
        let mut best: Vec<(f64, usize, Option<u32>)> = vec![(f64::NEG_INFINITY, 0, None); n + 1];
        best[0].0 = 0.0;
        let mut text = String::new();
        for end in 1..=n {
            for start in end.saturating_sub(self.longest)..end {
                if !best[start].0.is_finite() {
                    continue;
                }
                text.clear();
                text.extend(&chars[start..end]);
                let (score, word) = match self.ids.get(text.as_str()) {
                    Some(&id) => (self.scores[id as usize], Some(id)),
                    None if end - start == 1 => (UNKNOWN_CHARACTER, None),
                    None => continue,
                };
                let total = best[start].0 + score;
                if total > best[end].0 {
                    best[end] = (total, start, word);
                }
            }
        }
        let mut words = Vec::new();
        let mut end = n;
        while end > 0 {
            let (_, start, word) = best[end];
            words.push(word);
            end = start;
        }
        words.reverse();
        words
    }

    /// The counts as pair source text, sorted by text. Every word that came before another
    /// keeps its total and its number of different next words; a pair is kept when its weighted
    /// difference c(u,w)·ln(1 + c(u,w)/(T(u)·P(w))) is at least `min_difference`
    /// (docs/adr/0031-word-bigram.md decision 9; research 16), P(number) being how often a
    /// number came next of all that came after a word.
    pub fn write(&self, min_difference: f64) -> (String, Written) {
        let mut next_words = vec![0u32; self.texts.len()];
        let mut pairs: Vec<(&str, &str, u32, u32)> = Vec::with_capacity(self.pairs.len());
        for (&(left, right), &count) in &self.pairs {
            next_words[left as usize] += 1;
            pairs.push((
                &self.texts[left as usize],
                &self.texts[right as usize],
                right,
                count,
            ));
        }
        let followed: u64 = self.before.iter().sum();
        let number = self.number();
        let probability = |right: u32| {
            if right == number {
                self.numbers as f64 / followed as f64
            } else {
                self.scores[right as usize].exp()
            }
        };
        let mut contexts: Vec<(&str, u32)> = (0..self.texts.len())
            .filter(|&w| self.before[w] > 0)
            .map(|w| (self.texts[w].as_str(), u32::try_from(w).unwrap_or(u32::MAX)))
            .collect();
        contexts.sort_unstable();
        pairs.sort_unstable();

        let mut out = String::new();
        out.push_str(
            "# te.ime word pairs (docs/adr/0031-word-bigram.md), written by `te-dict count-pairs`.\n\
             # left<TAB>*<TAB>total<TAB>right words, then left<TAB>right<TAB>count; <s> is the start,\n\
             # <NUM> a number, and *<TAB><NUM><TAB>count how often any word came before one.\n",
        );
        if self.numbers > 0 {
            let _ = writeln!(out, "*\t{NUMBER_TEXT}\t{}", self.numbers);
        }
        let mut kept = 0;
        let mut next = pairs.iter().peekable();
        for (text, left) in &contexts {
            let left = *left as usize;
            let total = self.before[left];
            let right_words = next_words[left];
            let _ = writeln!(out, "{text}\t*\t{total}\t{right_words}");
            while let Some(&&(pair_left, right, right_id, count)) = next.peek() {
                if pair_left != *text {
                    break;
                }
                next.next();
                let c = f64::from(count);
                let difference =
                    c * (1.0 + c / (f64::from(right_words) * probability(right_id))).ln();
                if difference >= min_difference {
                    let _ = writeln!(out, "{text}\t{right}\t{count}");
                    kept += 1;
                }
            }
        }
        let written = Written {
            contexts: contexts.len(),
            pairs: self.pairs.len(),
            kept,
            numbers: self.numbers,
        };
        (out, written)
    }
}

#[cfg(test)]
mod tests {
    use te_core::dict::Dictionary;

    use super::*;

    const SOURCE: &str = "\
過\tㄍㄨㄛˋ\t50
得\tㄉㄜ˙\t20
得\tㄉㄜˊ\t30
的\tㄉㄜ˙\t200
很\tㄏㄣˇ\t60
好\tㄏㄠˇ\t70
很好\tㄏㄣˇ ㄏㄠˇ\t1
他\tㄊㄚ\t80
她\tㄊㄚ\t60
";

    fn counter() -> Counter {
        let mut builder = Builder::new();
        builder.add_source(SOURCE).unwrap();
        Counter::new(&builder)
    }

    fn split(counter: &Counter, text: &str) -> Vec<String> {
        let chars: Vec<char> = text.chars().collect();
        counter
            .split(&chars)
            .into_iter()
            .map(|w| w.map_or("?".to_owned(), |w| counter.texts[w as usize].clone()))
            .collect()
    }

    #[test]
    fn splits_into_the_most_probable_words() {
        let counter = counter();
        assert_eq!(split(&counter, "過得很好"), ["過", "得", "很", "好"]);
        assert_eq!(split(&counter, "很好"), ["很", "好"]);
        assert_eq!(split(&counter, "他x的"), ["他", "?", "的"]);
        assert!(split(&counter, "").is_empty());
    }

    #[test]
    fn counts_pairs_from_the_start_of_each_line() {
        let mut counter = counter();
        counter.add_line("過得很好");
        counter.add_line("她過得");
        counter.add_line("他x的");
        counter.add_line("");
        assert_eq!(
            (counter.lines, counter.characters, counter.words),
            (3, 10, 9)
        );
        let (text, written) = counter.write(0.0);
        assert_eq!(
            written,
            Written {
                contexts: 5,
                pairs: 6,
                kept: 6,
                numbers: 0
            }
        );
        let lines: Vec<&str> = text.lines().filter(|l| !l.starts_with('#')).collect();
        // 她 counts as 他; a character no word covers ends the pairs on both sides of it
        assert_eq!(
            lines,
            [
                "<s>\t*\t3\t2",
                "<s>\t他\t2",
                "<s>\t過\t1",
                "他\t*\t1\t1",
                "他\t過\t1",
                "很\t*\t1\t1",
                "很\t好\t1",
                "得\t*\t1\t1",
                "得\t很\t1",
                "過\t*\t2\t1",
                "過\t得\t2",
            ]
        );
    }

    #[test]
    fn numbers_are_words_before_and_after() {
        let mut counter = counter();
        counter.add_line("<NUM>過得<NUM>");
        counter.add_line("<NUM>很好");
        counter.add_line("他x<NUM>");
        counter.add_line("<NUM>");
        assert_eq!((counter.lines, counter.characters), (3, 6));
        let (text, written) = counter.write(0.0);
        assert_eq!(written.numbers, 1);
        let lines: Vec<&str> = text.lines().filter(|l| !l.starts_with('#')).collect();
        // A character no word covers keeps the number from its word too
        assert_eq!(
            lines,
            [
                "*\t<NUM>\t1",
                "<NUM>\t*\t2\t2",
                "<NUM>\t很\t1",
                "<NUM>\t過\t1",
                "<s>\t*\t1\t1",
                "<s>\t他\t1",
                "很\t*\t1\t1",
                "很\t好\t1",
                "得\t*\t1\t1",
                "得\t<NUM>\t1",
                "過\t*\t1\t1",
                "過\t得\t1",
            ]
        );
        let mut builder = Builder::new();
        builder.add_source(SOURCE).unwrap();
        builder.add_pairs(&text).unwrap();
        let dictionary = Dictionary::from_bytes(builder.build().unwrap()).unwrap();
        assert!(dictionary.has_numbers());
    }

    #[test]
    fn keeps_pairs_worth_their_size() {
        let mut counter = counter();
        for _ in 0..3 {
            counter.add_line("過得");
        }
        counter.add_line("過的");
        let (text, written) = counter.write(2.0);
        assert_eq!((written.pairs, written.kept), (3, 2));
        assert!(text.contains("過\t*\t4\t2\n過\t得\t3\n"));
        assert!(!text.contains("過\t的"));
    }

    #[test]
    fn the_output_builds_into_the_dictionary() {
        let mut counter = counter();
        counter.add_line("過得很好");
        counter.add_line("他很好");
        let (text, _) = counter.write(0.0);
        let mut builder = Builder::new();
        builder.add_source(SOURCE).unwrap();
        builder.add_pairs(&text).unwrap();
        assert_eq!(builder.unknown_pair_words(), 0);
        let dictionary = Dictionary::from_bytes(builder.build().unwrap()).unwrap();
        assert!(dictionary.has_pairs());
        assert_eq!(
            (dictionary.context_count(), dictionary.pair_count()),
            (5, 6)
        );
    }
}
