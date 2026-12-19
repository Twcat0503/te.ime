//! Syllables to text: the best-scoring segmentation of a reading into dictionary words
//! (docs/adr/0011-dictionary-format-and-conversion.md), weighing the word before each word when
//! the dictionary has word pairs (docs/adr/0031-word-bigram.md).

use std::cmp::Ordering;
use std::ops::Range;

use crate::dict::{Before, Context, Dictionary, START_TEXT, WordId};
use crate::user_dict::{ENGLISH_CONTEXT, START_CONTEXT, UserWords};
use crate::zhuyin::Syllable;

/// `len` syllables starting at syllable `start`, shown as `text`. `known` is false for a
/// syllable the dictionary has no word for; its text is the Zhuyin itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Phrase {
    pub start: usize,
    pub len: usize,
    pub text: String,
    pub known: bool,
}

#[derive(Debug, Clone, Copy)]
struct Best<'a> {
    score: f64,
    pieces: usize,
    start: usize,
    text: Option<&'a str>,
}

impl Best<'_> {
    /// Higher score wins; on a tie, fewer pieces.
    fn beats(&self, other: &Best<'_>) -> bool {
        match self.score.total_cmp(&other.score) {
            Ordering::Greater => true,
            Ordering::Equal => self.pieces < other.pieces,
            Ordering::Less => false,
        }
    }
}

/// A phrase the conversion has to keep: `len` syllables starting at syllable `start`, shown
/// as `text` (a candidate the user chose).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fixed<'a> {
    pub start: usize,
    pub len: usize,
    pub text: &'a str,
}

/// Splits `reading` (syllable codes) into the phrases with the highest total score, each the
/// most frequent word of its reading. Covers every syllable; empty input gives no phrases.
pub fn convert(dict: &Dictionary, reading: &[u16]) -> Vec<Phrase> {
    convert_with(dict, reading, &[])
}

/// Like [`convert`], but every phrase in `fixed` is kept as given and no other phrase crosses
/// it. Fixed phrases that are empty, out of range or overlap an earlier one are ignored.
pub fn convert_with<'a>(dict: &'a Dictionary, reading: &[u16], fixed: &[Fixed<'a>]) -> Vec<Phrase> {
    convert_with_user(dict, None, reading, fixed)
}

/// How much a user word scores above the best the dictionary does for the same syllables.
const USER_WORD_BONUS: f64 = 0.5;
/// The same for a data pack phrase: less, so a word the user chose inside it still wins.
const PACK_WORD_BONUS: f64 = 0.25;

/// Like [`convert_with`], with the user's words first: a stretch of syllables that has user words
/// is their most recent one, scored a little above the dictionary's best for that stretch, so
/// it wins wherever the segmentation has a boundary on both of its ends and changes nothing
/// across them (docs/adr/0025-user-dictionary-and-learning.md). A stretch the dictionary has no
/// word for may be a data pack phrase, scored the same way with a smaller bonus
/// (docs/adr/0027-plugin-descriptor-and-data-packs.md).
pub fn convert_with_user<'a>(
    dict: &'a Dictionary,
    user: Option<&'a UserWords>,
    reading: &[u16],
    fixed: &[Fixed<'a>],
) -> Vec<Phrase> {
    convert_with_neighbours(dict, user, reading, fixed, Neighbours::default())
}

/// What is right outside the syllables being converted, other than the edges of the
/// composition.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Neighbours {
    /// A number comes right before the first syllable.
    pub number_before: bool,
    /// A number comes right after the last syllable.
    pub number_after: bool,
    /// English comes right before the first syllable, and no number.
    pub english_before: bool,
}

/// Like [`convert_with_user`], with a number right before the first syllable as the word before
/// the first word, and one right after the last syllable as the word after the last word, when
/// the dictionary counts numbers (docs/adr/0045-number-word-pairs.md). After English the
/// user's words in context are those learned after English
/// (docs/adr/0046-learned-words-after-english.md).
pub fn convert_with_neighbours<'a>(
    dict: &'a Dictionary,
    user: Option<&'a UserWords>,
    reading: &[u16],
    fixed: &[Fixed<'a>],
    neighbours: Neighbours,
) -> Vec<Phrase> {
    let owner = owners(reading.len(), fixed);
    let user = user.filter(|u| !u.is_empty());
    let longest = longest(dict, user);
    if dict.has_pairs() || user.is_some_and(UserWords::has_context_overrides) {
        convert_in_context(dict, user, reading, &owner, longest, neighbours)
    } else {
        convert_by_counts(dict, user, reading, &owner, longest)
    }
}

/// `owner[i]`: the fixed phrase that syllable i belongs to.
fn owners<'a>(syllables: usize, fixed: &[Fixed<'a>]) -> Vec<Option<Fixed<'a>>> {
    let mut owner: Vec<Option<Fixed<'a>>> = vec![None; syllables];
    for phrase in fixed {
        let end = phrase.start.saturating_add(phrase.len);
        if phrase.len == 0
            || end > syllables
            || owner[phrase.start..end].iter().any(Option::is_some)
        {
            continue;
        }
        owner[phrase.start..end].fill(Some(*phrase));
    }
    owner
}

