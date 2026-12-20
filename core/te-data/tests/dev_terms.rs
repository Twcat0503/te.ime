//! The developer abbreviations data pack, `plugins/dev-terms`
//! (docs/adr/0047-developer-abbreviations-with-digits.md): with the built-in data, each of its
//! words stays English, none takes a reading away from Zhuyin in a built-in layout, and the
//! evaluation sets lose nothing with it installed.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use te_core::{Engine, Key, KeyEvent, Platform, Settings, UserDictionary};
use te_dict::eval;

const LAYOUTS: &[&str] = &["standard", "eten41", "ibm"];

fn pack_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/dev-terms")
}

/// The pack's words as typed: lowercase keys.
fn words() -> Vec<String> {
    let text = std::fs::read_to_string(pack_dir().join("english.txt")).expect("the list reads");
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_ascii_lowercase)
        .collect()
}

/// A te.ime folder with only the pack installed, as the settings window installs it.
struct Installed {
    dir: PathBuf,
    user: Arc<UserDictionary>,
}

impl Installed {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("te-dev-terms-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        te_core::plugins::install_from_folder(&dir, &pack_dir(), false).expect("the pack installs");
        let user = Arc::new(UserDictionary::open(&dir, false));
        assert_eq!(
            user.words().pack_word_count(),
            words().len(),
            "every line of the list loads"
        );
        Self { dir, user }
    }
}

impl Drop for Installed {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn engine(layout: &str, user: Option<&Arc<UserDictionary>>) -> Engine {
    let mut engine = Engine::new();
    engine.set_dictionary(te_data::dictionary());
    engine.set_word_list(te_data::word_list());
    engine.set_english_words(te_data::english_words());
    engine.apply_settings(
        &Settings::parse(&format!("zhuyin_layout = {layout}"), Platform::Linux).settings,
    );
    engine.set_user_dictionary(user.cloned());
    engine.set_learning(false);
    engine
}

/// What an application ends up with: committed text and the keys let through, then what is
/// still composed.
fn typed(mut engine: Engine, keys: &str) -> String {
    let mut document = String::new();
    for c in keys.chars() {
        let key = if c == ' ' { Key::Space } else { Key::Char(c) };
        let handled = engine.process_key(KeyEvent::press(key));
        document.push_str(engine.commit_text().unwrap_or(""));
        if !handled {
            document.push(c);
        }
    }
    engine.flush();
    document.push_str(engine.commit_text().unwrap_or(""));
    document
}

/// Text with no ASCII letter or digit: a reading typed as Chinese.
fn is_reading(text: &str) -> bool {
    !text.trim().is_empty() && !text.chars().any(|c| c.is_ascii_alphanumeric())
}

#[test]
fn every_word_stays_english() {
    let pack = Installed::new("english");
    for word in words() {
        let alone = format!("{word} ");
        assert_eq!(typed(engine("standard", Some(&pack.user)), &alone), alone);
        // Zhuyin right before it and right after it, without spaces: 你…好.
        assert_eq!(
            typed(
                engine("standard", Some(&pack.user)),
                &format!("su3{word}cl3")
            ),
            format!("你{word}好"),
            "word: {word}"
        );
    }
}

#[test]
fn no_word_takes_a_reading_away() {
    let pack = Installed::new("readings");
    for layout in LAYOUTS {
        for word in words() {
            assert!(
                !is_reading(&typed(engine(layout, None), &format!("{word} "))),
                "{layout}: {word} is Zhuyin itself"
            );
            let keys: Vec<char> = word.chars().collect();
            for end in 1..keys.len() {
                let start: String = keys[..end].iter().collect();
                for typed_alone in [start.clone(), format!("{start} ")] {
                    let without = typed(engine(layout, None), &typed_alone);
                    if is_reading(&without) {
                        assert_eq!(
                            typed(engine(layout, Some(&pack.user)), &typed_alone),
                            without,
                            "{layout}: {word} starts with the reading {typed_alone:?}"
                        );
                    }
                }
            }
        }
    }
}

/// The conversion set converts the same, and the mixed set does at least as well in every
/// category (`try gpt4 today` gets right).
#[test]
fn evaluation_sets_lose_nothing() {
    let pack = Installed::new("eval");
    let dictionary = te_data::dictionary().expect("the built-in dictionary loads");
    let samples = eval::parse(include_str!("../eval/sentences.tsv")).expect("the set parses");
    let without = eval::run(&dictionary, &samples);
    let with = eval::run_with_user(&dictionary, Some(&pack.user), &samples);
    assert_eq!(with.misses, without.misses, "{with}");

    let mixed = eval::parse_mixed(include_str!("../eval/mixed.tsv")).expect("the set parses");
    let word_list = te_data::word_list();
    let without = eval::run_mixed(&dictionary, word_list.as_ref(), &mixed);
    let with = eval::run_mixed_with_user(&dictionary, word_list.as_ref(), Some(&pack.user), &mixed);
    for (category, before) in &without.categories {
        let after = with.tally(category).expect("the same categories");
        assert!(
            after.exact >= before.exact && after.char_errors <= before.char_errors,
            "{category}: {with}\n{:#?}",
            with.misses
        );
    }
    assert!(
        !with
            .misses
            .iter()
            .any(|miss| miss.expected.contains("gpt4")),
        "{:#?}",
        with.misses
    );
}
