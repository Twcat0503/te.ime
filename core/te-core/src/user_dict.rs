//! The user's own words: candidates they chose (learned words), phrases from their own file
//! (custom words) and phrases of the data packs they installed (pack words), shared by every
//! engine of a process (docs/adr/0025-user-dictionary-and-learning.md,
//! docs/adr/0026-forgetting-and-the-shared-folder.md,
//! docs/adr/0027-plugin-descriptor-and-data-packs.md).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;
use std::fs::OpenOptions;
use std::io::{self, Write as _};
use std::ops::Bound;
use std::path::{Path, PathBuf};
use std::sync::atomic::{self, AtomicU64};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use crate::english;
use crate::log_target;
use crate::plugins::{self, Kind};
use crate::user_files::{self, Files, Reset, new_reset_id};
use crate::zhuyin::Syllable;

pub use crate::user_files::{
    BASE_FILE, CUSTOM_ENGLISH_FILE, CUSTOM_FILE, ENGLISH_BASE_FILE, LEARNED_DIR, RESET_FILE,
};

/// The journal the sync plugin writes words from other devices to.
pub const SYNC_JOURNAL: &str = "journal-sync.txt";

/// The journal the sync plugin writes English words from other devices to.
pub const SYNC_ENGLISH_JOURNAL: &str = "en-journal-sync.txt";

/// A larger phrases file of a data pack is not read at all.
pub const MAX_PACK_BYTES: usize = 4 << 20;

/// Pack words kept across all data packs; every process holds them in memory.
pub const MAX_PACK_WORDS: usize = 100_000;

/// Learned words kept; past this the least recently chosen is forgotten.
pub const MAX_LEARNED: usize = 10_000;

/// A larger custom words file is not read at all.
pub const MAX_FILE_BYTES: usize = 1 << 20;

/// A larger learned words file is not read at all; [`MAX_LEARNED`] words of
/// [`MAX_TEXT_CHARS`] stay below it.
pub const MAX_LEARNED_FILE_BYTES: usize = 8 << 20;

/// Lines of a custom words file that [`CustomWordsFile::problem`] names.
const MAX_LINES_LISTED: usize = 5;

/// Longest reading a user word may have; bounds the work of every conversion.
pub const MAX_SYLLABLES: usize = 16;

/// Longest user word, in characters.
pub const MAX_TEXT_CHARS: usize = 32;

/// Longest custom or learned English word, in characters.
pub const MAX_ENGLISH_WORD_CHARS: usize = 64;

/// The latest use a file may give a word. The clock goes up by one for every word chosen, so a
/// later one is damage, and the words chosen after it could not be told from older ones.
pub const LATEST_TIME: u64 = 1 << 62;

/// First line of the learned words file; the number is the format version.
pub const LEARNED_HEADER: &str = "# te.ime user dictionary 1";

/// First line of the learned English words file; the number is the format version.
pub const ENGLISH_LEARNED_HEADER: &str = "# te.ime user english 1";

/// Left context recorded when a learned word is at the start of a Chinese run.
pub const START_CONTEXT: &str = crate::dict::START_TEXT;

/// Left context recorded when a learned word comes right after English, kept apart from the
/// start (docs/adr/0046-learned-words-after-english.md).
pub const ENGLISH_CONTEXT: &str = "<ENG>";

/// Starts the context of a record of what came after a choice: the first character of the next
/// word, or [`END_OF_RUN`]. Stored in the left context's column, so older versions read it as a
/// word before that never comes (docs/adr/0049-learned-words-in-context.md).
pub const NEXT_CONTEXT: &str = "<NEXT>";

/// What came after a choice that no Chinese followed.
pub const END_OF_RUN: &str = "</s>";

/// Minimum quadratic decay factor for a non-custom learned word to keep winning over the
/// built-in dictionary in conversion (docs/adr/0033-context-override-and-decay-learning.md).
pub const DECAY_THRESHOLD: f64 = 0.25;

/// Logical-clock quadratic decay factor `1 / (1 + (age / horizon)^2)`, where
/// `horizon = min(100 * count^2, 50_000)`.
pub fn decay_factor(count: u32, age: u64) -> f64 {
    if count == 0 {
        return 0.0;
    }
    let c = f64::from(count);
    let horizon = (100.0 * c * c).min(50_000.0);
    let ratio = age as f64 / horizon;
    1.0 / (1.0 + ratio * ratio)
}

type TombstoneKey = (Option<Box<str>>, Box<[u16]>, Box<str>);
type ContextWords = HashMap<Box<str>, Vec<UserWord>>;
type SerializedRecord<'a> = (u64, Option<&'a str>, &'a [u16], &'a str, u32);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserWord {
    pub text: String,
    /// Times the user chose it from the candidates.
    pub count: u32,
    /// When it was last chosen, on the dictionary's own clock; 0 if never.
    pub last_used: u64,
    /// Listed in the custom words file.
    pub custom: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadError {
    TooLarge,
    /// The learned words file does not start with [`LEARNED_HEADER`].
    UnknownFormat,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::TooLarge => write!(f, "file larger than {MAX_FILE_BYTES} bytes"),
            LoadError::UnknownFormat => write!(f, "not a te.ime user dictionary of version 1"),
        }
    }
}

impl std::error::Error for LoadError {}

/// What a load took in: the number of words and the 1-based lines it skipped.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Loaded {
    pub words: usize,
    pub skipped: Vec<usize>,
}

/// Phrases of the data packs, in pack and file order. Shared between rebuilds of the user's
/// words, as they change only when a pack does.
#[derive(Debug, Default, Clone)]
pub struct PackWords {
    by_reading: HashMap<Box<[u16]>, Vec<String>>,
    en_by_key: BTreeMap<Box<str>, Vec<String>>,
    /// The English words with digits, lowercased: typed, they stay English
    /// (docs/adr/0047-developer-abbreviations-with-digits.md).
    abbreviations: BTreeSet<Box<str>>,
    syllables: HashSet<u16>,
    max_syllables: usize,
    count: usize,
}

impl PackWords {
    /// False when [`MAX_PACK_WORDS`] are held already.
    fn add(&mut self, reading: &[u16], text: &str) -> bool {
        if self.count >= MAX_PACK_WORDS {
            return false;
        }
        let words = self.by_reading.entry(reading.into()).or_default();
        if !words.iter().any(|w| w == text) {
            words.push(text.to_owned());
            self.count += 1;
            self.syllables.extend(reading.iter().copied());
            self.max_syllables = self.max_syllables.max(reading.len());
        }
        true
    }

    /// False when [`MAX_PACK_WORDS`] are held already.
    fn add_english(&mut self, text: &str) -> bool {
        if self.count >= MAX_PACK_WORDS {
            return false;
        }
        let key = english::key_string(text).into_boxed_str();
        let words = self.en_by_key.entry(key).or_default();
        if !words.iter().any(|w| w == text) {
            words.push(text.to_owned());
            self.count += 1;
        }
        if english::is_abbreviation(text) {
            self.abbreviations
                .insert(text.to_ascii_lowercase().into_boxed_str());
        }
        true
    }
}

/// Whether `typed` is in `words` or starts one of them.
fn starts_any(words: &BTreeSet<Box<str>>, typed: &str) -> bool {
    words
        .range::<str, _>((Bound::Included(typed), Bound::Unbounded))
        .next()
        .is_some_and(|word| word.starts_with(typed))
}

/// The words of a [`UserDictionary`], read under its lock.
#[derive(Debug, Default)]
pub struct UserWords {
    /// Per reading: chosen words, most recent first, then custom words never chosen, in file order.
    by_reading: HashMap<Box<[u16]>, Vec<UserWord>>,
    /// Per reading and left context word: chosen words overriding unigram/bigram conversion.
    by_context: HashMap<Box<[u16]>, ContextWords>,
    /// Deleted words recorded as `count = 0` tombstones: `(prev, reading, text) -> deleted_at`.
    tombstones: HashMap<TombstoneKey, u64>,
    /// Per comparison key (lowercase ASCII letters without apostrophes): chosen English words
    /// (most recent first) and custom English words from `user-english.txt`.
    en_by_key: BTreeMap<Box<str>, Vec<UserWord>>,
    /// The custom English words with digits, lowercased: typed, they stay English
    /// (docs/adr/0047-developer-abbreviations-with-digits.md). Learned words have no digits.
    abbreviations: BTreeSet<Box<str>>,
    /// Deleted English words recorded as `count = 0` tombstones: `word -> deleted_at`.
    en_tombstones: HashMap<Box<str>, u64>,
    /// Syllables of the user's words: a reading the built-in dictionary lacks is still Zhuyin
    /// when a user word has it.
    syllables: HashSet<u16>,
    packs: Arc<PackWords>,
    clock: u64,
    learned: usize,
    context_learned: usize,
    en_learned: usize,
    max_syllables: usize,
    revision: u64,
}

impl UserWords {
    /// Words of exactly this reading, the most recently chosen first.
    pub fn lookup(&self, reading: &[u16]) -> &[UserWord] {
        self.by_reading.get(reading).map_or(&[], Vec::as_slice)
    }

    /// Context-specific overrides for `(prev, reading)`, most recently chosen first.
    pub fn lookup_in_context(&self, prev: &str, reading: &[u16]) -> &[UserWord] {
        self.by_context
            .get(reading)
            .and_then(|contexts| contexts.get(prev))
            .map_or(&[], Vec::as_slice)
    }

    pub(crate) fn context_map(&self, reading: &[u16]) -> Option<&HashMap<Box<str>, Vec<UserWord>>> {
        self.by_context.get(reading)
    }

    /// Whether any context-specific learned words exist.
    pub fn has_context_overrides(&self) -> bool {
        self.context_learned > 0
    }

    /// Decay factor for `word` at the current logical clock, or `None` once decayed below
    /// [`DECAY_THRESHOLD`]. Custom words never decay.
    pub fn decay_factor(&self, word: &UserWord) -> Option<f64> {
        if word.custom {
            return Some(1.0);
        }
        if word.last_used == 0 || word.count == 0 {
            return None;
        }
        let factor = decay_factor(word.count, self.clock.saturating_sub(word.last_used));
        (factor >= DECAY_THRESHOLD).then_some(factor)
    }

    /// Most recent active unigram or custom word for `reading`, with its decay factor.
    pub fn active_word(&self, reading: &[u16]) -> Option<(&UserWord, f64)> {
        self.lookup(reading)
            .iter()
            .find_map(|word| self.decay_factor(word).map(|factor| (word, factor)))
    }

    /// Most recent active context-override word for `(prev, reading)`, with its decay factor.
    pub fn active_context_word(&self, prev: &str, reading: &[u16]) -> Option<(&UserWord, f64)> {
        self.lookup_in_context(prev, reading)
            .iter()
            .find_map(|word| self.decay_factor(word).map(|factor| (word, factor)))
    }

    /// Data pack phrases of exactly this reading, in pack order.
    pub fn pack_lookup(&self, reading: &[u16]) -> &[String] {
        self.packs
            .by_reading
            .get(reading)
            .map_or(&[], Vec::as_slice)
    }

    /// Syllables in the longest reading that has words.
    pub fn max_syllables(&self) -> usize {
        self.max_syllables.max(self.packs.max_syllables)
    }

    /// Whether a user word or a pack word has this syllable.
    pub fn knows_syllable(&self, code: u16) -> bool {
        self.syllables.contains(&code) || self.packs.syllables.contains(&code)
    }

    pub fn is_empty(&self) -> bool {
        self.by_reading.is_empty()
            && self.by_context.is_empty()
            && self.en_by_key.is_empty()
            && self.packs.count == 0
    }

    pub fn pack_word_count(&self) -> usize {
        self.packs.count
    }

    /// Number of words the user has chosen at least once (unigram plus context overrides).
    /// The records of what came after a choice are not words and are left out.
    pub fn learned_count(&self) -> usize {
        let after: usize = self
            .by_context
            .values()
            .flatten()
            .filter(|(context, _)| context.starts_with(NEXT_CONTEXT))
            .map(|(_, words)| words.len())
            .sum();
        self.record_count() - after
    }

    /// Every learned record, which [`MAX_LEARNED`] bounds.
    fn record_count(&self) -> usize {
        self.learned + self.context_learned
    }

    /// Number of English words the user has chosen at least once.
    pub fn english_learned_count(&self) -> usize {
        self.en_learned
    }

    /// User English words (learned and custom) whose comparison key starts with `prefix_key`,
    /// ordered by ADR-0038 decisions 2 & 6: active learned words (most recently chosen first),
    /// then unchosen custom words, and (when `include_decayed` is true) decayed learned words.
    pub fn english_matches(&self, prefix_key: &str, include_decayed: bool) -> Vec<String> {
        if prefix_key.is_empty() || self.en_by_key.is_empty() {
            return Vec::new();
        }
        let mut active_learned: Vec<(u64, &str)> = Vec::new();
        let mut custom_unchosen: Vec<(&str, &str)> = Vec::new();
        let mut decayed_learned: Vec<(u64, &str)> = Vec::new();
        for (key, words) in self
            .en_by_key
            .range::<str, _>((Bound::Included(prefix_key), Bound::Unbounded))
            .take_while(|(k, _)| k.starts_with(prefix_key))
        {
            for word in words {
                if word.last_used > 0 {
                    if self.decay_factor(word).is_some() {
                        active_learned.push((word.last_used, word.text.as_str()));
                    } else if include_decayed {
                        decayed_learned.push((word.last_used, word.text.as_str()));
                    }
                } else if word.custom {
                    custom_unchosen.push((key.as_ref(), word.text.as_str()));
                }
            }
        }
        active_learned.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
        decayed_learned.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
        let mut out = Vec::with_capacity(
            active_learned.len() + custom_unchosen.len() + decayed_learned.len(),
        );
        for (_, text) in active_learned {
            if !out.iter().any(|existing| existing == text) {
                out.push(text.to_owned());
            }
        }
        for (_, text) in custom_unchosen {
            if !out.iter().any(|existing| existing == text) {
                out.push(text.to_owned());
            }
        }
        for (_, text) in decayed_learned {
            if !out.iter().any(|existing| existing == text) {
                out.push(text.to_owned());
            }
        }
        out
    }

