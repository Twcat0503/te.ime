//! Release-build report for the built-in dictionary: conversion accuracy over the evaluation
//! set and per-key latency against the target
//! (docs/adr/0015-conversion-evaluation-and-latency.md), also with a full user dictionary
//! (docs/adr/0025-user-dictionary-and-learning.md), and English with its completion and ↓
//! (docs/adr/0038-english-word-selection.md). Fails when the 99th percentile misses the target.

use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use te_core::UserDictionary;
use te_core::user_dict::MAX_LEARNED;
use te_dict::eval::{self, Latencies, Sample};

/// Per key, in the core, as frontends drive it (docs/planning/requirements.md).
const TARGET_P99: Duration = Duration::from_millis(5);
/// Times over the set, so the percentiles rest on enough keys.
const ROUNDS: usize = 20;
/// About a paragraph typed without committing.
const LONG_SYLLABLES: usize = 100;
/// Data pack phrases beside the learned words: a large pack.
const PACK_PHRASES: usize = 10_000;
/// Longest word made from the evaluation set.
const MAX_WORD_SYLLABLES: usize = 4;

fn main() -> ExitCode {
    let samples =
        eval::parse(include_str!("../eval/sentences.tsv")).expect("the evaluation set parses");
    let dictionary = te_data::dictionary().expect("the built-in dictionary loads");

    let report = eval::run(&dictionary, &samples);
    for miss in &report.misses {
        println!("line {}: {} -> {}", miss.line, miss.expected, miss.got);
    }
    println!("{report}");

    let mixed = eval::parse_mixed(include_str!("../eval/mixed.tsv")).expect("the mixed set parses");
    let word_list = te_data::word_list().expect("the built-in word list loads");
    let mixed = eval::run_mixed(&dictionary, Some(&word_list), &mixed);
    for miss in &mixed.misses {
        println!(
            "mixed line {}: {} -> {}",
            miss.line, miss.expected, miss.got
        );
    }
    println!("{mixed}");

    let user = Arc::new(full_user_dictionary(&samples));
    let english_words = te_data::english_words().expect("the built-in English words load");
    let english_inputs = short_english_inputs();
    let mut sentences = Latencies::default();
    let mut long = Latencies::default();
    let mut with_user = Latencies::default();
    let mut english = Latencies::default();
    let mut english_typing = Latencies::default();
    for _ in 0..ROUNDS {
        sentences.extend(eval::run(&dictionary, &samples).latencies);
        long.extend(eval::run_long(&dictionary, &samples, LONG_SYLLABLES));
        with_user.extend(eval::run_long_with_user(
            &dictionary,
            Some(&user),
            &samples,
            LONG_SYLLABLES,
        ));
        english.extend(eval::run_english_candidates(
            &dictionary,
            Some(&word_list),
            &english_words,
            &english_inputs,
        ));
        english_typing.extend(eval::run_english_typing(
            &dictionary,
            Some(&word_list),
            &english_words,
            &english_inputs,
        ));
    }
    println!("sentences, {ROUNDS} rounds: {sentences}");
    println!("{LONG_SYLLABLES}-syllable compositions, {ROUNDS} rounds: {long}");
    println!(
        "{LONG_SYLLABLES}-syllable compositions with {MAX_LEARNED} learned words and \
         {PACK_PHRASES} pack phrases, {ROUNDS} rounds: {with_user}"
    );
    println!(
        "↓ on English of {} one- and two-letter inputs, {ROUNDS} rounds: {english}",
        english_inputs.len()
    );
    println!(
        "keys and Tab of the same inputs with their completion, {ROUNDS} rounds: {english_typing}"
    );

    let worst = sentences
        .percentile(99.0)
        .max(long.percentile(99.0))
        .max(with_user.percentile(99.0))
        .max(english.percentile(99.0))
        .max(english_typing.percentile(99.0));
    if worst > TARGET_P99 {
        eprintln!("p99 {worst:?} misses the {TARGET_P99:?} target");
        return ExitCode::FAILURE;
    }
    println!("p99 {worst:?} is within the {TARGET_P99:?} target");
    ExitCode::SUCCESS
}

/// Every input of one or two letters: the shortest start the most words, so ↓ sorts the most
/// and a completion looks through the most.
fn short_english_inputs() -> Vec<String> {
    let letters = || (b'a'..=b'z').map(char::from);
    letters()
        .map(String::from)
        .chain(letters().flat_map(|a| letters().map(move |b| format!("{a}{b}"))))
        .collect()
}

/// As many learned words as a user dictionary keeps, and a large data pack, all made from the
/// evaluation set's own words so that they overlap what is typed.
fn full_user_dictionary(samples: &[Sample]) -> UserDictionary {
    let mut words: Vec<(Vec<u16>, String)> = Vec::new();
    for sample in samples {
        let chars: Vec<char> = sample.text.chars().collect();
        let codes: Option<Vec<u16>> = sample.reading.iter().map(|s| s.code()).collect();
        let Some(codes) = codes.filter(|codes| codes.len() == chars.len()) else {
            continue;
        };
        for len in 1..=MAX_WORD_SYLLABLES {
            for start in 0..codes.len().saturating_sub(len - 1) {
                let text: String = chars[start..start + len].iter().collect();
                words.push((codes[start..start + len].to_vec(), text));
            }
        }
    }
    words.sort();
    words.dedup();
    assert!(!words.is_empty(), "the evaluation set has words");
    let user = UserDictionary::new();
    // Repeats get a mark of their own, so every learned word is a separate one.
    for i in 0..MAX_LEARNED {
        let (reading, text) = &words[i % words.len()];
        let text = if i < words.len() {
            text.clone()
        } else {
            format!("{text}{i}")
        };
        user.learn(reading, &text);
    }
    let mut pack = String::new();
    for i in 0..PACK_PHRASES {
        let (reading, text) = &words[(i * 7) % words.len()];
        let reading: Vec<String> = reading
            .iter()
            .filter_map(|&code| te_core::zhuyin::Syllable::from_code(code))
            .map(|syllable| syllable.to_string())
            .collect();
        pack.push_str(&format!("{text}{i}\t{}\n", reading.join(" ")));
    }
    let loaded = user.load_pack(&pack).expect("the pack loads");
    assert_eq!(loaded.words, PACK_PHRASES);
    assert_eq!(user.words().learned_count(), MAX_LEARNED);
    user
}
