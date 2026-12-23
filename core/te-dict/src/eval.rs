//! Conversion accuracy and per-key latency over an evaluation set: each sentence is typed key
//! by key into an [`Engine`] the way a frontend drives it
//! (docs/adr/0015-conversion-evaluation-and-latency.md).

use std::fmt;
use std::hint::black_box;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use te_core::dict::Dictionary;
use te_core::zhuyin::{Syllable, Symbol, standard_layout, standard_punctuation};
use te_core::{Engine, EnglishWords, Key, KeyEvent, Modifiers, UserDictionary, WordList};

/// One line of an evaluation set: the text meant and the reading typed for it, one syllable
/// per character.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sample {
    pub line: usize,
    pub text: String,
    pub reading: Vec<Syllable>,
}

/// Parses `text<TAB>reading` lines, the reading in dictionary notation (`ㄓㄜˋ ㄍㄜ˙`).
/// Lines starting with `#` and blank lines are skipped.
pub fn parse(source: &str) -> Result<Vec<Sample>, String> {
    let mut samples = Vec::new();
    for (index, line) in source.lines().enumerate() {
        let number = index + 1;
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((text, reading)) = line.split_once('\t') else {
            return Err(format!("line {number}: expected text<TAB>reading"));
        };
        let reading = reading
            .split(' ')
            .map(str::parse::<Syllable>)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("line {number}: {e}"))?;
        let chars = text.chars().count();
        if chars != reading.len() {
            return Err(format!(
                "line {number}: {chars} characters but {} syllables",
                reading.len()
            ));
        }
        samples.push(Sample {
            line: number,
            text: text.to_owned(),
            reading,
        });
    }
    Ok(samples)
}

/// Positions in `sample` whose character the dictionary never reads that way: neither the
/// character alone nor a word of the sentence that covers it has the reading typed there.
/// A typo in the set shows up here instead of as a conversion error.
pub fn unlisted_readings(dictionary: &Dictionary, sample: &Sample) -> Vec<usize> {
    let codes: Vec<u16> = sample.reading.iter().filter_map(Syllable::code).collect();
    let chars: Vec<char> = sample.text.chars().collect();
    if codes.len() != chars.len() {
        return (0..chars.len()).collect();
    }
    let listed = |start: usize, end: usize| {
        let word: String = chars[start..end].iter().collect();
        dictionary
            .lookup(&codes[start..end])
            .any(|entry| entry.text == word)
    };
    let longest = dictionary.max_syllables().max(1);
    (0..chars.len())
        .filter(|&i| {
            !(1..=longest).any(|len| {
                let first = (i + 1).saturating_sub(len);
                (first..=i)
                    .filter(|&start| start + len <= chars.len())
                    .any(|start| listed(start, start + len))
            })
        })
        .collect()
}

/// Standard-layout keys that type `syllable`, ending with its tone (Space for the first).
pub fn keys(syllable: &Syllable) -> Vec<Key> {
    let shown = syllable.to_string();
    let mut keys: Vec<Key> = shown
        .chars()
        .filter_map(|c| {
            (' '..='~')
                .find(|&key| standard_layout(key).is_some_and(|symbol| writes(symbol, c)))
                .map(Key::Char)
        })
        .collect();
    if !shown.ends_with(['ˊ', 'ˇ', 'ˋ', '˙']) {
        keys.push(Key::Space);
    }
    keys
}

fn writes(symbol: Symbol, c: char) -> bool {
    match symbol {
        Symbol::Initial(s) | Symbol::Medial(s) | Symbol::Rime(s) => s == c,
        Symbol::Tone(tone) => tone.mark().starts_with(c),
    }
}

/// A sentence converted differently from the text meant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Miss {
    pub line: usize,
    pub expected: String,
    pub got: String,
}

/// Time spent on each key, sorted on demand.
#[derive(Debug, Clone, Default)]
pub struct Latencies(Vec<Duration>);