/// Syllables of the longest word either dictionary has.
fn longest(dict: &Dictionary, user: Option<&UserWords>) -> usize {
    dict.max_syllables()
        .max(user.map_or(0, UserWords::max_syllables))
        .max(1)
}

/// [`convert_with_user`] for a dictionary without word pairs: every stretch's most frequent
/// word, the path with the highest total.
fn convert_by_counts<'a>(
    dict: &'a Dictionary,
    user: Option<&'a UserWords>,
    reading: &[u16],
    owner: &[Option<Fixed<'a>>],
    longest: usize,
) -> Vec<Phrase> {
    // best[i]: the best way to cover reading[..i].
    let mut best: Vec<Option<Best<'a>>> = vec![None; reading.len() + 1];
    best[0] = Some(Best {
        score: 0.0,
        pieces: 0,
        start: 0,
        text: None,
    });
    for end in 1..=reading.len() {
        if let Some(phrase) = owner[end - 1] {
            // Only the whole fixed phrase may end inside it, and only at its end. Every path
            // contains it, so its score does not change which path wins.
            if phrase.start + phrase.len == end
                && let Some(before) = best[phrase.start]
            {
                best[end] = Some(Best {
                    score: before.score,
                    pieces: before.pieces + 1,
                    start: phrase.start,
                    text: Some(phrase.text),
                });
            }
            continue;
        }
        for start in end.saturating_sub(longest)..end {
            if owner[start..end].iter().any(Option::is_some) {
                continue;
            }
            let Some(before) = best[start] else {
                continue;
            };
            let span = &reading[start..end];
            let user_word = user.and_then(|u| u.active_word(span));
            let pack_word = || user.and_then(|u| u.pack_lookup(span).first());
            let (score, text) = match (user_word, dict.lookup(span).next()) {
                (Some((word, factor)), _) => (
                    dictionary_best(dict, span) + USER_WORD_BONUS * factor,
                    Some(word.text.as_str()),
                ),
                (None, Some(entry)) => (dict.score(entry.count), Some(entry.text)),
                (None, None) => match pack_word() {
                    Some(text) => (
                        dictionary_best(dict, span) + PACK_WORD_BONUS,
                        Some(text.as_str()),
                    ),
                    None if end - start == 1 => (dict.unknown_score(), None),
                    None => continue,
                },
            };
            let candidate = Best {
                score: before.score + score,
                pieces: before.pieces + 1,
                start,
                text,
            };
            if best[end].is_none_or(|current| candidate.beats(&current)) {
                best[end] = Some(candidate);
            }
        }
    }
    let mut phrases = Vec::new();
    let mut end = reading.len();
    while end > 0 {
        let Some(piece) = best[end] else {
            break;
        };
        let text = match piece.text {
            Some(text) => text.to_owned(),
            None => Syllable::from_code(reading[piece.start])
                .map(|s| s.to_string())
                .unwrap_or_default(),
        };
        phrases.push(Phrase {
            start: piece.start,
            len: end - piece.start,
            text,
            known: piece.text.is_some(),
        });
        end = piece.start;
    }
    phrases.reverse();
    phrases
}

/// Score of the best segmentation of `reading` with the dictionary alone.
fn dictionary_best(dict: &Dictionary, reading: &[u16]) -> f64 {
    let longest = dict.max_syllables().max(1);
    let mut best = vec![f64::NEG_INFINITY; reading.len() + 1];
    best[0] = 0.0;
    for end in 1..=reading.len() {
        for start in end.saturating_sub(longest)..end {
            let score = match dict.lookup(&reading[start..end]).next() {
                Some(entry) => dict.score(entry.count),
                None if end - start == 1 => dict.unknown_score(),
                None => continue,
            };
            best[end] = best[end].max(best[start] + score);
        }
    }
    best[reading.len()]
}

const LOCAL_BEAM: usize = 4;
const MAX_LOCAL_SPAN: usize = crate::user_dict::MAX_SYLLABLES;

fn push_beam(
    beam: &mut [(Option<Context>, f64); LOCAL_BEAM],
    len: &mut usize,
    next: Option<Context>,
    score: f64,
) {
    let key = next.as_ref().map(Context::key);
    for (existing, best) in &mut beam[..*len] {
        if existing.as_ref().map(Context::key) == key {
            *best = (*best).max(score);
            return;
        }
    }
    if *len < LOCAL_BEAM {
        beam[*len] = (next, score);
        *len += 1;
        return;
    }
    if let Some((min_i, &(_, min_score))) = beam
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| a.1.total_cmp(&b.1))
        && score > min_score
    {
        beam[min_i] = (next, score);
    }
}

