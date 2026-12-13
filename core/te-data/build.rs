//! Converts McBopomofo's data (`data/mcbopomofo`) into the built-in dictionary
//! (docs/adr/0013-builtin-dictionary.md), and SCOWLv2's size 50 American list
//! (`data/scowl`) into the built-in English word list
//! (docs/adr/0019-split-english-before-zhuyin.md).

use std::path::{Path, PathBuf};

use te_core::WordList;
use te_core::dict::{Builder, Dictionary};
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

    build_word_list(
        &manifest_dir.join("../../data/scowl/en_US-50.txt"),
        &out_dir,
    );
}

fn build_word_list(source: &Path, out_dir: &Path) {
    println!("cargo::rerun-if-changed={}", source.display());
    let text =
        std::fs::read_to_string(source).unwrap_or_else(|e| panic!("{}: {e}", source.display()));
    let list = WordList::from_text(&text);
    let out = out_dir.join("words.txt");
    std::fs::write(&out, list.text()).unwrap_or_else(|e| panic!("{}: {e}", out.display()));
}