    /// Data pack English words whose comparison key starts with `prefix_key`, ordered by
    /// shortest key first (exact matches before longer words), then lexicographically by key and
    /// pack order (ADR-0043).
    pub fn pack_english_matches(&self, prefix_key: &str) -> Vec<String> {
        if prefix_key.is_empty() || self.packs.en_by_key.is_empty() {
            return Vec::new();
        }
        let mut matched: Vec<(usize, &str, &str)> = Vec::new();
        for (key, words) in self
            .packs
            .en_by_key
            .range::<str, _>((Bound::Included(prefix_key), Bound::Unbounded))
            .take_while(|(k, _)| k.starts_with(prefix_key))
        {
            for word in words {
                matched.push((key.len(), key.as_ref(), word.as_str()));
            }
        }
        matched.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(b.1)));
        let mut out = Vec::with_capacity(matched.len());
        for (_, _, word) in matched {
            if !out.iter().any(|existing| existing == word) {
                out.push(word.to_owned());
            }
        }
        out
    }

    /// Learned and custom English entries stored under `key` (exact comparison key).
    pub fn english_lookup(&self, key: &str) -> &[UserWord] {
        self.en_by_key.get(key).map_or(&[], Vec::as_slice)
    }

    /// Whether `typed`, lowercase, is or starts a custom or pack English word with digits
    /// (docs/adr/0047-developer-abbreviations-with-digits.md).
    pub fn starts_abbreviation(&self, typed: &str) -> bool {
        starts_any(&self.abbreviations, typed) || starts_any(&self.packs.abbreviations, typed)
    }

    /// Whether `typed`, lowercase, is a custom or pack English word with digits.
    pub fn is_abbreviation(&self, typed: &str) -> bool {
        self.abbreviations.contains(typed) || self.packs.abbreviations.contains(typed)
    }

    /// Whether `typed` is a custom or pack English word, in any case; words only learned are not.
    pub fn lists_english(&self, typed: &str) -> bool {
        let key = english::key_string(typed);
        self.english_lookup(&key)
            .iter()
            .any(|word| word.custom && word.text.eq_ignore_ascii_case(typed))
            || self
                .packs
                .en_by_key
                .get(key.as_str())
                .is_some_and(|words| words.iter().any(|w| w.eq_ignore_ascii_case(typed)))
    }

    /// Records a chosen English word on the shared logical clock (ADR-0038 decision 6).
    fn learn_english(&mut self, text: &str) -> UserWord {
        self.clock += 1;
        let clock = self.clock;
        let key: Box<str> = english::key_string(text).into_boxed_str();
        let words = self.en_by_key.entry(key).or_default();
        let (entry, added) = bump_word(words, text, clock);
        if added {
            self.en_learned += 1;
        }
        while self.en_learned > MAX_LEARNED {
            self.forget_oldest_english();
        }
        self.revision += 1;
        entry
    }

    /// Deletes a learned English word, returning a tombstone line to journal. Leaves custom words
    /// untouched.
    fn forget_english_word(&mut self, text: &str) -> Option<String> {
        let key = english::key_string(text);
        let entry = self
            .en_by_key
            .get(key.as_str())
            .and_then(|words| words.iter().find(|w| w.text == text))?;
        if entry.custom || entry.last_used == 0 {
            return None;
        }
        self.clock += 1;
        let deleted_at = self.clock;
        self.apply_english_tombstone(text, deleted_at);
        self.trim_english_tombstones();
        self.revision += 1;
        Some(english_record_line(text, 0, deleted_at))
    }

    fn add_custom_english(&mut self, text: &str) -> bool {
        if english::is_abbreviation(text) {
            self.abbreviations
                .insert(text.to_ascii_lowercase().into_boxed_str());
        }
        let key: Box<str> = english::key_string(text).into_boxed_str();
        let words = self.en_by_key.entry(key).or_default();
        match words.iter_mut().find(|w| w.text == text) {
            Some(word) => {
                let newly_custom = !word.custom;
                word.custom = true;
                newly_custom
            }
            None => {
                words.push(UserWord {
                    text: text.to_owned(),
                    count: 0,
                    last_used: 0,
                    custom: true,
                });
                true
            }
        }
    }

    fn english_tombstone_at(&self, text: &str) -> u64 {
        self.en_tombstones.get(text).copied().unwrap_or(0)
    }

    fn apply_english_tombstone(&mut self, text: &str, deleted_at: u64) {
        self.clock = self.clock.max(deleted_at);
        let entry = self.en_tombstones.entry(text.into()).or_insert(0);
        *entry = (*entry).max(deleted_at);
        let key = english::key_string(text);
        if let Some(words) = self.en_by_key.get_mut(key.as_str()) {
            if let Some(pos) = words
                .iter()
                .position(|w| w.text == text && w.last_used > 0 && w.last_used <= deleted_at)
            {
                self.en_learned -= 1;
                if words[pos].custom {
                    words[pos].count = 0;
                    words[pos].last_used = 0;
                } else {
                    words.remove(pos);
                }
            }
            words.sort_by_key(|w| std::cmp::Reverse(w.last_used));
            if words.is_empty() {
                self.en_by_key.remove(key.as_str());
            }
        }
    }

    fn apply_english_live(&mut self, word: UserWord) {
        if word.last_used <= self.english_tombstone_at(&word.text) {
            return;
        }
        self.clock = self.clock.max(word.last_used);
        let key: Box<str> = english::key_string(&word.text).into_boxed_str();
        let words = self.en_by_key.entry(key).or_default();
        if merge_word_into_list(words, word) {
            self.en_learned += 1;
        }
    }

    fn apply_english_records(&mut self, records: &[EnglishLearnedRecord]) {
        for record in records {
            if let EnglishLearnedRecord::Tombstone { text, deleted_at } = record {
                self.apply_english_tombstone(text, *deleted_at);
            }
        }
        for record in records {
            if let EnglishLearnedRecord::Live { word } = record {
                self.apply_english_live(word.clone());
            }
        }
    }

    fn trim_english(&mut self) {
        let excess = self.en_learned.saturating_sub(MAX_LEARNED);
        if excess > 0 {
            let mut entries: Vec<(u64, Box<str>)> = self
                .en_by_key
                .values()
                .flat_map(|words| {
                    words
                        .iter()
                        .filter(|w| w.last_used > 0)
                        .map(|w| (w.last_used, Box::<str>::from(w.text.as_str())))
                })
                .collect();
            entries.sort_unstable();
            let oldest: HashSet<Box<str>> =
                entries.into_iter().take(excess).map(|(_, w)| w).collect();
            let mut dropped = 0;
            for words in self.en_by_key.values_mut() {
                for word in words.iter_mut() {
                    if word.last_used > 0 && oldest.contains(word.text.as_str()) {
                        word.count = 0;
                        word.last_used = 0;
                        dropped += 1;
                    }
                }
                words.retain(|w| w.last_used > 0 || w.custom);
                words.sort_by_key(|w| std::cmp::Reverse(w.last_used));
            }
            self.en_by_key.retain(|_, words| !words.is_empty());
            self.en_learned -= dropped;
        }
        self.trim_english_tombstones();
    }

    fn trim_english_tombstones(&mut self) {
        let excess = self.en_tombstones.len().saturating_sub(MAX_LEARNED);
        if excess == 0 {
            return;
        }
        let mut sorted: Vec<(u64, Box<str>)> = self
            .en_tombstones
            .iter()
            .map(|(k, &ts)| (ts, k.clone()))
            .collect();
        sorted.sort_unstable();
        for (_, key) in sorted.into_iter().take(excess) {
            self.en_tombstones.remove(&key);
        }
    }

    fn forget_oldest_english(&mut self) {
        let oldest = self
            .en_by_key
            .iter()
            .flat_map(|(key, words)| {
                words
                    .iter()
                    .enumerate()
                    .filter(|(_, w)| w.last_used > 0)
                    .map(move |(i, w)| (w.last_used, w.text.clone(), key.clone(), i))
            })
            .min();
        let Some((_, _, key, i)) = oldest else {
            return;
        };
        let Some(words) = self.en_by_key.get_mut(&key) else {
            return;
        };
        let mut word = words.remove(i);
        self.en_learned -= 1;
        if word.custom {
            word.count = 0;
            word.last_used = 0;
            let first_unchosen = words.iter().position(|w| w.last_used == 0);
            words.insert(first_unchosen.unwrap_or(words.len()), word);
        } else if words.is_empty() {
            self.en_by_key.remove(&key);
        }
    }

    fn english_learned_entries(&self) -> impl Iterator<Item = &UserWord> {
        self.en_by_key
            .values()
            .flat_map(|words| words.iter())
            .filter(|w| w.last_used > 0)
    }

    fn learned_english_text(&self) -> String {
        let mut records: Vec<(u64, &str, u32)> = self
            .english_learned_entries()
            .map(|w| (w.last_used, w.text.as_str(), w.count))
            .chain(
                self.en_tombstones
                    .iter()
                    .map(|(text, &ts)| (ts, text.as_ref(), 0)),
            )
            .collect();
        records.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
        let mut out = format!("{ENGLISH_LEARNED_HEADER}\n");
        for (time, text, count) in records {
            out.push_str(&english_record_line(text, count, time));
        }
        out
    }

    fn learned_english_after(&self, through: u64) -> UserWords {
        let mut kept = UserWords::default();
        for (text, &ts) in &self.en_tombstones {
            if ts > through {
                kept.apply_english_tombstone(text, ts);
            }
        }
        for word in self.english_learned_entries() {
            if word.last_used > through {
                let word = UserWord {
                    custom: false,
                    ..word.clone()
                };
                kept.apply_english_live(word);
            }
        }
        kept
    }

    fn lookup_english_entry(&self, text: &str) -> Option<&UserWord> {
        let key = english::key_string(text);
        self.en_by_key
            .get(key.as_str())?
            .iter()
            .find(|w| w.text == text && w.last_used > 0)
    }

    /// Records a unigram choice; returns the word as it now stands.
    #[cfg(test)]
    fn learn(&mut self, reading: &[u16], text: &str) -> UserWord {
        self.learn_in_context(None, reading, text)
    }

    /// Records a choice, updating unigram `reading -> text` and, when `prev` is given, the
    /// context override `(prev, reading) -> text` at the same logical clock tick.
    #[cfg(test)]
    fn learn_in_context(&mut self, prev: Option<&str>, reading: &[u16], text: &str) -> UserWord {
        self.learn_choice([prev, None], reading, text, false)
            .swap_remove(0)
            .1
    }

    /// Records one choice on one clock tick: the unigram unless `context_only`, and the word
    /// under each of `contexts`. Returns each record with its context.
    fn learn_choice<'c>(
        &mut self,
        contexts: [Option<&'c str>; 2],
        reading: &[u16],
        text: &str,
        context_only: bool,
    ) -> Vec<(Option<&'c str>, UserWord)> {
        self.clock += 1;
        let clock = self.clock;
        let mut records = Vec::new();
        if !context_only {
            let words = self.by_reading.entry(reading.into()).or_default();
            let (unigram, added) = bump_word(words, text, clock);
            if added {
                self.learned += 1;
            }
            records.push((None, unigram));
        }
        for context in contexts.into_iter().flatten() {
            let by_context = self.by_context.entry(reading.into()).or_default();
            let list = by_context.entry(context.into()).or_default();
            let (entry, added) = bump_word(list, text, clock);
            if added {
                self.context_learned += 1;
            }
            records.push((Some(context), entry));
        }
        self.syllables.extend(reading.iter().copied());
        self.max_syllables = self.max_syllables.max(reading.len());
        while self.record_count() > MAX_LEARNED {
            self.forget_oldest();
        }
        self.revision += 1;
        records
    }

    /// Deletes a learned word (its context override when `prev` matches, and what it remembers
    /// came after it), returning the tombstone lines to journal. Leaves custom words untouched.
    fn forget_word(&mut self, prev: Option<&str>, reading: &[u16], text: &str) -> Vec<String> {
        let is_custom = self
            .by_reading
            .get(reading)
            .and_then(|words| words.iter().find(|w| w.text == text))
            .is_some_and(|w| w.custom);
        if is_custom {
            return Vec::new();
        }
        let has_context = prev.is_some_and(|p| {
            self.by_context
                .get(reading)
                .and_then(|m| m.get(p))
                .is_some_and(|list| list.iter().any(|w| w.text == text && w.last_used > 0))
        });
        let has_unigram = self
            .by_reading
            .get(reading)
            .is_some_and(|list| list.iter().any(|w| w.text == text && w.last_used > 0));
        let mut after: Vec<Box<str>> = self.by_context.get(reading).map_or_else(Vec::new, |m| {
            m.iter()
                .filter(|(context, list)| {
                    context.starts_with(NEXT_CONTEXT)
                        && list.iter().any(|w| w.text == text && w.last_used > 0)
                })
                .map(|(context, _)| context.clone())
                .collect()
        });
        after.sort_unstable();
        if !has_context && !has_unigram && after.is_empty() {
            return Vec::new();
        }
        self.clock += 1;
        let deleted_at = self.clock;
        let mut lines = Vec::new();
        if has_context && let Some(p) = prev {
            self.apply_tombstone(Some(p), reading, text, deleted_at);
            lines.push(tombstone_line(Some(p), reading, text, deleted_at));
        }
        if has_unigram {
            self.apply_tombstone(None, reading, text, deleted_at);
            lines.push(tombstone_line(None, reading, text, deleted_at));
        }
        for context in &after {
            self.apply_tombstone(Some(context), reading, text, deleted_at);
            lines.push(tombstone_line(Some(context), reading, text, deleted_at));
        }
        self.trim_tombstones();
        self.revision += 1;
        lines
    }

    /// Forgets the least recently chosen words past [`MAX_LEARNED`], all in one pass.
    fn trim(&mut self) {
        let excess = self.record_count().saturating_sub(MAX_LEARNED);
        if excess > 0 {
            let mut entries: Vec<(u64, TombstoneKey)> = self
                .by_reading
                .iter()
                .flat_map(|(reading, words)| {
                    words.iter().filter(|w| w.last_used > 0).map(move |w| {
                        (
                            w.last_used,
                            (None, reading.clone(), Box::<str>::from(w.text.as_str())),
                        )
                    })
                })
                .chain(self.by_context.iter().flat_map(|(reading, contexts)| {
                    contexts.iter().flat_map(move |(prev, words)| {
                        words.iter().filter(|w| w.last_used > 0).map(move |w| {
                            (
                                w.last_used,
                                (
                                    Some(prev.clone()),
                                    reading.clone(),
                                    Box::<str>::from(w.text.as_str()),
                                ),
                            )
                        })
                    })
                }))
                .collect();
            // Words from other devices can share a use: prev, reading and text break ties.
            entries.sort_unstable();
            let oldest: HashSet<TombstoneKey> =
                entries.into_iter().take(excess).map(|(_, k)| k).collect();
            let mut dropped_unigram = 0;
            for (reading, words) in &mut self.by_reading {
                for word in words.iter_mut() {
                    if word.last_used > 0
                        && oldest.contains(&(
                            None,
                            reading.clone(),
                            Box::<str>::from(word.text.as_str()),
                        ))
                    {
                        word.count = 0;
                        word.last_used = 0;
                        dropped_unigram += 1;
                    }
                }
                // Never chosen now: custom words stay, after the chosen ones; the rest go.
                words.retain(|w| w.last_used > 0 || w.custom);
                words.sort_by_key(|w| std::cmp::Reverse(w.last_used));
            }
            self.by_reading.retain(|_, words| !words.is_empty());
            self.learned -= dropped_unigram;

            let mut dropped_context = 0;
            for (reading, contexts) in &mut self.by_context {
                for (prev, words) in contexts.iter_mut() {
                    let before = words.len();
                    words.retain(|w| {
                        w.last_used > 0
                            && !oldest.contains(&(
                                Some(prev.clone()),
                                reading.clone(),
                                Box::<str>::from(w.text.as_str()),
                            ))
                    });
                    dropped_context += before - words.len();
                }
                contexts.retain(|_, words| !words.is_empty());
            }
            self.by_context.retain(|_, contexts| !contexts.is_empty());
            self.context_learned -= dropped_context;
        }
        self.trim_tombstones();
    }

    fn trim_tombstones(&mut self) {
        let excess = self.tombstones.len().saturating_sub(MAX_LEARNED);
        if excess == 0 {
            return;
        }
        let mut sorted: Vec<(u64, TombstoneKey)> = self
            .tombstones
            .iter()
            .map(|(k, &ts)| (ts, k.clone()))
            .collect();
        sorted.sort_unstable();
        for (_, key) in sorted.into_iter().take(excess) {
            self.tombstones.remove(&key);
        }
    }

    fn learned_entries(&self) -> impl Iterator<Item = (Option<&str>, &[u16], &UserWord)> {
        self.by_reading
            .iter()
            .flat_map(|(reading, list)| list.iter().map(move |w| (None, &reading[..], w)))
            .chain(self.by_context.iter().flat_map(|(reading, contexts)| {
                contexts.iter().flat_map(move |(prev, list)| {
                    list.iter()
                        .map(move |w| (Some(prev.as_ref()), &reading[..], w))
                })
            }))
            .filter(|(_, _, w)| w.last_used > 0)
    }

    /// The learned words (unigram, context overrides, and tombstones) as a learned words file,
    /// oldest first. Words sharing a use follow `(prev, reading, text)`, so the same state
    /// always gives the same text: the sync plugin uploads only when it changes.
    fn learned_text(&self) -> String {
        let mut records: Vec<SerializedRecord<'_>> = self
            .learned_entries()
            .map(|(prev, reading, word)| {
                (
                    word.last_used,
                    prev,
                    reading,
                    word.text.as_str(),
                    word.count,
                )
            })
            .chain(self.tombstones.iter().map(|((prev, reading, text), &ts)| {
                (ts, prev.as_deref(), &reading[..], text.as_ref(), 0)
            }))
            .collect();
        records.sort_by(|a, b| (a.0, a.1, a.2, a.3).cmp(&(b.0, b.1, b.2, b.3)));
        let mut out = format!("{LEARNED_HEADER}\n");
        for (time, prev, reading, text, count) in records {
            out.push_str(&record_line(prev, reading, text, count, time));
        }
        out
    }

    /// Drops the least recently chosen word; a custom word stays as one never chosen.
    fn forget_oldest(&mut self) {
        let oldest_unigram = self
            .by_reading
            .iter()
            .flat_map(|(reading, words)| {
                words
                    .iter()
                    .enumerate()
                    .filter(|(_, w)| w.last_used > 0)
                    .map(move |(i, w)| (w.last_used, None, reading.clone(), w.text.clone(), i))
            })
            .min();
        let oldest_context = self
            .by_context
            .iter()
            .flat_map(|(reading, contexts)| {
                contexts.iter().flat_map(move |(prev, words)| {
                    words
                        .iter()
                        .enumerate()
                        .filter(|(_, w)| w.last_used > 0)
                        .map(move |(i, w)| {
                            (
                                w.last_used,
                                Some(prev.clone()),
                                reading.clone(),
                                w.text.clone(),
                                i,
                            )
                        })
                })
            })
            .min();
        let winner = match (oldest_unigram, oldest_context) {
            (Some(a), Some(b)) => {
                if (a.0, &a.1, &a.2, &a.3) <= (b.0, &b.1, &b.2, &b.3) {
                    Some(a)
                } else {
                    Some(b)
                }
            }
            (a, b) => a.or(b),
        };
        let Some((_, prev, reading, _, i)) = winner else {
            return;
        };
        match prev {
            None => {
                let Some(words) = self.by_reading.get_mut(&reading) else {
                    return;
                };
                let mut word = words.remove(i);
                self.learned -= 1;
                if word.custom {
                    word.count = 0;
                    word.last_used = 0;
                    let first_unchosen = words.iter().position(|w| w.last_used == 0);
                    words.insert(first_unchosen.unwrap_or(words.len()), word);
                } else if words.is_empty() {
                    self.by_reading.remove(&reading);
                }
            }
            Some(prev) => {
                let Some(contexts) = self.by_context.get_mut(&reading) else {
                    return;
                };
                let Some(words) = contexts.get_mut(&prev) else {
                    return;
                };
                words.remove(i);
                self.context_learned -= 1;
                if words.is_empty() {
                    contexts.remove(&prev);
                    if contexts.is_empty() {
                        self.by_context.remove(&reading);
                    }
                }
            }
        }
    }

    fn add_custom(&mut self, reading: &[u16], text: &str) -> bool {
        let words = self.by_reading.entry(reading.into()).or_default();
        let added = match words.iter_mut().find(|w| w.text == text) {
            Some(word) => {
                let newly_custom = !word.custom;
                word.custom = true;
                newly_custom
            }
            None => {
                words.push(UserWord {
                    text: text.to_owned(),
                    count: 0,
                    last_used: 0,
                    custom: true,
                });
                true
            }
        };
        self.syllables.extend(reading.iter().copied());
        self.max_syllables = self.max_syllables.max(reading.len());
        added
    }

    fn tombstone_at(&self, prev: Option<&str>, reading: &[u16], text: &str) -> u64 {
        self.tombstones
            .get(&(prev.map(Box::<str>::from), reading.into(), text.into()))
            .copied()
            .unwrap_or(0)
    }

    fn apply_tombstone(
        &mut self,
        prev: Option<&str>,
        reading: &[u16],
        text: &str,
        deleted_at: u64,
    ) {
        self.clock = self.clock.max(deleted_at);
        let key: TombstoneKey = (prev.map(Box::<str>::from), reading.into(), text.into());
        let entry = self.tombstones.entry(key).or_insert(0);
        *entry = (*entry).max(deleted_at);
        match prev {
            None => {
                if let Some(words) = self.by_reading.get_mut(reading) {
                    if let Some(pos) = words.iter().position(|w| {
                        w.text == text && w.last_used > 0 && w.last_used <= deleted_at
                    }) {
                        self.learned -= 1;
                        if words[pos].custom {
                            words[pos].count = 0;
                            words[pos].last_used = 0;
                        } else {
                            words.remove(pos);
                        }
                    }
                    words.sort_by_key(|w| std::cmp::Reverse(w.last_used));
                    if words.is_empty() {
                        self.by_reading.remove(reading);
                    }
                }
            }
            Some(prev) => {
                if let Some(contexts) = self.by_context.get_mut(reading) {
                    if let Some(words) = contexts.get_mut(prev) {
                        let before = words.len();
                        words.retain(|w| !(w.text == text && w.last_used <= deleted_at));
                        self.context_learned -= before - words.len();
                        if words.is_empty() {
                            contexts.remove(prev);
                        }
                    }
                    if contexts.is_empty() {
                        self.by_context.remove(reading);
                    }
                }
            }
        }
    }

    fn apply_live(&mut self, prev: Option<&str>, reading: &[u16], word: UserWord) {
        if word.last_used <= self.tombstone_at(prev, reading, &word.text) {
            return;
        }
        self.clock = self.clock.max(word.last_used);
        match prev {
            None => {
                let words = self.by_reading.entry(reading.into()).or_default();
                if merge_word_into_list(words, word) {
                    self.learned += 1;
                }
            }
            Some(prev) => {
                let contexts = self.by_context.entry(reading.into()).or_default();
                let words = contexts.entry(prev.into()).or_default();
                if merge_word_into_list(words, word) {
                    self.context_learned += 1;
                }
            }
        }
        self.syllables.extend(reading.iter().copied());
        self.max_syllables = self.max_syllables.max(reading.len());
    }

    fn apply_records(&mut self, records: &[LearnedRecord]) {
        for record in records {
            if let LearnedRecord::Tombstone {
                prev,
                reading,
                text,
                deleted_at,
            } = record
            {
                self.apply_tombstone(prev.as_deref(), reading, text, *deleted_at);
            }
        }
        for record in records {
            if let LearnedRecord::Live {
                prev,
                reading,
                word,
            } = record
            {
                self.apply_live(prev.as_deref(), reading, word.clone());
            }
        }
    }

    /// Only the learned entries and tombstones at times strictly after `through`, as a fresh set.
    fn learned_after(&self, through: u64) -> UserWords {
        let mut kept = UserWords::default();
        for ((prev, reading, text), &ts) in &self.tombstones {
            if ts > through {
                kept.apply_tombstone(prev.as_deref(), reading, text, ts);
            }
        }
        for (prev, reading, word) in self.learned_entries() {
            if word.last_used > through {
                let word = UserWord {
                    custom: false,
                    ..word.clone()
                };
                kept.apply_live(prev, reading, word);
            }
        }
        kept
    }

    fn lookup_entry(&self, prev: Option<&str>, reading: &[u16], text: &str) -> Option<&UserWord> {
        let list = match prev {
            None => self.lookup(reading),
            Some(prev) => self.lookup_in_context(prev, reading),
        };
        list.iter().find(|w| w.text == text && w.last_used > 0)
    }
}

