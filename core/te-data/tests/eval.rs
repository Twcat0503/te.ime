//! The evaluation set against the built-in dictionary: every reading in it is one the
//! dictionary lists, and conversion accuracy stays at or above the recorded numbers
//! (docs/adr/0015-conversion-evaluation-and-latency.md). Latency needs a release build:
//! `cargo bench -p te-data`.

use te_dict::eval;

/// Raise these when the conversion improves, and record the new numbers in the ADR.
const EXACT_AT_LEAST: usize = 119;
const CHAR_ERRORS_AT_MOST: usize = 26;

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
