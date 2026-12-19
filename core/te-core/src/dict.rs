//! Read-only dictionary: readings (sequences of syllable codes) to words with counts, word pairs
//! for converting in context, and the builder that turns source text into it. Scoring:
//! docs/adr/0011-dictionary-format-and-conversion.md, docs/adr/0031-word-bigram.md,
//! docs/adr/0045-number-word-pairs.md.
//!
//! Format 3, little-endian. The 56-byte header holds the magic, the version, then u32 counts of
//! readings, entries, syllables, text bytes and words, the u64 total of the entries' counts, u32
//! counts of contexts, pairs and folds, and the u32 count of words that came right before a
//! number. The tables follow in this order:
//!
//! - readings, 12 bytes: u32 first syllable, u16 syllables, u16 entries, u32 first entry;
//!   ascending the way slices order.
//! - entries, 8 bytes: u32 word, u32 count; each reading's in candidate order.
//! - words, 4 bytes: u32 where the word's text ends in the text pool, starting where the one
//!   before ends; ascending by text, so identical texts share one word.
//! - contexts, 8 bytes: u32 word << 14 | total code, u32 first pair; ascending by word. Word
//!   2^18 - 1 is the start of the composition, 2^18 - 2 a number.
//! - pairs, 4 bytes: u32 word << 14 | count code; each context's ascending by word, 2^18 - 2
//!   being a number.
//! - folds, 8 bytes: u32 word, u32 the word its pairs are counted as; ascending.
//! - syllables, 2 bytes each; then the text pool, UTF-8.
//!
//! A count code keeps a count exactly up to 2047 and its 11 highest bits above that. Format 2
//! (the same tables, no numbers, a zero in place of their count) loads as a dictionary without
//! numbers; format 1 (a 40-byte header, 12-byte entries holding their text, no words, contexts,
//! pairs or folds) as one without pairs.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;

use crate::zhuyin::Syllable;

const MAGIC: &[u8; 8] = b"TEIMEDIC";
pub const FORMAT_VERSION: u32 = 3;
const HEADER_LEN_V1: usize = 40;
const HEADER_LEN: usize = 56;
const KEY_LEN: usize = 12;
const ENTRY_LEN_V1: usize = 12;
const ENTRY_LEN: usize = 8;
const WORD_LEN: usize = 4;
const CONTEXT_LEN: usize = 8;
const PAIR_LEN: usize = 4;
const FOLD_LEN: usize = 8;
/// How far below the rarest word a syllable the dictionary does not know scores, in natural
/// log units, so a conversion always exists but never prefers an unknown syllable.
const UNKNOWN_PENALTY: f64 = 20.0;
/// One bit per syllable code; codes fit in 14 bits.
const SYLLABLE_WORDS: usize = (1 << 14) / 64;
const CODE_BITS: u32 = 14;
const CODE_MASK: u32 = (1 << CODE_BITS) - 1;
/// The word number contexts use for the start of the composition: the highest that fits
/// beside a count code.
const START: u32 = (1 << (32 - CODE_BITS)) - 1;
/// The word number contexts and pairs use for a number (docs/adr/0045-number-word-pairs.md).
const NUMBER: u32 = START - 1;
/// Most words a dictionary with word pairs can have, so their numbers fit beside a count code
/// below the start's and a number's.
pub const MAX_PAIR_WORDS: usize = NUMBER as usize;
/// How the source of word pairs writes the start of the composition.
pub const START_TEXT: &str = "<s>";
/// How the source of word pairs writes a number.
pub const NUMBER_TEXT: &str = "<NUM>";
/// λ of the interpolation (docs/adr/0031-word-bigram.md decision 1, from research 16).
const PAIR_WEIGHT: f64 = 0.4;

#[derive(Debug)]
pub enum DictError {
    Io(std::io::Error),
    /// The binary dictionary is malformed or of another format version.
    Invalid(&'static str),
    /// A source text line (1-based) is malformed.
    Source {
        line: usize,
        reason: &'static str,
    },
    /// The entries do not fit the binary format.
    TooLarge(&'static str),
}

impl fmt::Display for DictError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DictError::Io(err) => write!(f, "{err}"),
            DictError::Invalid(reason) => write!(f, "invalid dictionary: {reason}"),
            DictError::Source { line, reason } => write!(f, "line {line}: {reason}"),
            DictError::TooLarge(what) => write!(f, "too large for the dictionary format: {what}"),
        }
    }
}

impl std::error::Error for DictError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            DictError::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<std::io::Error> for DictError {
    fn from(err: std::io::Error) -> Self {
        DictError::Io(err)
    }
}

/// A word of a format 2 dictionary; identical texts share one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct WordId(u32);

/// What a word comes after, for its pair score.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Before {
    Start,
    Number,
    Word(WordId),
}

/// A word's counts as the word before others: how often it was followed by any word, and its
/// pairs in the pair table.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Context {
    total: f64,
    first: usize,
    end: usize,
}

impl Context {
    pub(crate) fn key(&self) -> (usize, usize) {
        (self.first, self.end)
    }
}

/// One word of a reading; a reading's entries come most frequent first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry<'a> {
    pub text: &'a str,
    pub count: u32,
    /// `None` in a format 1 dictionary.
    pub(crate) word: Option<WordId>,
    pub(crate) at: TextRef,
}

/// Where a dictionary's text sits in it, to read it back without holding a borrow of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TextRef {
    start: usize,
    len: usize,
}

/// The text a word's pairs are counted and looked up as (docs/adr/0031-word-bigram.md decision
/// 3): 她, 它, 牠 and 祂 as 他, and 妳 as 你, so the context never picks a pronoun's gender or
/// whether it means a person; the counts of the reading decide.
pub fn pair_text(text: &str) -> Cow<'_, str> {
    if !text.contains(['她', '它', '牠', '祂', '妳']) {
        return Cow::Borrowed(text);
    }
    Cow::Owned(
        text.chars()
            .map(|c| match c {
                '她' | '它' | '牠' | '祂' => '他',
                '妳' => '你',
                c => c,
            })
            .collect(),
    )
}

/// A count in 14 bits: exact up to 2047, its 11 highest bits above that. `None` for 0 and for
/// 2^25 and more.
fn encode_count(count: u32) -> Option<u32> {
    if count < 1024 {
        return (count > 0).then_some(count);
    }
    let shift = (32 - count.leading_zeros()) - 11;
    let exponent = shift + 1;
    (exponent < 16).then(|| (exponent << 10) | ((count >> shift) - 1024))
}

fn decode_count(code: u32) -> u32 {
    let (exponent, mantissa) = (code >> 10, code & 1023);
    if exponent == 0 {
        mantissa
    } else {
        (1024 | mantissa) << (exponent - 1)
    }
}

#[derive(Debug, Clone, Copy)]
struct KeyRecord {
    syllable: usize,
    syllable_len: usize,
    entry: usize,
    entry_len: usize,
}

#[derive(Debug, Clone, Copy)]
struct EntryRecord {
    text: usize,
    text_len: usize,
    count: u32,
    word: Option<u32>,
}

fn bytes_at<const N: usize>(data: &[u8], pos: usize) -> Option<[u8; N]> {
    data.get(pos..pos.checked_add(N)?)?.try_into().ok()
}

fn u16_at(data: &[u8], pos: usize) -> Option<u16> {
    bytes_at(data, pos).map(u16::from_le_bytes)
}

fn u32_at(data: &[u8], pos: usize) -> Option<u32> {
    bytes_at(data, pos).map(u32::from_le_bytes)
}

fn index_at(data: &[u8], pos: usize) -> Option<usize> {
    u32_at(data, pos).and_then(|v| usize::try_from(v).ok())
}

fn u64_at(data: &[u8], pos: usize) -> Option<u64> {
    bytes_at(data, pos).map(u64::from_le_bytes)
}

/// `base + index * size`, or `None` on overflow.
fn offset(base: usize, index: usize, size: usize) -> Option<usize> {
    base.checked_add(index.checked_mul(size)?)
}

/// Where each table starts, and how many records it has. Reads records from the bytes it was
/// made for, without checking them; loading checks every record once.
#[derive(Debug, Clone, Copy)]
struct Layout {
    version: u32,
    /// Words that came right before a number; 0 before format 3.
    numbers: u32,
    key_count: usize,
    entry_count: usize,
    word_count: usize,
    context_count: usize,
    pair_count: usize,
    fold_count: usize,
    keys: usize,
    entries: usize,
    words: usize,
    contexts: usize,
    pairs: usize,
    folds: usize,
    syllables: usize,
    text: usize,
}

