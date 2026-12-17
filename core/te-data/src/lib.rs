//! te.ime's built-in dictionary: McBopomofo's data (`data/mcbopomofo`) converted when the
//! crate is built and embedded in the binary (docs/adr/0013-builtin-dictionary.md); the
//! English word list, SCOWLv2's size 50 American list (`data/scowl`) in lowercase
//! (docs/adr/0019-split-english-before-zhuyin.md); and the English candidates, its sizes 35, 50
//! and 60 with their case and apostrophes (docs/adr/0038-english-word-selection.md).

use std::sync::{Arc, OnceLock};
use std::time::Instant;

use te_core::dict::Dictionary;
use te_core::{EnglishWords, WordList, log_target};

static BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/builtin.dict"));
static WORDS: &str = include_str!(concat!(env!("OUT_DIR"), "/words.txt"));
static ENGLISH: &str = include_str!(concat!(env!("OUT_DIR"), "/english.txt"));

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

/// The built-in English word list, shared like [`dictionary`]: validated on the first call;
/// if that fails, the error is logged and every call returns `None`, so English typed without
/// a space before Zhuyin is not split.
pub fn word_list() -> Option<Arc<WordList>> {
    static WORD_LIST: OnceLock<Option<Arc<WordList>>> = OnceLock::new();
    WORD_LIST.get_or_init(load_word_list).clone()
}

fn load_word_list() -> Option<Arc<WordList>> {
    let start = Instant::now();
    match WordList::from_static(WORDS) {
        Ok(list) => {
            log::info!(
                target: log_target::DICT,
                "built-in word list: {} words, {} bytes, validated in {} ms",
                list.len(),
                WORDS.len(),
                start.elapsed().as_millis()
            );
            Some(Arc::new(list))
        }
        Err(e) => {
            log::error!(target: log_target::DICT, "built-in word list rejected: {e}");
            None
        }
    }
}

/// The built-in English candidates, shared like [`dictionary`]: validated on the first call;
/// if that fails, the error is logged and every call returns `None`, so ↓ lists nothing for
/// English.
pub fn english_words() -> Option<Arc<EnglishWords>> {
    static ENGLISH_WORDS: OnceLock<Option<Arc<EnglishWords>>> = OnceLock::new();
    ENGLISH_WORDS.get_or_init(load_english_words).clone()
}

