//! What the engine learns from corrections, over `eval/sentences.tsv` and `eval/learning.tsv`
//! together, against the built-in dictionary (docs/adr/0049-learned-words-in-context.md).

use te_dict::eval::{self, Correction};

/// Tighten these when learning improves, and record the new numbers in the ADR.
const LONGEST: Goal = Goal {
    kept_at_least: 92,
    broken_at_most: 5,
    helped_at_least: 93,
    wrong_in_third_round_at_most: 28,
};
const ONE_CHARACTER: Goal = Goal {
    kept_at_least: 89,
    broken_at_most: 4,
    helped_at_least: 100,
    wrong_in_third_round_at_most: 21,
};

struct Goal {
    kept_at_least: usize,
    broken_at_most: usize,
    helped_at_least: usize,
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

fn check(with: Correction, goal: &Goal) {
    let dictionary = te_data::dictionary().expect("the built-in dictionary loads");
    let report = eval::run_learning(&dictionary, &samples(), with);
    assert!(
        report.kept >= goal.kept_at_least
            && report.broken <= goal.broken_at_most
            && report.helped >= goal.helped_at_least
            && report.wrong_in_third_round <= goal.wrong_in_third_round_at_most,
        "{with:?}: {report:#?}"
    );
}

#[test]
fn choosing_the_longest_candidate_does_not_regress() {
    check(Correction::Longest, &LONGEST);
}

#[test]
fn choosing_one_character_does_not_regress() {
    check(Correction::OneCharacter, &ONE_CHARACTER);
}