impl Latencies {
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn extend(&mut self, other: Latencies) {
        self.0.extend(other.0);
    }

    /// Nearest-rank percentile, `p` in `0.0..=100.0`; zero when empty.
    pub fn percentile(&self, p: f64) -> Duration {
        let mut sorted = self.0.clone();
        sorted.sort_unstable();
        let rank = (p / 100.0 * sorted.len() as f64).ceil() as usize;
        sorted
            .get(rank.clamp(1, sorted.len().max(1)) - 1)
            .copied()
            .unwrap_or_default()
    }

    pub fn max(&self) -> Duration {
        self.0.iter().max().copied().unwrap_or_default()
    }
}

impl fmt::Display for Latencies {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} keys, p50 {:?}, p99 {:?}, max {:?}",
            self.len(),
            self.percentile(50.0),
            self.percentile(99.0),
            self.max()
        )
    }
}

/// Results of [`run`].
#[derive(Debug, Clone, Default)]
pub struct Report {
    pub sentences: usize,
    /// Sentences converted exactly as meant.
    pub exact: usize,
    pub chars: usize,
    /// Edit distance between what was meant and what was converted, summed over sentences.
    pub char_errors: usize,
    pub misses: Vec<Miss>,
    pub latencies: Latencies,
}

impl Report {
    pub fn sentence_accuracy(&self) -> f64 {
        ratio(self.exact, self.sentences)
    }

    pub fn char_error_rate(&self) -> f64 {
        ratio(self.char_errors, self.chars)
    }
}

fn ratio(part: usize, whole: usize) -> f64 {
    if whole == 0 {
        0.0
    } else {
        part as f64 / whole as f64
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "sentences: {}/{} exact ({:.1}%)",
            self.exact,
            self.sentences,
            self.sentence_accuracy() * 100.0
        )?;
        writeln!(
            f,
            "characters: {} edits in {} ({:.1}% character error rate)",
            self.char_errors,
            self.chars,
            self.char_error_rate() * 100.0
        )?;
        write!(f, "latency: {}", self.latencies)
    }
}

/// Types each sample into an empty composition, reads what it converted to, opens and closes
/// the candidate list and commits with Enter, timing every key.
pub fn run(dictionary: &Arc<Dictionary>, samples: &[Sample]) -> Report {
    run_with_user(dictionary, None, samples)
}

/// Like [`run`], with the user's words, data packs included
/// (docs/adr/0047-developer-abbreviations-with-digits.md).
pub fn run_with_user(
    dictionary: &Arc<Dictionary>,
    user: Option<&Arc<UserDictionary>>,
    samples: &[Sample],
) -> Report {
    let mut typist = Typist::new(dictionary);
    typist.engine.set_user_dictionary(user.cloned());
    // Measured on the words given, not on what the run itself would learn.
    typist.engine.set_learning(false);
    let mut report = Report::default();
    for sample in samples {
        for syllable in &sample.reading {
            for key in keys(syllable) {
                typist.press(key);
            }
        }
        let got = typist.engine.preedit();
        report.sentences += 1;
        report.chars += sample.text.chars().count();
        let errors = edit_distance(&sample.text, &got);
        report.char_errors += errors;
        if errors == 0 {
            report.exact += 1;
        } else {
            report.misses.push(Miss {
                line: sample.line,
                expected: sample.text.clone(),
                got,
            });
        }
        typist.press(Key::Down);
        if typist.engine.candidates().is_some() {
            typist.press(Key::Escape);
        }
        typist.press(Key::Enter);
    }
    report.latencies = typist.latencies;
    report
}

/// Types the samples one after another into a single composition, committing only when it
/// reaches `syllables` syllables: every key converts the whole composition again, so its
/// cost grows with the composition's length.
pub fn run_long(dictionary: &Arc<Dictionary>, samples: &[Sample], syllables: usize) -> Latencies {
    run_long_with_user(dictionary, None, samples, syllables)
}

