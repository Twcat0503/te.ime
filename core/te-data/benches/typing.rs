//! Release-build report for the built-in dictionary: conversion accuracy over the evaluation
//! set and per-key latency against the target
//! (docs/adr/0015-conversion-evaluation-and-latency.md). Fails when the 99th percentile
//! misses the target.

use std::process::ExitCode;
use std::time::Duration;

use te_dict::eval::{self, Latencies};

/// Per key, in the core, as frontends drive it (docs/planning/requirements.md).
const TARGET_P99: Duration = Duration::from_millis(5);
/// Times over the set, so the percentiles rest on enough keys.
const ROUNDS: usize = 20;
/// About a paragraph typed without committing.
const LONG_SYLLABLES: usize = 100;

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

    let mut sentences = Latencies::default();
    let mut long = Latencies::default();
    for _ in 0..ROUNDS {
        sentences.extend(eval::run(&dictionary, &samples).latencies);
        long.extend(eval::run_long(&dictionary, &samples, LONG_SYLLABLES));
    }
    println!("sentences, {ROUNDS} rounds: {sentences}");
    println!("{LONG_SYLLABLES}-syllable compositions, {ROUNDS} rounds: {long}");

    let worst = sentences.percentile(99.0).max(long.percentile(99.0));
    if worst > TARGET_P99 {
        eprintln!("p99 {worst:?} misses the {TARGET_P99:?} target");
        return ExitCode::FAILURE;
    }
    println!("p99 {worst:?} is within the {TARGET_P99:?} target");
    ExitCode::SUCCESS
}
