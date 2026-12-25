//! The evaluation sets against the built-in dictionary: every reading in them is one the
//! dictionary lists, and accuracy stays at or above the recorded numbers
//! (docs/adr/0015-conversion-evaluation-and-latency.md; the mixed Chinese and English set:
//! docs/adr/0017-smart-english-detection.md). Latency needs a release build:
//! `cargo bench -p te-data`.

use te_core::{Engine, Key, KeyEvent};
use te_dict::eval;

/// Raise these when the conversion improves, and record the new numbers in the ADR.
const EXACT_AT_LEAST: usize = 346;
const CHAR_ERRORS_AT_MOST: usize = 90;

fn samples() -> Vec<eval::Sample> {
    eval::parse(include_str!("../eval/sentences.tsv")).expect("the evaluation set parses")
}

#[test]
fn every_reading_is_listed_in_the_dictionary() {
    let dictionary = te_data::dictionary().expect("the built-in dictionary loads");
    let unlisted: Vec<(usize, Vec<usize>)> = samples()
        .iter()
        .map(|sample| (sample.line, eval::unlisted_readings(&dictionary, sample)))
        .filter(|(_, positions)| !positions.is_empty())
        .collect();
    assert!(
        unlisted.is_empty(),
        "lines and character positions: {unlisted:?}"
    );
}

#[test]
fn accuracy_does_not_regress() {
    let dictionary = te_data::dictionary().expect("the built-in dictionary loads");
    let report = eval::run(&dictionary, &samples());
    assert!(
        report.exact >= EXACT_AT_LEAST && report.char_errors <= CHAR_ERRORS_AT_MOST,
        "{report}\n{:#?}",
        report.misses
    );
}

/// Per category of `eval/mixed.tsv`: sentences typed exactly as meant at least, character
/// edits at most. Raise them when detection improves, and record the numbers in ADR-0015.
const MIXED_AT_LEAST: &[(&str, usize, usize)] = &[
    ("english", 52, 2),
    ("mixed", 68, 19),
    ("number", 44, 6),
    ("punctuation", 29, 3),
];

fn mixed_samples() -> Vec<eval::MixedSample> {
    eval::parse_mixed(include_str!("../eval/mixed.tsv")).expect("the mixed set parses")
}

#[test]
fn every_mixed_reading_is_listed_in_the_dictionary() {
    let dictionary = te_data::dictionary().expect("the built-in dictionary loads");
    let unlisted: Vec<(usize, String)> = mixed_samples()
        .iter()
        .flat_map(|sample| &sample.chinese)
        .filter(|run| !eval::unlisted_readings(&dictionary, run).is_empty())
        .map(|run| (run.line, run.text.clone()))
        .collect();
    assert!(unlisted.is_empty(), "lines and text: {unlisted:?}");
}

/// Keys that split after words of several lengths, the reading shown before the last key, and
/// what they become (docs/issues/0028-english-split-takes-a-longer-word.md).
#[test]
fn a_word_ends_before_the_commonest_syllable() {
    for (keys, last, reading, typed) in [
        ("macej/", Key::Space, "ㄍㄨㄥ", "mac公"),
        ("blanchedji", Key::Char('3'), "ㄨㄛ", "blanched我"),
        ("batul", Key::Char('4'), "ㄧㄠ", "bat要"),
        // One key after the word shows no reading
        ("catsu", Key::Char('3'), "", "cats以"),
    ] {
        let mut engine = Engine::new();
        engine.set_dictionary(te_data::dictionary());
        engine.set_word_list(te_data::word_list());
        for key in keys.chars().map(Key::Char) {
            engine.process_key(KeyEvent::press(key));
        }
        assert_eq!(engine.reading(), reading, "{keys}");
        engine.process_key(KeyEvent::press(last));
        assert_eq!(engine.preedit(), typed, "{keys}");
    }
}

#[test]
fn mixed_input_does_not_regress() {
    let dictionary = te_data::dictionary().expect("the built-in dictionary loads");
    let word_list = te_data::word_list().expect("the built-in word list loads");
    let report = eval::run_mixed(&dictionary, Some(&word_list), &mixed_samples());
    for &(category, exact, char_errors) in MIXED_AT_LEAST {
        let tally = report.tally(category).expect("the category is in the set");
        assert!(
            tally.exact >= exact && tally.char_errors <= char_errors,
            "{category}: {report}
{:#?}",
            report.misses
        );
    }
}
