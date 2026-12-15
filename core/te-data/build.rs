//! Converts McBopomofo's data (`data/mcbopomofo`) into the built-in dictionary
//! (docs/adr/0013-builtin-dictionary.md), SCOWLv2's size 50 American list (`data/scowl`) into
//! the built-in English word list (docs/adr/0019-split-english-before-zhuyin.md), and its sizes
//! 35, 50 and 60 into the English candidates (docs/adr/0038-english-word-selection.md).

use std::path::{Path, PathBuf};

use te_core::dict::{Builder, Dictionary};
use te_core::{EnglishWords, WordList};
use te_dict::mcbopomofo;

fn main() {
    let manifest_dir = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("set by cargo"));
    let data = manifest_dir.join("../../data/mcbopomofo");
    for name in mcbopomofo::FILES {
        println!("cargo::rerun-if-changed={}", data.join(name).display());
    }

    let import = mcbopomofo::import_dir(&data).unwrap_or_else(|e| panic!("{e}"));
    if import.uncounted > 0 {
        println!(
            "cargo::warning={} McBopomofo words have no count in phrase.occ",
            import.uncounted
        );
    }
    let mut builder = Builder::new();
    builder
        .add_source(&import.to_source())
        .unwrap_or_else(|e| panic!("{e}"));
    let pairs_path = manifest_dir.join("../../data/bigram/pairs.txt");
    println!("cargo::rerun-if-changed={}", pairs_path.display());
    let pairs = std::fs::read_to_string(&pairs_path)
        .unwrap_or_else(|e| panic!("{}: {e}", pairs_path.display()));
    builder
        .add_pairs(&pairs)
        .unwrap_or_else(|e| panic!("{}: {e}", pairs_path.display()));
    let bytes = builder.build().unwrap_or_else(|e| panic!("{e}"));
    // A builder bug must fail the build, not ship a dictionary every engine would reject.
    Dictionary::from_bytes(bytes.clone())
        .unwrap_or_else(|e| panic!("the built dictionary does not load: {e}"));

    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").expect("set by cargo"));
    let out = out_dir.join("builtin.dict");
    std::fs::write(&out, bytes).unwrap_or_else(|e| panic!("{}: {e}", out.display()));

    let scowl = manifest_dir.join("../../data/scowl");
    build_word_list(&scowl.join("en_US-50.txt"), &out_dir);
    build_english_words(&scowl, &out_dir);
}

fn build_word_list(source: &Path, out_dir: &Path) {
    println!("cargo::rerun-if-changed={}", source.display());
    let text =
        std::fs::read_to_string(source).unwrap_or_else(|e| panic!("{}: {e}", source.display()));
    let list = WordList::from_text(&text);
    let out = out_dir.join("words.txt");
    std::fs::write(&out, list.text()).unwrap_or_else(|e| panic!("{}: {e}", out.display()));
}

/// SCOWL's sizes, most common first: each holds the one before it.
const ENGLISH_SIZES: [&str; 3] = ["en_US-35.txt", "en_US-50.txt", "en_US-60.txt"];

fn build_english_words(scowl: &Path, out_dir: &Path) {
    let texts: Vec<String> = ENGLISH_SIZES
        .iter()
        .map(|name| {
            let source = scowl.join(name);
            println!("cargo::rerun-if-changed={}", source.display());
            std::fs::read_to_string(&source).unwrap_or_else(|e| panic!("{}: {e}", source.display()))
        })
        .collect();
    let tiers: Vec<&str> = texts.iter().map(String::as_str).collect();
    let words = EnglishWords::from_tiers(&tiers);
    EnglishWords::from_stored(words.text().to_owned())
        .unwrap_or_else(|e| panic!("the built English words do not load: {e}"));
    let out = out_dir.join("english.txt");
    std::fs::write(&out, words.text()).unwrap_or_else(|e| panic!("{}: {e}", out.display()));
}