impl Layout {
    fn key(&self, data: &[u8], i: usize) -> Option<KeyRecord> {
        if i >= self.key_count {
            return None;
        }
        let pos = offset(self.keys, i, KEY_LEN)?;
        Some(KeyRecord {
            syllable: index_at(data, pos)?,
            syllable_len: usize::from(u16_at(data, pos.checked_add(4)?)?),
            entry_len: usize::from(u16_at(data, pos.checked_add(6)?)?),
            entry: index_at(data, pos.checked_add(8)?)?,
        })
    }

    fn entry(&self, data: &[u8], i: usize) -> Option<EntryRecord> {
        if i >= self.entry_count {
            return None;
        }
        if self.version == 1 {
            let pos = offset(self.entries, i, ENTRY_LEN_V1)?;
            if u16_at(data, pos.checked_add(6)?)? != 0 {
                return None;
            }
            return Some(EntryRecord {
                text: index_at(data, pos)?,
                text_len: usize::from(u16_at(data, pos.checked_add(4)?)?),
                count: u32_at(data, pos.checked_add(8)?)?,
                word: None,
            });
        }
        let pos = offset(self.entries, i, ENTRY_LEN)?;
        let word = u32_at(data, pos)?;
        let (start, end) = self.word_span(data, word)?;
        Some(EntryRecord {
            text: start,
            text_len: end - start,
            count: u32_at(data, pos.checked_add(4)?)?,
            word: Some(word),
        })
    }

    /// Where word `word`'s text starts and ends in the text pool.
    fn word_span(&self, data: &[u8], word: u32) -> Option<(usize, usize)> {
        let word = usize::try_from(word)
            .ok()
            .filter(|&w| w < self.word_count)?;
        let start = match word.checked_sub(1) {
            Some(before) => index_at(data, offset(self.words, before, WORD_LEN)?)?,
            None => 0,
        };
        let end = index_at(data, offset(self.words, word, WORD_LEN)?)?;
        (start < end).then_some((start, end))
    }

    fn text<'d>(&self, data: &'d [u8], start: usize, len: usize) -> Option<&'d str> {
        let start = self.text.checked_add(start)?;
        std::str::from_utf8(data.get(start..start.checked_add(len)?)?).ok()
    }

    fn syllable(&self, data: &[u8], i: usize) -> Option<u16> {
        u16_at(data, offset(self.syllables, i, 2)?)
    }

    /// Context `i`: its word, its total's code and its first pair.
    fn context(&self, data: &[u8], i: usize) -> Option<(u32, u32, usize)> {
        if i >= self.context_count {
            return None;
        }
        let pos = offset(self.contexts, i, CONTEXT_LEN)?;
        let packed = u32_at(data, pos)?;
        Some((
            packed >> CODE_BITS,
            packed & CODE_MASK,
            index_at(data, pos.checked_add(4)?)?,
        ))
    }

    /// Where context `i`'s pairs end: where the next one's start.
    fn context_end(&self, data: &[u8], i: usize) -> Option<usize> {
        match i.checked_add(1) {
            Some(next) if next < self.context_count => self.context(data, next).map(|c| c.2),
            _ => Some(self.pair_count),
        }
    }

    /// Pair `i`: its word and its count's code.
    fn pair(&self, data: &[u8], i: usize) -> Option<(u32, u32)> {
        if i >= self.pair_count {
            return None;
        }
        let packed = u32_at(data, offset(self.pairs, i, PAIR_LEN)?)?;
        Some((packed >> CODE_BITS, packed & CODE_MASK))
    }

    fn fold(&self, data: &[u8], i: usize) -> Option<(u32, u32)> {
        if i >= self.fold_count {
            return None;
        }
        let pos = offset(self.folds, i, FOLD_LEN)?;
        Some((u32_at(data, pos)?, u32_at(data, pos.checked_add(4)?)?))
    }
}

/// A dictionary validated once when loaded, so lookups never read out of bounds or panic.
/// Wrap it in an `Arc` to share one between engines.
pub struct Dictionary {
    data: Cow<'static, [u8]>,
    layout: Layout,
    total: u64,
    max_syllables: usize,
    /// Syllable codes that appear in any reading.
    known: Box<[u64; SYLLABLE_WORDS]>,
    /// ln(1 - λ): what a word scores below its unigram score after a word it never followed.
    unseen: f64,
    /// ln of how often a number comes next, over all words that come before another; `None`
    /// without numbers.
    number: Option<f64>,
}

impl fmt::Debug for Dictionary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Dictionary")
            .field("version", &self.layout.version)
            .field("readings", &self.layout.key_count)
            .field("entries", &self.layout.entry_count)
            .field("words", &self.layout.word_count)
            .field("contexts", &self.layout.context_count)
            .field("pairs", &self.layout.pair_count)
            .field("numbers", &self.layout.numbers)
            .field("bytes", &self.data.len())
            .finish()
    }
}

impl Dictionary {
    pub fn from_bytes(data: Vec<u8>) -> Result<Self, DictError> {
        Self::load(Cow::Owned(data))
    }

    /// Uses the bytes in place, e.g. from `include_bytes!`.
    pub fn from_static(data: &'static [u8]) -> Result<Self, DictError> {
        Self::load(Cow::Borrowed(data))
    }

    pub fn open(path: impl AsRef<Path>) -> Result<Self, DictError> {
        Self::from_bytes(std::fs::read(path)?)
    }

    /// Number of entries (reading and word pairs).
    pub fn len(&self) -> usize {
        self.layout.entry_count
    }

    pub fn is_empty(&self) -> bool {
        self.layout.entry_count == 0
    }

    /// Number of distinct readings.
    pub fn reading_count(&self) -> usize {
        self.layout.key_count
    }

    /// Number of distinct word texts; 0 in a format 1 dictionary.
    pub fn word_count(&self) -> usize {
        self.layout.word_count
    }

    /// Whether the dictionary has word pairs, so conversion weighs the word before.
    pub fn has_pairs(&self) -> bool {
        self.layout.context_count > 0
    }

    /// Words (and the start) that have counts as the word before others.
    pub fn context_count(&self) -> usize {
        self.layout.context_count
    }

    pub fn pair_count(&self) -> usize {
        self.layout.pair_count
    }

    /// Bytes the contexts, pairs and folds take.
    pub fn pair_bytes(&self) -> usize {
        self.layout.syllables - self.layout.contexts
    }

    /// Syllables in the longest reading; no word spans more.
    pub fn max_syllables(&self) -> usize {
        self.max_syllables
    }

    /// Whether any reading contains the syllable `code`.
    pub fn knows_syllable(&self, code: u16) -> bool {
        let code = usize::from(code);
        self.known
            .get(code / 64)
            .is_some_and(|word| word & (1 << (code % 64)) != 0)
    }

    /// Entries of exactly this reading, most frequent first.
    pub fn lookup(&self, reading: &[u16]) -> impl Iterator<Item = Entry<'_>> + '_ {
        let range = self
            .find(reading)
            .and_then(|i| self.layout.key(&self.data, i))
            .map_or(0..0, |key| key.entry..key.entry + key.entry_len);
        range.filter_map(move |i| {
            let record = self.layout.entry(&self.data, i)?;
            Some(Entry {
                text: self.layout.text(&self.data, record.text, record.text_len)?,
                count: record.count,
                word: record.word.map(WordId),
                at: TextRef {
                    start: record.text,
                    len: record.text_len,
                },
            })
        })
    }

    /// The text of an entry of this dictionary.
    pub(crate) fn text(&self, at: TextRef) -> Option<&str> {
        self.layout.text(&self.data, at.start, at.len)
    }

    /// Natural log of the add-one smoothed unigram probability of a word seen `count` times.
    pub fn score(&self, count: u32) -> f64 {
        ((f64::from(count) + 1.0) / self.denominator()).ln()
    }

    /// Score of a syllable no reading in the dictionary covers.
    pub fn unknown_score(&self) -> f64 {
        self.score(0) - UNKNOWN_PENALTY
    }

