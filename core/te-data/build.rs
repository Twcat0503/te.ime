//! Converts McBopomofo's data (`data/mcbopomofo`) into the built-in dictionary
//! (docs/adr/0013-builtin-dictionary.md).

use std::path::PathBuf;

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
    let bytes = builder.build().unwrap_or_else(|e| panic!("{e}"));
    // A builder bug must fail the build, not ship a dictionary every engine would reject.
    Dictionary::from_bytes(bytes.clone())
        .unwrap_or_else(|e| panic!("the built dictionary does not load: {e}"));

    let out =
        PathBuf::from(std::env::var_os("OUT_DIR").expect("set by cargo")).join("builtin.dict");
    std::fs::write(&out, bytes).unwrap_or_else(|e| panic!("{}: {e}", out.display()));
}
