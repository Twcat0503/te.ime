//! What the engine learns from corrections, over `eval/sentences.tsv` and `eval/learning.tsv`
//! together, against the built-in dictionary (docs/adr/0049-learned-words-in-context.md).

use te_dict::eval;

/// Tighten these when learning improves, and record the new numbers in the ADR.
const KEPT_AT_LEAST: usize = 33;
const BROKEN_AT_MOST: usize = 4;
const WRONG_IN_THIRD_ROUND_AT_MOST: usize = 16;

fn samples() -> Vec<eval::Sample> {
    let mut samples = eval::parse(include_str!("../eval/sentences.tsv")).expect("the set parses");
    samples.extend(eval::parse(include_str!("../eval/learning.tsv")).expect("the set parses"));
    samples
}

#[test]
fn every_reading_is_listed_in_the_dictionary() {
    let dictionary = te_data::dictionary().expect("the built-in dictionary loads");
    let unlisted: Vec<(String, Vec<usize>)> = samples()
        .iter()
        .map(|sample| {
            (
                sample.text.clone(),
                eval::unlisted_readings(&dictionary, sample),
            )
        })
        .filter(|(_, positions)| !positions.is_empty())
        .collect();
    assert!(
        unlisted.is_empty(),
        "text and character positions: {unlisted:?}"
    );
}

#[test]
fn learning_does_not_regress() {
    let dictionary = te_data::dictionary().expect("the built-in dictionary loads");
    let report = eval::run_learning(&dictionary, &samples());
    println!("{report:?}");
    assert!(
        report.kept >= KEPT_AT_LEAST
            && report.broken <= BROKEN_AT_MOST
            && report.wrong_in_third_round <= WRONG_IN_THIRD_ROUND_AT_MOST,
        "{report:#?}"
    );
}
