//! Syllables to text: the best-scoring segmentation of a reading into dictionary words
//! (docs/adr/0011-dictionary-format-and-conversion.md).

use std::cmp::Ordering;

use crate::dict::Dictionary;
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
    // owner[i]: the fixed phrase that syllable i belongs to.
    let mut owner: Vec<Option<Fixed<'a>>> = vec![None; reading.len()];
    for phrase in fixed {
        let end = phrase.start.saturating_add(phrase.len);
        if phrase.len == 0
            || end > reading.len()
            || owner[phrase.start..end].iter().any(Option::is_some)
        {
            continue;
        }
        owner[phrase.start..end].fill(Some(*phrase));
    }

    let longest = dict.max_syllables().max(1);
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
            let (score, text) = match dict.lookup(&reading[start..end]).next() {
                Some(entry) => (dict.score(entry.count), Some(entry.text)),
                None if end - start == 1 => (dict.unknown_score(), None),
                None => continue,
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
}