    fn denominator(&self) -> f64 {
        let entries = u64::try_from(self.layout.entry_count).unwrap_or(u64::MAX);
        // Rounding above 2^53 shifts every score by the same amount, so rankings hold.
        self.total.saturating_add(entries).max(1) as f64
    }

    /// The word with exactly this text.
    pub(crate) fn word_of(&self, text: &str) -> Option<WordId> {
        let (mut low, mut high) = (0, self.layout.word_count);
        while low < high {
            let mid = low + (high - low) / 2;
            let id = u32::try_from(mid).ok()?;
            let (start, end) = self.layout.word_span(&self.data, id)?;
            let own = self.layout.text(&self.data, start, end - start)?;
            match own.cmp(text) {
                Ordering::Less => low = mid + 1,
                Ordering::Greater => high = mid,
                Ordering::Equal => return Some(WordId(id)),
            }
        }
        None
    }

    /// The word `word`'s pairs are counted as ([`pair_text`]).
    pub(crate) fn paired(&self, word: WordId) -> WordId {
        let (mut low, mut high) = (0, self.layout.fold_count);
        while low < high {
            let mid = low + (high - low) / 2;
            let Some((from, to)) = self.layout.fold(&self.data, mid) else {
                break;
            };
            match from.cmp(&word.0) {
                Ordering::Less => low = mid + 1,
                Ordering::Greater => high = mid,
                Ordering::Equal => return WordId(to),
            }
        }
        word
    }

    /// The counts of what comes before a word, if it has any.
    pub(crate) fn context(&self, before: Before) -> Option<Context> {
        let word = match before {
            Before::Start => START,
            Before::Number if self.number.is_some() => NUMBER,
            Before::Number => return None,
            Before::Word(word) => self.paired(word).0,
        };
        let (mut low, mut high) = (0, self.layout.context_count);
        while low < high {
            let mid = low + (high - low) / 2;
            let (own, code, first) = self.layout.context(&self.data, mid)?;
            match own.cmp(&word) {
                Ordering::Less => low = mid + 1,
                Ordering::Greater => high = mid,
                Ordering::Equal => {
                    return Some(Context {
                        total: f64::from(decode_count(code)),
                        first,
                        end: self.layout.context_end(&self.data, mid)?,
                    });
                }
            }
        }
        None
    }

    /// Score of `word` (already [`Self::paired`]) after `context`, whose unigram score is
    /// `base`: ln(λ·c(u,w)/c(u) + (1−λ)·P(w)) (docs/adr/0031-word-bigram.md decision 1).
    pub(crate) fn pair_score(&self, context: &Context, word: WordId, base: f64) -> f64 {
        let count = self.pair_in(context, word.0);
        if count == 0 {
            return base + self.unseen;
        }
        (PAIR_WEIGHT * f64::from(count) / context.total + (1.0 - PAIR_WEIGHT) * base.exp()).ln()
    }

    /// Whether the dictionary counts numbers among the words before and after others.
    pub fn has_numbers(&self) -> bool {
        self.number.is_some()
    }

    /// Score of a number coming after `context` (none: a word without pairs of its own), the
    /// same way [`Self::pair_score`] scores a word; 0 for every context without numbers, so it
    /// changes nothing then (docs/adr/0045-number-word-pairs.md).
    pub(crate) fn number_after(&self, context: Option<&Context>) -> f64 {
        let Some(base) = self.number else {
            return 0.0;
        };
        match context {
            Some(context) => self.pair_score(context, WordId(NUMBER), base),
            None => base,
        }
    }

    fn pair_in(&self, context: &Context, word: u32) -> u32 {
        let (mut low, mut high) = (context.first, context.end);
        while low < high {
            let mid = low + (high - low) / 2;
            let Some((own, code)) = self.layout.pair(&self.data, mid) else {
                return 0;
            };
            match own.cmp(&word) {
                Ordering::Less => low = mid + 1,
                Ordering::Greater => high = mid,
                Ordering::Equal => return decode_count(code),
            }
        }
        0
    }

    fn find(&self, reading: &[u16]) -> Option<usize> {
        let (mut low, mut high) = (0, self.layout.key_count);
        while low < high {
            let mid = low + (high - low) / 2;
            match self.compare_key(mid, reading)? {
                Ordering::Less => low = mid + 1,
                Ordering::Greater => high = mid,
                Ordering::Equal => return Some(mid),
            }
        }
        None
    }

    /// Orders key `i` against `reading` the way slices order: element by element, then by
    /// length.
    fn compare_key(&self, i: usize, reading: &[u16]) -> Option<Ordering> {
        let key = self.layout.key(&self.data, i)?;
        for (n, &code) in reading.iter().enumerate().take(key.syllable_len) {
            let own = self.layout.syllable(&self.data, key.syllable + n)?;
            match own.cmp(&code) {
                Ordering::Equal => {}
                other => return Some(other),
            }
        }
        Some(key.syllable_len.cmp(&reading.len()))
    }

    fn load(data: Cow<'static, [u8]>) -> Result<Self, DictError> {
        let invalid = DictError::Invalid;
        if data.get(..MAGIC.len()) != Some(MAGIC.as_slice()) {
            return Err(invalid("not a te.ime dictionary"));
        }
        let version = u32_at(&data, 8).ok_or(invalid("truncated header"))?;
        let (header_len, entry_len) = match version {
            1 => (HEADER_LEN_V1, ENTRY_LEN_V1),
            2 | FORMAT_VERSION => (HEADER_LEN, ENTRY_LEN),
            _ => return Err(invalid("unsupported format version")),
        };
        let header = |pos| index_at(&data, pos).ok_or(invalid("truncated header"));
        let key_count = header(12)?;
        let entry_count = header(16)?;
        let syllable_count = header(20)?;
        let text_len = header(24)?;
        let word_count = header(28)?;
        let total = u64_at(&data, 32).ok_or(invalid("truncated header"))?;
        let (context_count, pair_count, fold_count, numbers) = if version == 1 {
            if word_count != 0 {
                return Err(invalid("reserved header field is not zero"));
            }
            (0, 0, 0, 0)
        } else {
            let numbers = u32_at(&data, 52).ok_or(invalid("truncated header"))?;
            if version == 2 && numbers != 0 {
                return Err(invalid("reserved header field is not zero"));
            }
            (header(40)?, header(44)?, header(48)?, numbers)
        };
        let overflow = || invalid("table sizes overflow");
        let keys = header_len;
        let entries = offset(keys, key_count, KEY_LEN).ok_or_else(overflow)?;
        let words = offset(entries, entry_count, entry_len).ok_or_else(overflow)?;
        let contexts = offset(words, word_count, WORD_LEN).ok_or_else(overflow)?;
        let pairs = offset(contexts, context_count, CONTEXT_LEN).ok_or_else(overflow)?;
        let folds = offset(pairs, pair_count, PAIR_LEN).ok_or_else(overflow)?;
        let syllables = offset(folds, fold_count, FOLD_LEN).ok_or_else(overflow)?;
        let text = offset(syllables, syllable_count, 2).ok_or_else(overflow)?;
        let end = text.checked_add(text_len).ok_or_else(overflow)?;
        if end != data.len() {
            return Err(invalid("length does not match the header"));
        }
        let pool = std::str::from_utf8(&data[text..]).map_err(|_| invalid("text is not UTF-8"))?;
        let layout = Layout {
            version,
            numbers,
            key_count,
            entry_count,
            word_count,
            context_count,
            pair_count,
            fold_count,
            keys,
            entries,
            words,
            contexts,
            pairs,
            folds,
            syllables,
            text,
        };
        validate_words(&data, &layout, pool)?;
        let (max_syllables, known) =
            validate_readings(&data, &layout, pool, syllable_count, total)?;
        let followed = validate_pairs(&data, &layout)?;
        validate_folds(&data, &layout)?;
        // Every word before a number is a word before another, so the share is at most one.
        let number = (numbers > 0 && followed >= u64::from(numbers))
            .then(|| (f64::from(numbers) / followed as f64).ln());
        if numbers > 0 && number.is_none() {
            return Err(invalid("more words before a number than before any word"));
        }
        Ok(Self {
            data,
            layout,
            total,
            max_syllables,
            known,
            unseen: (1.0 - PAIR_WEIGHT).ln(),
            number,
        })
    }
}