/// Like [`run_long`], with the user's words (docs/adr/0025-user-dictionary-and-learning.md).
pub fn run_long_with_user(
    dictionary: &Arc<Dictionary>,
    user: Option<&Arc<UserDictionary>>,
    samples: &[Sample],
    syllables: usize,
) -> Latencies {
    let mut typist = Typist::new(dictionary);
    typist.engine.set_user_dictionary(user.cloned());
    // Measured on the words given, not on what the run itself would learn.
    typist.engine.set_learning(false);
    let mut composed = 0;
    for syllable in samples.iter().flat_map(|sample| &sample.reading) {
        for key in keys(syllable) {
            typist.press(key);
        }
        composed += 1;
        if composed >= syllables {
            typist.press(Key::Enter);
            composed = 0;
        }
    }
    typist.latencies
}

/// Times ↓ on English in the composition (docs/adr/0038-english-word-selection.md): each input
/// is typed with Shift on its first letter, so that it is English, then ↓ lists its English
/// words, timed as frontends drive a key; the composition is then discarded.
pub fn run_english_candidates(
    dictionary: &Arc<Dictionary>,
    word_list: Option<&Arc<WordList>>,
    english_words: &Arc<EnglishWords>,
    inputs: &[String],
) -> Latencies {
    let mut typist = Typist::new(dictionary);
    typist.engine.set_word_list(word_list.cloned());
    typist
        .engine
        .set_english_words(Some(Arc::clone(english_words)));
    for input in inputs {
        for (i, c) in input.chars().enumerate() {
            let event = if i == 0 {
                KeyEvent::press(Key::Char(c.to_ascii_uppercase())).with_modifiers(Modifiers::SHIFT)
            } else {
                KeyEvent::press(Key::Char(c))
            };
            typist.engine.process_key(event);
        }
        typist.press(Key::Down);
        typist.engine.reset();
    }
    typist.latencies
}

/// Times typing English with its completion (docs/adr/0038-english-word-selection.md
/// decision 3): every key of each input, typed with Shift on its first letter so that it is
/// English, then Tab; the composition is then discarded.
pub fn run_english_typing(
    dictionary: &Arc<Dictionary>,
    word_list: Option<&Arc<WordList>>,
    english_words: &Arc<EnglishWords>,
    inputs: &[String],
) -> Latencies {
    let mut typist = Typist::new(dictionary);
    typist.engine.set_word_list(word_list.cloned());
    typist
        .engine
        .set_english_words(Some(Arc::clone(english_words)));
    for input in inputs {
        for (i, c) in input.chars().enumerate() {
            let event = if i == 0 {
                KeyEvent::press(Key::Char(c.to_ascii_uppercase())).with_modifiers(Modifiers::SHIFT)
            } else {
                KeyEvent::press(Key::Char(c))
            };
            typist.press_event(event);
        }
        typist.press(Key::Tab);
        typist.engine.reset();
    }
    typist.latencies
}

/// Which candidate [`run_learning`] corrects a wrong character with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Correction {
    /// The first one listed that matches the text meant, the list going longest first.
    Longest,
    /// The character alone.
    OneCharacter,
}

/// What correcting the conversion once does (docs/adr/0049-learned-words-in-context.md).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LearningReport {
    /// Sentences that convert wrong before anything is learned.
    pub wrong: usize,
    /// Of those, the ones the candidate list cannot put right.
    pub unfixable: usize,
    /// Of those put right, the ones that are right when typed again.
    pub kept: usize,
    /// Over every correction on its own: sentences that were right and no longer are.
    pub broken: usize,
    /// The same, as `corrected sentence: what the other one becomes`.
    pub breaks: Vec<String>,
    /// Over every correction on its own: other sentences that were wrong and are right with it.
    pub helped: usize,
    /// One user typing every sentence in order, correcting each: the sentences still wrong
    /// before their correction in the third round.
    pub wrong_in_third_round: usize,
}

