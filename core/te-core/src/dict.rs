//! Read-only dictionary: readings (sequences of syllable codes) to words with counts, and the
//! builder that turns source text into it. Format and scoring:
//! docs/adr/0011-dictionary-format-and-conversion.md.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use crate::zhuyin::Syllable;

const MAGIC: &[u8; 8] = b"TEIMEDIC";
pub const FORMAT_VERSION: u32 = 1;
const HEADER_LEN: usize = 40;
const KEY_LEN: usize = 12;
const ENTRY_LEN: usize = 12;
/// How far below the rarest word a syllable the dictionary does not know scores, in natural
/// log units, so a conversion always exists but never prefers an unknown syllable.
const UNKNOWN_PENALTY: f64 = 20.0;
/// One bit per syllable code; codes fit in 14 bits.
const SYLLABLE_WORDS: usize = (1 << 14) / 64;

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

/// One word of a reading; a reading's entries come most frequent first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry<'a> {
    pub text: &'a str,
    pub count: u32,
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

/// A dictionary validated once when loaded, so lookups never read out of bounds or panic.
/// Wrap it in an `Arc` to share one between engines.
pub struct Dictionary {
    data: Cow<'static, [u8]>,
    key_count: usize,
    entry_count: usize,
    keys: usize,
    entries: usize,
    syllables: usize,
    text: usize,
    total: u64,
    max_syllables: usize,
    /// Syllable codes that appear in any reading.
    known: Box<[u64; SYLLABLE_WORDS]>,
}

impl fmt::Debug for Dictionary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Dictionary")
            .field("readings", &self.key_count)
            .field("entries", &self.entry_count)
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
        self.entry_count
    }

    pub fn is_empty(&self) -> bool {
        self.entry_count == 0
    }

    /// Number of distinct readings.
    pub fn reading_count(&self) -> usize {
        self.key_count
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
            .and_then(|i| self.key(i))
            .map_or(0..0, |key| key.entry..key.entry + key.entry_len);
        range.filter_map(move |i| {
            let record = self.entry(i)?;
            Some(Entry {
                text: self.text_of(record)?,
                count: record.count,
            })
        })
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
        let entries = u64::try_from(self.entry_count).unwrap_or(u64::MAX);
        // Rounding above 2^53 shifts every score by the same amount, so rankings hold.
        self.total.saturating_add(entries).max(1) as f64
    }

    fn find(&self, reading: &[u16]) -> Option<usize> {
        let (mut low, mut high) = (0, self.key_count);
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
        let key = self.key(i)?;
        for (n, &code) in reading.iter().enumerate().take(key.syllable_len) {
            let own = self.syllable(key.syllable + n)?;
            match own.cmp(&code) {
                Ordering::Equal => {}
                other => return Some(other),
            }
        }
        Some(key.syllable_len.cmp(&reading.len()))
    }

    fn key(&self, i: usize) -> Option<KeyRecord> {
        if i >= self.key_count {
            return None;
        }
        read_key(&self.data, offset(self.keys, i, KEY_LEN)?)
    }

    fn entry(&self, i: usize) -> Option<EntryRecord> {
        if i >= self.entry_count {
            return None;
        }
        read_entry(&self.data, offset(self.entries, i, ENTRY_LEN)?)
    }

    fn syllable(&self, i: usize) -> Option<u16> {
        u16_at(&self.data, offset(self.syllables, i, 2)?)
    }

    fn text_of(&self, record: EntryRecord) -> Option<&str> {
        let start = self.text.checked_add(record.text)?;
        let bytes = self.data.get(start..start.checked_add(record.text_len)?)?;
        std::str::from_utf8(bytes).ok()
    }

    fn load(data: Cow<'static, [u8]>) -> Result<Self, DictError> {
        let invalid = DictError::Invalid;
        if data.get(..MAGIC.len()) != Some(MAGIC.as_slice()) {
            return Err(invalid("not a te.ime dictionary"));
        }
        if u32_at(&data, 8) != Some(FORMAT_VERSION) {
            return Err(invalid("unsupported format version"));
        }
        let header = |pos| index_at(&data, pos).ok_or(invalid("truncated header"));
        let key_count = header(12)?;
        let entry_count = header(16)?;
        let syllable_count = header(20)?;
        let text_len = header(24)?;
        if header(28)? != 0 {
            return Err(invalid("reserved header field is not zero"));
        }
        let total = u64_at(&data, 32).ok_or(invalid("truncated header"))?;
        let overflow = || invalid("table sizes overflow");
        let keys = HEADER_LEN;
        let entries = offset(keys, key_count, KEY_LEN).ok_or_else(overflow)?;
        let syllables = offset(entries, entry_count, ENTRY_LEN).ok_or_else(overflow)?;
        let text = offset(syllables, syllable_count, 2).ok_or_else(overflow)?;
        let end = text.checked_add(text_len).ok_or_else(overflow)?;
        if end != data.len() {
            return Err(invalid("length does not match the header"));
        }
        let pool = std::str::from_utf8(&data[text..]).map_err(|_| invalid("text is not UTF-8"))?;
        let mut dictionary = Self {
            data: Cow::Borrowed(&[]),
            key_count,
            entry_count,
            keys,
            entries,
            syllables,
            text,
            total,
            max_syllables: 0,
            known: Box::new([0; SYLLABLE_WORDS]),
        };
        let (max_syllables, known) = validate(&data, &dictionary, pool, syllable_count)?;
        dictionary.max_syllables = max_syllables;
        dictionary.known = known;
        dictionary.data = data;
        Ok(dictionary)
    }
}

