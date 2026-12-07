//! `te-dict`: builds te.ime's read-only dictionary from source text, looks words up in it and
//! evaluates its conversion (docs/adr/0011-dictionary-format-and-conversion.md,
//! docs/adr/0015-conversion-evaluation-and-latency.md).

use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

use te_core::convert::convert;
use te_core::dict::{Builder, Dictionary};
use te_core::zhuyin::Syllable;
use te_dict::{eval, mcbopomofo};

const USAGE: &str = "\
usage:
  te-dict build -o <output> <source>...   build a dictionary from source files
  te-dict lookup <dictionary> <reading>   words of exactly this reading, most frequent first
  te-dict convert <dictionary> <reading>  best conversion of a reading
  te-dict eval <dictionary> <sentences>   type an evaluation set (`text<TAB>reading` lines)
                                         and report accuracy and per-key latency
  te-dict import-mcbopomofo -o <output> <directory>
                                         McBopomofo's data files to a source file

A source line is `word<TAB>reading<TAB>count`; a reading is space-separated Zhuyin
syllables with the first tone unmarked, e.g. `ㄓㄜˋ ㄍㄜ˙`.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("te-dict: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    match args {
        [command, rest @ ..] if command == "build" => build(rest),
        [command, rest @ ..] if command == "import-mcbopomofo" => import_mcbopomofo(rest),
        [command, dictionary, reading @ ..] if command == "lookup" && !reading.is_empty() => {
            let dictionary = open(dictionary)?;
            for entry in dictionary.lookup(&parse_reading(reading)?) {
                println!("{}\t{}", entry.text, entry.count);
            }
            Ok(())
        }
        [command, dictionary, reading @ ..] if command == "convert" && !reading.is_empty() => {
            let dictionary = open(dictionary)?;
            let phrases = convert(&dictionary, &parse_reading(reading)?);
            let text: Vec<&str> = phrases.iter().map(|p| p.text.as_str()).collect();
            println!("{}", text.join(" "));
            Ok(())
        }
        [command, dictionary, sentences] if command == "eval" => evaluate(dictionary, sentences),
        _ => Err(USAGE.to_owned()),
    }
}

fn build(args: &[String]) -> Result<(), String> {
    let (output, sources) = match args {
        [flag, output, sources @ ..] if flag == "-o" && !sources.is_empty() => (output, sources),
        _ => return Err(USAGE.to_owned()),
    };
    let mut builder = Builder::new();
    for source in sources {
        let text = std::fs::read_to_string(source).map_err(|e| format!("{source}: {e}"))?;
        builder
            .add_source(&text)
            .map_err(|e| format!("{source}: {e}"))?;
    }
    let bytes = builder.build().map_err(|e| e.to_string())?;
    let size = bytes.len();
    // Load what was built before writing it, so a builder bug never ships a file the engine
    // would reject.
    let dictionary = Dictionary::from_bytes(bytes.clone()).map_err(|e| e.to_string())?;
    std::fs::write(output, bytes).map_err(|e| format!("{output}: {e}"))?;
    eprintln!(
        "{}: {} readings, {} entries, {size} bytes",
        Path::new(output).display(),
        dictionary.reading_count(),
        dictionary.len()
    );
    Ok(())
}

/// Reads `BPMFBase.txt`, `BPMFMappings.txt` and `phrase.occ` from `directory`.
fn import_mcbopomofo(args: &[String]) -> Result<(), String> {
    let (output, directory) = match args {
        [flag, output, directory] if flag == "-o" => (output, Path::new(directory)),
        _ => return Err(USAGE.to_owned()),
    };
    let import = mcbopomofo::import_dir(directory)?;
    std::fs::write(output, import.to_source()).map_err(|e| format!("{output}: {e}"))?;
    eprintln!(
        "{output}: {} entries from {} characters and {} words; {} rows without a Zhuyin \
         reading left out; {} without a count",
        import.entries.len(),
        import.characters,
        import.words,
        import.skipped.len(),
        import.uncounted
    );
    for row in import.skipped.iter().take(10) {
        eprintln!("  left out: {row}");
    }
    Ok(())
}

/// Readings the dictionary does not list are reported apart: they are mistakes in the set, not
/// in the conversion.
fn evaluate(dictionary: &str, sentences: &str) -> Result<(), String> {
    let dictionary = Arc::new(open(dictionary)?);
    let text = std::fs::read_to_string(sentences).map_err(|e| format!("{sentences}: {e}"))?;
    let samples = eval::parse(&text).map_err(|e| format!("{sentences}: {e}"))?;
    for sample in &samples {
        let unlisted = eval::unlisted_readings(&dictionary, sample);
        if !unlisted.is_empty() {
            eprintln!(
                "{sentences}:{}: reading not in the dictionary at characters {unlisted:?}",
                sample.line
            );
        }
    }
    let report = eval::run(&dictionary, &samples);
    for miss in &report.misses {
        println!(
            "{sentences}:{}: {} -> {}",
            miss.line, miss.expected, miss.got
        );
    }
    println!("{report}");
    Ok(())
}

fn open(path: &str) -> Result<Dictionary, String> {
    Dictionary::open(path).map_err(|e| format!("{path}: {e}"))
}

/// Accepts the syllables as separate arguments or as one quoted argument.
fn parse_reading(args: &[String]) -> Result<Vec<u16>, String> {
    let reading = args
        .iter()
        .flat_map(|arg| arg.split_whitespace())
        .map(|s| {
            s.parse::<Syllable>()
                .ok()
                .and_then(|s| s.code())
                .ok_or_else(|| format!("not a Zhuyin syllable: {s}"))
        })
        .collect::<Result<Vec<u16>, String>>()?;
    if reading.is_empty() {
        return Err("the reading is empty".to_owned());
    }
    Ok(reading)
}