/// Words cover the text pool in order, each non-empty and greater than the one before.
fn validate_words(data: &[u8], layout: &Layout, pool: &str) -> Result<(), DictError> {
    let invalid = DictError::Invalid;
    if layout.version == 1 {
        return Ok(());
    }
    let mut previous: Option<&str> = None;
    let mut start = 0;
    for i in 0..layout.word_count {
        let end = offset(layout.words, i, WORD_LEN)
            .and_then(|pos| index_at(data, pos))
            .ok_or(invalid("truncated word table"))?;
        let word = pool
            .get(start..end)
            .filter(|word| !word.is_empty())
            .ok_or(invalid("word text outside the text pool"))?;
        if previous.is_some_and(|previous| previous >= word) {
            return Err(invalid("words are not strictly ascending"));
        }
        previous = Some(word);
        start = end;
    }
    if start != pool.len() {
        return Err(invalid("text not covered by any word"));
    }
    Ok(())
}

/// Checks every reading and entry; returns the length of the longest reading and the syllables
/// the readings use.
fn validate_readings(
    data: &[u8],
    layout: &Layout,
    pool: &str,
    syllable_count: usize,
    total: u64,
) -> Result<(usize, Box<[u64; SYLLABLE_WORDS]>), DictError> {
    let invalid = DictError::Invalid;
    let syllable = |i: usize| layout.syllable(data, i);
    // Slice order: element by element, then by length.
    let compare = |a: &KeyRecord, b: &KeyRecord| -> Option<Ordering> {
        for n in 0..a.syllable_len.min(b.syllable_len) {
            match syllable(a.syllable + n)?.cmp(&syllable(b.syllable + n)?) {
                Ordering::Equal => {}
                other => return Some(other),
            }
        }
        Some(a.syllable_len.cmp(&b.syllable_len))
    };
    let mut previous: Option<KeyRecord> = None;
    let mut next_entry = 0;
    let mut max_syllables = 0;
    let mut sum: u64 = 0;
    let mut known = Box::new([0; SYLLABLE_WORDS]);
    for i in 0..layout.key_count {
        let key = layout
            .key(data, i)
            .ok_or(invalid("truncated reading table"))?;
        let in_pool = key
            .syllable
            .checked_add(key.syllable_len)
            .is_some_and(|end| end <= syllable_count);
        if key.syllable_len == 0 || !in_pool {
            return Err(invalid("reading outside the syllable pool"));
        }
        for n in 0..key.syllable_len {
            let code = syllable(key.syllable + n).ok_or(invalid("truncated syllable pool"))?;
            if Syllable::from_code(code).is_none() {
                return Err(invalid("invalid syllable code"));
            }
            let code = usize::from(code);
            if let Some(word) = known.get_mut(code / 64) {
                *word |= 1 << (code % 64);
            }
        }
        if let Some(previous) = &previous
            && compare(previous, &key) != Some(Ordering::Less)
        {
            return Err(invalid("readings are not strictly ascending"));
        }
        if key.entry != next_entry || key.entry_len == 0 {
            return Err(invalid("entries are not contiguous"));
        }
        next_entry = key
            .entry
            .checked_add(key.entry_len)
            .filter(|&end| end <= layout.entry_count)
            .ok_or(invalid("entries outside the entry table"))?;
        let mut last: Option<(u32, Option<u32>, &str)> = None;
        for e in key.entry..next_entry {
            let record = layout.entry(data, e).ok_or(invalid("malformed entry"))?;
            // A format 2 entry's word was checked with the word table.
            let word = match record.word {
                Some(_) => "",
                None => record
                    .text
                    .checked_add(record.text_len)
                    .and_then(|end| pool.get(record.text..end))
                    .filter(|word| !word.is_empty())
                    .ok_or(invalid("entry text outside the text pool"))?,
            };
            // Word numbers follow their texts, so they order a format 2 reading just as well.
            let ordered = last.is_none_or(|(count, id, text)| {
                count > record.count
                    || (count == record.count
                        && match (id, record.word) {
                            (Some(id), Some(own)) => id < own,
                            _ => text < word,
                        })
            });
            if !ordered {
                return Err(invalid("entries are not in candidate order"));
            }
            last = Some((record.count, record.word, word));
            sum = sum
                .checked_add(u64::from(record.count))
                .ok_or(invalid("total count overflows"))?;
        }
        max_syllables = max_syllables.max(key.syllable_len);
        previous = Some(key);
    }
    if next_entry != layout.entry_count {
        return Err(invalid("entries not covered by any reading"));
    }
    if sum != total {
        return Err(invalid("total count does not match the entries"));
    }
    Ok((max_syllables, known))
}

/// Contexts ascend by word and cover the pair table in order; each context's pairs ascend by
/// word, and no pair counts more than its context's total. Returns the sum of the totals.
fn validate_pairs(data: &[u8], layout: &Layout) -> Result<u64, DictError> {
    let invalid = DictError::Invalid;
    let words = u32::try_from(layout.word_count).unwrap_or(u32::MAX);
    let number = |word: u32| layout.version >= 3 && word == NUMBER;
    if layout.context_count == 0 && layout.pair_count != 0 {
        return Err(invalid("pairs not covered by any context"));
    }
    let mut previous: Option<u32> = None;
    let mut next_pair = 0;
    let mut followed: u64 = 0;
    for i in 0..layout.context_count {
        let (word, code, first) = layout
            .context(data, i)
            .ok_or(invalid("truncated context table"))?;
        if word != START && !number(word) && word >= words {
            return Err(invalid("context of a word outside the word table"));
        }
        if previous.is_some_and(|previous| previous >= word) {
            return Err(invalid("contexts are not strictly ascending"));
        }
        let total = decode_count(code);
        if total == 0 {
            return Err(invalid("context without a count"));
        }
        followed += u64::from(total);
        let end = layout
            .context_end(data, i)
            .ok_or(invalid("truncated context table"))?;
        if first != next_pair || end < first || end > layout.pair_count {
            return Err(invalid("pairs are not contiguous"));
        }
        let mut last: Option<u32> = None;
        for p in first..end {
            let (own, code) = layout
                .pair(data, p)
                .ok_or(invalid("truncated pair table"))?;
            if !number(own) && own >= words {
                return Err(invalid("pair of a word outside the word table"));
            }
            if last.is_some_and(|last| last >= own) {
                return Err(invalid("pairs are not strictly ascending"));
            }
            let count = decode_count(code);
            if count == 0 || count > total {
                return Err(invalid("pair count outside its context's total"));
            }
            last = Some(own);
        }
        previous = Some(word);
        next_pair = end;
    }
    if next_pair != layout.pair_count {
        return Err(invalid("pairs not covered by any context"));
    }
    Ok(followed)
}

fn validate_folds(data: &[u8], layout: &Layout) -> Result<(), DictError> {
    let invalid = DictError::Invalid;
    let words = u32::try_from(layout.word_count).unwrap_or(u32::MAX);
    let mut previous: Option<u32> = None;
    for i in 0..layout.fold_count {
        let (from, to) = layout
            .fold(data, i)
            .ok_or(invalid("truncated fold table"))?;
        if from >= words || to >= words || from == to {
            return Err(invalid("fold outside the word table"));
        }
        if previous.is_some_and(|previous| previous >= from) {
            return Err(invalid("folds are not strictly ascending"));
        }
        previous = Some(from);
    }
    Ok(())
}

/// Collects entries from source text, and word pairs, and writes the binary dictionary. The
/// output depends only on what was added, not on the order.
#[derive(Debug, Default)]
pub struct Builder {
    readings: BTreeMap<Vec<u16>, BTreeMap<String, u32>>,
    /// Totals of the words before others.
    contexts: BTreeMap<Token, u32>,
    pairs: BTreeMap<(Token, Token), u32>,
    /// How often any word came right before a number.
    numbers: u32,
}

/// A word of the pairs, or what stands in for one.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Token {
    /// The start of the composition; never a right word.
    Start,
    Number,
    Word(String),
}