fn read_key(data: &[u8], pos: usize) -> Option<KeyRecord> {
    Some(KeyRecord {
        syllable: index_at(data, pos)?,
        syllable_len: usize::from(u16_at(data, pos.checked_add(4)?)?),
        entry_len: usize::from(u16_at(data, pos.checked_add(6)?)?),
        entry: index_at(data, pos.checked_add(8)?)?,
    })
}

fn read_entry(data: &[u8], pos: usize) -> Option<EntryRecord> {
    if u16_at(data, pos.checked_add(6)?)? != 0 {
        return None;
    }
    Some(EntryRecord {
        text: index_at(data, pos)?,
        text_len: usize::from(u16_at(data, pos.checked_add(4)?)?),
        count: u32_at(data, pos.checked_add(8)?)?,
    })
}

/// Checks every record of `layout` (whose `data` is not attached yet) against `data`; returns
/// the length of the longest reading and the syllables the readings use.
fn validate(
    data: &[u8],
    layout: &Dictionary,
    pool: &str,
    syllable_count: usize,
) -> Result<(usize, Box<[u64; SYLLABLE_WORDS]>), DictError> {
    let invalid = DictError::Invalid;
    let syllable = |i: usize| u16_at(data, offset(layout.syllables, i, 2)?);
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
    let mut total: u64 = 0;
    let mut known = Box::new([0; SYLLABLE_WORDS]);
    for i in 0..layout.key_count {
        let key = offset(layout.keys, i, KEY_LEN)
            .and_then(|pos| read_key(data, pos))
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
        let mut last: Option<(u32, &str)> = None;
        for e in key.entry..next_entry {
            let record = offset(layout.entries, e, ENTRY_LEN)
                .and_then(|pos| read_entry(data, pos))
                .ok_or(invalid("malformed entry"))?;
            let word = record
                .text
                .checked_add(record.text_len)
                .and_then(|end| pool.get(record.text..end))
                .filter(|word| !word.is_empty())
                .ok_or(invalid("entry text outside the text pool"))?;
            let ordered = last.is_none_or(|(count, text)| {
                count > record.count || (count == record.count && text < word)
            });
            if !ordered {
                return Err(invalid("entries are not in candidate order"));
            }
            last = Some((record.count, word));
            total = total
                .checked_add(u64::from(record.count))
                .ok_or(invalid("total count overflows"))?;
        }
        max_syllables = max_syllables.max(key.syllable_len);
        previous = Some(key);
    }
    if next_entry != layout.entry_count {
        return Err(invalid("entries not covered by any reading"));
    }
    if total != layout.total {
        return Err(invalid("total count does not match the entries"));
    }
    Ok((max_syllables, known))
}

/// Collects entries from source text and writes the binary dictionary. The output depends
/// only on the set of entries, not on the order they were added.
#[derive(Debug, Default)]
pub struct Builder {
    readings: BTreeMap<Vec<u16>, BTreeMap<String, u32>>,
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

