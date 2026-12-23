//! Files people edit, plugins bring and other devices send, damaged at random: reading them
//! never panics, and what was read is written so that it reads the same.

mod damage;

use std::path::PathBuf;

use damage::{over_damaged, over_damaged_text};
use te_core::keymap::Action;
use te_core::settings::{
    EXPORT_SECTIONS, merge_local_keys, normalize_for_sync_hash, preview_import,
};
use te_core::user_dict::{self, ENGLISH_LEARNED_HEADER, LEARNED_HEADER};
use te_core::zhuyin::Syllable;
use te_core::{
    Engine, Key, KeyEvent, Platform, Settings, UserDictionary, WordList, ZhuyinLayout, plugins,
};

const PLATFORMS: [Platform; 3] = [Platform::Windows, Platform::MacOs, Platform::Linux];

const SETTINGS: &str = "\
# te.ime settings
mode_scope = app
shift_toggle = left   # a comment
shift_tap_timeout_ms = 250
; another
candidate_select_keys = asdfghjkl
zhuyin_layout = eten41
punctuation_preset = mac
half_width_punctuation = ， 。 「
punct./ = 、
punct.\\ = ＼
punct.ctrl+[ = 【
key.global.toggle_mode = f9, tap:ctrl_l
key.comp.commit = enter, ctrl+m
key.cand.next = down
code_apps = code.exe, windowsterminal.exe
disabled_plugins = example-pack
unknown_setting = 3
";

const WORDS: &str = "# words\n輸入法\tㄕㄨ ㄖㄨˋ ㄈㄚˇ\n特\tㄊㄜˋ\n";
const ENGLISH: &str = "# words\nte.ime\nGPT4\nkubectl\n";
const LAYOUT_KEYS: &str = "1qaz2wsxedcrfv5tgbyhnujm8ik,9ol.0p;/-6347";
const LAYOUT_SYMBOLS: &str =
    "ㄅㄆㄇㄈㄉㄊㄋㄌㄍㄎㄏㄐㄑㄒㄓㄔㄕㄖㄗㄘㄙㄧㄨㄩㄚㄛㄜㄝㄞㄟㄠㄡㄢㄣㄤㄥㄦˊˇˋ˙";

fn learned() -> String {
    format!("{LEARNED_HEADER}\n她\tㄊㄚ\t3\t10\n輸入\tㄕㄨ ㄖㄨˋ\t1\t11\t她\n塔\tㄊㄚˇ\t0\t12\n")
}

fn learned_english() -> String {
    format!("{ENGLISH_LEARNED_HEADER}\napple\t3\t10\niPhone\t1\t11\npear\t0\t12\n")
}

fn type_a_little(engine: &mut Engine) {
    for key in "su3cl3hello ,1".chars() {
        engine.process_key(KeyEvent::press(Key::Char(key)));
    }
    for key in [Key::Down, Key::Space, Key::Enter, Key::Escape] {
        engine.process_key(KeyEvent::press(key));
    }
}

/// What the user does next counts, whatever the files say was done before.
fn learn_and_forget(user: &UserDictionary) {
    let syllable: Syllable = "ㄊㄚ".parse().unwrap();
    let reading = [syllable.code().unwrap()];
    let knows = |word: &str| user.words().lookup(&reading).iter().any(|w| w.text == word);
    user.learn(&reading, "薯");
    assert!(knows("薯"));
    assert!(user.forget_word(None, &reading, "薯"));
    assert!(!knows("薯"));
    user.learn_english("zebra");
    assert!(user.forget_english_word("zebra"));
}

/// A folder of the test's own, gone afterwards.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("te-damaged-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    fn write(&self, name: &str, bytes: &[u8]) {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Keys the file gives an action that has them anyway are not written, so the keys are compared
/// as they work.
fn assert_same(mut read: Settings, written: &Settings) {
    let mut written = written.clone();
    assert_eq!(read.keymap(), written.keymap());
    let select_keys = "candidate_select_keys";
    assert_eq!(read.value(select_keys), written.value(select_keys));
    read.reset_keys();
    written.reset_keys();
    assert_eq!(read, written);
}

#[test]
fn settings_read_back_as_they_are_written() {
    let local_keys = ["shift_toggle".to_owned(), "punct./".to_owned()];
    over_damaged_text(&[SETTINGS], |text| {
        for platform in PLATFORMS {
            let settings = Settings::parse(text, platform).settings;
            let read = |text: &str| Settings::parse(text, platform).settings;
            assert_same(read(&settings.write_into(text, platform)), &settings);
            assert_same(read(&settings.write_into("", platform)), &settings);
            let _ = settings.key_findings(platform);

            // What a device keeps of its own is not a change it has to send.
            let kept = merge_local_keys(text, "", &local_keys, platform);
            let hashed = |text: &str| normalize_for_sync_hash(text, &local_keys, platform);
            assert_eq!(hashed(&kept), hashed(text));
            let own = Settings::defaults(platform).shift_toggle;
            assert_eq!(read(&kept).shift_toggle, own);
        }
        let mut engine = Engine::new();
        engine.apply_settings(&Settings::parse(text, Platform::Linux).settings);
        type_a_little(&mut engine);
    });
}

#[test]
fn settings_to_import_are_shown_before_they_apply() {
    let settings = Settings::parse(SETTINGS, Platform::Linux).settings;
    let exported = settings.export(&EXPORT_SECTIONS, Platform::MacOs);
    over_damaged_text(&[&exported], |text| {
        let current = Settings::defaults(Platform::Linux);
        if let Ok(preview) = preview_import(&current, text, Platform::Linux) {
            assert!(!preview.summary(Platform::Linux).is_empty());
            assert_eq!(preview.changed.is_empty(), preview.settings == current);
        }
    });
}

#[test]
fn keys_and_layouts_are_read_or_refused() {
    let preset = Settings::defaults(Platform::Windows);
    let keys: String = Action::ALL
        .iter()
        .filter_map(|action| preset.value(&format!("key.{}", action.name())))
        .map(|keys| format!("{keys}\n"))
        .collect();
    over_damaged_text(&[&keys], |text| {
        let mut settings = Settings::defaults(Platform::Windows);
        for (action, value) in Action::ALL.iter().zip(text.lines()) {
            let key = format!("key.{}", action.name());
            if settings.set_value(&key, value) {
                let written = settings.value(&key).unwrap();
                let mut again = Settings::defaults(Platform::Windows);
                assert!(again.set_value(&key, &written), "{key} = {written}");
                assert_eq!(again.value(&key), Some(written));
            }
        }
    });
    let mut layout = "# te.ime keymap 1\n".to_owned();
    for (key, symbol) in LAYOUT_KEYS.chars().zip(LAYOUT_SYMBOLS.chars()) {
        layout.push_str(&format!("{key} = {symbol}\n"));
    }
    assert!(ZhuyinLayout::parse_custom(&layout).is_ok());
    over_damaged_text(&[&layout], |text| {
        let _ = ZhuyinLayout::parse_custom(text);
    });
}

#[test]
fn word_files_are_read_line_by_line() {
    let (learned, english) = (learned(), learned_english());
    over_damaged_text(&[WORDS, ENGLISH, &learned, &english], |text| {
        let user = UserDictionary::new();
        let _ = user.load_custom(text);
        let _ = user.load_pack(text);
        let _ = user.load_custom_english(text);
        let _ = WordList::from_text(text);
        let _ = user.load_learned(text);
        let _ = user.load_learned_english(text);

        let again = UserDictionary::new();
        again.load_learned(&user.learned_text()).unwrap();
        assert_eq!(again.learned_text(), user.learned_text());
        again
            .load_learned_english(&user.learned_english_text())
            .unwrap();
        assert_eq!(again.learned_english_text(), user.learned_english_text());

        learn_and_forget(&user);
    });
}

#[test]
fn a_folder_of_damaged_files_still_opens() {
    const END: &str = "\n== next file ==\n";
    const NAMES: [&str; 8] = [
        "user-phrases.txt",
        "user-english.txt",
        "learned/words.txt",
        "learned/en-words.txt",
        "learned/reset",
        "plugins/pack/plugin.ini",
        "plugins/pack/phrases.txt",
        "plugins/pack/english.txt",
    ];
    let folder = Folder::new("open");
    let files = [
        WORDS,
        ENGLISH,
        &learned(),
        &learned_english(),
        "# te.ime reset 1\n77\t9\n",
        "format = 1\nid = pack\nname = Pack\nversion = 1.0.0\nkind = data\n\
         license = Apache-2.0\nphrases = phrases.txt\nenglish_phrases = english.txt\n\
         min_te_ime = 0.1.0\nhomepage = https://example.org\n",
        WORDS,
        ENGLISH,
    ]
    .join(END);
    over_damaged(&[files.as_bytes()], |bytes| {
        let mut rest = bytes;
        for name in NAMES {
            let end = rest.windows(END.len()).position(|w| w == END.as_bytes());
            let (file, after) = end.map_or((rest, &b""[..]), |at| {
                (&rest[..at], &rest[at + END.len()..])
            });
            folder.write(name, file);
            rest = after;
        }
        let _ = plugins::list(&folder.0);
        let user = UserDictionary::open(&folder.0, true);
        learn_and_forget(&user);
        user.refresh();
        let state = user_dict::read_learned_state(&folder.0);
        let _ = user_dict::import_learned(&folder.0, &state.text);
        let _ = user_dict::import_learned_english(&folder.0, &state.english_text);
        let _ = user_dict::forget_learned(&folder.0, None);
        let _ = std::fs::remove_dir_all(folder.0.join("learned"));
    });
}