/// Types each sample that converts wrong, corrects it from the candidates the way a user does
/// and commits, each time with an empty user dictionary; then types all samples three times
/// with one user dictionary.
pub fn run_learning(
    dictionary: &Arc<Dictionary>,
    samples: &[Sample],
    with: Correction,
) -> LearningReport {
    let before: Vec<String> = samples
        .iter()
        .map(|sample| converted(dictionary, None, sample))
        .collect();
    let mut report = LearningReport::default();
    let wrong: Vec<usize> = (0..samples.len())
        .filter(|&i| before[i] != samples[i].text)
        .collect();
    report.wrong = wrong.len();
    let threads = thread::available_parallelism().map_or(1, usize::from);
    let share = wrong.len().div_ceil(threads).max(1);
    let effects: Vec<Option<Effect>> = thread::scope(|scope| {
        let workers: Vec<_> = wrong
            .chunks(share)
            .map(|part| {
                let before = &before;
                scope.spawn(move || {
                    part.iter()
                        .map(|&i| corrected_alone(dictionary, samples, before, i, with))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("typing does not panic"))
            .collect()
    });
    for effect in effects {
        match effect {
            Some(effect) => {
                report.kept += usize::from(effect.kept);
                report.broken += effect.breaks.len();
                report.breaks.extend(effect.breaks);
                report.helped += effect.helped;
            }
            None => report.unfixable += 1,
        }
    }
    let user = Arc::new(UserDictionary::new());
    for round in 1..=3 {
        for sample in samples {
            if round == 3 && converted(dictionary, Some(&user), sample) != sample.text {
                report.wrong_in_third_round += 1;
            }
            correct(dictionary, &user, sample, with);
        }
    }
    report
}

/// What one correction does; the fields as in [`LearningReport`].
struct Effect {
    kept: bool,
    breaks: Vec<String>,
    helped: usize,
}

/// Corrects only `samples[i]`; `before` is what each sample converts to with nothing learned.
/// `None` when the candidates cannot put it right.
fn corrected_alone(
    dictionary: &Arc<Dictionary>,
    samples: &[Sample],
    before: &[String],
    i: usize,
    with: Correction,
) -> Option<Effect> {
    let user = Arc::new(UserDictionary::new());
    if !correct(dictionary, &user, &samples[i], with) {
        return None;
    }
    let mut effect = Effect {
        kept: converted(dictionary, Some(&user), &samples[i]) == samples[i].text,
        breaks: Vec::new(),
        helped: 0,
    };
    for (j, (other, before)) in samples.iter().zip(before).enumerate() {
        if j == i {
            continue;
        }
        let now = converted(dictionary, Some(&user), other);
        if *before != other.text {
            effect.helped += usize::from(now == other.text);
        } else if !same_but_pronouns(&now, &other.text) {
            effect.breaks.push(format!("{}: {now}", samples[i].text));
        }
    }
    Some(effect)
}

fn type_reading(typist: &mut Typist, sample: &Sample) {
    for syllable in &sample.reading {
        for key in keys(syllable) {
            typist.engine.process_key(KeyEvent::press(key));
        }
    }
}

/// What typing `sample` shows, learning nothing.
fn converted(
    dictionary: &Arc<Dictionary>,
    user: Option<&Arc<UserDictionary>>,
    sample: &Sample,
) -> String {
    let mut typist = Typist::new(dictionary);
    typist.engine.set_user_dictionary(user.cloned());
    typist.engine.set_learning(false);
    type_reading(&mut typist, sample);
    typist.engine.preedit()
}

/// Types `sample`, then from the first wrong character on chooses the candidate `with` says,
/// and commits with Enter. False when
/// the text cannot be reached, in which case nothing is learned.
fn correct(
    dictionary: &Arc<Dictionary>,
    user: &Arc<UserDictionary>,
    sample: &Sample,
    with: Correction,
) -> bool {
    let mut typist = Typist::new(dictionary);
    typist.engine.set_user_dictionary(Some(Arc::clone(user)));
    type_reading(&mut typist, sample);
    let meant: Vec<char> = sample.text.chars().collect();
    for _ in 0..=meant.len() {
        let shown: Vec<char> = typist.engine.preedit().chars().collect();
        if shown == meant {
            typist.press(Key::Enter);
            return true;
        }
        let Some(at) = shown.iter().zip(&meant).position(|(a, b)| a != b) else {
            return false;
        };
        typist.press(Key::Home);
        for _ in 0..at {
            typist.press(Key::Right);
        }
        typist.press(Key::Down);
        let pages = typist.engine.candidates().map_or(0, |page| page.page_count);
        let chosen = (0..pages).any(|_| {
            let found = typist.engine.candidates().and_then(|page| {
                page.texts.iter().position(|text| {
                    let text: Vec<char> = text.chars().collect();
                    meant[at..].starts_with(&text)
                        && (text.len() == 1 || with == Correction::Longest)
                })
            });
            match found {
                Some(index) => typist.engine.choose_candidate(index),
                None => {
                    typist.press(Key::PageDown);
                    false
                }
            }
        });
        if !chosen {
            return false;
        }
    }
    false
}

/// Which pronoun or which 你 is meant cannot be told from the reading, so a correction that
/// swaps them is not held against it.
fn same_but_pronouns(a: &str, b: &str) -> bool {
    let plain = |c: char| match c {
        '她' | '它' | '牠' | '祂' => '他',
        '妳' => '你',
        c => c,
    };
    a.chars().map(plain).eq(b.chars().map(plain))
}

struct Typist {
    engine: Engine,
    latencies: Latencies,
}

impl Typist {
    fn new(dictionary: &Arc<Dictionary>) -> Self {
        let mut engine = Engine::new();
        engine.set_dictionary(Some(Arc::clone(dictionary)));
        Self {
            engine,
            latencies: Latencies::default(),
        }
    }

    /// Windows asks whether the engine wants a key before delivering it, and every frontend
    /// reads the whole state back after a key; all of that counts as the key's time.
    fn press(&mut self, key: Key) {
        self.press_event(KeyEvent::press(key));
    }

    fn press_event(&mut self, event: KeyEvent) {
        let start = Instant::now();
        black_box(self.engine.wants_key(event));
        black_box(self.engine.process_key(event));
        black_box(self.engine.commit_text().map(str::len));
        black_box(self.engine.preedit_with_cursor());
        black_box(self.engine.reading());
        black_box(self.engine.completion());
        black_box(self.engine.candidates().map(|page| page.texts.len()));
        self.latencies.0.push(start.elapsed());
    }
}

/// One line of the mixed Chinese and English set (docs/adr/0017-smart-english-detection.md):
/// keys typed in Smart mode and the text meant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MixedSample {
    pub line: usize,
    pub category: String,
    pub text: String,
    pub keys: Vec<KeyEvent>,
    /// The Chinese runs, to check their readings against the dictionary.
    pub chinese: Vec<Sample>,
}

/// Parses `category<TAB>input` lines. In the input, `{text|reading}` is Chinese typed in
/// Zhuyin (the reading as in [`parse`]); every other character is typed as itself, a space
/// with Space and characters such as uppercase letters with Shift. Lines starting with `#`
/// and blank lines are skipped.
pub fn parse_mixed(source: &str) -> Result<Vec<MixedSample>, String> {
    let mut samples = Vec::new();
    for (index, line) in source.lines().enumerate() {
        let number = index + 1;
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((category, input)) = line.split_once('\t') else {
            return Err(format!("line {number}: expected category<TAB>input"));
        };
        let mut sample = MixedSample {
            line: number,
            category: category.to_owned(),
            text: String::new(),
            keys: Vec::new(),
            chinese: Vec::new(),
        };
        let mut chars = input.chars();
        while let Some(c) = chars.next() {
            if c != '{' {
                let key_char = punctuation_key(c).unwrap_or(c);
                let key = if c == ' ' {
                    Key::Space
                } else {
                    Key::Char(key_char)
                };
                let event = KeyEvent::press(key);
                sample.keys.push(if typed_with_shift(key_char) {
                    event.with_modifiers(Modifiers::SHIFT)
                } else {
                    event
                });
                sample.text.push(c);
                continue;
            }
            let group: String = chars.by_ref().take_while(|&c| c != '}').collect();
            let Some((text, reading)) = group.split_once('|') else {
                return Err(format!("line {number}: expected {{text|reading}}"));
            };
            let mut run = parse(&format!("{text}\t{reading}"))
                .map_err(|e| e.replacen("line 1", &format!("line {number}"), 1))?;
            let Some(mut run) = run.pop() else {
                return Err(format!("line {number}: empty {{text|reading}}"));
            };
            run.line = number;
            for syllable in &run.reading {
                sample
                    .keys
                    .extend(keys(syllable).into_iter().map(KeyEvent::press));
            }
            sample.text.push_str(text);
            sample.chinese.push(run);
        }
        samples.push(sample);
    }
    Ok(samples)
}

/// The key that types Chinese punctuation `c` in Smart mode (docs/adr/0020-chinese-punctuation.md).
fn punctuation_key(c: char) -> Option<char> {
    if c.is_ascii() {
        return None;
    }
    (' '..='~').find(|&key| standard_punctuation(key) == Some(c))
}

/// US keyboard characters typed with Shift.
fn typed_with_shift(c: char) -> bool {
    c.is_ascii_uppercase() || "~!@#$%^&*()_+{}|:\"<>?".contains(c)
}

/// Sentences and character edits of one category of [`run_mixed`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    pub sentences: usize,
    pub exact: usize,
    pub chars: usize,
    pub char_errors: usize,
}

/// Results of [`run_mixed`] by category, in the order categories first appear.
#[derive(Debug, Clone, Default)]
pub struct MixedReport {
    pub categories: Vec<(String, Tally)>,
    pub misses: Vec<Miss>,
}

impl MixedReport {
    pub fn tally(&self, category: &str) -> Option<Tally> {
        self.categories
            .iter()
            .find(|(name, _)| name == category)
            .map(|&(_, tally)| tally)
    }
}

impl fmt::Display for MixedReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, (name, tally)) in self.categories.iter().enumerate() {
            if i > 0 {
                writeln!(f)?;
            }
            write!(
                f,
                "{name}: {}/{} exact, {} edits in {} characters",
                tally.exact, tally.sentences, tally.char_errors, tally.chars
            )?;
        }
        Ok(())
    }
}

