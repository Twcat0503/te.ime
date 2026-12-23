//! English words of letters alone that the user added to `user-english.txt`
//! (docs/issues/0028-english-split-takes-a-longer-word.md), with the built-in data: these stay whole
//! in the built-in layouts, and the mixed set types no sentence worse with them. A word whose first
//! keys are a complete reading still types it: `tsmc` in the IBM layout, where M is a tone key.

use std::path::PathBuf;
use std::sync::Arc;

use te_core::user_dict::CUSTOM_ENGLISH_FILE;
use te_core::{Engine, Key, KeyEvent, Platform, Settings, UserDictionary};
use te_dict::eval;

const LAYOUTS: &[&str] = &["standard", "eten41", "ibm"];

/// Words of work and software; some are in the built-in list, `standup` is not.
const WORDS: &[&str] = &[
    "standup",
    "kubernetes",
    "webhook",
    "monorepo",
    "changelog",
    "codebase",
    "backend",
    "frontend",
    "middleware",
    "namespace",
    "localhost",
    "homelab",
    "devops",
    "nginx",
    "postgres",
    "grafana",
    "terraform",
    "ansible",
    "pytest",
    "eslint",
    "figma",
    "notion",
    "slack",
    "discord",
    "youtube",
    "github",
    "gitlab",
    "vscode",
    "typescript",
    "nextjs",
    "tailwind",
    "vercel",
];

struct Folder {
    dir: PathBuf,
    user: Arc<UserDictionary>,
}

impl Folder {
    fn new(name: &str, words: &[&str]) -> Self {
        let dir = std::env::temp_dir().join(format!("te-user-words-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(CUSTOM_ENGLISH_FILE), words.join("\n")).unwrap();
        let user = Arc::new(UserDictionary::open(&dir, false));
        Self { dir, user }
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// What an application ends up with after `keys`, whatever is still composed included.
fn typed(layout: &str, user: Option<&Arc<UserDictionary>>, keys: &str) -> String {
    let mut engine = Engine::new();
    engine.set_dictionary(te_data::dictionary());
    engine.set_word_list(te_data::word_list());
    engine.set_english_words(te_data::english_words());
    engine.apply_settings(
        &Settings::parse(&format!("zhuyin_layout = {layout}"), Platform::Linux).settings,
    );
    engine.set_user_dictionary(user.cloned());
    engine.set_learning(false);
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

#[test]
fn listed_words_stay_whole() {
    let folder = Folder::new("whole", WORDS);
    let mut split = Vec::new();
    for layout in LAYOUTS {
        for word in WORDS {
            let keys = format!("{word} ");
            let text = typed(layout, Some(&folder.user), &keys);
            if text != keys {
                split.push((*layout, *word, text));
            }
        }
    }
    for word in WORDS {
        // Zhuyin right before it and right after it, without spaces: 你…好.
        let text = typed("standard", Some(&folder.user), &format!("su3{word}cl3"));
        if text != format!("你{word}好") {
            split.push(("standard", *word, text));
        }
    }
    assert!(split.is_empty(), "{split:?}");
    assert_ne!(typed("standard", None, "standup "), "standup ");
}

#[test]
fn listed_words_make_no_mixed_sentence_worse() {
    let samples = eval::parse_mixed(include_str!("../eval/mixed.tsv")).expect("the set parses");
    let dictionary = te_data::dictionary().expect("the built-in dictionary loads");
    let word_list = te_data::word_list();
    let folder = Folder::new("mixed", WORDS);
    let lines = |user| -> Vec<usize> {
        eval::run_mixed_with_user(&dictionary, word_list.as_ref(), user, &samples)
            .misses
            .iter()
            .map(|miss| miss.line)
            .collect()
    };
    let before = lines(None);
    let after = lines(Some(&folder.user));
    let worse: Vec<_> = after.iter().filter(|line| !before.contains(line)).collect();
    let better: Vec<_> = before.iter().filter(|line| !after.contains(line)).collect();
    assert!(worse.is_empty(), "lines typed worse: {worse:?}");
    let standup = samples
        .iter()
        .find(|sample| sample.text.contains("standup"))
        .expect("the set has the word")
        .line;
    assert!(better.contains(&&standup), "lines typed better: {better:?}");
}