/// Score of the best segmentation of `span` in `dict` starting after `before_ctx`, weighing
/// word pairs with stack-only storage so multi-syllable user/pack phrases and context
/// overrides beat splits on the same syllables without hurting typing latency.
fn dictionary_best_in_context(
    dict: &Dictionary,
    before_ctx: Option<&Context>,
    span: &[u16],
) -> f64 {
    if !dict.has_pairs() || span.len() > MAX_LOCAL_SPAN {
        return dictionary_best(dict, span);
    }
    if span.is_empty() {
        return 0.0;
    }
    if span.len() == 1 {
        let mut best = f64::NEG_INFINITY;
        for entry in dict.lookup(span).take(WORDS_PER_READING) {
            let base = dict.score(entry.count);
            let score = match (before_ctx, entry.word) {
                (Some(ctx), Some(word)) => dict.pair_score(ctx, dict.paired(word), base),
                _ => base,
            };
            best = best.max(score);
        }
        return if best.is_finite() {
            best
        } else {
            dict.unknown_score()
        };
    }
    let longest = dict.max_syllables().max(1);
    let mut beams: [[(Option<Context>, f64); LOCAL_BEAM]; MAX_LOCAL_SPAN + 1] =
        [[(None, f64::NEG_INFINITY); LOCAL_BEAM]; MAX_LOCAL_SPAN + 1];
    let mut lens = [0usize; MAX_LOCAL_SPAN + 1];
    beams[0][0] = (before_ctx.copied(), 0.0);
    lens[0] = 1;
    for end in 1..=span.len() {
        let mut out_beam = [(None, f64::NEG_INFINITY); LOCAL_BEAM];
        let mut out_len = 0usize;
        for start in end.saturating_sub(longest)..end {
            let prev_len = lens[start];
            if prev_len == 0 {
                continue;
            }
            let sub = &span[start..end];
            let take_n = if start == 0 && end == span.len() {
                WORDS_PER_READING
            } else {
                LOCAL_BEAM
            };
            let mut any_entry = false;
            for entry in dict.lookup(sub).take(take_n) {
                any_entry = true;
                let base = dict.score(entry.count);
                let paired = entry.word.map(|w| dict.paired(w));
                let next_ctx = entry.word.and_then(|w| dict.context(Before::Word(w)));
                let mut best_edge = f64::NEG_INFINITY;
                for (prev_ctx, prev_score) in &beams[start][..prev_len] {
                    let edge = match (prev_ctx.as_ref(), paired) {
                        (Some(ctx), Some(word)) => dict.pair_score(ctx, word, base),
                        _ => base,
                    };
                    best_edge = best_edge.max(*prev_score + edge);
                }
                if best_edge.is_finite() {
                    push_beam(&mut out_beam, &mut out_len, next_ctx, best_edge);
                }
            }
            if !any_entry && end - start == 1 {
                let mut best_prev = f64::NEG_INFINITY;
                for (_, prev_score) in &beams[start][..prev_len] {
                    best_prev = best_prev.max(*prev_score);
                }
                if best_prev.is_finite() {
                    push_beam(
                        &mut out_beam,
                        &mut out_len,
                        None,
                        best_prev + dict.unknown_score(),
                    );
                }
            }
        }
        beams[end] = out_beam;
        lens[end] = out_len;
    }
    beams[span.len()][..lens[span.len()]]
        .iter()
        .map(|(_, score)| *score)
        .fold(f64::NEG_INFINITY, f64::max)
}

/// Most frequent words of each reading that the conversion with word pairs weighs
/// (docs/adr/0031-word-bigram.md decision 1).
const WORDS_PER_READING: usize = 16;

/// A word the conversion with word pairs may use, and the best way to end with it.
struct Node<'a> {
    start: usize,
    end: usize,
    /// `None` for a syllable the dictionary has no word for.
    text: Option<&'a str>,
    /// Score after a word without counts.
    base: f64,
    /// When set, this context-override node is only valid after `START_TEXT` (`"<s>"` at start
    /// `0`) or after a predecessor node whose `text` matches it.
    only_after: Option<&'a str>,
    /// For a dictionary word, the word its pairs are counted as; other words score `base`
    /// after any word.
    word: Option<WordId>,
    /// What the next word sees before it; `None` scores it `base`.
    next: Option<Context>,
    score: f64,
    pieces: usize,
    back: Option<usize>,
}

impl<'a> Node<'a> {
    fn new(
        span: Range<usize>,
        text: Option<&'a str>,
        base: f64,
        word: Option<WordId>,
        next: Option<Context>,
    ) -> Self {
        Self {
            start: span.start,
            end: span.end,
            text,
            base,
            only_after: None,
            word,
            next,
            score: f64::NEG_INFINITY,
            pieces: usize::MAX,
            back: None,
        }
    }

    fn with_only_after(mut self, prev: &'a str) -> Self {
        self.only_after = Some(prev);
        self
    }
}

