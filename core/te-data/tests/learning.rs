//! What the engine learns from corrections, over `eval/sentences.tsv` and `eval/learning.tsv`
//! together, against the built-in dictionary (docs/adr/0049-learned-words-in-context.md).

use te_dict::eval::{self, Correction};

/// Tighten these when learning improves, and record the new numbers in the ADR.
const LEARNING: [Goal; 2] = [
    Goal {
        with: Correction::Longest,
        kept_at_least: 33,
        broken_at_most: 4,
        wrong_in_third_round_at_most: 16,
    },
    Goal {
        with: Correction::OneCharacter,
        kept_at_least: 32,
        broken_at_most: 6,
        wrong_in_third_round_at_most: 12,
    },
];

struct Goal {
    with: Correction,
    kept_at_least: usize,
    broken_at_most: usize,
    wrong_in_third_round_at_most: usize,
}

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
    for goal in LEARNING {
        let report = eval::run_learning(&dictionary, &samples(), goal.with);
        println!("{:?}: {report:?}", goal.with);
        assert!(
            report.kept >= goal.kept_at_least
                && report.broken <= goal.broken_at_most
                && report.wrong_in_third_round <= goal.wrong_in_third_round_at_most,
            "{:?}: {report:#?}",
            goal.with
        );
    }
}