/// Types each sample into a new engine with `word_list` attached, as an application receives
/// it: committed text and the keys the engine lets through, with what is still composed
/// committed at the end.
pub fn run_mixed(
    dictionary: &Arc<Dictionary>,
    word_list: Option<&Arc<WordList>>,
    samples: &[MixedSample],
) -> MixedReport {
    run_mixed_with_user(dictionary, word_list, None, samples)
}

/// Like [`run_mixed`], with the user's words, data packs included
/// (docs/adr/0047-developer-abbreviations-with-digits.md).
pub fn run_mixed_with_user(
    dictionary: &Arc<Dictionary>,
    word_list: Option<&Arc<WordList>>,
    user: Option<&Arc<UserDictionary>>,
    samples: &[MixedSample],
) -> MixedReport {
    let mut report = MixedReport::default();
    for sample in samples {
        let mut engine = Engine::new();
        engine.set_dictionary(Some(Arc::clone(dictionary)));
        engine.set_word_list(word_list.cloned());
        engine.set_user_dictionary(user.cloned());
        engine.set_learning(false);
        let mut document = String::new();
        for &event in &sample.keys {
            let handled = engine.process_key(event);
            document.push_str(engine.commit_text().unwrap_or(""));
            if !handled {
                match event.key {
                    Key::Char(c) => document.push(c),
                    Key::Space => document.push(' '),
                    _ => {}
                }
            }
        }
        engine.flush();
        document.push_str(engine.commit_text().unwrap_or(""));
        let errors = edit_distance(&sample.text, &document);
        let index = match report
            .categories
            .iter()
            .position(|(name, _)| *name == sample.category)
        {
            Some(index) => index,
            None => {
                report
                    .categories
                    .push((sample.category.clone(), Tally::default()));
                report.categories.len() - 1
            }
        };
        let tally = &mut report.categories[index].1;
        tally.sentences += 1;
        tally.chars += sample.text.chars().count();
        tally.char_errors += errors;
        if errors == 0 {
            tally.exact += 1;
        } else {
            report.misses.push(Miss {
                line: sample.line,
                expected: sample.text.clone(),
                got: document,
            });
        }
    }
    report
}