/// Higher score wins; on a tie, fewer pieces.
fn beats(score: f64, pieces: usize, than: (f64, usize)) -> bool {
    match score.total_cmp(&than.0) {
        Ordering::Greater => true,
        Ordering::Equal => pieces < than.1,
        Ordering::Less => false,
    }
}

/// [`convert_with_user`] for a dictionary with word pairs: the best path through every
/// reading's most frequent words, each scored after the word before it. Words the user chose,
/// user words and data pack phrases score as without pairs (using contextual path comparison
/// for multi-syllable phrases and context overrides) and are the word before the next one: as
/// their dictionary word, or as the start when the dictionary lacks them
/// (docs/adr/0031-word-bigram.md decision 4, docs/adr/0033-context-override-and-decay-learning.md).
fn convert_in_context<'a>(
    dict: &'a Dictionary,
    user: Option<&'a UserWords>,
    reading: &[u16],
    owner: &[Option<Fixed<'a>>],
    longest: usize,
    neighbours: Neighbours,
) -> Vec<Phrase> {
    let start = dict.context(Before::Start);
    // What the first word sees before it: a number when there is one and the dictionary counts
    // them; the start otherwise.
    let start_context = neighbours
        .number_before
        .then(|| dict.context(Before::Number))
        .flatten()
        .or(start);
    // The word before the first one for the user's words in context.
    let start_text = if neighbours.english_before && !neighbours.number_before {
        ENGLISH_CONTEXT
    } else {
        START_CONTEXT
    };
    let context_of = |text: &str| match dict.word_of(text) {
        Some(word) => dict.context(Before::Word(word)),
        None => start,
    };
    let mut nodes: Vec<Node<'a>> = Vec::new();
    // ending[i]: the nodes that end at syllable i; nodes are added in order of their end.
    let mut ending: Vec<Range<usize>> = vec![0..0; reading.len() + 1];
    let mut best_ctx_at: Vec<Option<Context>> = vec![None; reading.len() + 1];
    best_ctx_at[0] = start_context;
    for end in 1..=reading.len() {
        let first = nodes.len();
        let min_start = end.saturating_sub(longest);
        let mut overridden: Option<Vec<Vec<&'a str>>> = None;
        if let Some(phrase) = owner[end - 1] {
            if phrase.start + phrase.len == end {
                let span = phrase.start..end;
                nodes.push(Node::new(
                    span,
                    Some(phrase.text),
                    0.0,
                    None,
                    context_of(phrase.text),
                ));
            }
        } else {
            for start in min_start..end {
                if owner[start..end].iter().any(Option::is_some) {
                    continue;
                }
                let span = &reading[start..end];
                if let Some(user) = user
                    && let Some(contexts) = user.context_map(span)
                {
                    for (prev, list) in contexts {
                        if let Some((word, factor)) = list
                            .iter()
                            .find_map(|w| user.decay_factor(w).map(|f| (w, f)))
                        {
                            let list_by_start =
                                overridden.get_or_insert_with(|| vec![Vec::new(); end - min_start]);
                            list_by_start[start - min_start].push(prev.as_ref());
                            let req_ctx = if [START_TEXT, START_CONTEXT, ENGLISH_CONTEXT]
                                .contains(&prev.as_ref())
                            {
                                start_context
                            } else {
                                context_of(prev.as_ref())
                            };
                            let base = dictionary_best_in_context(dict, req_ctx.as_ref(), span)
                                + USER_WORD_BONUS * factor;
                            let next = context_of(&word.text);
                            nodes.push(
                                Node::new(start..end, Some(&word.text), base, None, next)
                                    .with_only_after(prev.as_ref()),
                            );
                        }
                    }
                }
                if let Some((word, factor)) = user.and_then(|u| u.active_word(span)) {
                    let bonus = USER_WORD_BONUS * factor;
                    let base = if span.len() >= 2 {
                        dictionary_best_in_context(dict, best_ctx_at[start].as_ref(), span) + bonus
                    } else {
                        dictionary_best(dict, span) + bonus
                    };
                    nodes.push(Node::new(
                        start..end,
                        Some(&word.text),
                        base,
                        None,
                        context_of(&word.text),
                    ));
                    continue;
                }
                let before = nodes.len();
                for entry in dict.lookup(span).take(WORDS_PER_READING) {
                    let word = entry.word.map(|word| dict.paired(word));
                    let next = entry.word.and_then(|word| dict.context(Before::Word(word)));
                    let base = dict.score(entry.count);
                    nodes.push(Node::new(start..end, Some(entry.text), base, word, next));
                }
                if nodes.len() > before {
                    continue;
                }
                match user.and_then(|u| u.pack_lookup(span).first()) {
                    Some(text) => {
                        let base = if span.len() >= 2 {
                            dictionary_best_in_context(dict, best_ctx_at[start].as_ref(), span)
                                + PACK_WORD_BONUS
                        } else {
                            dictionary_best(dict, span) + PACK_WORD_BONUS
                        };
                        nodes.push(Node::new(
                            start..end,
                            Some(text),
                            base,
                            None,
                            context_of(text),
                        ));
                    }
                    None if end - start == 1 => {
                        nodes.push(Node::new(
                            start..end,
                            None,
                            dict.unknown_score(),
                            None,
                            None,
                        ));
                    }
                    None => {}
                }
            }
        }
        ending[end] = first..nodes.len();
        // Every node that ends where these start is already scored.
        let mut best_end: Option<(f64, usize, Option<Context>)> = None;
        for i in first..nodes.len() {
            let (start, base, only_after, word) = (
                nodes[i].start,
                nodes[i].base,
                nodes[i].only_after,
                nodes[i].word,
            );
            let blocked: &[&str] = if only_after.is_none() {
                overridden
                    .as_ref()
                    .map_or(&[], |list| list[start - min_start].as_slice())
            } else {
                &[]
            };
            let after = |context: Option<&Context>| match (context, word) {
                (Some(context), Some(word)) => dict.pair_score(context, word, base),
                _ => base,
            };
            let mut best: (f64, usize, Option<usize>) = (f64::NEG_INFINITY, usize::MAX, None);
            if start == 0 {
                let allowed = match only_after {
                    Some(req) => req == start_text,
                    None => !blocked.contains(&start_text),
                };
                if allowed {
                    best = (after(start_context.as_ref()), 1, None);
                }
            } else {
                for j in ending[start].clone() {
                    let before = &nodes[j];
                    if !before.score.is_finite() {
                        continue;
                    }
                    if let Some(req) = only_after {
                        if before.text != Some(req) {
                            continue;
                        }
                    } else if !blocked.is_empty()
                        && before.text.is_some_and(|text| blocked.contains(&text))
                    {
                        continue;
                    }
                    let score = before.score + after(before.next.as_ref());
                    if best.2.is_none() || beats(score, before.pieces + 1, (best.0, best.1)) {
                        best = (score, before.pieces + 1, Some(j));
                    }
                }
            }
            let node = &mut nodes[i];
            (node.score, node.pieces, node.back) = best;
            if node.score.is_finite()
                && best_end.is_none_or(|(b_score, b_pieces, _)| {
                    beats(node.score, node.pieces, (b_score, b_pieces))
                })
            {
                best_end = Some((node.score, node.pieces, node.next));
            }
        }
        best_ctx_at[end] = best_end.and_then(|(_, _, ctx)| ctx);
    }

    let finish = |node: &Node<'_>| {
        if neighbours.number_after {
            node.score + dict.number_after(node.next.as_ref())
        } else {
            node.score
        }
    };
    let mut last: Option<(usize, f64)> = None;
    for i in ending[reading.len()].clone() {
        let node = &nodes[i];
        let score = finish(node);
        if score.is_finite()
            && last.is_none_or(|(l, l_score)| beats(score, node.pieces, (l_score, nodes[l].pieces)))
        {
            last = Some((i, score));
        }
    }
    let mut last = last.map(|(i, _)| i);
    let mut phrases = Vec::new();
    while let Some(i) = last {
        let node = &nodes[i];
        let text = match node.text {
            Some(text) => text.to_owned(),
            None => Syllable::from_code(reading[node.start])
                .map(|s| s.to_string())
                .unwrap_or_default(),
        };
        phrases.push(Phrase {
            start: node.start,
            len: node.end - node.start,
            text,
            known: node.text.is_some(),
        });
        last = node.back;
    }
    phrases.reverse();
    phrases
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dict::Builder;

    fn dictionary(source: &str) -> Dictionary {
        let mut builder = Builder::new();
        builder.add_source(source).unwrap();
        Dictionary::from_bytes(builder.build().unwrap()).unwrap()
    }

    fn codes(reading: &str) -> Vec<u16> {
        reading
            .split(' ')
            .map(|s| s.parse::<Syllable>().unwrap().code().unwrap())
            .collect()
    }

    fn text(dict: &Dictionary, reading: &str) -> Vec<String> {
        convert(dict, &codes(reading))
            .into_iter()
            .map(|p| p.text)
            .collect()
    }

    const SOURCE: &str = "\
書\tㄕㄨ\t60
輸\tㄕㄨ\t20
入\tㄖㄨˋ\t30
輸入\tㄕㄨ ㄖㄨˋ\t40
法\tㄈㄚˇ\t50
輸入法\tㄕㄨ ㄖㄨˋ ㄈㄚˇ\t30
";

    #[test]
    fn picks_the_best_segmentation() {
        let dict = dictionary(SOURCE);
        assert_eq!(text(&dict, "ㄕㄨ"), ["書"]);
        assert_eq!(text(&dict, "ㄕㄨ ㄖㄨˋ"), ["輸入"]);
        assert_eq!(text(&dict, "ㄕㄨ ㄖㄨˋ ㄈㄚˇ"), ["輸入法"]);
        assert_eq!(text(&dict, "ㄖㄨˋ ㄕㄨ"), ["入", "書"]);
    }

    #[test]
    fn reports_spans() {
        let dict = dictionary(SOURCE);
        let phrases = convert(&dict, &codes("ㄈㄚˇ ㄕㄨ ㄖㄨˋ"));
        let spans: Vec<(usize, usize, bool)> =
            phrases.iter().map(|p| (p.start, p.len, p.known)).collect();
        assert_eq!(spans, [(0, 1, true), (1, 2, true)]);
    }

    #[test]
    fn rare_words_lose_to_frequent_characters() {
        let dict = dictionary("書\tㄕㄨ\t60\n入\tㄖㄨˋ\t30\n輸入\tㄕㄨ ㄖㄨˋ\t0\n");
        assert_eq!(text(&dict, "ㄕㄨ ㄖㄨˋ"), ["書", "入"]);
    }

    #[test]
    fn unknown_syllables_stay_zhuyin() {
        let dict = dictionary(SOURCE);
        let phrases = convert(&dict, &codes("ㄕㄨ ㄓㄨㄥ ㄍㄜ˙"));
        let shown: Vec<(&str, bool)> = phrases.iter().map(|p| (p.text.as_str(), p.known)).collect();
        assert_eq!(shown, [("書", true), ("ㄓㄨㄥ", false), ("ㄍㄜ˙", false)]);
    }

    #[test]
    fn ties_prefer_fewer_pieces() {
        let best = |score, pieces| Best {
            score,
            pieces,
            start: 0,
            text: None,
        };
        assert!(best(-2.0, 1).beats(&best(-2.0, 2)));
        assert!(!best(-2.0, 2).beats(&best(-2.0, 1)));
        assert!(!best(-2.0, 1).beats(&best(-2.0, 1)));
        assert!(best(-1.0, 3).beats(&best(-2.0, 1)));
    }

    fn text_with(dict: &Dictionary, reading: &str, fixed: &[Fixed<'_>]) -> Vec<String> {
        convert_with(dict, &codes(reading), fixed)
            .into_iter()
            .map(|p| p.text)
            .collect()
    }

    #[test]
    fn fixed_phrases_are_kept_and_never_crossed() {
        let dict = dictionary(SOURCE);
        let fixed = |start, len, text| Fixed { start, len, text };
        // 輸 is fixed, so 輸入法 and 輸入 cannot be used; 入 and 法 still convert.
        assert_eq!(
            text_with(&dict, "ㄕㄨ ㄖㄨˋ ㄈㄚˇ", &[fixed(0, 1, "輸")]),
            ["輸", "入", "法"]
        );
        assert_eq!(
            text_with(&dict, "ㄕㄨ ㄖㄨˋ ㄈㄚˇ", &[fixed(2, 1, "發")]),
            ["輸入", "發"]
        );
        // A fixed text does not have to be the most frequent one, or in the dictionary.
        assert_eq!(text_with(&dict, "ㄕㄨ", &[fixed(0, 1, "疏")]), ["疏"]);
        let phrases = convert_with(&dict, &codes("ㄕㄨ ㄖㄨˋ"), &[fixed(0, 2, "輸入")]);
        let spans: Vec<(usize, usize, bool)> =
            phrases.iter().map(|p| (p.start, p.len, p.known)).collect();
        assert_eq!(spans, [(0, 2, true)]);
    }

    #[test]
    fn invalid_fixed_phrases_are_ignored() {
        let dict = dictionary(SOURCE);
        let fixed = |start, len, text| Fixed { start, len, text };
        for bad in [
            fixed(0, 0, "x"),
            fixed(2, 2, "x"),
            fixed(usize::MAX, 2, "x"),
        ] {
            assert_eq!(text_with(&dict, "ㄕㄨ ㄖㄨˋ ㄈㄚˇ", &[bad]), ["輸入法"]);
        }
        assert_eq!(
            text_with(
                &dict,
                "ㄕㄨ ㄖㄨˋ ㄈㄚˇ",
                &[fixed(0, 2, "樹入"), fixed(1, 1, "如")]
            ),
            ["樹入", "法"]
        );
    }

    #[test]
    fn empty_input_and_empty_dictionary() {
        let dict = dictionary(SOURCE);
        assert!(convert(&dict, &[]).is_empty());
        let empty = dictionary("");
        assert_eq!(text(&empty, "ㄕㄨ ㄖㄨˋ"), ["ㄕㄨ", "ㄖㄨˋ"]);
    }

    fn with_pairs(source: &str, pairs: &str) -> Dictionary {
        let mut builder = Builder::new();
        builder.add_source(source).unwrap();
        builder.add_pairs(pairs).unwrap();
        Dictionary::from_bytes(builder.build().unwrap()).unwrap()
    }

    /// Every sequence of up to `max` of these syllables.
    fn every_reading(syllables: &[&str], max: usize) -> Vec<Vec<u16>> {
        let codes: Vec<u16> = syllables.iter().map(|s| codes(s)[0]).collect();
        let mut all: Vec<Vec<u16>> = vec![Vec::new()];
        let mut last: Vec<Vec<u16>> = vec![Vec::new()];
        for _ in 0..max {
            last = last
                .iter()
                .flat_map(|reading| {
                    codes.iter().map(move |&code| {
                        let mut longer = reading.clone();
                        longer.push(code);
                        longer
                    })
                })
                .collect();
            all.extend(last.iter().cloned());
        }
        all
    }

    /// Where no word has counts as the word before, the conversion with pairs is the one
    /// without, ties and all: with user words, data pack phrases and fixed phrases too.
    #[test]
    fn context_agrees_with_counts_where_no_pair_applies() {
        let dict = with_pairs(
            &format!("{SOURCE}甲\tㄐㄧㄚˇ\t1\n"),
            "甲\t*\t2\t1\n甲\t甲\t1\n",
        );
        assert!(dict.has_pairs());
        let user = crate::UserDictionary::new();
        user.learn(&codes("ㄖㄨˋ ㄈㄚˇ"), "入髮");
        user.learn(&codes("ㄕㄨ"), "輸");
        user.load_pack("髮梳\tㄈㄚˇ ㄕㄨ\n").unwrap();
        let words = user.words();
        let fixed = |start, text| Fixed {
            start,
            len: 1,
            text,
        };
        let readings = every_reading(&["ㄕㄨ", "ㄖㄨˋ", "ㄈㄚˇ", "ㄓㄨㄥ"], 5);
        for reading in &readings {
            for user in [None, Some(&*words)] {
                for fixed in [vec![], vec![fixed(0, "疏")], vec![fixed(1, "入")]] {
                    let owner = owners(reading.len(), &fixed);
                    let longest = longest(&dict, user);
                    assert_eq!(
                        convert_in_context(
                            &dict,
                            user,
                            reading,
                            &owner,
                            longest,
                            Neighbours::default()
                        ),
                        convert_by_counts(&dict, user, reading, &owner, longest),
                        "{reading:?} {fixed:?} {}",
                        user.is_some()
                    );
                }
            }
        }
    }

    const CONTEXT_SOURCE: &str = "\
代\tㄉㄞˋ\t60
帶\tㄉㄞˋ\t30
散\tㄙㄢˇ\t40
傘\tㄙㄢˇ\t10
雨\tㄩˇ\t20
雨傘\tㄩˇ ㄙㄢˇ\t3
";

    fn text_in_context(dict: &Dictionary, reading: &str, fixed: &[Fixed<'_>]) -> Vec<String> {
        convert_with(dict, &codes(reading), fixed)
            .into_iter()
            .map(|p| p.text)
            .collect()
    }

    #[test]
    fn the_word_before_chooses() {
        let pairs = "<s>\t*\t4\t2\n<s>\t帶\t3\n帶\t*\t6\t2\n帶\t傘\t5\n雨\t*\t1\t1\n";
        let dict = with_pairs(CONTEXT_SOURCE, pairs);
        let plain = dictionary(CONTEXT_SOURCE);
        assert_eq!(text(&plain, "ㄉㄞˋ ㄙㄢˇ"), ["代", "散"]);
        assert_eq!(text(&dict, "ㄉㄞˋ ㄙㄢˇ"), ["帶", "傘"]);
        // The start of the composition is a word before too
        assert_eq!(text(&plain, "ㄉㄞˋ"), ["代"]);
        assert_eq!(text(&dict, "ㄉㄞˋ"), ["帶"]);
        // A word with counts but no pair with the next one makes it less likely, so the longer
        // word wins here
        assert_eq!(text(&plain, "ㄩˇ ㄙㄢˇ"), ["雨", "散"]);
        assert_eq!(text(&dict, "ㄩˇ ㄙㄢˇ"), ["雨傘"]);
        let phrases = convert(&dict, &codes("ㄉㄞˋ ㄓㄨㄥ ㄙㄢˇ"));
        let shown: Vec<(&str, usize, bool)> = phrases
            .iter()
            .map(|p| (p.text.as_str(), p.start, p.known))
            .collect();
        assert_eq!(
            shown,
            [("帶", 0, true), ("ㄓㄨㄥ", 1, false), ("散", 2, true)]
        );
    }

    #[test]
    fn fixed_words_are_the_word_before() {
        let pairs = "<s>\t*\t4\t1\n<s>\t代\t3\n帶\t*\t6\t2\n帶\t傘\t5\n";
        let dict = with_pairs(CONTEXT_SOURCE, pairs);
        let fixed = |start, text| Fixed {
            start,
            len: 1,
            text,
        };
        assert_eq!(text(&dict, "ㄉㄞˋ ㄙㄢˇ"), ["代", "散"]);
        assert_eq!(
            text_in_context(&dict, "ㄉㄞˋ ㄙㄢˇ", &[fixed(0, "帶")]),
            ["帶", "傘"]
        );
        // A fixed word the dictionary lacks is followed as the start is, one without counts as
        // a word without counts
        let start = with_pairs(CONTEXT_SOURCE, "<s>\t*\t4\t1\n<s>\t帶\t3\n");
        assert_eq!(
            text_in_context(&start, "ㄉㄞˋ ㄉㄞˋ", &[fixed(0, "岱")]),
            ["岱", "帶"]
        );
        assert_eq!(
            text_in_context(&start, "ㄉㄞˋ ㄉㄞˋ", &[fixed(0, "代")]),
            ["代", "代"]
        );
        let no_start = with_pairs(CONTEXT_SOURCE, "帶\t*\t6\t2\n帶\t傘\t5\n");
        assert_eq!(
            text_in_context(&no_start, "ㄉㄞˋ ㄙㄢˇ", &[fixed(0, "帶")]),
            ["帶", "傘"]
        );
    }

    fn text_beside(dict: &Dictionary, reading: &[u16], before: bool, after: bool) -> Vec<String> {
        let neighbours = Neighbours {
            number_before: before,
            number_after: after,
            english_before: false,
        };
        convert_with_neighbours(dict, None, reading, &[], neighbours)
            .into_iter()
            .map(|p| p.text)
            .collect()
    }

    #[test]
    fn numbers_are_the_word_before_and_after() {
        let pairs = "<s>\t*\t4\t1\n<s>\t代\t3\n*\t<NUM>\t5\n<NUM>\t*\t5\t1\n<NUM>\t帶\t4\n\
                     傘\t*\t5\t1\n傘\t<NUM>\t5\n散\t*\t100\t1\n";
        let dict = with_pairs(CONTEXT_SOURCE, pairs);
        let beside = |reading, before, after| text_beside(&dict, &codes(reading), before, after);
        assert_eq!(beside("ㄉㄞˋ", false, false), ["代"]);
        assert_eq!(beside("ㄉㄞˋ", true, false), ["帶"]);
        assert_eq!(beside("ㄙㄢˇ", false, false), ["散"]);
        assert_eq!(beside("ㄙㄢˇ", false, true), ["傘"]);
        assert_eq!(beside("ㄉㄞˋ ㄙㄢˇ", true, true), ["帶", "傘"]);
        // A dictionary without numbers converts as if there were none
        let plain = with_pairs(
            CONTEXT_SOURCE,
            "<s>\t*\t4\t1\n<s>\t代\t3\n帶\t*\t6\t2\n帶\t傘\t5\n",
        );
        for reading in &every_reading(&["ㄉㄞˋ", "ㄙㄢˇ", "ㄩˇ"], 3) {
            let alone = text_beside(&plain, reading, false, false);
            for (before, after) in [(true, false), (false, true), (true, true)] {
                assert_eq!(
                    text_beside(&plain, reading, before, after),
                    alone,
                    "{reading:?}"
                );
            }
        }
    }

    #[test]
    fn words_learned_after_english_stay_after_english() {
        let dict = with_pairs(CONTEXT_SOURCE, "<s>\t*\t4\t1\n<s>\t代\t3\n");
        let user = crate::UserDictionary::new();
        user.learn_context_only(ENGLISH_CONTEXT, &codes("ㄉㄞˋ"), "帶");
        let words = user.words();
        let text = |number_before, english_before| {
            let neighbours = Neighbours {
                number_before,
                english_before,
                ..Neighbours::default()
            };
            convert_with_neighbours(&dict, Some(&words), &codes("ㄉㄞˋ ㄙㄢˇ"), &[], neighbours)
                .into_iter()
                .map(|p| p.text)
                .collect::<Vec<_>>()
        };
        assert_eq!(text(false, true), ["帶", "散"]);
        assert_eq!(text(false, false), ["代", "散"]);
        // A number right before is the word before, as without English
        assert_eq!(text(true, true), ["代", "散"]);
    }

    #[test]
    fn multi_syllable_user_and_pack_phrases_beat_bigram_splits() {
        let pairs = "<s>\t*\t10\t2\n<s>\t帶\t9\n帶\t*\t10\t2\n帶\t傘\t9\n";
        let dict = with_pairs(CONTEXT_SOURCE, pairs);
        let reading = codes("ㄉㄞˋ ㄙㄢˇ");
        assert_eq!(text(&dict, "ㄉㄞˋ ㄙㄢˇ"), ["帶", "傘"]);

        let user = crate::UserDictionary::new();
        user.load_pack("待傘\tㄉㄞˋ ㄙㄢˇ\n").unwrap();
        let pack_result: Vec<String> = convert_with_user(&dict, Some(&user.words()), &reading, &[])
            .into_iter()
            .map(|p| p.text)
            .collect();
        assert_eq!(pack_result, ["待傘"]);

        user.load_custom("代傘\tㄉㄞˋ ㄙㄢˇ\n").unwrap();
        let custom_result: Vec<String> =
            convert_with_user(&dict, Some(&user.words()), &reading, &[])
                .into_iter()
                .map(|p| p.text)
                .collect();
        assert_eq!(custom_result, ["代傘"]);
    }
}