fn bump_word(words: &mut Vec<UserWord>, text: &str, clock: u64) -> (UserWord, bool) {
    let mut word = match words.iter().position(|w| w.text == text) {
        Some(i) => words.remove(i),
        None => UserWord {
            text: text.to_owned(),
            count: 0,
            last_used: 0,
            custom: false,
        },
    };
    let added = word.last_used == 0;
    word.count = word.count.saturating_add(1);
    word.last_used = clock;
    let saved = word.clone();
    words.insert(0, word);
    (saved, added)
}

fn merge_word_into_list(words: &mut Vec<UserWord>, word: UserWord) -> bool {
    let added = match words.iter_mut().find(|w| w.text == word.text) {
        Some(existing) => {
            let was_unchosen = existing.last_used == 0;
            existing.count = existing.count.max(word.count);
            existing.last_used = existing.last_used.max(word.last_used);
            was_unchosen
        }
        None => {
            words.push(word);
            true
        }
    };
    words.sort_by_key(|w| std::cmp::Reverse(w.last_used));
    added
}

/// Words the user chose and wrote down, consulted before the built-in dictionary. Engines of
/// one process share it, so a word chosen in one window is known in every other.
#[derive(Debug, Default)]
pub struct UserDictionary {
    words: RwLock<UserWords>,
    generation: AtomicU64,
    /// `None` for a dictionary kept in memory only.
    store: Mutex<Option<Store>>,
}

/// The folder a [`UserDictionary`] was opened from, and what it last read there.
#[derive(Debug)]
struct Store {
    files: Files,
    /// IDs of plugins the user turned off.
    disabled: Vec<String>,
    /// The data packs are read again at the next refresh.
    packs_stale: bool,
}

/// Custom words read from a file, and the 1-based lines skipped.
type CustomWords = (Vec<(Vec<u16>, String)>, Loaded);

#[derive(Debug, Clone)]
enum LearnedRecord {
    Live {
        prev: Option<String>,
        reading: Vec<u16>,
        word: UserWord,
    },
    Tombstone {
        prev: Option<String>,
        reading: Vec<u16>,
        text: String,
        deleted_at: u64,
    },
}

impl LearnedRecord {
    fn time(&self) -> u64 {
        match self {
            LearnedRecord::Live { word, .. } => word.last_used,
            LearnedRecord::Tombstone { deleted_at, .. } => *deleted_at,
        }
    }

    /// Whether this records what came after a choice.
    fn is_after(&self) -> bool {
        let (LearnedRecord::Live { prev, .. } | LearnedRecord::Tombstone { prev, .. }) = self;
        prev.as_deref()
            .is_some_and(|prev| prev.starts_with(NEXT_CONTEXT))
    }

    fn to_line(&self) -> String {
        match self {
            LearnedRecord::Live {
                prev,
                reading,
                word,
            } => record_line(
                prev.as_deref(),
                reading,
                &word.text,
                word.count,
                word.last_used,
            ),
            LearnedRecord::Tombstone {
                prev,
                reading,
                text,
                deleted_at,
            } => record_line(prev.as_deref(), reading, text, 0, *deleted_at),
        }
    }
}

/// Learned records (entries and tombstones) read from a file, and the 1-based lines skipped.
type LearnedRecords = (Vec<LearnedRecord>, Loaded);

#[derive(Debug, Clone)]
enum EnglishLearnedRecord {
    Live { word: UserWord },
    Tombstone { text: String, deleted_at: u64 },
}

impl EnglishLearnedRecord {
    fn time(&self) -> u64 {
        match self {
            EnglishLearnedRecord::Live { word } => word.last_used,
            EnglishLearnedRecord::Tombstone { deleted_at, .. } => *deleted_at,
        }
    }

