//! te.ime's built-in dictionary: McBopomofo's data (`data/mcbopomofo`) converted when the
//! crate is built and embedded in the binary (docs/adr/0013-builtin-dictionary.md).

use std::sync::{Arc, OnceLock};
use std::time::Instant;

use te_core::dict::Dictionary;
use te_core::log_target;

static BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/builtin.dict"));

/// The built-in dictionary, shared by every engine in the process. The first call validates
/// it; if that fails, the error is logged and every call returns `None`, so engines show
/// Zhuyin instead of failing.
pub fn dictionary() -> Option<Arc<Dictionary>> {
    static DICTIONARY: OnceLock<Option<Arc<Dictionary>>> = OnceLock::new();
    DICTIONARY.get_or_init(load).clone()
}

fn load() -> Option<Arc<Dictionary>> {
    let start = Instant::now();
    match Dictionary::from_static(BYTES) {
        Ok(dictionary) => {
            log::info!(
                target: log_target::DICT,
                "built-in dictionary: {} readings, {} entries, {} bytes, validated in {} ms",
                dictionary.reading_count(),
                dictionary.len(),
                BYTES.len(),
                start.elapsed().as_millis()
            );
            Some(Arc::new(dictionary))
        }
        Err(e) => {
            log::error!(target: log_target::DICT, "built-in dictionary rejected: {e}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use te_core::convert::convert;
    use te_core::zhuyin::Syllable;

    use super::*;

    fn converted(dictionary: &Dictionary, reading: &str) -> String {
        let codes: Vec<u16> = reading
            .split(' ')
            .map(|s| s.parse::<Syllable>().unwrap().code().unwrap())
            .collect();
        convert(dictionary, &codes)
            .into_iter()
            .map(|p| p.text)
            .collect()
    }

    #[test]
    fn loads_once_and_is_shared() {
        let first = dictionary().expect("the built-in dictionary loads");
        let second = dictionary().unwrap();
        assert!(Arc::ptr_eq(&first, &second));
        assert!(first.len() > 100_000, "{first:?}");
    }

    /// The repository's McBopomofo data, end to end: import, build, embed, load, convert.
    #[test]
    fn converts_common_readings() {
        let dictionary = dictionary().unwrap();
        for (reading, expected) in [
            ("ㄉㄧˋ", "地"),
            ("ㄉㄜ˙", "的"),
            ("ㄏㄨㄢˊ", "環"),
            ("ㄋㄧˇ", "你"),
            ("ㄕㄨ ㄖㄨˋ ㄈㄚˇ", "輸入法"),
            ("ㄐㄧㄣ ㄊㄧㄢ ㄊㄧㄢ ㄑㄧˋ ㄏㄣˇ ㄏㄠˇ", "今天天氣很好"),
            (
                "ㄓㄜˋ ㄍㄜ˙ ㄨㄣˋ ㄊㄧˊ ㄏㄣˇ ㄓㄨㄥˋ ㄧㄠˋ",
                "這個問題很重要",
            ),
        ] {
            assert_eq!(converted(&dictionary, reading), expected, "{reading}");
        }
    }
}