impl Builder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds every line of `source`: `word TAB reading TAB count`, the reading being
    /// space-separated syllables (`這個 TAB ㄓㄜˋ ㄍㄜ˙ TAB 60`). Blank lines and lines starting
    /// with `#` are skipped. A word listed again under the same reading keeps the larger count.
    pub fn add_source(&mut self, source: &str) -> Result<(), DictError> {
        let source = source.strip_prefix('\u{feff}').unwrap_or(source);
        for (index, line) in source.lines().enumerate() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let error = |reason| DictError::Source {
                line: index + 1,
                reason,
            };
            let mut fields = line.split('\t');
            let (Some(word), Some(reading), Some(count), None) =
                (fields.next(), fields.next(), fields.next(), fields.next())
            else {
                return Err(error("expected word, reading and count separated by tabs"));
            };
            if word.is_empty() || word.trim() != word {
                return Err(error("empty word or surrounding whitespace"));
            }
            let reading: Vec<u16> = reading
                .split(' ')
                .map(|s| s.parse::<Syllable>().ok().and_then(|s| s.code()))
                .collect::<Option<_>>()
                .ok_or_else(|| error("reading is not space-separated Zhuyin syllables"))?;
            let count: u32 = count.parse().map_err(|_| error("count is not a number"))?;
            let slot = self
                .readings
                .entry(reading)
                .or_default()
                .entry(word.to_owned())
                .or_insert(0);
            *slot = (*slot).max(count);
        }
        Ok(())
    }

    /// Adds every line of `pairs` (docs/adr/0031-word-bigram.md): `left TAB * TAB total TAB
    /// right words` is how often `left` came before any word and before how many different
    /// ones, `left TAB right TAB count` how often it came right before `right`; `<s>` as `left`
    /// is the start of the composition, `<NUM>` either side a number, and `* TAB <NUM> TAB
    /// count` how often any word came right before a number
    /// (docs/adr/0045-number-word-pairs.md). Every pair needs its left word's total, in the
    /// same text or added before, and cannot count more. Blank lines and lines starting with
    /// `#` are skipped; a line given again keeps the larger count.
    pub fn add_pairs(&mut self, pairs: &str) -> Result<(), DictError> {
        let pairs = pairs.strip_prefix('\u{feff}').unwrap_or(pairs);
        let before = |s: &str| match s {
            START_TEXT => Some(Token::Start),
            NUMBER_TEXT => Some(Token::Number),
            _ => (!s.is_empty() && s.trim() == s).then(|| Token::Word(s.to_owned())),
        };
        let after = |s: &str| before(s).filter(|t| *t != Token::Start && s != "*");
        let positive = |s: &str| s.parse::<u32>().ok().filter(|&n| n > 0);
        let mut pending = Vec::new();
        for (index, line) in pairs.lines().enumerate() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let error = |reason| DictError::Source {
                line: index + 1,
                reason,
            };
            let fields: Vec<&str> = line.split('\t').collect();
            match fields.as_slice() {
                ["*", NUMBER_TEXT, count] => {
                    let count =
                        positive(count).ok_or_else(|| error("count is not a positive number"))?;
                    self.numbers = self.numbers.max(count);
                }
                [left, "*", total, right_words] => {
                    let left = before(left)
                        .ok_or_else(|| error("empty word or surrounding whitespace"))?;
                    let total =
                        positive(total).ok_or_else(|| error("total is not a positive number"))?;
                    positive(right_words)
                        .ok_or_else(|| error("right words is not a positive number"))?;
                    let slot = self.contexts.entry(left).or_insert(0);
                    *slot = (*slot).max(total);
                }
                [left, right, count] => {
                    let left = before(left)
                        .ok_or_else(|| error("empty word or surrounding whitespace"))?;
                    let right = after(right)
                        .ok_or_else(|| error("empty word or surrounding whitespace"))?;
                    let count =
                        positive(count).ok_or_else(|| error("count is not a positive number"))?;
                    pending.push((index + 1, left, right, count));
                }
                _ => {
                    return Err(error(
                        "expected left, right and count, or left, *, total and right words, \
                         separated by tabs",
                    ));
                }
            }
        }
        for (line, left, right, count) in pending {
            match self.contexts.get(&left) {
                None => {
                    return Err(DictError::Source {
                        line,
                        reason: "pair without its left word's total",
                    });
                }
                Some(&total) if count > total => {
                    return Err(DictError::Source {
                        line,
                        reason: "pair counts more than its left word's total",
                    });
                }
                Some(_) => {}
            }
            let slot = self.pairs.entry((left, right)).or_insert(0);
            *slot = (*slot).max(count);
        }
        Ok(())
    }

    /// Each word's count summed over its readings, as text is segmented for counting pairs.
    pub fn word_counts(&self) -> BTreeMap<&str, u64> {
        let mut counts = BTreeMap::new();
        for words in self.readings.values() {
            for (word, &count) in words {
                *counts.entry(word.as_str()).or_insert(0) += u64::from(count);
            }
        }
        counts
    }

    /// The denominator of [`Dictionary::score`] for what was added: the total count plus one
    /// for every entry.
    pub fn denominator(&self) -> u64 {
        self.readings
            .values()
            .flat_map(BTreeMap::values)
            .map(|&count| u64::from(count) + 1)
            .sum::<u64>()
            .max(1)
    }

    /// Words of the added pairs that no reading has; [`Self::build`] leaves out their pairs.
    pub fn unknown_pair_words(&self) -> usize {
        let known = self.words();
        let mut unknown: BTreeSet<&str> = BTreeSet::new();
        let lefts = self.contexts.keys();
        let pairs = self.pairs.keys().flat_map(|(left, right)| [left, right]);
        for token in lefts.chain(pairs) {
            if let Token::Word(word) = token
                && !known.contains(word.as_str())
            {
                unknown.insert(word);
            }
        }
        unknown.len()
    }

    fn words(&self) -> BTreeSet<&str> {
        self.readings
            .values()
            .flat_map(|words| words.keys().map(String::as_str))
            .collect()
    }

    pub fn build(&self) -> Result<Vec<u8>, DictError> {
        let too_large = DictError::TooLarge;
        let position = |n: usize, what| u32::try_from(n).map_err(|_| too_large(what));
        let words: Vec<&str> = self.words().into_iter().collect();
        let number = |text: &str| -> Option<u32> {
            words
                .binary_search(&text)
                .ok()
                .and_then(|i| u32::try_from(i).ok())
        };

        let mut text: Vec<u8> = Vec::new();
        let mut word_table: Vec<u8> = Vec::new();
        for word in &words {
            text.extend(word.as_bytes());
            word_table.extend(position(text.len(), "text")?.to_le_bytes());
        }

        let mut keys: Vec<u8> = Vec::new();
        let mut entries: Vec<u8> = Vec::new();
        let mut syllables: Vec<u8> = Vec::new();
        let mut total: u64 = 0;
        let mut entry_count: usize = 0;
        for (reading, readings_words) in &self.readings {
            let mut list: Vec<(u32, u32)> = readings_words
                .iter()
                .map(|(w, &c)| number(w).map(|id| (id, c)))
                .collect::<Option<_>>()
                .ok_or(too_large("words"))?;
            list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            keys.extend(position(syllables.len() / 2, "syllables")?.to_le_bytes());
            keys.extend(
                u16::try_from(reading.len())
                    .map_err(|_| too_large("reading length"))?
                    .to_le_bytes(),
            );
            keys.extend(
                u16::try_from(list.len())
                    .map_err(|_| too_large("words per reading"))?
                    .to_le_bytes(),
            );
            keys.extend(position(entry_count, "entries")?.to_le_bytes());
            for code in reading {
                syllables.extend(code.to_le_bytes());
            }
            for (word, count) in list {
                entries.extend(word.to_le_bytes());
                entries.extend(count.to_le_bytes());
                total += u64::from(count);
                entry_count += 1;
            }
        }

        let token = |token: &Token| match token {
            Token::Start => Some(START),
            Token::Number => Some(NUMBER),
            Token::Word(text) => number(text),
        };
        // (word, total, pairs) of every context whose word the readings have.
        let mut contexts = Vec::new();
        for (left, &left_total) in &self.contexts {
            let Some(id) = token(left) else {
                continue;
            };
            let mut pairs: Vec<(u32, u32)> = self
                .pairs
                .range((left.clone(), Token::Start)..)
                .take_while(|((l, _), _)| l == left)
                .filter_map(|((_, right), &count)| token(right).map(|id| (id, count)))
                .collect();
            pairs.sort_unstable();
            contexts.push((id, left_total, pairs));
        }
        contexts.sort_by_key(|context| context.0);
        if !contexts.is_empty() && words.len() > MAX_PAIR_WORDS {
            return Err(too_large("words of a dictionary with word pairs"));
        }
        let code = |count: u32| encode_count(count).ok_or(too_large("pair count"));
        let mut context_table: Vec<u8> = Vec::new();
        let mut pair_table: Vec<u8> = Vec::new();
        let mut pair_count: usize = 0;
        let mut followed: u64 = 0;
        for (word, left_total, pairs) in &contexts {
            let total = code(*left_total)?;
            followed += u64::from(decode_count(total));
            context_table.extend(((word << CODE_BITS) | total).to_le_bytes());
            context_table.extend(position(pair_count, "pairs")?.to_le_bytes());
            for &(right, count) in pairs {
                pair_table.extend(((right << CODE_BITS) | code(count)?).to_le_bytes());
                pair_count += 1;
            }
        }
        // Without pairs a number has nothing to be weighed against.
        let numbers = if contexts.is_empty() { 0 } else { self.numbers };
        if u64::from(numbers) > followed {
            return Err(DictError::Invalid(
                "more words before a number than before any word",
            ));
        }

        let mut fold_table: Vec<u8> = Vec::new();
        let mut fold_count: usize = 0;
        if !contexts.is_empty() {
            for (i, word) in words.iter().enumerate() {
                let folded = pair_text(word);
                if let Cow::Owned(folded) = folded
                    && let Some(to) = number(&folded)
                {
                    fold_table.extend(position(i, "words")?.to_le_bytes());
                    fold_table.extend(to.to_le_bytes());
                    fold_count += 1;
                }
            }
        }

        let count = |n: usize, what| u32::try_from(n).map_err(|_| too_large(what));
        let mut out = Vec::with_capacity(
            HEADER_LEN
                + keys.len()
                + entries.len()
                + word_table.len()
                + context_table.len()
                + pair_table.len()
                + fold_table.len()
                + syllables.len()
                + text.len(),
        );
        out.extend(MAGIC);
        out.extend(FORMAT_VERSION.to_le_bytes());
        out.extend(count(self.readings.len(), "readings")?.to_le_bytes());
        out.extend(count(entry_count, "entries")?.to_le_bytes());
        out.extend(count(syllables.len() / 2, "syllables")?.to_le_bytes());
        out.extend(count(text.len(), "text")?.to_le_bytes());
        out.extend(count(words.len(), "words")?.to_le_bytes());
        out.extend(total.to_le_bytes());
        out.extend(count(contexts.len(), "contexts")?.to_le_bytes());
        out.extend(count(pair_count, "pairs")?.to_le_bytes());
        out.extend(count(fold_count, "folds")?.to_le_bytes());
        out.extend(numbers.to_le_bytes());
        out.extend(keys);
        out.extend(entries);
        out.extend(word_table);
        out.extend(context_table);
        out.extend(pair_table);
        out.extend(fold_table);
        out.extend(syllables);
        out.extend(text);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = "\
# test
這\tㄓㄜˋ\t100
者\tㄓㄜˇ\t50
個\tㄍㄜ˙\t80
這個\tㄓㄜˋ ㄍㄜ˙\t60
浙\tㄓㄜˋ\t5
";

    const PAIRS: &str = "\
# test
<s>\t*\t9\t2
<s>\t這\t6
這\t*\t20\t3
這\t個\t12
這\t者\t3
個\t*\t4\t1
";

    /// Numbers beside the words of [`PAIRS`]; the totals sum to 9 + 20 + 4 + 5 = 38.
    const NUMBERS: &str = "\
*\t<NUM>\t4
<NUM>\t*\t5\t1
<NUM>\t個\t3
這\t<NUM>\t2
";

    fn codes(reading: &str) -> Vec<u16> {
        reading
            .split(' ')
            .map(|s| s.parse::<Syllable>().unwrap().code().unwrap())
            .collect()
    }

    fn builder(source: &str, pairs: &str) -> Builder {
        let mut builder = Builder::new();
        builder.add_source(source).unwrap();
        builder.add_pairs(pairs).unwrap();
        builder
    }

    fn build(source: &str) -> Vec<u8> {
        builder(source, "").build().unwrap()
    }

    fn with_pairs(source: &str, pairs: &str) -> Dictionary {
        Dictionary::from_bytes(builder(source, pairs).build().unwrap()).unwrap()
    }

    /// The format 1 writer, before word pairs.
    fn build_v1(builder: &Builder) -> Vec<u8> {
        let mut keys: Vec<u8> = Vec::new();
        let mut entries: Vec<u8> = Vec::new();
        let mut syllables: Vec<u8> = Vec::new();
        let mut text: Vec<u8> = Vec::new();
        let mut total: u64 = 0;
        let mut entry_count: u32 = 0;
        for (reading, words) in &builder.readings {
            let mut words: Vec<(&String, u32)> = words.iter().map(|(w, &c)| (w, c)).collect();
            words.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
            keys.extend((syllables.len() as u32 / 2).to_le_bytes());
            keys.extend((reading.len() as u16).to_le_bytes());
            keys.extend((words.len() as u16).to_le_bytes());
            keys.extend(entry_count.to_le_bytes());
            for code in reading {
                syllables.extend(code.to_le_bytes());
            }
            for (word, count) in words {
                entries.extend((text.len() as u32).to_le_bytes());
                entries.extend((word.len() as u16).to_le_bytes());
                entries.extend(0u16.to_le_bytes());
                entries.extend(count.to_le_bytes());
                text.extend(word.as_bytes());
                total += u64::from(count);
                entry_count += 1;
            }
        }
        let mut out = Vec::new();
        out.extend(MAGIC);
        out.extend(1u32.to_le_bytes());
        out.extend((builder.readings.len() as u32).to_le_bytes());
        out.extend(entry_count.to_le_bytes());
        out.extend((syllables.len() as u32 / 2).to_le_bytes());
        out.extend((text.len() as u32).to_le_bytes());
        out.extend(0u32.to_le_bytes());
        out.extend(total.to_le_bytes());
        out.extend(keys);
        out.extend(entries);
        out.extend(syllables);
        out.extend(text);
        out
    }

    fn words(dict: &Dictionary, reading: &str) -> Vec<(String, u32)> {
        dict.lookup(&codes(reading))
            .map(|e| (e.text.to_owned(), e.count))
            .collect()
    }

    fn word(dict: &Dictionary, text: &str) -> WordId {
        dict.word_of(text).unwrap()
    }

    #[test]
    fn looks_up_readings_in_candidate_order() {
        let dict = Dictionary::from_bytes(build(SOURCE)).unwrap();
        assert_eq!(dict.len(), 5);
        assert_eq!(dict.reading_count(), 4);
        assert_eq!(dict.word_count(), 5);
        assert_eq!(dict.max_syllables(), 2);
        assert_eq!(
            words(&dict, "ㄓㄜˋ"),
            [("這".into(), 100), ("浙".into(), 5)]
        );
        assert_eq!(words(&dict, "ㄓㄜˋ ㄍㄜ˙"), [("這個".into(), 60)]);
        assert!(words(&dict, "ㄍㄜ").is_empty());
        assert!(words(&dict, "ㄓㄜˋ ㄍㄜ˙ ㄍㄜ˙").is_empty());
        assert_eq!(dict.lookup(&[]).count(), 0);
        assert!(!dict.has_pairs());
    }

    #[test]
    fn identical_texts_share_a_word() {
        let dict =
            Dictionary::from_bytes(build("得\tㄉㄜˊ\t30\n得\tㄉㄜ˙\t9\n的\tㄉㄜ˙\t90\n")).unwrap();
        assert_eq!((dict.len(), dict.word_count()), (3, 2));
        let first = dict.lookup(&codes("ㄉㄜˊ")).next().unwrap();
        let second: Vec<Entry<'_>> = dict.lookup(&codes("ㄉㄜ˙")).collect();
        assert_eq!(second[1].text, "得");
        assert_eq!(first.word, second[1].word);
        assert_ne!(first.word, second[0].word);
        assert_eq!(dict.word_of("得"), first.word);
        assert_eq!(dict.word_of("的"), second[0].word);
        assert_eq!(dict.word_of("地"), None);
        assert_eq!(dict.word_of(""), None);
    }

    #[test]
    fn knows_the_syllables_of_every_reading() {
        let dict = Dictionary::from_bytes(build(SOURCE)).unwrap();
        for reading in ["ㄓㄜˋ", "ㄓㄜˇ", "ㄍㄜ˙"] {
            assert!(dict.knows_syllable(codes(reading)[0]), "{reading}");
        }
        for reading in ["ㄍㄜ", "ㄓㄜ", "ㄕㄨ"] {
            assert!(!dict.knows_syllable(codes(reading)[0]), "{reading}");
        }
        assert!(!dict.knows_syllable(u16::MAX));
    }

    #[test]
    fn output_depends_only_on_the_entries() {
        let mut lines: Vec<&str> = SOURCE.lines().collect();
        lines.reverse();
        let reversed = lines.join("\n");
        assert_eq!(build(SOURCE), build(&reversed));
        let doubled = format!("{SOURCE}這\tㄓㄜˋ\t7\n");
        assert_eq!(build(SOURCE), build(&doubled));
        let mut pair_lines: Vec<&str> = PAIRS.lines().collect();
        let built = builder(SOURCE, PAIRS).build().unwrap();
        pair_lines.reverse();
        assert_eq!(
            builder(SOURCE, &pair_lines.join("\n")).build().unwrap(),
            built
        );
    }

    #[test]
    fn repeated_entries_keep_the_larger_count() {
        let dict =
            Dictionary::from_bytes(build("書\tㄕㄨ\t3\n書\tㄕㄨ\t9\n書\tㄕㄨ\t4\n")).unwrap();
        assert_eq!(words(&dict, "ㄕㄨ"), [("書".into(), 9)]);
    }

    #[test]
    fn accepts_crlf_and_a_byte_order_mark() {
        let dict = Dictionary::from_bytes(build("\u{feff}書\tㄕㄨ\t3\r\n輸\tㄕㄨ\t1\r\n")).unwrap();
        assert_eq!(words(&dict, "ㄕㄨ"), [("書".into(), 3), ("輸".into(), 1)]);
        let dict = with_pairs(SOURCE, "\u{feff}這\t*\t3\t1\r\n這\t個\t2\r\n");
        assert_eq!(dict.pair_count(), 1);
    }

    #[test]
    fn reports_the_line_of_malformed_source() {
        let cases = [
            ("書\tㄕㄨ", 1),
            ("# ok\n書\tㄕㄨ\t3\t4", 2),
            ("\t ㄕㄨ\t3", 1),
            (" 書\tㄕㄨ\t3", 1),
            ("書\tㄕㄨ  ㄕㄨ\t3", 1),
            ("書\tshu\t3", 1),
            ("書\tㄕㄨ\t-1", 1),
            ("書\tㄕㄨ\t", 1),
        ];
        for (source, line) in cases {
            let err = Builder::new().add_source(source).unwrap_err();
            assert!(
                matches!(err, DictError::Source { line: l, .. } if l == line),
                "{source:?}: {err}"
            );
        }
    }

    #[test]
    fn reports_the_line_of_malformed_pairs() {
        let cases = [
            ("這\t個", 1),
            ("這\t*\t3", 1),
            ("這\t*\t3\t1\t1", 1),
            ("# ok\n這\t*\t0\t1", 2),
            ("這\t*\t3\t0", 1),
            ("這\t*\tx\t1", 1),
            (" 這\t*\t3\t1", 1),
            ("這\t*\t3\t1\n這\t\t2", 2),
            ("這\t*\t3\t1\n這\t*\t2", 2),
            ("這\t*\t3\t1\n這\t<s>\t2", 2),
            ("這\t*\t3\t1\n這\t個\t0", 2),
            ("這\t個\t1", 1),
            ("這\t*\t3\t1\n\n這\t個\t4", 3),
            ("*\t<NUM>\t0", 1),
            ("*\t<NUM>\tx", 1),
            ("<NUM>\t*\t3\t1\n<NUM>\t<s>\t2", 2),
            ("<NUM>\t個\t1", 1),
        ];
        for (pairs, line) in cases {
            let err = Builder::new().add_pairs(pairs).unwrap_err();
            assert!(
                matches!(err, DictError::Source { line: l, .. } if l == line),
                "{pairs:?}: {err}"
            );
        }
        // A total added before covers the pairs of a later text
        let mut builder = Builder::new();
        builder.add_pairs("這\t*\t3\t1").unwrap();
        builder.add_pairs("這\t個\t3").unwrap();
    }

    #[test]
    fn empty_dictionary_builds_and_loads() {
        let dict = Dictionary::from_bytes(Builder::new().build().unwrap()).unwrap();
        assert!(dict.is_empty());
        assert_eq!(dict.max_syllables(), 0);
        assert!(dict.score(0).is_finite());
        assert!(dict.unknown_score() < dict.score(0));
    }

    #[test]
    fn static_bytes_load_in_place() {
        let bytes: &'static [u8] = Box::leak(build(SOURCE).into_boxed_slice());
        let dict = Dictionary::from_static(bytes).unwrap();
        assert_eq!(words(&dict, "ㄓㄜˇ"), [("者".into(), 50)]);
    }

    #[test]
    fn scores_follow_counts() {
        let dict = Dictionary::from_bytes(build(SOURCE)).unwrap();
        let denominator = (100 + 50 + 80 + 60 + 5 + 5) as f64;
        assert!((dict.score(100) - (101.0 / denominator).ln()).abs() < 1e-12);
        assert!(dict.score(100) > dict.score(5));
        assert!(dict.unknown_score() < dict.score(0));
        assert_eq!(builder(SOURCE, "").denominator(), 300);
    }

    #[test]
    fn format_1_still_loads_without_pairs() {
        let v1 = build_v1(&builder(SOURCE, PAIRS));
        let dict = Dictionary::from_bytes(v1.clone()).unwrap();
        assert_eq!(
            (dict.len(), dict.reading_count(), dict.word_count()),
            (5, 4, 0)
        );
        assert_eq!(
            words(&dict, "ㄓㄜˋ"),
            [("這".into(), 100), ("浙".into(), 5)]
        );
        assert!(dict.lookup(&codes("ㄓㄜˋ")).all(|e| e.word.is_none()));
        assert!(!dict.has_pairs());
        assert_eq!(dict.word_of("這"), None);
        assert!(dict.context(Before::Start).is_none());
        let current = Dictionary::from_bytes(build(SOURCE)).unwrap();
        assert_eq!(dict.score(80), current.score(80));
        let mut reserved = v1;
        reserved[28] = 1;
        assert!(Dictionary::from_bytes(reserved).is_err());
    }

    #[test]
    fn rejects_other_files_and_versions() {
        let bytes = build(SOURCE);
        let invalid =
            |bytes: Vec<u8>| matches!(Dictionary::from_bytes(bytes), Err(DictError::Invalid(_)));
        assert!(invalid(Vec::new()));
        assert!(invalid(b"TEIMEDIX".to_vec()));
        for version in [0, 4] {
            let mut other = bytes.clone();
            other[8] = version;
            assert!(invalid(other));
        }
        let mut longer = bytes.clone();
        longer.push(0);
        assert!(invalid(longer));
        let mut total = bytes.clone();
        total[32] ^= 1;
        assert!(invalid(total));
        // Numbers without any word before another
        let mut numbers = bytes;
        numbers[52] = 1;
        assert!(invalid(numbers));
    }

    #[test]
    fn format_2_still_loads_without_numbers() {
        let mut v2 = builder(SOURCE, PAIRS).build().unwrap();
        v2[8] = 2;
        let dict = Dictionary::from_bytes(v2.clone()).unwrap();
        assert!(dict.has_pairs() && !dict.has_numbers());
        assert!(dict.context(Before::Start).is_some());
        assert!(dict.context(Before::Number).is_none());
        assert_eq!(dict.number_after(None), 0.0);
        let mut reserved = v2;
        reserved[52] = 1;
        assert!(Dictionary::from_bytes(reserved).is_err());
        let mut numbers = builder(SOURCE, &format!("{PAIRS}{NUMBERS}"))
            .build()
            .unwrap();
        numbers[8] = 2;
        assert!(Dictionary::from_bytes(numbers).is_err());
    }

    #[test]
    fn counts_keep_their_highest_bits() {
        for count in (1..=4096).chain([65_535, 1 << 20, (1 << 25) - 1]) {
            let code = encode_count(count).unwrap();
            assert!(code <= CODE_MASK, "{count}");
            let back = decode_count(code);
            if count < 2048 {
                assert_eq!(back, count);
            }
            assert!(
                back <= count && count - back <= count >> 10,
                "{count} -> {back}"
            );
        }
        assert_eq!(encode_count(0), None);
        assert_eq!(encode_count(1 << 25), None);
        assert_eq!(encode_count(u32::MAX), None);
        let mut last = 0;
        for code in 1..=CODE_MASK {
            let count = decode_count(code);
            assert!(count > last, "{code}");
            last = count;
        }
    }

    #[test]
    fn pairs_score_the_word_after() {
        let dict = with_pairs(SOURCE, PAIRS);
        assert!(dict.has_pairs());
        assert_eq!((dict.context_count(), dict.pair_count()), (3, 3));
        assert_eq!(dict.pair_bytes(), 3 * CONTEXT_LEN + 3 * PAIR_LEN);
        let start = dict.context(Before::Start).unwrap();
        let this = dict.context(Before::Word(word(&dict, "這"))).unwrap();
        let one = dict.context(Before::Word(word(&dict, "個"))).unwrap();
        assert!(dict.context(Before::Word(word(&dict, "者"))).is_none());
        let base = dict.score(80);
        let expected = (0.4 * 12.0 / 20.0 + 0.6 * base.exp()).ln();
        let ge = word(&dict, "個");
        assert!((dict.pair_score(&this, ge, base) - expected).abs() < 1e-12);
        assert!(
            (dict.pair_score(&start, word(&dict, "這"), base)
                - (0.4 * 6.0 / 9.0 + 0.6 * base.exp()).ln())
            .abs()
                < 1e-12
        );
        // A context without the pair, or without any pairs, scores below the unigram
        for context in [start, one] {
            let unseen = dict.pair_score(&context, ge, base);
            assert!((unseen - (base + 0.6f64.ln())).abs() < 1e-12);
        }
    }

    #[test]
    fn numbers_are_words_before_and_after() {
        let dict = with_pairs(SOURCE, &format!("{PAIRS}{NUMBERS}"));
        assert!(dict.has_numbers());
        assert_eq!((dict.context_count(), dict.pair_count()), (4, 5));
        let number = dict.context(Before::Number).unwrap();
        let base = dict.score(80);
        let ge = word(&dict, "個");
        let expected = (0.4 * 3.0 / 5.0 + 0.6 * base.exp()).ln();
        assert!((dict.pair_score(&number, ge, base) - expected).abs() < 1e-12);
        let share: f64 = 4.0 / 38.0;
        let this = dict.context(Before::Word(word(&dict, "這"))).unwrap();
        let one = dict.context(Before::Word(word(&dict, "個"))).unwrap();
        let after_this = (0.4 * 2.0 / 20.0 + 0.6 * share).ln();
        assert!((dict.number_after(Some(&this)) - after_this).abs() < 1e-12);
        assert!((dict.number_after(Some(&one)) - (share.ln() + 0.6f64.ln())).abs() < 1e-12);
        assert!((dict.number_after(None) - share.ln()).abs() < 1e-12);
        // Without numbers they change nothing
        let plain = with_pairs(SOURCE, PAIRS);
        assert!(!plain.has_numbers());
        assert!(plain.context(Before::Number).is_none());
        let this = plain.context(Before::Word(word(&plain, "這"))).unwrap();
        assert_eq!(plain.number_after(Some(&this)), 0.0);
        assert_eq!(plain.number_after(None), 0.0);
        // Numbers are no unknown words, and need words before others to be counted against
        assert_eq!(
            builder(SOURCE, &format!("{PAIRS}{NUMBERS}")).unknown_pair_words(),
            0
        );
        let alone = builder(SOURCE, "*\t<NUM>\t4\n").build().unwrap();
        assert!(!Dictionary::from_bytes(alone).unwrap().has_numbers());
        let too_many = builder(SOURCE, &format!("{PAIRS}*\t<NUM>\t40\n"));
        assert!(matches!(too_many.build(), Err(DictError::Invalid(_))));
    }

    #[test]
    fn pairs_of_words_the_readings_lack_are_left_out() {
        let pairs = "這\t*\t9\t3\n這\t個\t2\n這\t乙\t3\n甲\t*\t5\t1\n甲\t個\t5\n";
        let builder = builder(SOURCE, pairs);
        assert_eq!(builder.unknown_pair_words(), 2);
        let dict = Dictionary::from_bytes(builder.build().unwrap()).unwrap();
        assert_eq!((dict.context_count(), dict.pair_count()), (1, 1));
    }

    #[test]
    fn pronouns_are_paired_as_he_and_you() {
        assert_eq!(pair_text("她們"), "他們");
        assert_eq!(pair_text("妳好"), "你好");
        assert_eq!(pair_text("它牠祂"), "他他他");
        assert!(matches!(pair_text("他們"), Cow::Borrowed(_)));
        let source = "他\tㄊㄚ\t80\n她\tㄊㄚ\t60\n它\tㄊㄚ\t20\n牠\tㄊㄚ\t5\n塔\tㄊㄚˇ\t3\n";
        let dict = with_pairs(source, "他\t*\t4\t1\n他\t塔\t2\n");
        let he = word(&dict, "他");
        for text in ["她", "它", "牠"] {
            assert_eq!(dict.paired(word(&dict, text)), he, "{text}");
        }
        assert_eq!(dict.paired(word(&dict, "塔")), word(&dict, "塔"));
        let she = dict.context(Before::Word(word(&dict, "她"))).unwrap();
        assert!(dict.pair_score(&she, word(&dict, "塔"), dict.score(3)) > dict.score(3));
        // Without pairs there is nothing to fold
        let plain = Dictionary::from_bytes(build(source)).unwrap();
        assert_eq!(plain.paired(word(&plain, "她")), word(&plain, "她"));
    }

    #[test]
    fn large_pair_counts_load() {
        let pairs = "這\t*\t5000000\t2\n這\t個\t4000000\n這\t者\t1\n";
        let dict = with_pairs(SOURCE, pairs);
        let this = dict.context(Before::Word(word(&dict, "這"))).unwrap();
        assert!(dict.pair_score(&this, word(&dict, "個"), dict.score(80)) > -0.8);
        let too_many = builder(SOURCE, "這\t*\t40000000\t1\n");
        assert!(matches!(too_many.build(), Err(DictError::TooLarge(_))));
    }

    /// Every truncation and every single-byte change either fails to load or loads into a
    /// dictionary whose lookups still work: loading never panics and never reads out of bounds.
    #[test]
    fn corrupt_files_never_panic() {
        let readings = ["ㄓㄜˋ", "ㄓㄜˇ", "ㄍㄜ˙", "ㄓㄜˋ ㄍㄜ˙"].map(codes);
        let probe = |dict: &Dictionary| {
            for reading in &readings {
                for entry in dict.lookup(reading) {
                    if let Some(word) = entry.word {
                        let paired = dict.paired(word);
                        for before in [Before::Start, Before::Number, Before::Word(word)] {
                            if let Some(context) = dict.context(before) {
                                let _ = dict.pair_score(&context, paired, -3.0);
                                let _ = dict.number_after(Some(&context));
                            }
                        }
                    }
                }
            }
            for text in ["這", "個", "浙", "x"] {
                let _ = dict.word_of(text);
            }
        };
        let source = format!("{SOURCE}她\tㄊㄚ\t3\n他\tㄊㄚ\t5\n");
        for bytes in [
            build(SOURCE),
            builder(&source, &format!("{PAIRS}{NUMBERS}"))
                .build()
                .unwrap(),
            build_v1(&builder(SOURCE, "")),
        ] {
            for len in 0..bytes.len() {
                assert!(
                    Dictionary::from_bytes(bytes[..len].to_vec()).is_err(),
                    "len {len}"
                );
            }
            for pos in 0..bytes.len() {
                for flip in [0x01, 0x80, 0xff] {
                    let mut corrupt = bytes.clone();
                    corrupt[pos] ^= flip;
                    if let Ok(dict) = Dictionary::from_bytes(corrupt) {
                        probe(&dict);
                    }
                }
            }
        }
    }
}