    fn to_line(&self) -> String {
        match self {
            EnglishLearnedRecord::Live { word } => {
                english_record_line(&word.text, word.count, word.last_used)
            }
            EnglishLearnedRecord::Tombstone { text, deleted_at } => {
                english_record_line(text, 0, *deleted_at)
            }
        }
    }
}

type EnglishLearnedRecords = (Vec<EnglishLearnedRecord>, Loaded);

impl UserDictionary {
    /// A dictionary in memory only, for tests and for frontends with no te.ime folder.
    pub fn new() -> Self {
        Self::default()
    }

    /// The user's words in `dir`, the te.ime folder: custom words from [`CUSTOM_FILE`],
    /// learned words from the [`LEARNED_DIR`] folder, which every process using te.ime
    /// shares, and the phrases of the data packs in the plugins folder. With `save` false, for
    /// a process that may not write there, words learned stay in this process's memory.
    pub fn open(dir: &Path, save: bool) -> Self {
        Self::open_with_disabled(dir, save, &[])
    }

    /// Like [`UserDictionary::open`], leaving out the data packs whose IDs are in `disabled`.
    pub fn open_with_disabled(dir: &Path, save: bool, disabled: &[String]) -> Self {
        let user = Self {
            words: RwLock::default(),
            generation: AtomicU64::default(),
            store: Mutex::new(Some(Store {
                files: Files::new(dir, save),
                disabled: disabled.to_vec(),
                packs_stale: true,
            })),
        };
        user.refresh();
        user
    }

    /// Leaves out the data packs whose IDs are in `disabled` from the next refresh on; true
    /// when that changed anything.
    pub fn set_disabled_plugins(&self, disabled: &[String]) -> bool {
        let mut store = self.store();
        let Some(store) = store.as_mut() else {
            return false;
        };
        if store.disabled == disabled {
            return false;
        }
        store.disabled = disabled.to_vec();
        store.packs_stale = true;
        store.files.forget_seen();
        true
    }

    /// Reads the files again if any of them appeared, disappeared or changed, and saves
    /// words learned while the journal could not be written. A few stats when nothing changed,
    /// so frontends call it whenever an input field gets focus. True when the words were read
    /// again.
    pub fn refresh(&self) -> bool {
        let mut store = self.store();
        let Some(store) = store.as_mut() else {
            return false;
        };
        store.files.save_pending();
        let Some(contents) = store.files.read_if_changed() else {
            return false;
        };
        let reset = contents.reset;
        // Another process forgot the learned words, or the user deleted the folder.
        let forgotten = contents.forgotten;
        if forgotten {
            store.files.clear_pending();
            log::info!(target: log_target::DICT, "learned words forgotten elsewhere");
        }
        let mut next = UserWords::default();
        if let Some(text) = &contents.custom
            && let Ok((custom, loaded)) = parse_custom_text(text)
        {
            for (reading, word) in custom {
                next.add_custom(&reading, &word);
            }
            log_loaded("custom", &loaded);
        }
        if let Some(text) = &contents.custom_english
            && let Ok((custom, loaded)) = parse_custom_english_text(text)
        {
            for word in custom {
                next.add_custom_english(&word);
            }
            log_loaded("custom_english", &loaded);
        }
        let mut file_records = Vec::new();
        for (_, text) in &contents.learned {
            if let Ok((records, loaded)) = parse_learned_text(text) {
                file_records.push(records);
                log_loaded("learned", &loaded);
            }
        }
        let mut en_file_records = Vec::new();
        for (_, text) in &contents.learned_english {
            if let Ok((records, loaded)) = parse_learned_english_text(text) {
                en_file_records.push(records);
                log_loaded("learned_english", &loaded);
            }
        }
        {
            let current = self.words();
            for records in &file_records {
                for record in records {
                    if let LearnedRecord::Tombstone {
                        prev,
                        reading,
                        text,
                        deleted_at,
                    } = record
                    {
                        next.apply_tombstone(prev.as_deref(), reading, text, *deleted_at);
                    }
                }
            }
            for records in &en_file_records {
                for record in records {
                    if let EnglishLearnedRecord::Tombstone { text, deleted_at } = record {
                        next.apply_english_tombstone(text, *deleted_at);
                    }
                }
            }
            if !forgotten {
                for ((prev, reading, text), &deleted_at) in &current.tombstones {
                    next.apply_tombstone(prev.as_deref(), reading, text, deleted_at);
                }
                for (text, &deleted_at) in &current.en_tombstones {
                    next.apply_english_tombstone(text, deleted_at);
                }
            }
            for records in &file_records {
                for record in records {
                    if let LearnedRecord::Live {
                        prev,
                        reading,
                        word,
                    } = record
                    {
                        next.apply_live(prev.as_deref(), reading, word.clone());
                    }
                }
            }
            for records in &en_file_records {
                for record in records {
                    if let EnglishLearnedRecord::Live { word } = record {
                        next.apply_english_live(word.clone());
                    }
                }
            }
            if !forgotten {
                // Words this process learned but could not save, or saved after the files
                // were read.
                for (prev, reading, word) in current.learned_entries() {
                    let word = UserWord {
                        custom: false,
                        ..word.clone()
                    };
                    next.apply_live(prev, reading, word);
                }
                for word in current.english_learned_entries() {
                    let word = UserWord {
                        custom: false,
                        ..word.clone()
                    };
                    next.apply_english_live(word);
                }
            }
            // Words learned from now on come after every word forgotten.
            next.clock = next
                .clock
                .max(current.clock)
                .max(reset.map_or(0, |r| r.through));
            next.revision = current.revision + 1;
            next.packs = if contents.plugins_changed || store.packs_stale {
                Arc::new(load_packs(store.files.dir(), &store.disabled))
            } else {
                Arc::clone(&current.packs)
            };
        }
        store.packs_stale = false;
        next.trim();
        next.trim_english();
        *self.words_mut() = next;
        if store.files.wants_compaction() {
            compact(&mut store.files);
        }
        if store.files.wants_english_compaction() {
            compact_english(&mut store.files);
        }
        true
    }

    /// Read access. Do not call again on the same thread while the guard is alive.
    pub fn words(&self) -> RwLockReadGuard<'_, UserWords> {
        self.words.read().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes whenever the words may have: read it while holding [`UserDictionary::words`],
    /// so that it goes with what the guard shows.
    pub fn generation(&self) -> u64 {
        self.generation.load(atomic::Ordering::Relaxed)
    }

    fn words_mut(&self) -> RwLockWriteGuard<'_, UserWords> {
        let words = self.words.write().unwrap_or_else(PoisonError::into_inner);
        // Bumped under the write lock, so a reader holding the read lock sees the count of the
        // words it reads.
        self.generation.fetch_add(1, atomic::Ordering::Relaxed);
        words
    }

    fn store(&self) -> MutexGuard<'_, Option<Store>> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Records that the user chose `text` for `reading` (syllable codes), and saves it when
    /// the dictionary was opened from a folder. Empty or overlong readings and text are
    /// ignored.
    pub fn learn(&self, reading: &[u16], text: &str) {
        self.learn_in_context(None, reading, text);
    }

    /// Records that the user chose `text` for `reading`, and when `prev` is given, also records
    /// a context override `(prev, reading) -> text` at the same logical clock tick.
    pub fn learn_in_context(&self, prev: Option<&str>, reading: &[u16], text: &str) {
        self.learn_choice(prev, None, reading, text, false);
    }

    /// Records only the context override `(prev, reading) -> text`, so the choice does not
    /// reach other places the reading is typed (docs/adr/0046-learned-words-after-english.md).
    pub fn learn_context_only(&self, prev: &str, reading: &[u16], text: &str) {
        self.learn_choice(Some(prev), None, reading, text, true);
    }

    /// Records one choice with what was around it, all at the same logical clock tick:
    /// `reading -> text` unless `context_only`, the override after `prev`, and with `next` (the
    /// first character of the word after it, or [`END_OF_RUN`]) what came after it
    /// (docs/adr/0049-learned-words-in-context.md).
    pub fn learn_choice(
        &self,
        prev: Option<&str>,
        next: Option<&str>,
        reading: &[u16],
        text: &str,
        context_only: bool,
    ) {
        let next = next.map(|next| format!("{NEXT_CONTEXT}{next}"));
        let contexts = [prev, next.as_deref()];
        if reading.is_empty()
            || reading.len() > MAX_SYLLABLES
            || !valid_text(text)
            || contexts.iter().flatten().any(|c| !valid_text(c))
        {
            return;
        }
        let records = self
            .words_mut()
            .learn_choice(contexts, reading, text, context_only);
        if let Some(store) = self.store().as_mut() {
            for (context, word) in records {
                store.files.record(record_line(
                    context,
                    reading,
                    &word.text,
                    word.count,
                    word.last_used,
                ));
            }
        }
    }

    /// Adds `text` for `reading` as a custom phrase (`user-phrases.txt`), activating it at once
    /// in memory and appending it to the folder if opened with `save`.
    pub fn add_custom(&self, reading: &[u16], text: &str) -> bool {
        if reading.is_empty() || reading.len() > MAX_SYLLABLES || !valid_text(text) {
            return false;
        }
        let added = {
            let mut words = self.words_mut();
            let added = words.add_custom(reading, text);
            if added {
                words.revision += 1;
            }
            added
        };
        if added
            && let Some(store) = self.store().as_mut()
            && let Err(error) = store
                .files
                .append_custom(&format!("{text}\t{}\n", reading_text(reading)))
        {
            log::warn!(
                target: log_target::DICT,
                "custom phrase not saved: {}",
                error.kind()
            );
        }
        added
    }

    /// Deletes a learned word (its context override when `prev` matches, and what it remembers
    /// came after it), recording `count = 0` tombstones so other processes and synced devices
    /// forget it too. Custom words are left untouched; returns whether anything learned was
    /// forgotten.
    pub fn forget_word(&self, prev: Option<&str>, reading: &[u16], text: &str) -> bool {
        if reading.is_empty() || reading.len() > MAX_SYLLABLES || !valid_text(text) {
            return false;
        }
        let lines = self.words_mut().forget_word(prev, reading, text);
        if lines.is_empty() {
            return false;
        }
        if let Some(store) = self.store().as_mut() {
            for line in lines {
                store.files.record(line);
            }
        }
        true
    }

    /// Whether a user word or a pack word has the syllable `code`.
    pub fn knows_syllable(&self, code: u16) -> bool {
        self.words().knows_syllable(code)
    }

    /// Changes whenever a word is learned or loaded.
    pub fn revision(&self) -> u64 {
        self.words().revision
    }

    /// Adds the custom words of a file: `text<Tab>reading` per line, the reading as Zhuyin
    /// syllables separated by spaces, `#` starting a comment line.
    pub fn load_custom(&self, text: &str) -> Result<Loaded, LoadError> {
        let (custom, loaded) = parse_custom_text(text)?;
        let mut words = self.words_mut();
        for (reading, word) in custom {
            words.add_custom(&reading, &word);
        }
        words.revision += 1;
        drop(words);
        log_loaded("custom", &loaded);
        Ok(loaded)
    }

    /// Adds the phrases of a data pack, in the custom words format, after those of the packs
    /// already loaded.
    pub fn load_pack(&self, text: &str) -> Result<Loaded, LoadError> {
        let (phrases, loaded) = parse_phrases(text, MAX_PACK_BYTES)?;
        let mut words = self.words_mut();
        let mut packs = PackWords::clone(&words.packs);
        for (reading, word) in phrases {
            if !packs.add(&reading, &word) {
                break;
            }
        }
        words.packs = Arc::new(packs);
        words.revision += 1;
        drop(words);
        log_pack_loaded(&loaded);
        Ok(loaded)
    }

    /// Adds the learned words of a file written by [`UserDictionary::learned_text`]. Words
    /// already known keep the larger count and the later use.
    pub fn load_learned(&self, text: &str) -> Result<Loaded, LoadError> {
        let (records, loaded) = parse_learned_text(text)?;
        let mut words = self.words_mut();
        words.apply_records(&records);
        words.trim();
        words.revision += 1;
        drop(words);
        log_loaded("learned", &loaded);
        Ok(loaded)
    }

    /// Records that the user chose English `word` from candidates or completion and committed it.
    pub fn learn_english(&self, word: &str) {
        if !valid_english_word(word) {
            return;
        }
        let saved = self.words_mut().learn_english(word);
        if let Some(store) = self.store().as_mut() {
            store.files.record_english(english_record_line(
                &saved.text,
                saved.count,
                saved.last_used,
            ));
        }
    }

    /// Deletes a learned English word, recording a `count = 0` tombstone so other processes and
    /// synced devices forget it too. Custom English words are left untouched.
    pub fn forget_english_word(&self, word: &str) -> bool {
        if !valid_english_word(word) {
            return false;
        }
        let Some(line) = self.words_mut().forget_english_word(word) else {
            return false;
        };
        if let Some(store) = self.store().as_mut() {
            store.files.record_english(line);
        }
        true
    }

    /// Adds custom English words (`user-english.txt`), one word per line, `#` for comments.
    pub fn load_custom_english(&self, text: &str) -> Result<Loaded, LoadError> {
        let (custom, loaded) = parse_custom_english_text(text)?;
        let mut words = self.words_mut();
        for word in custom {
            words.add_custom_english(&word);
        }
        words.revision += 1;
        drop(words);
        log_loaded("custom_english", &loaded);
        Ok(loaded)
    }

    /// Adds learned English words written by [`UserDictionary::learned_english_text`].
    pub fn load_learned_english(&self, text: &str) -> Result<Loaded, LoadError> {
        let (records, loaded) = parse_learned_english_text(text)?;
        let mut words = self.words_mut();
        words.apply_english_records(&records);
        words.trim_english();
        words.revision += 1;
        drop(words);
        log_loaded("learned_english", &loaded);
        Ok(loaded)
    }

    /// The learned English words in the format [`UserDictionary::load_learned_english`] reads.
    pub fn learned_english_text(&self) -> String {
        self.words().learned_english_text()
    }

    /// The learned words in the file format [`UserDictionary::load_learned`] reads, oldest
    /// first. Custom words never chosen are left to their own file.
    pub fn learned_text(&self) -> String {
        self.words().learned_text()
    }
}