    pub fn build(&self) -> Result<Vec<u8>, DictError> {
        let too_large = DictError::TooLarge;
        let mut keys: Vec<u8> = Vec::new();
        let mut entries: Vec<u8> = Vec::new();
        let mut syllables: Vec<u8> = Vec::new();
        let mut text: Vec<u8> = Vec::new();
        let mut total: u64 = 0;
        let mut entry_count: usize = 0;
        for (reading, words) in &self.readings {
            let mut words: Vec<(&String, u32)> = words.iter().map(|(w, &c)| (w, c)).collect();
            words.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
            let position = |n: usize, what| u32::try_from(n).map_err(|_| too_large(what));
            keys.extend(position(syllables.len() / 2, "syllables")?.to_le_bytes());
            keys.extend(
                u16::try_from(reading.len())
                    .map_err(|_| too_large("reading length"))?
                    .to_le_bytes(),
            );
            keys.extend(
                u16::try_from(words.len())
                    .map_err(|_| too_large("words per reading"))?
                    .to_le_bytes(),
            );
            keys.extend(position(entry_count, "entries")?.to_le_bytes());
            for code in reading {
                syllables.extend(code.to_le_bytes());
            }
            for (word, count) in words {
                entries.extend(position(text.len(), "text")?.to_le_bytes());
                entries.extend(
                    u16::try_from(word.len())
                        .map_err(|_| too_large("word length"))?
                        .to_le_bytes(),
                );
                entries.extend(0u16.to_le_bytes());
                entries.extend(count.to_le_bytes());
                text.extend(word.as_bytes());
                total += u64::from(count);
                entry_count += 1;
            }
        }
        let count = |n: usize, what| u32::try_from(n).map_err(|_| too_large(what));
        let mut out = Vec::with_capacity(
            HEADER_LEN + keys.len() + entries.len() + syllables.len() + text.len(),
        );
        out.extend(MAGIC);
        out.extend(FORMAT_VERSION.to_le_bytes());
        out.extend(count(self.readings.len(), "readings")?.to_le_bytes());
        out.extend(count(entry_count, "entries")?.to_le_bytes());
        out.extend(count(syllables.len() / 2, "syllables")?.to_le_bytes());
        out.extend(count(text.len(), "text")?.to_le_bytes());
        out.extend(0u32.to_le_bytes());
        out.extend(total.to_le_bytes());
        out.extend(keys);
        out.extend(entries);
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

    fn codes(reading: &str) -> Vec<u16> {
        reading
            .split(' ')
            .map(|s| s.parse::<Syllable>().unwrap().code().unwrap())
            .collect()
    }

    fn build(source: &str) -> Vec<u8> {
        let mut builder = Builder::new();
        builder.add_source(source).unwrap();
        builder.build().unwrap()
    }

    fn words(dict: &Dictionary, reading: &str) -> Vec<(String, u32)> {
        dict.lookup(&codes(reading))
            .map(|e| (e.text.to_owned(), e.count))
            .collect()
    }

    #[test]
    fn looks_up_readings_in_candidate_order() {
        let dict = Dictionary::from_bytes(build(SOURCE)).unwrap();
        assert_eq!(dict.len(), 5);
        assert_eq!(dict.reading_count(), 4);
        assert_eq!(dict.max_syllables(), 2);
        assert_eq!(
            words(&dict, "ㄓㄜˋ"),
            [("這".into(), 100), ("浙".into(), 5)]
        );
        assert_eq!(words(&dict, "ㄓㄜˋ ㄍㄜ˙"), [("這個".into(), 60)]);
        assert!(words(&dict, "ㄍㄜ").is_empty());
        assert!(words(&dict, "ㄓㄜˋ ㄍㄜ˙ ㄍㄜ˙").is_empty());
        assert_eq!(dict.lookup(&[]).count(), 0);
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
    }

    #[test]
    fn rejects_other_files_and_versions() {
        let bytes = build(SOURCE);
        let invalid =
            |bytes: Vec<u8>| matches!(Dictionary::from_bytes(bytes), Err(DictError::Invalid(_)));
        assert!(invalid(Vec::new()));
        assert!(invalid(b"TEIMEDIX".to_vec()));
        let mut version = bytes.clone();
        version[8] = 2;
        assert!(invalid(version));
        let mut longer = bytes.clone();
        longer.push(0);
        assert!(invalid(longer));
        let mut total = bytes;
        total[32] ^= 1;
        assert!(invalid(total));
    }

    /// Every truncation and every single-byte change either fails to load or loads into a
    /// dictionary whose lookups still work: loading never panics and never reads out of bounds.
    #[test]
    fn corrupt_files_never_panic() {
        let bytes = build(SOURCE);
        for len in 0..bytes.len() {
            assert!(
                Dictionary::from_bytes(bytes[..len].to_vec()).is_err(),
                "len {len}"
            );
        }
        let readings = ["ㄓㄜˋ", "ㄓㄜˇ", "ㄍㄜ˙", "ㄓㄜˋ ㄍㄜ˙"].map(codes);
        for pos in 0..bytes.len() {
            for flip in [0x01, 0x80, 0xff] {
                let mut corrupt = bytes.clone();
                corrupt[pos] ^= flip;
                if let Ok(dict) = Dictionary::from_bytes(corrupt) {
                    for reading in &readings {
                        let _ = dict.lookup(reading).count();
                    }
                }
            }
        }
    }
}