/// Levenshtein distance in characters.
fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, &cb) in b.iter().enumerate() {
            let substitution = diagonal + usize::from(ca != cb);
            diagonal = row[j + 1];
            row[j + 1] = substitution.min(row[j] + 1).min(row[j + 1] + 1);
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use te_core::dict::Builder;

    use super::*;

    fn dictionary() -> Arc<Dictionary> {
        let mut builder = Builder::new();
        builder
            .add_source(
                "這\tㄓㄜˋ\t100\n個\tㄍㄜ˙\t80\n這個\tㄓㄜˋ ㄍㄜ˙\t60\n\
                 好\tㄏㄠˇ\t90\n號\tㄏㄠˋ\t40\n你\tㄋㄧˇ\t95\n",
            )
            .unwrap();
        Arc::new(Dictionary::from_bytes(builder.build().unwrap()).unwrap())
    }

    #[test]
    fn parses_lines_and_rejects_mismatched_lengths() {
        let samples = parse("# comment\n\n這個\tㄓㄜˋ ㄍㄜ˙\n").unwrap();
        assert_eq!(samples.len(), 1);
        assert_eq!(samples[0].line, 3);
        assert_eq!(samples[0].text, "這個");
        assert!(parse("這個\tㄓㄜˋ\n").unwrap_err().contains("line 1"));
        assert!(parse("這個 ㄓㄜˋ ㄍㄜ˙\n").is_err());
        assert!(parse("這\tㄓㄜ4\n").is_err());
    }

    #[test]
    fn keys_follow_the_standard_layout() {
        let typed = |reading: &str| keys(&reading.parse().unwrap());
        assert_eq!(
            typed("ㄓㄜˋ"),
            [Key::Char('5'), Key::Char('k'), Key::Char('4')]
        );
        assert_eq!(
            typed("ㄍㄜ˙"),
            [Key::Char('e'), Key::Char('k'), Key::Char('7')]
        );
        assert_eq!(
            typed("ㄒㄧㄣ"),
            [Key::Char('v'), Key::Char('u'), Key::Char('p'), Key::Space]
        );
        assert_eq!(typed("ㄦˊ"), [Key::Char('-'), Key::Char('6')]);
    }

    #[test]
    fn finds_readings_the_dictionary_does_not_list() {
        let dictionary = dictionary();
        let sample = |line: &str| parse(line).unwrap().remove(0);
        assert!(unlisted_readings(&dictionary, &sample("這個\tㄓㄜˋ ㄍㄜ˙")).is_empty());
        assert_eq!(
            unlisted_readings(&dictionary, &sample("你好\tㄋㄧˇ ㄏㄠˋ")),
            [1]
        );
    }

    #[test]
    fn scores_conversions_and_times_every_key() {
        let dictionary = dictionary();
        let samples = parse("這個\tㄓㄜˋ ㄍㄜ˙\n你號\tㄋㄧˇ ㄏㄠˋ\n好\tㄏㄠˋ\n").unwrap();
        let report = run(&dictionary, &samples);
        assert_eq!((report.sentences, report.exact), (3, 2));
        assert_eq!((report.chars, report.char_errors), (5, 1));
        assert_eq!(
            report.misses,
            [Miss {
                line: 3,
                expected: "好".into(),
                got: "號".into()
            }]
        );
        // Each sentence's keys, then ↓ Esc Enter.
        assert_eq!(report.latencies.len(), 6 + 6 + 3 + 3 * 3);
        assert_eq!(run_long(&dictionary, &samples, 2).len(), 15 + 2);
    }

    #[test]
    fn parses_mixed_lines() {
        let samples = parse_mixed("# comment\nmixed\t{你好|ㄋㄧˇ ㄏㄠˇ} ok Hi\n").unwrap();
        let sample = &samples[0];
        assert_eq!(
            (sample.line, sample.category.as_str(), sample.text.as_str()),
            (2, "mixed", "你好 ok Hi")
        );
        let typed: String = sample
            .keys
            .iter()
            .map(|event| match event.key {
                Key::Char(c) => c,
                _ => ' ',
            })
            .collect();
        assert_eq!(typed, "su3cl3 ok Hi");
        assert_eq!(
            sample.keys[10],
            KeyEvent::press(Key::Char('H')).with_modifiers(Modifiers::SHIFT)
        );
        assert_eq!(sample.keys[11], KeyEvent::press(Key::Char('i')));
        assert_eq!(sample.chinese.len(), 1);
        assert_eq!(
            (sample.chinese[0].line, sample.chinese[0].text.as_str()),
            (2, "你好")
        );
        let punctuation = parse_mixed("mixed\tOK，「{好|ㄏㄠˇ}」、\n").unwrap();
        assert_eq!(punctuation[0].text, "OK，「好」、");
        let press = |c| KeyEvent::press(Key::Char(c));
        assert_eq!(
            punctuation[0].keys[2..],
            [
                press('<').with_modifiers(Modifiers::SHIFT),
                press('['),
                press('c'),
                press('l'),
                press('3'),
                press(']'),
                press('\''),
            ]
        );
        assert!(parse_mixed("hello\n").is_err());
        assert!(parse_mixed("mixed\t{你}\n").is_err());
        assert!(
            parse_mixed("\nmixed\t{你好|ㄋㄧˇ}\n")
                .unwrap_err()
                .contains("line 2")
        );
    }

    #[test]
    fn scores_mixed_input_by_category() {
        let dictionary = dictionary();
        let samples =
            parse_mixed("english\thello world\nmixed\t{你好|ㄋㄧˇ ㄏㄠˇ}ok\nmixed\t{好|ㄏㄠˋ}\n")
                .unwrap();
        let report = run_mixed(&dictionary, None, &samples);
        assert_eq!(
            report.tally("english"),
            Some(Tally {
                sentences: 1,
                exact: 1,
                chars: 11,
                char_errors: 0
            })
        );
        assert_eq!(
            report.tally("mixed"),
            Some(Tally {
                sentences: 2,
                exact: 1,
                chars: 5,
                char_errors: 1
            })
        );
        assert_eq!(
            report.misses,
            [Miss {
                line: 3,
                expected: "好".into(),
                got: "號".into()
            }]
        );
        assert_eq!(report.tally("number"), None);
    }

    #[test]
    fn edit_distance_counts_characters() {
        assert_eq!(edit_distance("你好", "你好"), 0);
        assert_eq!(edit_distance("你好", "妳好"), 1);
        assert_eq!(edit_distance("這個", "這"), 1);
        assert_eq!(edit_distance("", "ㄓㄜˋ"), 3);
    }

    #[test]
    fn percentiles_use_the_nearest_rank() {
        let latencies = Latencies((1..=100).map(Duration::from_micros).collect());
        assert_eq!(latencies.percentile(50.0), Duration::from_micros(50));
        assert_eq!(latencies.percentile(99.0), Duration::from_micros(99));
        assert_eq!(latencies.max(), Duration::from_micros(100));
        assert_eq!(Latencies::default().percentile(99.0), Duration::ZERO);
    }
}