/// The phrases of every data pack the user installed and did not turn off, in folder order,
/// up to [`MAX_PACK_WORDS`] in all.
fn load_packs(dir: &Path, disabled: &[String]) -> PackWords {
    let mut packs = PackWords::default();
    for listed in plugins::list(dir) {
        let Ok(plugin) = listed.plugin else {
            continue;
        };
        if plugin.kind != Kind::Data || disabled.contains(&plugin.id) {
            continue;
        }
        if let Some(text) = plugin
            .phrases_path()
            .and_then(|path| user_files::read(&path, MAX_PACK_BYTES))
            && let Ok((phrases, loaded)) = parse_phrases(&text, MAX_PACK_BYTES)
        {
            log_pack_loaded(&loaded);
            for (reading, word) in phrases {
                if !packs.add(&reading, &word) {
                    log::warn!(target: log_target::DICT, "pack words past the limit of {MAX_PACK_WORDS} skipped");
                    return packs;
                }
            }
        }
        if let Some(text) = plugin
            .english_phrases_path()
            .and_then(|path| user_files::read(&path, MAX_PACK_BYTES))
            && let Ok((words, loaded)) = parse_english_words(&text, MAX_PACK_BYTES)
        {
            log_pack_loaded(&loaded);
            for word in words {
                if !packs.add_english(&word) {
                    log::warn!(target: log_target::DICT, "pack words past the limit of {MAX_PACK_WORDS} skipped");
                    return packs;
                }
            }
        }
    }
    packs
}

/// What [`forget_learned`] did: the latest use forgotten, and how many words went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Forgotten {
    pub through: u64,
    pub words: usize,
}

/// The files the user writes words of their own in (docs/adr/0025-user-dictionary-and-learning.md,
/// docs/adr/0038-english-word-selection.md decision 6), which settings windows open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CustomWordsFile {
    Phrases,
    English,
}

impl CustomWordsFile {
    fn name(self) -> &'static str {
        match self {
            CustomWordsFile::Phrases => CUSTOM_FILE,
            CustomWordsFile::English => CUSTOM_ENGLISH_FILE,
        }
    }

    /// How to write the file, in comments only.
    fn template(self) -> &'static str {
        match self {
            CustomWordsFile::Phrases => {
                "# te.ime 自訂詞：一行一個，詞和讀音之間按 Tab，讀音的每個音之間空一格，例如：\n\
                 # 妳好\tㄋㄧˇ ㄏㄠˇ\n\
                 # 存檔後切換到其他視窗再切回來就會生效。# 開頭的行不會讀。\n"
            }
            CustomWordsFile::English => {
                "# te.ime 自訂英文詞：一行一個，只用英文字母、撇號與數字，例如：\n\
                 # OpenAI\n\
                 # GPT4\n\
                 # 存檔後切換到其他視窗再切回來就會生效。# 開頭的行不會讀。\n"
            }
        }
    }

    /// The file in the te.ime folder `dir`, made there with comments on how to write it when
    /// there is none.
    pub fn made_in(self, dir: &Path) -> io::Result<PathBuf> {
        std::fs::create_dir_all(dir)?;
        let path = dir.join(self.name());
        // Appending, as the first phrase added while composing may get in between.
        let made = OpenOptions::new().append(true).create_new(true).open(&path);
        match made {
            Ok(mut file) => file.write_all(self.template().as_bytes())?,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
        Ok(path)
    }

    /// What of the file in `dir` is not read, for settings windows to show, by line number only;
    /// `None` when there is nothing to say or no file.
    pub fn problem(self, dir: &Path) -> Option<String> {
        let name = self.name();
        let bytes = std::fs::read(dir.join(name)).ok()?;
        if bytes.len() > MAX_FILE_BYTES {
            return Some(format!("{name} 超過 1 MiB，沒有讀取"));
        }
        let Ok(text) = str::from_utf8(&bytes) else {
            return Some(format!("{name} 不是 UTF-8 編碼，沒有讀取"));
        };
        let loaded = match self {
            CustomWordsFile::Phrases => parse_custom_text(text).ok()?.1,
            CustomWordsFile::English => parse_custom_english_text(text).ok()?.1,
        };
        let count = loaded.skipped.len();
        if count == 0 {
            return None;
        }
        let listed: Vec<String> = loaded
            .skipped
            .iter()
            .take(MAX_LINES_LISTED)
            .map(usize::to_string)
            .collect();
        let more = if count > listed.len() {
            format!(" 等 {count}")
        } else {
            String::new()
        };
        Some(format!(
            "{name} 第 {}{more} 行格式不正確",
            listed.join("、")
        ))
    }
}

/// Forgets the learned words (Chinese and English) of the te.ime folder `dir` last used up to
/// `through`, or all of them with `None`, and writes a new reset marker, so that every process
/// drops its copies at its next refresh. Custom words stay. Fails, changing nothing, when a base
/// file is of a format this version cannot read.
pub fn forget_learned(dir: &Path, through: Option<u64>) -> io::Result<Forgotten> {
    let mut files = Files::new(dir, true);
    let _lock = files.lock_exclusive()?;
    let base = files.base();
    let en_base = files.english_base();
    let mut words = UserWords::default();
    let mut merged = Vec::new();
    let mut en_merged = Vec::new();
    let mut parsed = Vec::new();
    let mut en_parsed = Vec::new();
    for (path, text) in files.read_learned() {
        match parse_learned_text(&text) {
            Ok((records, _)) => {
                parsed.push(records);
                merged.push(path);
            }
            Err(_) if path == base => return Err(io::ErrorKind::InvalidData.into()),
            Err(_) => {}
        }
    }
    for (path, text) in files.read_learned_english() {
        match parse_learned_english_text(&text) {
            Ok((records, _)) => {
                en_parsed.push(records);
                en_merged.push(path);
            }
            Err(_) if path == en_base => return Err(io::ErrorKind::InvalidData.into()),
            Err(_) => {}
        }
    }
    for records in &parsed {
        words.apply_records(records);
    }
    for records in &en_parsed {
        words.apply_english_records(records);
    }
    let previous = files.reset().map_or(0, |r| r.through);
    let through = through.unwrap_or(words.clock).max(previous);
    let kept = words.learned_after(through);
    let kept_en = words.learned_english_after(through);
    if kept.record_count() > 0 || !kept.tombstones.is_empty() {
        files.replace_base(&kept.learned_text())?;
        merged.retain(|path| *path != base);
    }
    if kept_en.english_learned_count() > 0 || !kept_en.en_tombstones.is_empty() {
        files.replace_english_base(&kept_en.learned_english_text())?;
        en_merged.retain(|path| *path != en_base);
    }
    files.remove(&merged);
    files.remove(&en_merged);
    files.write_reset(Reset {
        id: new_reset_id(),
        through,
    })?;
    let removed = words.learned_count().saturating_sub(kept.learned_count())
        + words
            .english_learned_count()
            .saturating_sub(kept_en.english_learned_count());
    log::info!(
        target: log_target::DICT,
        "learned words forgotten count={} kept={}",
        removed,
        kept.learned_count() + kept_en.english_learned_count()
    );
    Ok(Forgotten {
        through,
        words: removed,
    })
}

/// The learned words of a te.ime folder as learned words files, for the sync plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LearnedState {
    /// Every learned Chinese word, merged and within [`MAX_LEARNED`], oldest first.
    pub text: String,
    pub words: usize,
    /// Every learned English word, merged and within [`MAX_LEARNED`], oldest first.
    pub english_text: String,
    pub english_words: usize,
    /// Learned words used up to this were forgotten (0 if never).
    pub forgotten_through: u64,
}

/// Reads every learned file of `dir` without locking: what the text services see.
pub fn read_learned_state(dir: &Path) -> LearnedState {
    let files = Files::new(dir, false);
    let mut words = UserWords::default();
    let mut all_records = Vec::new();
    for (_, text) in files.read_learned() {
        if let Ok((records, _)) = parse_learned_text(&text) {
            all_records.extend(records);
        }
    }
    words.apply_records(&all_records);
    words.trim();
    let mut en_records = Vec::new();
    for (_, text) in files.read_learned_english() {
        if let Ok((records, _)) = parse_learned_english_text(&text) {
            en_records.extend(records);
        }
    }
    words.apply_english_records(&en_records);
    words.trim_english();
    LearnedState {
        text: words.learned_text(),
        words: words.learned_count(),
        english_text: words.learned_english_text(),
        english_words: words.english_learned_count(),
        forgotten_through: files.reset().map_or(0, |r| r.through),
    }
}

/// Adds the English words of a learned English file from elsewhere (another device) that are new
/// or newer here, through [`SYNC_ENGLISH_JOURNAL`]; words used no later than what was forgotten
/// here are left out. Returns how many were added.
pub fn import_learned_english(dir: &Path, text: &str) -> io::Result<usize> {
    let (remote, _) = parse_learned_english_text(text)
        .map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
    let state = read_learned_state(dir);
    let mut local = UserWords::default();
    if let Ok((records, _)) = parse_learned_english_text(&state.english_text) {
        local.apply_english_records(&records);
    }
    let lines: Vec<String> = remote
        .iter()
        .filter(|record| record.time() > state.forgotten_through)
        .filter(|record| match record {
            EnglishLearnedRecord::Live { word } => {
                word.last_used > local.english_tombstone_at(&word.text)
                    && local
                        .lookup_english_entry(&word.text)
                        .is_none_or(|w| word.count > w.count || word.last_used > w.last_used)
            }
            EnglishLearnedRecord::Tombstone { text, deleted_at } => {
                *deleted_at > local.english_tombstone_at(text)
            }
        })
        .map(EnglishLearnedRecord::to_line)
        .collect();
    if lines.is_empty() {
        return Ok(0);
    }
    let added = lines.len();
    Files::with_english_journal(dir, true, SYNC_ENGLISH_JOURNAL).append_english_now(lines)?;
    Ok(added)
}

/// Adds the words of a learned words file from elsewhere (another device) that are new or
/// newer here, through [`SYNC_JOURNAL`]; words used no later than what was forgotten here are
/// left out. Returns how many were added.
pub fn import_learned(dir: &Path, text: &str) -> io::Result<usize> {
    let (remote, _) =
        parse_learned_text(text).map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
    let state = read_learned_state(dir);
    let mut local = UserWords::default();
    if let Ok((records, _)) = parse_learned_text(&state.text) {
        local.apply_records(&records);
    }
    let newer: Vec<&LearnedRecord> = remote
        .iter()
        .filter(|record| record.time() > state.forgotten_through)
        .filter(|record| match record {
            LearnedRecord::Live {
                prev,
                reading,
                word,
            } => {
                word.last_used > local.tombstone_at(prev.as_deref(), reading, &word.text)
                    && local
                        .lookup_entry(prev.as_deref(), reading, &word.text)
                        .is_none_or(|w| word.count > w.count || word.last_used > w.last_used)
            }
            LearnedRecord::Tombstone {
                prev,
                reading,
                text,
                deleted_at,
            } => *deleted_at > local.tombstone_at(prev.as_deref(), reading, text),
        })
        .collect();
    if newer.is_empty() {
        return Ok(0);
    }
    let added = newer.iter().filter(|record| !record.is_after()).count();
    let lines = newer.into_iter().map(LearnedRecord::to_line).collect();
    Files::with_journal(dir, true, SYNC_JOURNAL).append_now(lines)?;
    Ok(added)
}

/// Merges every learned file into the base file and removes the journals merged, under the
/// exclusive lock so no process appends meanwhile. Skipped while another process holds the
/// lock, and when the base file cannot be read, so a newer format is never overwritten.
fn compact(files: &mut Files) {
    let Ok(_lock) = files.lock_exclusive() else {
        return;
    };
    let base = files.base();
    let mut words = UserWords::default();
    let mut merged: Vec<PathBuf> = Vec::new();
    let mut all_records = Vec::new();
    for (path, text) in files.read_learned() {
        match parse_learned_text(&text) {
            Ok((records, _)) => {
                all_records.extend(records);
                if path != base {
                    merged.push(path);
                }
            }
            Err(_) if path == base => return,
            Err(_) => {}
        }
    }
    words.apply_records(&all_records);
    words.trim();
    match files.replace_base(&words.learned_text()) {
        Ok(()) => {
            files.remove(&merged);
            log::info!(
                target: log_target::DICT,
                "learned words merged journals={} count={}",
                merged.len(),
                words.learned_count()
            );
        }
        Err(error) => {
            log::warn!(target: log_target::DICT, "learned words not merged: {}", error.kind());
        }
    }
}

fn compact_english(files: &mut Files) {
    let Ok(_lock) = files.lock_exclusive() else {
        return;
    };
    let base = files.english_base();
    let mut words = UserWords::default();
    let mut merged: Vec<PathBuf> = Vec::new();
    let mut all_records = Vec::new();
    for (path, text) in files.read_learned_english() {
        match parse_learned_english_text(&text) {
            Ok((records, _)) => {
                all_records.extend(records);
                if path != base {
                    merged.push(path);
                }
            }
            Err(_) if path == base => return,
            Err(_) => {}
        }
    }
    words.apply_english_records(&all_records);
    words.trim_english();
    match files.replace_english_base(&words.learned_english_text()) {
        Ok(()) => {
            files.remove(&merged);
            log::info!(
                target: log_target::DICT,
                "learned English words merged journals={} count={}",
                merged.len(),
                words.english_learned_count()
            );
        }
        Err(error) => {
            log::warn!(target: log_target::DICT, "learned English words not merged: {}", error.kind());
        }
    }
}

fn parse_custom_english_text(text: &str) -> Result<(Vec<String>, Loaded), LoadError> {
    parse_english_words(text, MAX_FILE_BYTES)
}

fn parse_english_words(text: &str, max_bytes: usize) -> Result<(Vec<String>, Loaded), LoadError> {
    if text.len() > max_bytes {
        log::warn!(target: log_target::DICT, "custom English file too large bytes={}", text.len());
        return Err(LoadError::TooLarge);
    }
    let mut loaded = Loaded::default();
    let mut words = Vec::new();
    for (number, line) in lines(text) {
        let word = line.trim();
        if valid_listed_english(word) {
            words.push(word.to_owned());
            loaded.words += 1;
        } else {
            loaded.skipped.push(number);
        }
    }
    Ok((words, loaded))
}