fn load_english_words() -> Option<Arc<EnglishWords>> {
    let start = Instant::now();
    match EnglishWords::from_stored(ENGLISH) {
        Ok(words) => {
            log::info!(
                target: log_target::DICT,
                "built-in English words: {} words, {} bytes, validated in {} ms",
                words.len(),
                ENGLISH.len(),
                start.elapsed().as_millis()
            );
            Some(Arc::new(words))
        }
        Err(e) => {
            log::error!(target: log_target::DICT, "built-in English words rejected: {e}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use te_core::convert::convert;
    use te_core::zhuyin::Syllable;
    use te_core::{CaseVariants, Key, KeyEvent};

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
        let words = word_list().expect("the built-in word list loads");
        assert!(Arc::ptr_eq(&words, &word_list().unwrap()));
        assert_eq!(words.len(), 70_631);
        assert!(words.contains("iPhone") && words.contains("hello") && !words.contains("jpg"));
    }

    /// A homophone the conversion gets wrong can be chosen from the candidates.
    #[test]
    fn homophones_can_be_chosen() {
        let mut engine = te_core::Engine::new();
        engine.set_dictionary(dictionary());
        for c in "w8".chars() {
            engine.process_key(KeyEvent::press(Key::Char(c)));
        }
        engine.process_key(KeyEvent::press(Key::Space));
        assert_eq!(engine.preedit(), "他");
        engine.process_key(KeyEvent::press(Key::Down));
        let page = engine.candidates().expect("ㄊㄚ has candidates");
        let she = page
            .texts
            .iter()
            .position(|&t| t == "她")
            .expect("她 is listed");
        assert!(engine.choose_candidate(she));
        assert_eq!(engine.preedit(), "她");
    }

    /// Smart mode against the full dictionary (docs/adr/0017-smart-english-detection.md):
    /// English words stop being readings within a few keys, while readings that are also
    /// short English words stay Zhuyin. With the word list, Zhuyin typed right after a word
    /// or a number splits from it (docs/adr/0019-split-english-before-zhuyin.md).
    #[test]
    fn smart_mode_tells_english_from_zhuyin() {
        for (keys, document, preedit) in [
            ("hello world ", "hello world ", ""),
            ("don't ", "don't ", ""),
            ("2024 ", "2024 ", ""),
            ("su3cl3ok ", "", "你好ok "),
            ("su3 ok ", "", "你 ok "),
            ("up ", "", "因"),
            ("iphoneq9 5l4", "", "iphone拍照"),
            ("2026su06", "", "2026年"),
            ("normal ", "normal ", ""),
            ("jpg ", "jpg ", ""),
            ("win10 ", "win10 ", ""),
        ] {
            assert_eq!(typed(keys), (document.into(), preedit.into()), "{keys}");
        }
    }

    /// Chinese punctuation without Shift (docs/adr/0020-chinese-punctuation.md): `'` after a
    /// reading still without its tone is English (`i` is ㄛ in the full dictionary).
    #[test]
    fn smart_mode_types_chinese_punctuation() {
        for (keys, document, preedit) in [
            ("i'm ", "i'm ", ""),
            ("su3cl3'", "", "你好、"),
            ("[su3cl3]", "「", "你好」"),
        ] {
            assert_eq!(typed(keys), (document.into(), preedit.into()), "{keys}");
        }
    }

    /// Plain keys typed into an engine with the built-in data: (committed text plus the keys
    /// the application received, preedit).
    fn typed(keys: &str) -> (String, String) {
        let mut engine = te_core::Engine::new();
        engine.set_dictionary(dictionary());
        engine.set_word_list(word_list());
        let mut document = String::new();
        for c in keys.chars() {
            let key = if c == ' ' { Key::Space } else { Key::Char(c) };
            let handled = engine.process_key(KeyEvent::press(key));
            document.push_str(engine.commit_text().unwrap_or(""));
            if !handled {
                document.push(c);
            }
        }
        (document, engine.preedit())
    }

    /// SCOWL's sizes as English candidates, and ↓ on English typed with the built-in data
    /// (docs/adr/0038-english-word-selection.md).
    #[test]
    fn lists_english_words() {
        let words = english_words().expect("the built-in English words load");
        assert!(Arc::ptr_eq(&words, &english_words().unwrap()));
        assert_eq!(words.len(), 109_646);
        let canonical =
            |input: &str, max: usize| words.candidates(input, CaseVariants::Canonical, max);
        for (input, first) in [
            ("iphone", "iPhone"),
            ("cia", "CIA"),
            ("dont", "don't"),
            ("youre", "you're"),
            ("lets", "lets"),
            ("github", "GitHub"),
            ("App", "App"),
        ] {
            assert_eq!(canonical(input, 1), [first], "{input}");
        }
        assert_eq!(canonical("app", 3), ["app", "apple", "apply"]);
        assert_eq!(canonical("lets", 2), ["lets", "let's"]);
        assert_eq!(canonical("app", 99).len(), 99);
        assert!(canonical("jpg", 45).is_empty());
        for (input, first) in [
            ("appl", Some("apple")),
            ("iph", Some("iPhone")),
            ("jpg", None),
        ] {
            assert_eq!(
                words.first(input, CaseVariants::Canonical).as_deref(),
                first,
                "{input}"
            );
        }

        let mut engine = te_core::Engine::new();
        engine.set_dictionary(dictionary());
        engine.set_word_list(word_list());
        engine.set_english_words(english_words());
        for c in "iphone".chars() {
            engine.process_key(KeyEvent::press(Key::Char(c)));
        }
        engine.process_key(KeyEvent::press(Key::Down));
        assert_eq!(
            engine.candidates().expect("iphone has candidates").texts,
            ["iPhone"]
        );
        assert!(engine.choose_candidate(0));
        assert_eq!(engine.preedit(), "iPhone");

        engine.reset();
        for c in "appl".chars() {
            engine.process_key(KeyEvent::press(Key::Char(c)));
        }
        assert_eq!(engine.completion().as_deref(), Some("apple"));
        assert!(engine.process_key(KeyEvent::press(Key::Tab)));
        assert_eq!(engine.preedit(), "apple");
    }

    /// The repository's McBopomofo data, end to end: import, build, embed, load, convert.
    #[test]
    fn converts_common_readings() {
        let dictionary = dictionary().unwrap();
        for (reading, expected) in [
            ("ㄉㄧˋ ㄈㄤ", "地方"),
            ("ㄉㄜ˙", "的"),
            ("ㄍㄨㄛˋ ㄉㄜ˙ ㄏㄣˇ ㄏㄠˇ", "過得很好"),
            ("ㄉㄞˋ ㄙㄢˇ", "帶傘"),
            ("ㄏㄨㄢˊ ㄐㄧㄥˋ", "環境"),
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