fn parse_learned_english_text(text: &str) -> Result<EnglishLearnedRecords, LoadError> {
    if text.len() > MAX_LEARNED_FILE_BYTES {
        log::warn!(target: log_target::DICT, "learned English file too large bytes={}", text.len());
        return Err(LoadError::TooLarge);
    }
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let header = text.lines().next().map(|l| l.trim_end_matches('\r'));
    if header != Some(ENGLISH_LEARNED_HEADER) {
        log::warn!(target: log_target::DICT, "learned English file has an unknown format");
        return Err(LoadError::UnknownFormat);
    }
    let mut loaded = Loaded::default();
    let mut learned = Vec::new();
    for (number, line) in lines(text) {
        match parse_learned_english(line) {
            Some(entry) => {
                learned.push(entry);
                loaded.words += 1;
            }
            None => loaded.skipped.push(number),
        }
    }
    Ok((learned, loaded))
}

fn parse_learned_english(line: &str) -> Option<EnglishLearnedRecord> {
    let fields: Vec<&str> = line.split('\t').collect();
    let [text, count, time] = fields.as_slice() else {
        return None;
    };
    if !valid_english_word(text) {
        return None;
    }
    let count = count.parse::<u32>().ok()?;
    let time = parse_time(time)?;
    if count == 0 {
        Some(EnglishLearnedRecord::Tombstone {
            text: (*text).to_owned(),
            deleted_at: time,
        })
    } else {
        Some(EnglishLearnedRecord::Live {
            word: UserWord {
                text: (*text).to_owned(),
                count,
                last_used: time,
                custom: false,
            },
        })
    }
}

fn english_record_line(text: &str, count: u32, time: u64) -> String {
    format!("{text}\t{count}\t{time}\n")
}

fn valid_english_word(word: &str) -> bool {
    !word.is_empty() && word.len() <= MAX_ENGLISH_WORD_CHARS && english::is_word(word)
}

/// A word the user or a data pack lists may also be an abbreviation with digits, which is never
/// learned (docs/adr/0047-developer-abbreviations-with-digits.md).
fn valid_listed_english(word: &str) -> bool {
    !word.is_empty() && word.len() <= MAX_ENGLISH_WORD_CHARS && english::is_term(word)
}

fn parse_custom_text(text: &str) -> Result<CustomWords, LoadError> {
    parse_phrases(text, MAX_FILE_BYTES)
}

/// `text<Tab>reading` lines, as in the custom words file and the phrases of data packs.
fn parse_phrases(text: &str, max_bytes: usize) -> Result<CustomWords, LoadError> {
    if text.len() > max_bytes {
        log::warn!(target: log_target::DICT, "phrases file too large bytes={}", text.len());
        return Err(LoadError::TooLarge);
    }
    let mut loaded = Loaded::default();
    let mut custom = Vec::new();
    for (number, line) in lines(text) {
        let mut fields = line.split('\t');
        let parsed = match (fields.next(), fields.next(), fields.next()) {
            (Some(word), Some(reading), None) if valid_text(word) => {
                parse_reading(reading).map(|codes| (codes, word.to_owned()))
            }
            _ => None,
        };
        match parsed {
            Some(entry) => {
                custom.push(entry);
                loaded.words += 1;
            }
            None => loaded.skipped.push(number),
        }
    }
    Ok((custom, loaded))
}
fn parse_learned_text(text: &str) -> Result<LearnedRecords, LoadError> {
    if text.len() > MAX_LEARNED_FILE_BYTES {
        log::warn!(target: log_target::DICT, "learned words file too large bytes={}", text.len());
        return Err(LoadError::TooLarge);
    }
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let header = text.lines().next().map(|l| l.trim_end_matches('\r'));
    if header != Some(LEARNED_HEADER) {
        log::warn!(target: log_target::DICT, "learned words file has an unknown format");
        return Err(LoadError::UnknownFormat);
    }
    let mut loaded = Loaded::default();
    let mut learned = Vec::new();
    for (number, line) in lines(text) {
        match parse_learned(line) {
            Some(entry) => {
                learned.push(entry);
                loaded.words += 1;
            }
            None => loaded.skipped.push(number),
        }
    }
    Ok((learned, loaded))
}

fn parse_time(time: &str) -> Option<u64> {
    let time = time.parse().ok()?;
    (1..=LATEST_TIME).contains(&time).then_some(time)
}

fn tombstone_line(prev: Option<&str>, reading: &[u16], text: &str, deleted_at: u64) -> String {
    record_line(prev, reading, text, 0, deleted_at)
}

fn record_line(prev: Option<&str>, reading: &[u16], text: &str, count: u32, time: u64) -> String {
    match prev {
        Some(prev) => format!(
            "{text}\t{}\t{count}\t{time}\t{prev}\n",
            reading_text(reading)
        ),
        None => format!("{text}\t{}\t{count}\t{time}\n", reading_text(reading)),
    }
}

fn valid_text(text: &str) -> bool {
    !text.trim().is_empty()
        && !text.contains(['\t', '\n', '\r'])
        && text.chars().count() <= MAX_TEXT_CHARS
}

/// Numbered lines without the BOM, line ends, blank lines and `#` comments.
fn lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    text.lines()
        .enumerate()
        .map(|(i, line)| (i + 1, line.trim_end_matches('\r')))
        .filter(|(_, line)| !line.trim().is_empty() && !line.starts_with('#'))
}

fn parse_reading(reading: &str) -> Option<Vec<u16>> {
    let codes: Option<Vec<u16>> = reading
        .split(' ')
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<Syllable>().ok()?.code())
        .collect();
    codes.filter(|c| !c.is_empty() && c.len() <= MAX_SYLLABLES)
}

/// `text<Tab>reading<Tab>count<Tab>time[<Tab>prev]` (`count == 0` is a tombstone).
fn parse_learned(line: &str) -> Option<LearnedRecord> {
    let fields: Vec<&str> = line.split('\t').collect();
    let (text, reading, count, time, prev) = match fields.as_slice() {
        [text, reading, count, time] => (*text, *reading, *count, *time, None),
        [text, reading, count, time, prev] if valid_text(prev) => {
            (*text, *reading, *count, *time, Some((*prev).to_owned()))
        }
        _ => return None,
    };
    if !valid_text(text) {
        return None;
    }
    let codes = parse_reading(reading)?;
    let count = count.parse::<u32>().ok()?;
    let time = parse_time(time)?;
    if count == 0 {
        Some(LearnedRecord::Tombstone {
            prev,
            reading: codes,
            text: (*text).to_owned(),
            deleted_at: time,
        })
    } else {
        Some(LearnedRecord::Live {
            prev,
            reading: codes,
            word: UserWord {
                text: (*text).to_owned(),
                count,
                last_used: time,
                custom: false,
            },
        })
    }
}

fn reading_text(reading: &[u16]) -> String {
    reading
        .iter()
        .filter_map(|&code| Syllable::from_code(code))
        .map(|s| s.to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

/// A pack may have many lines this version skips: only their number is logged.
fn log_pack_loaded(loaded: &Loaded) {
    log::info!(
        target: log_target::DICT,
        "pack words loaded count={} skipped={}",
        loaded.words,
        loaded.skipped.len()
    );
}

fn log_loaded(kind: &str, loaded: &Loaded) {
    log::info!(
        target: log_target::DICT,
        "{kind} words loaded count={} skipped={}",
        loaded.words,
        loaded.skipped.len()
    );
    for number in &loaded.skipped {
        log::warn!(target: log_target::DICT, "{kind} words line={number} skipped");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(reading: &str) -> Vec<u16> {
        parse_reading(reading).unwrap()
    }

    fn texts(user: &UserDictionary, reading: &str) -> Vec<String> {
        user.words()
            .lookup(&codes(reading))
            .iter()
            .map(|w| w.text.clone())
            .collect()
    }

    #[test]
    fn the_latest_choice_comes_first() {
        let user = UserDictionary::new();
        user.learn(&codes("ㄊㄚ"), "她");
        user.learn(&codes("ㄊㄚ"), "它");
        assert_eq!(texts(&user, "ㄊㄚ"), ["它", "她"]);
        user.learn(&codes("ㄊㄚ"), "她");
        assert_eq!(texts(&user, "ㄊㄚ"), ["她", "它"]);
        let words = user.words();
        let first = &words.lookup(&codes("ㄊㄚ"))[0];
        assert_eq!((first.count, first.last_used), (2, 3));
        assert_eq!(words.learned_count(), 2);
        assert!(texts_is_empty(&words, "ㄋㄧˇ"));
    }

    fn texts_is_empty(words: &UserWords, reading: &str) -> bool {
        words.lookup(&codes(reading)).is_empty()
    }

    #[test]
    fn invalid_words_are_not_learned() {
        let user = UserDictionary::new();
        user.learn(&[], "她");
        user.learn(&codes("ㄊㄚ"), "");
        user.learn(&codes("ㄊㄚ"), "她\t們");
        user.learn(&[codes("ㄊㄚ")[0]; MAX_SYLLABLES + 1], "她");
        assert!(user.words().is_empty());
        assert_eq!(user.revision(), 0);
    }

    #[test]
    fn custom_words_follow_chosen_ones() {
        let user = UserDictionary::new();
        let loaded = user
            .load_custom("\u{feff}# comment\r\n妳好\tㄋㄧˇ ㄏㄠˇ\r\n\r\n伊\tㄧ\n依\tㄧ\nbad line\n亦\tㄧ\textra\n怪\tㄅㄆ\n")
            .unwrap();
        assert_eq!(
            loaded,
            Loaded {
                words: 3,
                skipped: vec![6, 7, 8]
            }
        );
        assert_eq!(texts(&user, "ㄋㄧˇ ㄏㄠˇ"), ["妳好"]);
        assert_eq!(texts(&user, "ㄧ"), ["伊", "依"]);
        user.learn(&codes("ㄧ"), "依");
        assert_eq!(texts(&user, "ㄧ"), ["依", "伊"]);
        let words = user.words();
        assert_eq!(words.max_syllables(), 2);
        assert_eq!(words.learned_count(), 1);
        assert!(words.lookup(&codes("ㄧ")).iter().all(|w| w.custom));
    }

    #[test]
    fn too_large_files_are_not_read() {
        let user = UserDictionary::new();
        let large = "伊\tㄧ\n".repeat(MAX_FILE_BYTES / 4);
        assert_eq!(user.load_custom(&large), Err(LoadError::TooLarge));
        assert!(user.words().is_empty());
    }

    #[test]
    fn learned_words_round_trip() {
        let user = UserDictionary::new();
        user.learn(&codes("ㄊㄚ ㄇㄣ˙"), "她們");
        user.learn(&codes("ㄊㄚ"), "它");
        user.learn(&codes("ㄊㄚ"), "它");
        let text = user.learned_text();
        assert_eq!(
            text,
            "# te.ime user dictionary 1\n她們\tㄊㄚ ㄇㄣ˙\t1\t1\n它\tㄊㄚ\t2\t3\n"
        );
        let copy = UserDictionary::new();
        assert_eq!(
            copy.load_learned(&text).unwrap(),
            Loaded {
                words: 2,
                skipped: vec![]
            }
        );
        assert_eq!(copy.learned_text(), text);
        // The clock goes on from the loaded words
        copy.learn(&codes("ㄊㄚ"), "她");
        assert_eq!(texts(&copy, "ㄊㄚ"), ["她", "它"]);
        assert_eq!(copy.words().lookup(&codes("ㄊㄚ"))[0].last_used, 4);
    }

    #[test]
    fn times_no_clock_reaches_are_skipped() {
        let user = UserDictionary::new();
        let end = u64::MAX;
        let text = format!("{LEARNED_HEADER}\n她\tㄊㄚ\t1\t3\n它\tㄊㄚ\t1\t{end}\n");
        assert_eq!(user.load_learned(&text).unwrap().skipped, [3]);
        let text = format!("{ENGLISH_LEARNED_HEADER}\napple\t0\t{end}\n");
        assert_eq!(user.load_learned_english(&text).unwrap().skipped, [2]);
        user.learn(&codes("ㄊㄚ"), "他");
        assert_eq!(texts(&user, "ㄊㄚ"), ["他", "她"]);
        assert_eq!(user.words().lookup(&codes("ㄊㄚ"))[0].last_used, 4);
    }

    #[test]
    fn learned_text_does_not_depend_on_the_order_words_came_in() {
        // The first words of two devices share a use
        let lines = [
            "她\tㄊㄚ\t1\t1\n",
            "妳\tㄋㄧˇ\t1\t1\n",
            "伊\tㄧ\t1\t1\n",
            "它\tㄊㄚ\t1\t1\n",
            "你\tㄋㄧˇ\t1\t2\n",
        ];
        let text_of = |lines: &[&str]| {
            let user = UserDictionary::new();
            user.load_learned(&format!("{LEARNED_HEADER}\n{}", lines.concat()))
                .unwrap();
            user.learned_text()
        };
        let expected = text_of(&lines);
        assert!(expected.ends_with("你\tㄋㄧˇ\t1\t2\n"));
        for round in 0..20 {
            let mut order = lines.to_vec();
            order.rotate_left(round % lines.len());
            if round % 2 == 1 {
                order.reverse();
            }
            assert_eq!(text_of(&order), expected, "round {round}");
        }
    }

    #[test]
    fn learned_files_are_checked() {
        let user = UserDictionary::new();
        assert_eq!(
            user.load_learned("她\tㄊㄚ\t1\t1\n"),
            Err(LoadError::UnknownFormat)
        );
        assert_eq!(
            user.load_learned("# te.ime user dictionary 2\n她\tㄊㄚ\t1\t1\n"),
            Err(LoadError::UnknownFormat)
        );
        let loaded = user
            .load_learned(
                "\u{feff}# te.ime user dictionary 1\r\n她\tㄊㄚ\t1\t5\r\n它\tㄊㄚ\tx\t6\n他\tㄊㄚ\t1\t0\n他\tㄊㄚ\t1\n她\tㄊㄚ\t3\t2\n他\tㄊㄚ\t2\t4\t你\n她\tㄊㄚ\t1\t2\t你\ta\n",
            )
            .unwrap();
        assert_eq!(
            loaded,
            Loaded {
                words: 3,
                skipped: vec![3, 4, 5, 8]
            }
        );
        let words = user.words();
        let word = &words.lookup(&codes("ㄊㄚ"))[0];
        assert_eq!(
            (word.text.as_str(), word.count, word.last_used),
            ("她", 3, 5)
        );
        let ctx_word = &words.lookup_in_context("你", &codes("ㄊㄚ"))[0];
        assert_eq!(
            (ctx_word.text.as_str(), ctx_word.count, ctx_word.last_used),
            ("他", 2, 4)
        );
        assert_eq!(words.learned_count(), 2);
    }

    #[test]
    fn the_oldest_learned_word_is_forgotten() {
        let mut words = UserWords::default();
        words.add_custom(&codes("ㄧ"), "伊");
        words.learn(&codes("ㄧ"), "伊");
        words.learn(&codes("ㄊㄚ"), "她");
        words.forget_oldest();
        // The custom word stays, as never chosen
        let custom = &words.lookup(&codes("ㄧ"))[0];
        assert_eq!(
            (custom.count, custom.last_used, custom.custom),
            (0, 0, true)
        );
        assert_eq!(words.learned_count(), 1);
        words.forget_oldest();
        assert!(words.lookup(&codes("ㄊㄚ")).is_empty());
        assert_eq!(words.learned_count(), 0);
        words.forget_oldest();
        assert_eq!(words.lookup(&codes("ㄧ")).len(), 1);
    }

    /// A folder of the test's own under the system temp folder, never the user's te.ime folder.
    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("te-ime-user-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn journal(dir: &Path) -> PathBuf {
        dir.join(LEARNED_DIR)
            .join(format!("journal-{}.txt", std::process::id()))
    }

    #[test]
    fn learned_words_are_saved_and_read_back() {
        let dir = temp_dir("saved");
        let user = UserDictionary::open(&dir, true);
        assert!(user.words().is_empty());
        user.learn(&codes("ㄊㄚ"), "她");
        user.learn(&codes("ㄊㄚ"), "它");
        assert_eq!(
            std::fs::read_to_string(journal(&dir)).unwrap(),
            "# te.ime user dictionary 1\n她\tㄊㄚ\t1\t1\n它\tㄊㄚ\t1\t2\n"
        );
        // Its own write is not a change to read again
        assert!(!user.refresh());
        let again = UserDictionary::open(&dir, true);
        assert_eq!(texts(&again, "ㄊㄚ"), ["它", "她"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn processes_see_each_others_words_on_refresh() {
        let dir = temp_dir("shared");
        let first = UserDictionary::open(&dir, true);
        let second = UserDictionary::open(&dir, true);
        first.learn(&codes("ㄊㄚ"), "她");
        assert!(texts(&second, "ㄊㄚ").is_empty());
        assert!(second.refresh());
        assert_eq!(texts(&second, "ㄊㄚ"), ["她"]);
        // The clock moved past the word read, so a later choice elsewhere wins
        second.learn(&codes("ㄊㄚ"), "它");
        assert!(first.refresh());
        assert_eq!(texts(&first, "ㄊㄚ"), ["它", "她"]);
        assert!(!first.refresh());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn custom_words_follow_their_file() {
        let dir = temp_dir("custom");
        let file = dir.join(CUSTOM_FILE);
        std::fs::write(&file, "伊班\tㄧ ㄅㄢ\n妳好\tㄋㄧˇ ㄏㄠˇ\n").unwrap();
        let user = UserDictionary::open(&dir, true);
        assert_eq!(texts(&user, "ㄧ ㄅㄢ"), ["伊班"]);
        user.learn(&codes("ㄋㄧˇ ㄏㄠˇ"), "妳好");
        std::fs::write(&file, "# both removed\n").unwrap();
        assert!(user.refresh());
        assert!(texts(&user, "ㄧ ㄅㄢ").is_empty());
        // Chosen, it stays as a learned word
        let words = user.words();
        let learned = &words.lookup(&codes("ㄋㄧˇ ㄏㄠˇ"))[0];
        assert_eq!((learned.text.as_str(), learned.custom), ("妳好", false));
        drop(words);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_process_that_may_not_save_keeps_its_words_in_memory() {
        let dir = temp_dir("memory");
        let memory = UserDictionary::open(&dir, false);
        memory.learn(&codes("ㄊㄚ"), "她");
        assert!(!dir.join(LEARNED_DIR).exists());
        let saving = UserDictionary::open(&dir, true);
        saving.learn(&codes("ㄋㄧˇ"), "妳");
        assert!(memory.refresh());
        assert_eq!(texts(&memory, "ㄊㄚ"), ["她"]);
        assert_eq!(texts(&memory, "ㄋㄧˇ"), ["妳"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn journals_are_merged_into_the_base_file() {
        let dir = temp_dir("merge");
        let learned = dir.join(LEARNED_DIR);
        std::fs::create_dir_all(&learned).unwrap();
        for i in 1..=17u64 {
            std::fs::write(
                learned.join(format!("journal-{i}.txt")),
                format!("{LEARNED_HEADER}\n她\tㄊㄚ\t{i}\t{i}\n"),
            )
            .unwrap();
        }
        let newer = learned.join("journal-99.txt");
        std::fs::write(&newer, "# te.ime user dictionary 2\n").unwrap();
        let user = UserDictionary::open(&dir, true);
        assert_eq!(
            std::fs::read_to_string(learned.join(BASE_FILE)).unwrap(),
            format!("{LEARNED_HEADER}\n她\tㄊㄚ\t17\t17\n")
        );
        let left: Vec<String> = std::fs::read_dir(&learned)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.starts_with("journal-"))
            .collect();
        // A journal it could not read is kept for the version that wrote it
        assert_eq!(left, ["journal-99.txt"]);
        assert_eq!(user.words().lookup(&codes("ㄊㄚ"))[0].count, 17);
        // Read again from the base file alone
        let again = UserDictionary::open(&dir, true);
        assert_eq!(texts(&again, "ㄊㄚ"), ["她"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_line_cut_short_does_not_swallow_the_next() {
        let dir = temp_dir("cut");
        std::fs::create_dir_all(dir.join(LEARNED_DIR)).unwrap();
        std::fs::write(journal(&dir), format!("{LEARNED_HEADER}\n她\tㄊ")).unwrap();
        let user = UserDictionary::open(&dir, true);
        user.learn(&codes("ㄊㄚ"), "它");
        let again = UserDictionary::open(&dir, true);
        assert_eq!(texts(&again, "ㄊㄚ"), ["它"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn words_learned_while_locked_are_saved_later() {
        let dir = temp_dir("locked");
        let user = UserDictionary::open(&dir, true);
        user.learn(&codes("ㄊㄚ"), "她");
        let lock = std::fs::File::open(dir.join(LEARNED_DIR).join("lock")).unwrap();
        lock.lock().unwrap();
        user.learn(&codes("ㄊㄚ"), "它");
        assert!(!user.refresh());
        assert_eq!(
            std::fs::read_to_string(journal(&dir))
                .unwrap()
                .lines()
                .count(),
            2
        );
        lock.unlock().unwrap();
        user.refresh();
        let again = UserDictionary::open(&dir, true);
        assert_eq!(texts(&again, "ㄊㄚ"), ["它", "她"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn words_are_read_while_another_process_holds_the_lock() {
        let dir = temp_dir("read-locked");
        let writer = UserDictionary::open(&dir, true);
        let reader = UserDictionary::open(&dir, true);
        writer.learn(&codes("ㄊㄚ"), "她");
        let lock = std::fs::File::open(dir.join(LEARNED_DIR).join("lock")).unwrap();
        lock.lock().unwrap();
        assert!(reader.refresh());
        assert_eq!(texts(&reader, "ㄊㄚ"), ["她"]);
        lock.unlock().unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn learning_past_the_limit_forgets() {
        let mut words = UserWords::default();
        let reading = codes("ㄊㄚ");
        for i in 0..=MAX_LEARNED {
            words.learn(&reading, &format!("w{i}"));
        }
        assert_eq!(words.learned_count(), MAX_LEARNED);
        let list = words.lookup(&reading);
        assert_eq!(list.len(), MAX_LEARNED);
        assert_eq!(list[0].text, format!("w{MAX_LEARNED}"));
        assert!(list.iter().all(|w| w.text != "w0"));
    }

    #[test]
    fn a_custom_words_file_is_made_once_and_tells_what_it_cannot_read() {
        let dir = temp_dir("custom-files").join("te.ime");
        for (file, name, words, problem) in [
            (
                CustomWordsFile::Phrases,
                CUSTOM_FILE,
                "妳好\tㄋㄧˇ ㄏㄠˇ\n妳好 ㄋㄧˇ ㄏㄠˇ\n\n# note\n妳\tㄋㄧˇㄏ\n",
                "第 2、5 行格式不正確",
            ),
            (
                CustomWordsFile::English,
                CUSTOM_ENGLISH_FILE,
                "OpenAI\na b\nx-y\n1\n2\n3\n4\n",
                "第 2、3、4、5、6 等 6 行格式不正確",
            ),
        ] {
            assert_eq!(file.problem(&dir), None);
            let path = file.made_in(&dir).unwrap();
            assert_eq!(path, dir.join(name));
            let made = std::fs::read_to_string(&path).unwrap();
            assert!(made.lines().all(|line| line.starts_with('#')), "{made}");
            assert_eq!(file.problem(&dir), None);
            // The example in the comments is a word as it stands.
            let example = made.lines().nth(1).unwrap().trim_start_matches("# ");
            std::fs::write(&path, example).unwrap();
            assert_eq!(file.problem(&dir), None);
            std::fs::write(&path, words).unwrap();
            assert_eq!(file.made_in(&dir).unwrap(), path);
            assert_eq!(std::fs::read_to_string(&path).unwrap(), words);
            assert_eq!(file.problem(&dir), Some(format!("{name} {problem}")));
            std::fs::write(&path, [0xa7, 0x41]).unwrap();
            let problem = file.problem(&dir).unwrap();
            assert_eq!(problem, format!("{name} 不是 UTF-8 編碼，沒有讀取"));
            std::fs::write(&path, vec![b'#'; MAX_FILE_BYTES + 1]).unwrap();
            let problem = file.problem(&dir).unwrap();
            assert_eq!(problem, format!("{name} 超過 1 MiB，沒有讀取"));
        }
        std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn forgetting_reaches_every_process_and_keeps_custom_words() {
        let dir = temp_dir("forget");
        std::fs::write(dir.join(CUSTOM_FILE), "伊班\tㄧ ㄅㄢ\n").unwrap();
        let user = UserDictionary::open(&dir, true);
        user.learn(&codes("ㄊㄚ"), "她");
        user.learn(&codes("ㄋㄧˇ"), "妳");
        let forgotten = forget_learned(&dir, None).unwrap();
        assert_eq!(
            forgotten,
            Forgotten {
                through: 2,
                words: 2
            }
        );
        assert!(!journal(&dir).exists());
        assert!(user.refresh());
        assert!(texts(&user, "ㄊㄚ").is_empty());
        assert_eq!(texts(&user, "ㄧ ㄅㄢ"), ["伊班"]);
        // Words learned afterwards come after what was forgotten, and are kept
        user.learn(&codes("ㄊㄚ"), "它");
        assert_eq!(user.words().lookup(&codes("ㄊㄚ"))[0].last_used, 3);
        let again = UserDictionary::open(&dir, true);
        assert_eq!(texts(&again, "ㄊㄚ"), ["它"]);
        assert!(texts(&again, "ㄋㄧˇ").is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn forgetting_up_to_a_use_keeps_later_words() {
        let dir = temp_dir("forget-through");
        let user = UserDictionary::open(&dir, true);
        user.learn(&codes("ㄊㄚ"), "她");
        user.learn(&codes("ㄋㄧˇ"), "妳");
        assert_eq!(forget_learned(&dir, Some(1)).unwrap().words, 1);
        let again = UserDictionary::open(&dir, true);
        assert!(texts(&again, "ㄊㄚ").is_empty());
        assert_eq!(texts(&again, "ㄋㄧˇ"), ["妳"]);
        assert_eq!(read_learned_state(&dir).forgotten_through, 1);
        // A later call never forgets less than an earlier one
        assert_eq!(forget_learned(&dir, Some(0)).unwrap().through, 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn forgetting_in_a_folder_without_a_marker_reaches_running_processes() {
        let dir = temp_dir("no-marker");
        std::fs::create_dir_all(dir.join(LEARNED_DIR)).unwrap();
        std::fs::write(
            dir.join(LEARNED_DIR).join(BASE_FILE),
            format!("{LEARNED_HEADER}\n她\tㄊㄚ\t1\t1\n"),
        )
        .unwrap();
        let user = UserDictionary::open(&dir, false);
        assert_eq!(texts(&user, "ㄊㄚ"), ["她"]);
        forget_learned(&dir, None).unwrap();
        assert!(user.refresh());
        assert!(texts(&user, "ㄊㄚ").is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn deleting_the_learned_folder_forgets_in_running_processes() {
        let dir = temp_dir("deleted");
        let user = UserDictionary::open(&dir, true);
        user.learn(&codes("ㄊㄚ"), "她");
        std::fs::remove_dir_all(dir.join(LEARNED_DIR)).unwrap();
        assert!(user.refresh());
        assert!(texts(&user, "ㄊㄚ").is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn write_pack(dir: &Path, id: &str, phrases: &str) {
        let folder = dir.join(plugins::PLUGINS_DIR).join(id);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join(plugins::DESCRIPTOR),
            format!(
                "format = 1\nid = {id}\nname = {id}\nversion = 1.0.0\nkind = data\n\
                 license = CC0-1.0\nphrases = phrases.txt\n"
            ),
        )
        .unwrap();
        std::fs::write(folder.join("phrases.txt"), phrases).unwrap();
    }

    fn pack_texts(user: &UserDictionary, reading: &str) -> Vec<String> {
        user.words().pack_lookup(&codes(reading)).to_vec()
    }

    #[test]
    fn data_packs_are_read_and_can_be_turned_off() {
        let dir = temp_dir("packs");
        write_pack(&dir, "a-places", "塔\tㄊㄚ\n吃飯\tㄔ ㄈㄢˋ\n");
        write_pack(&dir, "b-more", "踏\tㄊㄚ\n塔\tㄊㄚ\n");
        let user = UserDictionary::open(&dir, true);
        assert_eq!(pack_texts(&user, "ㄊㄚ"), ["塔", "踏"]);
        assert_eq!(user.words().pack_word_count(), 3);
        assert!(user.knows_syllable(codes("ㄈㄢˋ")[0]));
        assert!(user.words().lookup(&codes("ㄊㄚ")).is_empty());
        assert!(user.set_disabled_plugins(&["a-places".to_owned()]));
        assert!(user.refresh());
        assert_eq!(pack_texts(&user, "ㄊㄚ"), ["踏", "塔"]);
        assert!(!user.knows_syllable(codes("ㄈㄢˋ")[0]));
        assert!(!user.set_disabled_plugins(&["a-places".to_owned()]));
        assert!(user.set_disabled_plugins(&[]));
        assert!(user.refresh());
        assert_eq!(pack_texts(&user, "ㄊㄚ"), ["塔", "踏"]);
        // A pack changed or removed is read again
        write_pack(&dir, "b-more", "他\tㄊㄚ\n");
        assert!(user.refresh());
        assert_eq!(pack_texts(&user, "ㄊㄚ"), ["塔", "他"]);
        std::fs::remove_dir_all(dir.join(plugins::PLUGINS_DIR).join("a-places")).unwrap();
        assert!(user.refresh());
        assert_eq!(pack_texts(&user, "ㄊㄚ"), ["他"]);
        let opened = UserDictionary::open_with_disabled(&dir, true, &["b-more".to_owned()]);
        assert!(opened.words().is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn learned_words_from_another_device_are_imported_once() {
        let here = temp_dir("import-here");
        let there = temp_dir("import-there");
        let remote = UserDictionary::open(&there, true);
        remote.learn(&codes("ㄊㄚ"), "她");
        remote.learn(&codes("ㄋㄧˇ"), "妳");
        let state = read_learned_state(&there);
        assert_eq!((state.words, state.forgotten_through), (2, 0));
        assert_eq!(import_learned(&here, &state.text).unwrap(), 2);
        assert!(here.join(LEARNED_DIR).join(SYNC_JOURNAL).exists());
        let user = UserDictionary::open(&here, true);
        assert_eq!(texts(&user, "ㄊㄚ"), ["她"]);
        assert_eq!(import_learned(&here, &state.text).unwrap(), 0);
        // Forgotten here: the same words from elsewhere do not come back
        forget_learned(&here, None).unwrap();
        assert_eq!(import_learned(&here, &state.text).unwrap(), 0);
        assert_eq!(read_learned_state(&here).words, 0);
        // A newer use does
        remote.learn(&codes("ㄊㄚ"), "她");
        assert_eq!(
            import_learned(&here, &read_learned_state(&there).text).unwrap(),
            1
        );
        assert!(import_learned(&here, "not a learned file").is_err());
        std::fs::remove_dir_all(&here).unwrap();
        std::fs::remove_dir_all(&there).unwrap();
    }

    #[test]
    fn context_override_and_decay_behavior() {
        let mut words = UserWords::default();
        let ta = codes("ㄊㄚ");
        let ni = codes("ㄋㄧˇ");
        words.learn_in_context(Some("<s>"), &ta, "她");
        // Clock = 1, count = 1, age = 0 => active factor = 1.0
        assert_eq!(words.learned_count(), 2);
        assert!(words.has_context_overrides());
        assert_eq!(words.active_context_word("<s>", &ta).unwrap().0.text, "她");
        assert_eq!(words.active_word(&ta).unwrap().0.text, "她");

        // Advance clock by 200 (age = 200 > 173 threshold for count = 1)
        for i in 0..200 {
            words.learn_in_context(None, &ni, &format!("w{i}"));
        }
        assert!(words.active_context_word("<s>", &ta).is_none());
        assert!(words.active_word(&ta).is_none());
        // Still kept in candidate lookup
        assert_eq!(words.lookup_in_context("<s>", &ta)[0].text, "她");

        // Choosing twice boosts horizon to 400; persists across 200 uses
        words.learn_in_context(Some("你"), &ta, "她");
        words.learn_in_context(Some("你"), &ta, "她");
        for i in 200..400 {
            words.learn_in_context(None, &ni, &format!("w{i}"));
        }
        assert!(words.active_context_word("你", &ta).is_some());

        // Custom words never decay even after 1000 uses
        words.add_custom(&ta, "牠");
        for i in 400..1400 {
            words.learn_in_context(None, &ni, &format!("w{i}"));
        }
        let custom = words.lookup(&ta).iter().find(|w| w.text == "牠").unwrap();
        assert_eq!(words.decay_factor(custom), Some(1.0));

        // Forgetting a custom word changes nothing
        assert!(words.forget_word(None, &ta, "牠").is_empty());
        // Forgetting a learned word removes both context and unigram
        assert!(!words.forget_word(Some("<s>"), &ta, "她").is_empty());
        assert!(words.lookup_in_context("<s>", &ta).is_empty());
        assert!(words.lookup(&ta).iter().all(|w| w.text != "她"));
    }

    #[test]
    fn learned_text_is_order_independent_with_context_and_tombstones() {
        let lines = [
            "她\tㄊㄚ\t1\t1\n",
            "她\tㄊㄚ\t1\t1\t<s>\n",
            "它\tㄊㄚ\t2\t2\t你\n",
            "它\tㄊㄚ\t0\t5\t你\n",
            "她\tㄊㄚ\t0\t3\n",
            "她\tㄊㄚ\t2\t6\n",
        ];
        let text_of = |lines: &[&str]| {
            let user = UserDictionary::new();
            user.load_learned(&format!("{LEARNED_HEADER}\n{}", lines.concat()))
                .unwrap();
            user.learned_text()
        };
        let expected = text_of(&lines);
        for round in 0..12 {
            let mut order = lines.to_vec();
            order.rotate_left(round % lines.len());
            if round % 2 == 1 {
                order.reverse();
            }
            assert_eq!(text_of(&order), expected, "round {round}");
        }
        let check = UserDictionary::new();
        check.load_learned(&expected).unwrap();
        let words = check.words();
        // 它 (last_used 2 <= deleted_at 5) was removed; 她 was re-learned at 6 > deleted_at 3
        assert!(words.lookup_in_context("你", &codes("ㄊㄚ")).is_empty());
        assert_eq!(words.lookup(&codes("ㄊㄚ"))[0].last_used, 6);
        assert_eq!(words.lookup_in_context("<s>", &codes("ㄊㄚ"))[0].text, "她");
    }

    #[test]
    fn forgetting_single_word_reaches_other_processes() {
        let dir = temp_dir("forget-word");
        let a = UserDictionary::open(&dir, true);
        let b = UserDictionary::open(&dir, true);
        let ta = codes("ㄊㄚ");
        a.learn_in_context(Some("<s>"), &ta, "她");
        assert!(b.refresh());
        assert_eq!(b.words().lookup_in_context("<s>", &ta)[0].text, "她");
        assert!(a.forget_word(Some("<s>"), &ta, "她"));
        assert!(b.refresh());
        assert!(b.words().lookup_in_context("<s>", &ta).is_empty());
        assert!(b.words().lookup(&ta).is_empty());
        let again = UserDictionary::open(&dir, true);
        assert!(again.words().lookup_in_context("<s>", &ta).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn what_came_after_a_choice_is_saved_synced_and_forgotten() {
        let dir = temp_dir("next-context");
        let other = temp_dir("next-context-other");
        let a = UserDictionary::open(&dir, true);
        let b = UserDictionary::open(&dir, true);
        let zai = codes("ㄗㄞˋ");
        a.learn_choice(Some("我"), Some("看"), &zai, "再", false);
        a.learn_choice(None, Some(END_OF_RUN), &zai, "再", true);
        let text = a.learned_text();
        // One choice is one tick: the records of the first share it
        assert!(text.contains("再\tㄗㄞˋ\t1\t1\n"), "{text}");
        assert!(text.contains("再\tㄗㄞˋ\t1\t1\t我\n"), "{text}");
        assert!(text.contains("再\tㄗㄞˋ\t1\t1\t<NEXT>看\n"), "{text}");
        assert!(text.contains("再\tㄗㄞˋ\t1\t2\t<NEXT></s>\n"), "{text}");
        assert!(b.refresh());
        assert_eq!(b.learned_text(), text);
        assert_eq!(import_learned(&other, &text).unwrap(), 2);
        assert_eq!(read_learned_state(&other).text, text);
        assert_eq!(read_learned_state(&other).words, 2);
        let loaded = UserDictionary::new();
        assert_eq!(loaded.load_learned(&text).unwrap().skipped, []);
        assert_eq!(loaded.learned_text(), text);

        assert!(a.forget_word(Some("我"), &zai, "再"));
        let after = a.learned_text();
        assert!(
            after.lines().skip(1).all(|line| line.contains("\t0\t3")),
            "{after}"
        );
        assert_eq!(after.lines().count(), 5);
        assert!(b.refresh());
        assert_eq!(b.words().learned_count(), 0);
        assert_eq!(import_learned(&other, &after).unwrap(), 2);
        assert_eq!(read_learned_state(&other).words, 0);
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::remove_dir_all(&other).unwrap();
    }

    #[test]
    fn a_word_remembered_only_by_what_came_after_it_is_forgotten() {
        let user = UserDictionary::new();
        let zai = codes("ㄗㄞˋ");
        user.learn_choice(None, Some("看"), &zai, "再", true);
        assert!(user.forget_word(None, &zai, "再"));
        assert_eq!(user.words().learned_count(), 0);
    }

    #[test]
    fn a_file_without_what_came_after_still_loads() {
        let user = UserDictionary::new();
        let file = format!("{LEARNED_HEADER}\n她\tㄊㄚ\t1\t1\n她\tㄊㄚ\t1\t1\t<s>\n");
        assert_eq!(user.load_learned(&file).unwrap().skipped, []);
        assert_eq!(user.learned_text(), file);
    }

    #[test]
    fn a_context_only_choice_keeps_out_of_the_reading() {
        let dir = temp_dir("context-only");
        let a = UserDictionary::open(&dir, true);
        let b = UserDictionary::open(&dir, true);
        let zai = codes("ㄗㄞˋ");
        a.learn_context_only(ENGLISH_CONTEXT, &zai, "再");
        assert_eq!(
            a.words().lookup_in_context(ENGLISH_CONTEXT, &zai)[0].text,
            "再"
        );
        assert!(a.words().lookup(&zai).is_empty());
        assert_eq!(a.words().learned_count(), 1);
        assert!(b.refresh());
        assert_eq!(
            b.words().lookup_in_context(ENGLISH_CONTEXT, &zai)[0].text,
            "再"
        );
        assert!(b.words().lookup(&zai).is_empty());
        let again = UserDictionary::open(&dir, true);
        assert_eq!(
            again.words().lookup_in_context(ENGLISH_CONTEXT, &zai)[0].text,
            "再"
        );
        assert!(again.words().lookup(&zai).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn english_learned_and_custom_words_round_trip_and_sync() {
        let dir = temp_dir("en-words");
        let other = temp_dir("en-words-other");
        std::fs::write(
            dir.join(CUSTOM_ENGLISH_FILE),
            "# custom English\nmyLib\nbad word\nmyApp\n",
        )
        .unwrap();
        let a = UserDictionary::open(&dir, true);
        let b = UserDictionary::open(&dir, true);
        assert_eq!(a.words().english_matches("my", false), ["myApp", "myLib"]);

        a.learn_english("apple");
        a.learn_english("iPhone");
        assert!(b.refresh());
        assert_eq!(b.words().english_matches("app", false), ["apple"]);
        assert_eq!(b.words().english_matches("iph", false), ["iPhone"]);

        // Single-word tombstone reaches other processes and does not remove custom words.
        assert!(!a.forget_english_word("myLib"));
        assert!(a.forget_english_word("apple"));
        assert!(b.refresh());
        assert!(b.words().english_matches("app", false).is_empty());
        assert_eq!(b.words().english_matches("iph", false), ["iPhone"]);

        // Sync import copies live words and tombstones into another folder.
        let state = read_learned_state(&dir);
        assert_eq!(state.english_words, 1);
        assert!(import_learned_english(&other, &state.english_text).unwrap() >= 2);
        assert_eq!(
            import_learned_english(&other, &state.english_text).unwrap(),
            0
        );
        let imported = UserDictionary::open(&other, false);
        assert_eq!(imported.words().english_matches("iph", false), ["iPhone"]);
        assert!(imported.words().english_matches("app", false).is_empty());

        // Global forget counts and removes English learned words while keeping custom English.
        let forgotten = forget_learned(&dir, None).unwrap();
        assert_eq!(forgotten.words, 1);
        assert!(b.refresh());
        assert!(b.words().english_matches("iph", false).is_empty());
        assert_eq!(b.words().english_matches("my", false), ["myApp", "myLib"]);

        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::remove_dir_all(&other).unwrap();
    }

    /// docs/adr/0047-developer-abbreviations-with-digits.md decision 1.
    #[test]
    fn custom_english_words_with_digits_are_abbreviations_never_learned() {
        let dir = temp_dir("en-abbreviations");
        std::fs::write(
            dir.join(CUSTOM_ENGLISH_FILE),
            "GPT4\nk8s\nmyLib\n2024\ngp't4\ngpt-4\n",
        )
        .unwrap();
        let user = UserDictionary::open(&dir, true);
        let words = user.words();
        assert_eq!(words.english_matches("gpt", false), ["GPT4"]);
        assert!(words.english_matches("2024", false).is_empty());
        assert!(words.is_abbreviation("gpt4"));
        assert!(words.is_abbreviation("k8s"));
        assert!(!words.is_abbreviation("mylib"));
        assert!(!words.is_abbreviation("gpt"));
        assert!(words.starts_abbreviation("gpt"));
        assert!(words.starts_abbreviation("k8"));
        assert!(!words.starts_abbreviation("gpt4o"));
        assert!(!words.starts_abbreviation("my"));
        drop(words);

        user.learn_english("gpt4");
        assert_eq!(user.words().english_learned_count(), 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
