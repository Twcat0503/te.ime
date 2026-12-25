//! Golden key-sequence tests: keys in, document text and preedit out.
//!
//! Key notation: plain characters are key presses (a literal space is the Space key);
//! `{enter}` `{bs}` `{esc}` `{tab}` `{left}` `{right}` `{up}` `{down}` `{ins}` `{f1}`–`{f24}` are named keys;
//! `{K-enter}` is the keypad's Enter; `{lctrl}` / `{rctrl}` tap the left / right Control on its
//! own; `{shift}` / `{rshift}` tap the left /
//! holds it for N ms first; `{shift-down}` / `{shift-up}` press and release left Shift separately;
//! `{S-x}` types `x` while holding left Shift, as a US layout reports it (`{S-<}` is Shift+comma,
//! `{S-}}` Shift+]); `{S-space}` `{S-left}` `{S-right}` `{S-del}` `{S-bs}` `{S-enter}` press
//! that named key with left Shift held; `{C-x}` presses `x` with Control held, `{CS-x}` presses
//! `x` with Control and left Shift held (`x` as the frontend reports it: `!` on Windows and
//! Linux, `1` on macOS), `{A-x}` / `{AS-x}` press `x` with Alt / Alt+Shift held, `{ctrl}`
//! presses and releases Control on its own; `{s-x}` presses Super (⌘), `x` and releases Super,
//! as macOS reports a shortcut, `{super}` presses and releases Super on its own; `{K-x}` presses
//! `x` on the numeric keypad;
//! `{caps}` toggles Caps Lock for the keys after it; `{blur}` is focus leaving the text field
//! (another window, an input method switch, a mouse click), where the frontend ends the
//! composition with `Engine::flush`; `{game}` is the application losing its text field (a game
//! back in play) and `{field}` a text field taking focus again, which the frontend reports with
//! `Engine::set_text_field`; `{field:xy}` reports it with the keys `x` and `y` that may have
//! opened it, pressed where the engine did not see them (`?` and capitals with Shift held, as a
//! US layout reports them). Without a text field the frontend hands the engine only Shift and
//! Control, other keys as a bare modifier, unless the engine is in a game, which sees every key;
//! those keys go to the application, not the document. "Document" simulates the application:
//! committed text plus the keys the engine let through.

use std::sync::{Arc, OnceLock};

use te_core::dict::{Builder, Dictionary};
use te_core::{
    BareInitial, BuiltInLayout, CANDIDATES_PER_PAGE, CapsLockCase, Engine, EnglishWords, Hotkey,
    Key, KeyEvent, MarkSet, Mode, Modifiers, Platform, PunctuationPreset, Settings, Side,
    UserDictionary, WordList, ZhuyinLayout,
};

struct Case {
    keys: &'static str,
    document: &'static str,
    preedit: &'static str,
}

#[rustfmt::skip]
const CASES: &[Case] = &[
    // Unfinished readings show the keys as typed; a tone completes the reading. Without a
    // dictionary, completed readings are shown and committed as Zhuyin
    Case { keys: "5k", document: "", preedit: "5k" },
    Case { keys: "5k4", document: "", preedit: "ㄓㄜˋ" },
    Case { keys: "5k{enter}", document: "5k", preedit: "" },
    Case { keys: "su3cl3{enter}", document: "ㄋㄧˇㄏㄠˇ", preedit: "" },
    Case { keys: "5j/ ", document: "", preedit: "ㄓㄨㄥ" },
    Case { keys: "5j/ {enter}", document: "ㄓㄨㄥ", preedit: "" },
    Case { keys: "su3cl{bs}{bs}", document: "", preedit: "ㄋㄧˇ" },
    Case { keys: "su3{bs}", document: "", preedit: "" },
    Case { keys: "su{esc}", document: "", preedit: "" },
    Case { keys: "su3=", document: "ㄋㄧˇ=", preedit: "" },
    Case { keys: "su33", document: "", preedit: "ㄋㄧˇ3" },
    Case { keys: "{enter}", document: "\n", preedit: "" },
    Case { keys: " ", document: " ", preedit: "" },
    Case { keys: "3", document: "3", preedit: "" },
    // Keys must follow the slot order (initial, medial, rime); the first key that cannot makes
    // them English until Space (docs/adr/0017-smart-english-detection.md). Without a
    // dictionary any reading in that order converts
    Case { keys: "1q", document: "", preedit: "1q" },
    Case { keys: "1q8 ", document: "1q8 ", preedit: "" },
    Case { keys: "1q{bs}8 ", document: "", preedit: "ㄅㄚ" },
    // ... except a bare initial ended by Space, which is English
    // (docs/adr/0019-split-english-before-zhuyin.md decision 8)
    Case { keys: "a ", document: "a ", preedit: "" },
    Case { keys: "t ", document: "", preedit: "ㄔ" },
    Case { keys: "hello", document: "", preedit: "hello" },
    Case { keys: "hello{enter}", document: "hello", preedit: "" },
    Case { keys: "hello world ", document: "hello world ", preedit: "" },
    Case { keys: "abc3 ", document: "abc3 ", preedit: "" },
    Case { keys: "don't ", document: "don't ", preedit: "" },
    Case { keys: "e.g. ", document: "e.g. ", preedit: "" },
    Case { keys: "ok su3", document: "ok ", preedit: "ㄋㄧˇ" },
    Case { keys: "{caps}hello ", document: "HELLO ", preedit: "" },
    // Next to Chinese, English and its space stay in the composition
    Case { keys: "su3ok", document: "", preedit: "ㄋㄧˇok" },
    Case { keys: "su3ok cl3", document: "", preedit: "ㄋㄧˇok ㄏㄠˇ" },
    Case { keys: "su3ok cl3{enter}", document: "ㄋㄧˇok ㄏㄠˇ", preedit: "" },
    // A Space with no unfinished keys is a space in the composition after Chinese, and with no
    // Chinese composed it is committed with the rest (docs/adr/0018-space-after-chinese.md)
    Case { keys: "su3 ", document: "", preedit: "ㄋㄧˇ " },
    Case { keys: "su3  ", document: "", preedit: "ㄋㄧˇ  " },
    Case { keys: "su3 ok cl3{enter}", document: "ㄋㄧˇ ok ㄏㄠˇ", preedit: "" },
    Case { keys: "su3cl3{left} ", document: "", preedit: "ㄋㄧˇ ㄏㄠˇ" },
    Case { keys: "su{shift}ok{shift} ", document: "suok ", preedit: "" },
    // Shift+letter makes the keys it joins English, and with nothing composed it starts the
    // composition: the keys after it continue the word until Space or Enter commits it
    Case { keys: "su{S-A} ", document: "suA ", preedit: "" },
    Case { keys: "su3{S-A}b ", document: "", preedit: "ㄋㄧˇAb " },
    Case { keys: "su{S-A}{bs}3", document: "", preedit: "ㄋㄧˇ" },
    Case { keys: "{S-H}i ", document: "Hi ", preedit: "" },
    Case { keys: "{S-H}i su3", document: "Hi ", preedit: "ㄋㄧˇ" },
    Case { keys: "{S-H}i{enter}su3", document: "Hi", preedit: "ㄋㄧˇ" },
    // A mode switch keeps the composition, English included, and the keys continue it
    Case { keys: "{S-H}{shift}{shift}su3", document: "", preedit: "Hsu3" },
    // Shortcuts go to the application; the composition stays
    Case { keys: "su{C-c}", document: "", preedit: "su" },
    Case { keys: "su3{C-c}", document: "", preedit: "ㄋㄧˇ" },
    Case { keys: "su3{ctrl}", document: "", preedit: "ㄋㄧˇ" },
    // Shift+letter gives uppercase English in the composition, which it opens if none is
    Case { keys: "{S-A}", document: "", preedit: "A" },
    Case { keys: "su3{S-A}", document: "", preedit: "ㄋㄧˇA" },
    Case { keys: "su{S-A}", document: "", preedit: "suA" },
    // Lone Shift toggles Smart <-> English; the composition is kept, not committed
    Case { keys: "{shift}su3", document: "su3", preedit: "" },
    Case { keys: "{rshift}su3", document: "su3", preedit: "" },
    Case { keys: "{shift}{shift}su3", document: "", preedit: "ㄋㄧˇ" },
    Case { keys: "{shift}ab cd", document: "ab cd", preedit: "" },
    Case { keys: "su{shift}ok", document: "", preedit: "suok" },
    Case { keys: "su3{shift}a b", document: "", preedit: "ㄋㄧˇa b" },
    Case { keys: "su3{shift}ok{bs}", document: "", preedit: "ㄋㄧˇo" },
    Case { keys: "su3{shift}ok{enter}", document: "ㄋㄧˇok", preedit: "" },
    Case { keys: "su3{shift}ok{shift}cl3{enter}", document: "ㄋㄧˇokㄏㄠˇ", preedit: "" },
    // Shift held longer than the tap timeout (default 250 ms) is not a tap
    Case { keys: "{shift:250}su3", document: "su3", preedit: "" },
    Case { keys: "{shift:251}su3", document: "", preedit: "ㄋㄧˇ" },
    Case { keys: "su{rshift:1000}3", document: "", preedit: "ㄋㄧˇ" },
    // Caps Lock only uppercases by default: Zhuyin keeps working in Smart mode, the keys of an
    // unfinished reading show in uppercase, and English is uppercase; the mode is unchanged
    Case { keys: "{caps}5k", document: "", preedit: "5K" },
    Case { keys: "{caps}5k4", document: "", preedit: "ㄓㄜˋ" },
    Case { keys: "{caps}5k{enter}", document: "5K", preedit: "" },
    Case { keys: "{caps}su3cl3{enter}", document: "ㄋㄧˇㄏㄠˇ", preedit: "" },
    Case { keys: "{caps}5j/ ", document: "", preedit: "ㄓㄨㄥ" },
    Case { keys: "{caps}su{caps}3", document: "", preedit: "ㄋㄧˇ" },
    Case { keys: "su3{caps}5k", document: "", preedit: "ㄋㄧˇ5K" },
    Case { keys: "{caps}5k{shift}ab", document: "", preedit: "5KAB" },
    Case { keys: "{caps}{shift}ab", document: "AB", preedit: "" },
    // ... and Shift+letter types lowercase English, in either mode
    Case { keys: "{caps}{S-A}", document: "", preedit: "a" },
    Case { keys: "{caps}5k{S-A}", document: "", preedit: "5Ka" },
    Case { keys: "su3{caps}{S-A}{S-B}", document: "", preedit: "ㄋㄧˇab" },
    Case { keys: "{caps}{shift}{S-A}b", document: "aB", preedit: "" },
    // A lone Shift still toggles the mode while Caps Lock is on
    Case { keys: "{caps}{shift}{caps}su3", document: "su3", preedit: "" },
    // Keypad keys always type their own character
    Case { keys: "{K-1}{K-/}{K-.}", document: "1/.", preedit: "" },
    Case { keys: "su3{K-1}", document: "", preedit: "ㄋㄧˇ1" },
    // Focus leaving commits the composition exactly as shown, once (never lost, e.g. on a mouse
    // click); the mode is kept and a held Shift no longer counts as a tap
    Case { keys: "5k{blur}", document: "5k", preedit: "" },
    Case { keys: "{caps}5k{blur}", document: "5K", preedit: "" },
    Case { keys: "su3cl{blur}", document: "ㄋㄧˇcl", preedit: "" },
    Case { keys: "su3{shift}ok{blur}", document: "ㄋㄧˇok", preedit: "" },
    Case { keys: "su3{blur}{blur}", document: "ㄋㄧˇ", preedit: "" },
    Case { keys: "{blur}", document: "", preedit: "" },
    Case { keys: "su3{blur}cl3", document: "ㄋㄧˇ", preedit: "ㄏㄠˇ" },
    Case { keys: "su{shift}{blur}ok", document: "suok", preedit: "" },
    Case { keys: "su{shift-down}{blur}{shift-up}cl3", document: "su", preedit: "ㄏㄠˇ" },
    Case { keys: "{shift-down}{blur}{shift-up}su3", document: "", preedit: "ㄋㄧˇ" },
    // The cursor moves between completed syllables and English characters; new syllables go
    // in at the cursor and Backspace deletes before it. Without a dictionary ↓ does nothing
    Case { keys: "su3cl3{left}{bs}{enter}", document: "ㄏㄠˇ", preedit: "" },
    Case { keys: "su3{left}cl3{enter}", document: "ㄏㄠˇㄋㄧˇ", preedit: "" },
    Case { keys: "su3{down}", document: "", preedit: "ㄋㄧˇ" },
    Case { keys: "{left}{down}", document: "", preedit: "" },
    Case { keys: "{del}{home}{end}{pgup}{pgdn}", document: "", preedit: "" },
];

/// macOS convention (vChewing, McBopomofo): Caps Lock types plain English in lowercase unless
/// Shift is held; the engine commits the letter itself because the application would
/// uppercase it.
#[rustfmt::skip]
const LOWERCASE_CAPS_LOCK_CASES: &[Case] = &[
    Case { keys: "{caps}su3", document: "su3", preedit: "" },
    Case { keys: "{caps}5k", document: "5k", preedit: "" },
    Case { keys: "su3{caps}ab", document: "", preedit: "ㄋㄧˇab" },
    Case { keys: "{caps}{S-A}b", document: "Ab", preedit: "" },
    Case { keys: "su3{caps}{S-A}b", document: "", preedit: "ㄋㄧˇAb" },
    Case { keys: "{caps}{shift}{caps}su3", document: "su3", preedit: "" },
    // Plain English: symbols are not Chinese punctuation (docs/adr/0020-chinese-punctuation.md)
    Case { keys: "{caps}{S-<}[", document: "<[", preedit: "" },
];

/// With a dictionary, completed readings show and commit as the best conversion
/// (docs/adr/0011-dictionary-format-and-conversion.md) of `tests/fixtures/mini-dict.tsv`.
#[rustfmt::skip]
const DICTIONARY_CASES: &[Case] = &[
    Case { keys: "5k4", document: "", preedit: "這" },
    Case { keys: "5k3", document: "", preedit: "者" },
    Case { keys: "5k4ek7", document: "", preedit: "這個" },
    Case { keys: "gj ", document: "", preedit: "書" },
    // A longer word beats the characters that make it up, but only where it fits
    Case { keys: "gj bj4", document: "", preedit: "輸入" },
    Case { keys: "gj bj4z83", document: "", preedit: "輸入法" },
    Case { keys: "gj bj4z83{enter}", document: "輸入法", preedit: "" },
    Case { keys: "su3cl3{enter}", document: "你好", preedit: "" },
    // Unfinished keys stay as typed after the converted text
    Case { keys: "gj bj", document: "", preedit: "書bj" },
    // Backspace removes the last syllable and the rest is converted again
    Case { keys: "gj bj4{bs}", document: "", preedit: "書" },
    // Keys that cannot become a reading the dictionary knows are English
    // (docs/adr/0017-smart-english-detection.md)
    Case { keys: "5j/ ", document: "5j/ ", preedit: "" },
    Case { keys: "su35j/ ", document: "", preedit: "你5j/ " },
    Case { keys: "5k6 ", document: "5k6 ", preedit: "" },
    Case { keys: "5k6{bs}4", document: "", preedit: "這" },
    Case { keys: "su3hello cl3{enter}", document: "你hello 好", preedit: "" },
    Case { keys: "su3 hello cl3{enter}", document: "你 hello 好", preedit: "" },
    // A space splits the conversion
    Case { keys: "su3 cl3", document: "", preedit: "你 好" },
    // A reading that is also an English word or a number is Zhuyin
    Case { keys: "up ", document: "", preedit: "音" },
    Case { keys: "co ", document: "", preedit: "黑" },
    Case { keys: "t ", document: "", preedit: "吃" },
    Case { keys: "284", document: "", preedit: "大" },
    // English splits the conversion
    Case { keys: "gj {shift}ok{shift}bj4", document: "", preedit: "書ok入" },
    // Committing before a key the application receives, and focus leaving, commit the
    // conversion
    Case { keys: "su3=", document: "你=", preedit: "" },
    Case { keys: "gj bj4{blur}", document: "輸入", preedit: "" },
];

/// Chinese punctuation in Smart mode (docs/adr/0020-chinese-punctuation.md), with
/// `tests/fixtures/mini-dict.tsv`.
#[rustfmt::skip]
const PUNCTUATION_CASES: &[Case] = &[
    // Shift+symbols in the table type Chinese punctuation; with nothing composed it is committed
    Case { keys: "{S-<}{S->}", document: "，。", preedit: "" },
    Case { keys: "{S-:}{S-\"}{S-?}{S-!}", document: "：；？！", preedit: "" },
    Case { keys: "{S-{}{S-}}{S-(}{S-)}{S-~}", document: "『』（）～", preedit: "" },
    // ... and so do ' [ ] without Shift
    Case { keys: "'[]", document: "、「」", preedit: "" },
    // In a composition the punctuation goes in at the cursor and splits the conversion
    Case { keys: "su3cl3{S-<}", document: "", preedit: "你好，" },
    Case { keys: "su3{S-<}cl3{S->}{enter}", document: "你，好。", preedit: "" },
    Case { keys: "su3[cl3]{enter}", document: "你「好」", preedit: "" },
    Case { keys: "su3'cl3", document: "", preedit: "你、好" },
    Case { keys: "gj {S-<}bj4", document: "", preedit: "書，入" },
    Case { keys: "su3cl3{left}{S-<}", document: "", preedit: "你，好" },
    Case { keys: "su3{S-<}{bs}", document: "", preedit: "你" },
    Case { keys: "su3{S-<} ", document: "", preedit: "你， " },
    // After English or unfinished keys, Shift+symbols are still punctuation; the keys stay as
    // typed
    Case { keys: "ok{S-<}", document: "", preedit: "ok，" },
    Case { keys: "ok{S-<}su3{enter}", document: "ok，你", preedit: "" },
    Case { keys: "su3ok{S-?}", document: "", preedit: "你ok？" },
    Case { keys: "su{S-<}", document: "", preedit: "su，" },
    Case { keys: "{S-H}i{S-!}", document: "", preedit: "Hi！" },
    // With no Chinese composed, Space still commits everything
    Case { keys: "ok{S-<} ", document: "ok， ", preedit: "" },
    // Without Shift, ' [ ] after unfinished keys (English, or a reading without its tone) are
    // part of an English word, one that starts with Shift included
    Case { keys: "don't ", document: "don't ", preedit: "" },
    Case { keys: "su'", document: "", preedit: "su'" },
    Case { keys: "a[0] ", document: "a[0] ", preedit: "" },
    Case { keys: "{S-I}'m ", document: "I'm ", preedit: "" },
    // Keys not in the table are unchanged, Control+symbol included
    Case { keys: "{S-@}`", document: "@`", preedit: "" },
    Case { keys: "su3{S-@}", document: "", preedit: "你@" },
    Case { keys: "su3{C-,}", document: "", preedit: "你" },
    // English mode types the key itself
    Case { keys: "{shift}{S-<}[", document: "<[", preedit: "" },
    Case { keys: "su3{shift}{S-<}[", document: "", preedit: "你<[" },
    // An open candidate list closes and the key is then handled as usual
    Case { keys: "w8 {down}{S-<}", document: "", preedit: "他，" },
    // Caps Lock only uppercases letters
    Case { keys: "{caps}{S-<}", document: "，", preedit: "" },
];

/// `chinese_punctuation = off` (docs/adr/0023-user-settings.md): Smart mode types half-width
/// punctuation (docs/adr/0034-punctuation-width.md), with `tests/fixtures/mini-dict.tsv`.
#[rustfmt::skip]
const NO_CHINESE_PUNCTUATION_CASES: &[Case] = &[
    // Shift+, Shift+. and Shift+' type the comma, period and semicolon, whose own keys are
    // Zhuyin keys: committed, or put in the composition like other punctuation
    Case { keys: "{S-<}{S->}{S-\"}", document: ",.;", preedit: "" },
    Case { keys: "su3cl3{S-<}", document: "", preedit: "你好," },
    Case { keys: "su3{S-<}cl3{S->}{enter}", document: "你,好.", preedit: "" },
    Case { keys: "ok{S-<} ", document: "ok, ", preedit: "" },
    Case { keys: "{S-H}i{S-<}", document: "", preedit: "Hi," },
    Case { keys: "{caps}{S-<}", document: ",", preedit: "" },
    // Other Shift+symbols are the key's own character, as before: the application types them,
    // or a composition takes them
    Case { keys: "{S-!}{S-?}{S-:}{S-(}{S-)}{S-~}{S-{}{S-}}", document: "!?:()~{}", preedit: "" },
    Case { keys: "su3cl3{S-(}", document: "", preedit: "你好(" },
    // ' [ ] commit the composition and go to the application
    Case { keys: "'[]", document: "'[]", preedit: "" },
    Case { keys: "su3[", document: "你[", preedit: "" },
    Case { keys: "su3'cl3", document: "你'", preedit: "好" },
    // After unfinished keys they still belong to an English word
    Case { keys: "don't ", document: "don't ", preedit: "" },
    Case { keys: "su'", document: "", preedit: "su'" },
    Case { keys: "{S-I}'m ", document: "I'm ", preedit: "" },
    // English mode types the key itself
    Case { keys: "{shift}{S-<}", document: "<", preedit: "" },
];

/// `half_width_punctuation = ， （ ） ～ 「` (docs/adr/0034-punctuation-width.md): with
/// full-width punctuation on, these marks stay half-width and the others are full-width, with
/// `tests/fixtures/mini-dict.tsv`.
#[rustfmt::skip]
const HALF_WIDTH_MARKS_CASES: &[Case] = &[
    Case { keys: "{S-<}{S->}", document: ",。", preedit: "" },
    Case { keys: "{S-(}{S-)}{S-~}{S-?}", document: "()~？", preedit: "" },
    Case { keys: "su3{S-(}cl3{S-)}{S-<}{enter}", document: "你(好),", preedit: "" },
    Case { keys: "[]", document: "[」", preedit: "" },
    Case { keys: "su3[cl3", document: "你[", preedit: "好" },
];

/// `punctuation_toggle_key = ctrl+.` (docs/adr/0034-punctuation-width.md): in Smart mode the
/// key switches between full-width and half-width punctuation, keeping the composition, with
/// `tests/fixtures/mini-dict.tsv`.
#[rustfmt::skip]
const PUNCTUATION_TOGGLE_CASES: &[Case] = &[
    Case { keys: "{C-.}{S-<}", document: ",", preedit: "" },
    Case { keys: "{C-.}{C-.}{S-<}", document: "，", preedit: "" },
    Case { keys: "{C-.}[{S-\"}", document: "[;", preedit: "" },
    Case { keys: "su3{C-.}{S-<}cl3{C-.}{S->}", document: "", preedit: "你,好。" },
    Case { keys: "su{C-.}", document: "", preedit: "su" },
    // An open candidate list stays open
    Case { keys: "w8 {down}{C-.}{S-<}", document: "", preedit: "他," },
    // In English mode the key is the application's shortcut, and the width stays
    Case { keys: "{shift}{C-.}{shift}{S-<}", document: "，", preedit: "" },
    // Other Control keys stay shortcuts
    Case { keys: "su3{C-,}{S-<}", document: "", preedit: "你，" },
    // A Shift tap around the key still switches the mode only when lone
    Case { keys: "{shift-down}{C-.}{shift-up}{S-<}", document: ",", preedit: "" },
];

/// `punctuation_toggle_key = ctrl+shift+.`, reported as `>` by Windows and Linux and as `.` by
/// macOS, and `shift+space`.
#[rustfmt::skip]
const SHIFTED_PUNCTUATION_TOGGLE_CASES: &[Case] = &[
    Case { keys: "{CS->}{S-<}", document: ",", preedit: "" },
    Case { keys: "{CS-.}{S-<}", document: ",", preedit: "" },
    Case { keys: "{C-.}{S-<}", document: "，", preedit: "" },
];

#[rustfmt::skip]
const SHIFT_SPACE_PUNCTUATION_TOGGLE_CASES: &[Case] = &[
    Case { keys: "{S-space}{S-<}", document: ",", preedit: "" },
    Case { keys: "su3{S-space}{S-<}", document: "", preedit: "你," },
    // Without Shift, Space is a space
    Case { keys: "su3 {S-<}", document: "", preedit: "你 ，" },
];

/// `ctrl_punctuation = on` (requirement F-10, docs/adr/0023-user-settings.md): Control with
/// the keys of McBopomofo's `_ctrl_punctuation_` types Chinese punctuation in Smart mode, with
/// `tests/fixtures/mini-dict.tsv`.
#[rustfmt::skip]
const CTRL_PUNCTUATION_CASES: &[Case] = &[
    Case { keys: "{C-,}{C-.}", document: "，。", preedit: "" },
    Case { keys: "{C-'}{C-;}{C-/}", document: "、；？", preedit: "" },
    Case { keys: "{CS-!}", document: "！", preedit: "" },
    Case { keys: "{CS-1}", document: "！", preedit: "" },
    // Like other punctuation it joins a composition at the cursor and splits the conversion
    Case { keys: "su3{C-,}", document: "", preedit: "你，" },
    Case { keys: "su3{C-,}cl3{C-.}{enter}", document: "你，好。", preedit: "" },
    Case { keys: "su{C-,}", document: "", preedit: "su，" },
    Case { keys: "su3cl3{left}{C-,}", document: "", preedit: "你，好" },
    Case { keys: "w8 {down}{C-,}", document: "", preedit: "他，" },
    // Other Control keys, and English mode, stay shortcuts for the application
    Case { keys: "su3{C-a}", document: "", preedit: "你" },
    Case { keys: "su3{C-[}", document: "", preedit: "你" },
    Case { keys: "{C-1}", document: "", preedit: "" },
    Case { keys: "{shift}{C-,}", document: "", preedit: "" },
    Case { keys: "su3{shift}{C-,}", document: "", preedit: "你" },
];

/// Windows commits the composition before a shortcut (ISSUE-0012); Control+punctuation is
/// typed, not a shortcut, so it does not commit.
#[rustfmt::skip]
const CTRL_PUNCTUATION_ON_WINDOWS_CASES: &[Case] = &[
    Case { keys: "su3{C-,}", document: "", preedit: "你，" },
    Case { keys: "su3{C-,}{C-a}", document: "你，", preedit: "" },
    Case { keys: "su3{C-[}", document: "你", preedit: "" },
];

/// Windows text services: applications such as Notepad end a composition themselves on a
/// shortcut and drop the key, so Ctrl+A took two presses. The composition is committed as
/// shown first and the shortcut then acts on the document (ISSUE-0012).
#[rustfmt::skip]
const COMMIT_ON_SHORTCUT_CASES: &[Case] = &[
    Case { keys: "su{C-a}", document: "su", preedit: "" },
    Case { keys: "su3{C-a}", document: "你", preedit: "" },
    Case { keys: "su3{shift}ok{C-a}", document: "你ok", preedit: "" },
    Case { keys: "w8 {down}{C-a}", document: "他", preedit: "" },
    Case { keys: "su3{C-a}cl3", document: "你", preedit: "好" },
    Case { keys: "su3{s-a}", document: "你", preedit: "" },
    // Control or Super on its own is not a shortcut yet, and with nothing composed nothing is
    // committed
    Case { keys: "su3{ctrl}", document: "", preedit: "你" },
    Case { keys: "su3{super}", document: "", preedit: "你" },
    Case { keys: "{C-a}su3", document: "", preedit: "你" },
];

/// macOS also commits as soon as Super (⌘) goes down, before the shortcut key arrives, with
/// `tests/fixtures/mini-dict.tsv`.
#[rustfmt::skip]
const COMMIT_ON_SUPER_PRESS_CASES: &[Case] = &[
    Case { keys: "su3{super}", document: "你", preedit: "" },
    Case { keys: "su{super}", document: "su", preedit: "" },
    Case { keys: "w8 {down}{super}", document: "他", preedit: "" },
    Case { keys: "su3{s-a}", document: "你", preedit: "" },
    Case { keys: "su3{s-a}cl3", document: "你", preedit: "好" },
    // Control still waits for the shortcut key, and with nothing composed nothing is committed
    Case { keys: "su3{ctrl}", document: "", preedit: "你" },
    Case { keys: "su3{C-a}", document: "你", preedit: "" },
    Case { keys: "{super}su3", document: "", preedit: "你" },
];

/// English or a number typed without a space before Zhuyin splits where a word ends
/// (docs/adr/0019-split-english-before-zhuyin.md), with `tests/fixtures/mini-dict.tsv` and
/// `tests/fixtures/mini-words.txt`.
#[rustfmt::skip]
const WORD_LIST_CASES: &[Case] = &[
    // The keys after a listed word or a number become a syllable at its tone key or Space
    Case { keys: "iphoneq9 ", document: "", preedit: "iphone拍" },
    Case { keys: "i{S-P}honeq9 5l4{enter}", document: "iPhone拍照", preedit: "" },
    Case { keys: "su3iphoneq9 ", document: "", preedit: "你iphone拍" },
    // A word that starts with Shift is English keys too (docs/adr/0021-zhuyin-after-english.md)
    Case { keys: "{S-I}phoneq9 ", document: "", preedit: "Iphone拍" },
    Case { keys: "{S-I}phoneq9 5l4{enter}", document: "Iphone拍照", preedit: "" },
    Case { keys: "2026su06", document: "", preedit: "2026年" },
    Case { keys: "2au/6", document: "", preedit: "2名" },
    Case { keys: "jpg4", document: "", preedit: "jp是" },
    // The keys after the split are read afresh
    Case { keys: "iphoneq9 5l", document: "", preedit: "iphone拍5l" },
    Case { keys: "iphoneq9 5l4{bs}", document: "", preedit: "iphone拍" },
    // Several ways to split: before the commonest syllable, whichever word is longer
    // (docs/issues/0028-english-split-takes-a-longer-word.md), or after a number the longest one
    Case { keys: "catsu3", document: "", preedit: "cat你" },
    Case { keys: "catsu4", document: "", preedit: "cats意" },
    Case { keys: "25l4", document: "", preedit: "2照" },
    // No split: a listed word as a whole, a word not listed, a syllable of digit keys only,
    // a one-key syllable ended by Space, a letter typed with Shift
    Case { keys: "normal ", document: "normal ", preedit: "" },
    Case { keys: "log4", document: "", preedit: "log4" },
    Case { keys: "xyzq9 ", document: "xyzq9 ", preedit: "" },
    Case { keys: "win10 ", document: "win10 ", preedit: "" },
    Case { keys: "jpg ", document: "jpg ", preedit: "" },
    Case { keys: "iphone{S-Q}9 ", document: "iphoneQ9 ", preedit: "" },
    // Backspace right after a split deletes the syllable like any converted one: the word stays,
    // and Zhuyin typed after it is read afresh and splits as before
    // (docs/adr/0021-zhuyin-after-english.md)
    Case { keys: "iphoneq9 {bs}", document: "", preedit: "iphone" },
    Case { keys: "iphoneq9 {bs} ", document: "iphone ", preedit: "" },
    Case { keys: "iphoneq9 {bs}{bs}", document: "", preedit: "iphon" },
    Case { keys: "jpg4{bs}", document: "", preedit: "jp" },
    Case { keys: "su3iphoneq9 {bs}", document: "", preedit: "你iphone" },
    Case { keys: "su3iphoneq9 {bs} cl3{enter}", document: "你iphone 好", preedit: "" },
    Case { keys: "iphoneq9 {bs}q9 ", document: "", preedit: "iphone拍" },
    Case { keys: "iphoneq9 5l4{bs}{bs}", document: "", preedit: "iphone" },
];

/// Syllables typed with number keys only that are a number in Smart mode
/// (docs/adr/0044-numbers-in-smart-mode.md), with `tests/fixtures/mini-dict.tsv` and
/// `tests/fixtures/mini-words.txt`.
#[rustfmt::skip]
const NUMBER_CASES: &[Case] = &[
    // On its own a syllable of number keys is Chinese, as before
    Case { keys: "194", document: "", preedit: "拜" },
    Case { keys: "10 ", document: "", preedit: "班" },
    Case { keys: "{enter}10 ", document: "\n", preedit: "班" },
    // Next to a digit it is part of the number, also a digit that is still a reading's keys
    Case { keys: "1945", document: "", preedit: "1945" },
    Case { keys: "1945{enter}", document: "1945", preedit: "" },
    Case { keys: "1943{enter}", document: "1943", preedit: "" },
    Case { keys: "1945su06{enter}", document: "1945年", preedit: "" },
    Case { keys: "su31945su06{enter}", document: "你1945年", preedit: "" },
    // ... but not next to Zhuyin keys that go on to Chinese
    Case { keys: "1945k", document: "", preedit: "拜5k" },
    Case { keys: "1945k4", document: "", preedit: "拜這" },
    // Backspace edits a number as the text it shows
    Case { keys: "1945{bs}", document: "", preedit: "194" },
    Case { keys: "1945{bs}{bs}{enter}", document: "19", preedit: "" },
    // A colon after a digit is half-width, so times and ratios keep their digits
    Case { keys: "10{S-:}10{enter}", document: "10:10", preedit: "" },
    Case { keys: "3{S-:}04", document: "3:", preedit: "04" },
    Case { keys: "3{S-:}04{enter}", document: "3:04", preedit: "" },
    Case { keys: "su3 3{S-:}04{enter}", document: "你 3:04", preedit: "" },
    Case { keys: "su3{S-:}", document: "", preedit: "你：" },
    Case { keys: "{S-:}", document: "：", preedit: "" },
    // Set apart by spaces, English or punctuation on both sides it is a number
    Case { keys: "ok 10 ", document: "ok ", preedit: "10 " },
    Case { keys: "ok 10 cats ", document: "ok 10 cats ", preedit: "" },
    Case { keys: "ok 10 {enter}", document: "ok 10 ", preedit: "" },
    Case { keys: "ok 194 cats{enter}", document: "ok 194 cats", preedit: "" },
    Case { keys: "su3 10 ek7{enter}", document: "你 10 個", preedit: "" },
    Case { keys: "su3{S-<}10 ek7{enter}", document: "你，10 個", preedit: "" },
    Case { keys: "su3 204 cl3{enter}", document: "你 204 好", preedit: "" },
    Case { keys: "ok 10 {bs}", document: "ok ", preedit: "10" },
    // ... unless it forms a word with the Chinese next to it, or keys that may still do so follow
    Case { keys: "ok 5 2l4", document: "ok ", preedit: "知道" },
    Case { keys: "ok 5 2l", document: "ok ", preedit: "知2l" },
    Case { keys: "su3 5 2l4{enter}", document: "你 知道", preedit: "" },
    // Chinese on one side keeps it Chinese, as does the end of the composition after a tone key
    Case { keys: "su310 ", document: "", preedit: "你班" },
    Case { keys: "ok 194", document: "ok ", preedit: "拜" },
];

/// The keys as typed in the candidates of number keys (docs/adr/0044-numbers-in-smart-mode.md),
/// with `tests/fixtures/mini-dict.tsv`.
#[rustfmt::skip]
const NUMBER_CANDIDATE_CASES: &[CandidateCase] = &[
    // First in their length, so a number turned Chinese can be chosen back ...
    CandidateCase { keys: "194{down}", document: "", preedit: "拜", cursor: 1, candidates: "194 [拜]" },
    CandidateCase { keys: "194{down}1", document: "", preedit: "194", cursor: 3, candidates: "" },
    CandidateCase { keys: "194{down}1{enter}{enter}194", document: "194\n", preedit: "拜", cursor: 1, candidates: "" },
    // Right after a committed digit it is part of that number
    CandidateCase { keys: "194{down}1{enter}194", document: "194", preedit: "194", cursor: 3, candidates: "" },
    CandidateCase { keys: "194{down}1{bs}", document: "", preedit: "19", cursor: 2, candidates: "" },
    // ... and Chinese shown as a number too
    CandidateCase { keys: "ok 194 {left}{down}", document: "ok ", preedit: "194 ", cursor: 3, candidates: "[194] 拜" },
    CandidateCase { keys: "ok 194 {left}{down}2{enter}", document: "ok 拜 ", preedit: "", cursor: 0, candidates: "" },
    // Zhuyin keys that are not all digits get no such candidate
    CandidateCase { keys: "5k4{down}", document: "", preedit: "這", cursor: 1, candidates: "[這]" },
];

struct CandidateCase {
    keys: &'static str,
    document: &'static str,
    preedit: &'static str,
    /// Caret position in the preedit, in characters.
    cursor: usize,
    /// The open candidate page, space-separated, with the highlighted one in brackets; empty
    /// when no list is open.
    candidates: &'static str,
}

/// Cursor movement, candidates and fixed choices (docs/adr/0014-candidates-and-correction.md)
/// with `tests/fixtures/mini-dict.tsv`.
#[rustfmt::skip]
const CANDIDATE_CASES: &[CandidateCase] = &[
    // At the end of the composition, ↓ lists the words that end there, longest first, with the
    // current conversion highlighted
    CandidateCase { keys: "w8 ", document: "", preedit: "他", cursor: 1, candidates: "" },
    CandidateCase { keys: "w8 {down}", document: "", preedit: "他", cursor: 1, candidates: "[他] 她 它" },
    CandidateCase { keys: "w8 ap7{down}", document: "", preedit: "他們", cursor: 2, candidates: "[他們] 她們 們" },
    // Digits choose on the page, Enter chooses the highlighted one; the composition stays
    CandidateCase { keys: "w8 {down}2", document: "", preedit: "她", cursor: 1, candidates: "" },
    CandidateCase { keys: "w8 {down}2{enter}", document: "她", preedit: "", cursor: 0, candidates: "" },
    CandidateCase { keys: "w8 {down}{down}", document: "", preedit: "他", cursor: 1, candidates: "他 [她] 它" },
    CandidateCase { keys: "w8 {down}{down}{enter}", document: "", preedit: "她", cursor: 1, candidates: "" },
    CandidateCase { keys: "w8 ap7{down}2", document: "", preedit: "她們", cursor: 2, candidates: "" },
    // ↓→ and ↑← move the highlight and stop at the ends
    CandidateCase { keys: "w8 {down}{right}{right}{right}", document: "", preedit: "他", cursor: 1, candidates: "他 她 [它]" },
    CandidateCase { keys: "w8 {down}{up}", document: "", preedit: "他", cursor: 1, candidates: "[他] 她 它" },
    CandidateCase { keys: "w8 {down}{down}{left}", document: "", preedit: "他", cursor: 1, candidates: "[他] 她 它" },
    // Esc and Backspace close the list without changing anything; a digit past the page does
    // nothing
    CandidateCase { keys: "w8 {down}{esc}", document: "", preedit: "他", cursor: 1, candidates: "" },
    CandidateCase { keys: "w8 {down}{esc}{esc}", document: "", preedit: "", cursor: 0, candidates: "" },
    CandidateCase { keys: "w8 {down}{bs}", document: "", preedit: "他", cursor: 1, candidates: "" },
    CandidateCase { keys: "w8 {down}9", document: "", preedit: "他", cursor: 1, candidates: "[他] 她 它" },
    // Shortcuts go to the application and a lone Shift switches the mode; the list stays
    CandidateCase { keys: "w8 {down}{C-c}", document: "", preedit: "他", cursor: 1, candidates: "[他] 她 它" },
    CandidateCase { keys: "w8 {down}{shift}", document: "", preedit: "他", cursor: 1, candidates: "[他] 她 它" },
    // Any other key closes the list and is then handled as usual (keypad digits type digits)
    CandidateCase { keys: "w8 {down}ap7", document: "", preedit: "他們", cursor: 2, candidates: "" },
    CandidateCase { keys: "w8 {down}{K-1}", document: "", preedit: "他1", cursor: 2, candidates: "" },
    CandidateCase { keys: "w8 {down}{blur}", document: "他", preedit: "", cursor: 0, candidates: "" },
    // With a syllable after the cursor, ↓ lists the words that start there
    CandidateCase { keys: "w8 ap7{left}", document: "", preedit: "他們", cursor: 1, candidates: "" },
    CandidateCase { keys: "w8 ap7{left}{down}", document: "", preedit: "他們", cursor: 1, candidates: "[們]" },
    CandidateCase { keys: "w8 ap7{left}{left}{down}", document: "", preedit: "他們", cursor: 0, candidates: "[他們] 她們 他 她 它" },
    // A choice stays fixed while the rest converts again, also as more is typed
    CandidateCase { keys: "w8 ap7{left}{left}{down}5", document: "", preedit: "它們", cursor: 0, candidates: "" },
    CandidateCase { keys: "w8 ap7{left}{left}{down}5{enter}", document: "它們", preedit: "", cursor: 0, candidates: "" },
    CandidateCase { keys: "w8 ap7{down}3", document: "", preedit: "他們", cursor: 2, candidates: "" },
    CandidateCase { keys: "w8 {down}3ap7", document: "", preedit: "它們", cursor: 2, candidates: "" },
    CandidateCase { keys: "w8 {down}3ap7{left}{left}{down}", document: "", preedit: "它們", cursor: 0, candidates: "他們 她們 他 她 [它]" },
    CandidateCase { keys: "w8 {down}3ap7{left}w8 ", document: "", preedit: "它他們", cursor: 2, candidates: "" },
    // A new choice replaces the fixed words it overlaps; inserting into a fixed word or deleting
    // its syllable releases it
    CandidateCase { keys: "w8 {down}3ap7{left}{left}{down}1", document: "", preedit: "他們", cursor: 0, candidates: "" },
    CandidateCase { keys: "w8 ap7{left}{left}{down}2{right}5k4", document: "", preedit: "他這們", cursor: 2, candidates: "" },
    CandidateCase { keys: "w8 {down}3{bs}w8 ", document: "", preedit: "他", cursor: 1, candidates: "" },
    // Editing in the middle: insert, unfinished keys at the cursor, delete before the cursor
    CandidateCase { keys: "gj z83{left}bj4", document: "", preedit: "輸入法", cursor: 2, candidates: "" },
    CandidateCase { keys: "gj z83{left}bj", document: "", preedit: "書bj法", cursor: 3, candidates: "" },
    CandidateCase { keys: "gj z83{left}bj{bs}{bs}", document: "", preedit: "書法", cursor: 1, candidates: "" },
    CandidateCase { keys: "gj bj4z83{left}{bs}", document: "", preedit: "書法", cursor: 1, candidates: "" },
    CandidateCase { keys: "gj bj4z83{left}{left}{blur}", document: "輸入法", preedit: "", cursor: 0, candidates: "" },
    // The cursor stops at the ends; with an unfinished reading ←→↓ do nothing
    CandidateCase { keys: "w8 {right}", document: "", preedit: "他", cursor: 1, candidates: "" },
    CandidateCase { keys: "w8 {left}{left}", document: "", preedit: "他", cursor: 0, candidates: "" },
    CandidateCase { keys: "w8 {left}{bs}", document: "", preedit: "他", cursor: 0, candidates: "" },
    CandidateCase { keys: "w8 ap{left}", document: "", preedit: "他ap", cursor: 3, candidates: "" },
    CandidateCase { keys: "w8 ap{down}", document: "", preedit: "他ap", cursor: 3, candidates: "" },
    // English characters are cursor stops too; before English, ↓ lists the words ending at the
    // cursor
    CandidateCase { keys: "gj {shift}ok{left}{left}{shift}bj4", document: "", preedit: "輸入ok", cursor: 2, candidates: "" },
    CandidateCase { keys: "gj {shift}ok{left}{left}{down}", document: "", preedit: "書ok", cursor: 1, candidates: "[書] 輸" },
    CandidateCase { keys: "su{shift}ok{down}", document: "", preedit: "suok", cursor: 4, candidates: "" },
    // English still being typed gives way to ←→↓, unlike an unfinished reading
    CandidateCase { keys: "su3ok{left}", document: "", preedit: "你ok", cursor: 2, candidates: "" },
    CandidateCase { keys: "su3ok{down}", document: "", preedit: "你ok", cursor: 3, candidates: "" },
    CandidateCase { keys: "su3ok{left}{left}{left}{down}", document: "", preedit: "你ok", cursor: 0, candidates: "[你]" },
    // Nine to a page: Space turns the page and wraps around; the highlight crosses pages
    CandidateCase { keys: "u4{down}", document: "", preedit: "意", cursor: 1, candidates: "[意] 億 義 易 藝 議 異 益 亦" },
    CandidateCase { keys: "u4{down} ", document: "", preedit: "意", cursor: 1, candidates: "[役] 譯" },
    CandidateCase { keys: "u4{down}  ", document: "", preedit: "意", cursor: 1, candidates: "[意] 億 義 易 藝 議 異 益 亦" },
    CandidateCase { keys: "u4{down} 2", document: "", preedit: "譯", cursor: 1, candidates: "" },
    CandidateCase { keys: "u4{down} 5", document: "", preedit: "意", cursor: 1, candidates: "[役] 譯" },
    CandidateCase { keys: "u4{down}{down}{down}{down}{down}{down}{down}{down}{down}", document: "", preedit: "意", cursor: 1, candidates: "意 億 義 易 藝 議 異 益 [亦]" },
    CandidateCase { keys: "u4{down}{down}{down}{down}{down}{down}{down}{down}{down}{down}", document: "", preedit: "意", cursor: 1, candidates: "[役] 譯" },
    CandidateCase { keys: "u4{down} {up}", document: "", preedit: "意", cursor: 1, candidates: "意 億 義 易 藝 議 異 益 [亦]" },
    // Composition Delete, Home, and End (docs/adr/0032-editing-keys-and-candidate-navigation.md)
    CandidateCase { keys: "gj bj4z83{left}{left}{del}", document: "", preedit: "書法", cursor: 1, candidates: "" },
    CandidateCase { keys: "gj bj4z83{del}", document: "", preedit: "輸入法", cursor: 3, candidates: "" },
    CandidateCase { keys: "w8 {down}3{left}{del}w8 ", document: "", preedit: "他", cursor: 1, candidates: "" },
    CandidateCase { keys: "w8 ap{del}", document: "", preedit: "他ap", cursor: 3, candidates: "" },
    CandidateCase { keys: "su3ok{home}", document: "", preedit: "你ok", cursor: 0, candidates: "" },
    CandidateCase { keys: "gj bj4z83{home}", document: "", preedit: "輸入法", cursor: 0, candidates: "" },
    CandidateCase { keys: "gj bj4z83{home}{end}", document: "", preedit: "輸入法", cursor: 3, candidates: "" },
    CandidateCase { keys: "gj bj4z83{home}{del}", document: "", preedit: "入法", cursor: 0, candidates: "" },
    CandidateCase { keys: "w8 ap{home}", document: "", preedit: "他ap", cursor: 3, candidates: "" },
    CandidateCase { keys: "w8 ap{end}", document: "", preedit: "他ap", cursor: 3, candidates: "" },
    // Candidate bidirectional paging, Home/End, and plain Delete closing
    CandidateCase { keys: "u4{down}{pgdn}", document: "", preedit: "意", cursor: 1, candidates: "[役] 譯" },
    CandidateCase { keys: "u4{down}{pgdn}{pgdn}", document: "", preedit: "意", cursor: 1, candidates: "[意] 億 義 易 藝 議 異 益 亦" },
    CandidateCase { keys: "u4{down}{pgup}", document: "", preedit: "意", cursor: 1, candidates: "[役] 譯" },
    CandidateCase { keys: "u4{down}{pgdn}{pgup}", document: "", preedit: "意", cursor: 1, candidates: "[意] 億 義 易 藝 議 異 益 亦" },
    CandidateCase { keys: "u4{down}{S-space}", document: "", preedit: "意", cursor: 1, candidates: "[役] 譯" },
    CandidateCase { keys: "u4{down}{pgdn}{S-space}", document: "", preedit: "意", cursor: 1, candidates: "[意] 億 義 易 藝 議 異 益 亦" },
    CandidateCase { keys: "u4{down}{S-space}{esc}su3", document: "", preedit: "意你", cursor: 2, candidates: "" },
    CandidateCase { keys: "u4{down}{end}", document: "", preedit: "意", cursor: 1, candidates: "役 [譯]" },
    CandidateCase { keys: "u4{down}{end}{home}", document: "", preedit: "意", cursor: 1, candidates: "[意] 億 義 易 藝 議 異 益 亦" },
    CandidateCase { keys: "u4{down}{del}", document: "", preedit: "意", cursor: 1, candidates: "" },
    // Keys no composition action uses are taken and change nothing; Shift does not change Enter
    // (docs/adr/0035-keymap-actions-and-presets.md keeps these as the default bindings)
    CandidateCase { keys: "w8 {tab}", document: "", preedit: "他", cursor: 1, candidates: "" },
    CandidateCase { keys: "w8 {up}", document: "", preedit: "他", cursor: 1, candidates: "" },
    CandidateCase { keys: "w8 {pgup}", document: "", preedit: "他", cursor: 1, candidates: "" },
    CandidateCase { keys: "w8 {pgdn}", document: "", preedit: "他", cursor: 1, candidates: "" },
    CandidateCase { keys: "w8 {S-enter}", document: "他", preedit: "", cursor: 0, candidates: "" },
    CandidateCase { keys: "w8 {down}{S-enter}", document: "", preedit: "他", cursor: 1, candidates: "" },
    // The keypad's Enter is Enter: macOS, IBus and Fcitx5 report it with the keypad flag
    CandidateCase { keys: "w8 {K-enter}", document: "他", preedit: "", cursor: 0, candidates: "" },
    CandidateCase { keys: "w8 {down}{right}{K-enter}", document: "", preedit: "她", cursor: 1, candidates: "" },
];

/// A typed English stretch and its candidates (docs/adr/0038-english-word-selection.md), with
/// `tests/fixtures/mini-dict.tsv`, `tests/fixtures/mini-words.txt` and [`ENGLISH_TIERS`].
struct EnglishCase {
    settings: &'static str,
    keys: &'static str,
    document: &'static str,
    preedit: &'static str,
    /// Caret position in the preedit, in characters.
    cursor: usize,
    /// The open candidate page, space-separated, with the highlighted one in brackets; empty
    /// when no list is open.
    candidates: &'static str,
}

/// Hand-written English words for the golden tests, most common first; not taken from any word
/// list. A word keeps the first tier it appears in.
const ENGLISH_TIERS: [&str; 2] = [
    "a\napp\napple\napply\ncat\ncats\ncat's\nCIA\ndon't\nhello\niPhone\niPhone's\nit's\nits\n",
    "app\napples\napplication\nhellos\nwindow\nwindows\nWindows\n",
];

#[rustfmt::skip]
const ENGLISH_CASES: &[EnglishCase] = &[
    // ↓ on English being typed lists the word list's spellings of it, then longer words it
    // starts, in the case typed; the one as typed is highlighted
    EnglishCase { settings: "", keys: "app{down}", document: "", preedit: "app", cursor: 3, candidates: "[app] apple apply apples application" },
    EnglishCase { settings: "", keys: "iphone{down}", document: "", preedit: "iphone", cursor: 6, candidates: "[iPhone]" },
    EnglishCase { settings: "", keys: "iphones{down}", document: "", preedit: "iphones", cursor: 7, candidates: "[iPhone's]" },
    EnglishCase { settings: "", keys: "cia{down}", document: "", preedit: "cia", cursor: 3, candidates: "[CIA]" },
    EnglishCase { settings: "", keys: "dont{down}", document: "", preedit: "dont", cursor: 4, candidates: "[don't]" },
    EnglishCase { settings: "", keys: "its{down}", document: "", preedit: "its", cursor: 3, candidates: "[its] it's" },
    EnglishCase { settings: "", keys: "{S-A}pp{down}", document: "", preedit: "App", cursor: 3, candidates: "[App] Apple Apply Apples Application" },
    EnglishCase { settings: "", keys: "{S-A}{S-P}{S-P}{down}", document: "", preedit: "APP", cursor: 3, candidates: "[APP] APPLE APPLY APPLES APPLICATION" },
    // The list works as for Chinese: select keys, the highlight, Enter, Esc
    EnglishCase { settings: "", keys: "app{down}{down}{down}", document: "", preedit: "app", cursor: 3, candidates: "app apple [apply] apples application" },
    EnglishCase { settings: "", keys: "app{down}{down}{down}{enter}", document: "", preedit: "apply", cursor: 5, candidates: "" },
    EnglishCase { settings: "candidate_select_keys = asdf", keys: "app{down}s", document: "", preedit: "apple", cursor: 5, candidates: "" },
    EnglishCase { settings: "", keys: "app{down}{esc}", document: "", preedit: "app", cursor: 3, candidates: "" },
    // A chosen word replaces the English and is settled: Zhuyin after it is read afresh,
    // Backspace deletes its last letter, and with no Chinese composed Space commits it with the
    // space
    EnglishCase { settings: "", keys: "app{down}2", document: "", preedit: "apple", cursor: 5, candidates: "" },
    EnglishCase { settings: "", keys: "iphone{down}{enter}", document: "", preedit: "iPhone", cursor: 6, candidates: "" },
    EnglishCase { settings: "", keys: "app{down}2{enter}", document: "apple", preedit: "", cursor: 0, candidates: "" },
    EnglishCase { settings: "", keys: "app{down}2 ", document: "apple ", preedit: "", cursor: 0, candidates: "" },
    EnglishCase { settings: "", keys: "su3app{down}2cl3", document: "", preedit: "你apple好", cursor: 7, candidates: "" },
    EnglishCase { settings: "", keys: "su3app{down}2{bs}", document: "", preedit: "你appl", cursor: 5, candidates: "" },
    // ↓ no longer ends the English: with nothing to list it does nothing, and the keys after it
    // continue the same English
    EnglishCase { settings: "", keys: "jpg{down}", document: "", preedit: "jpg", cursor: 3, candidates: "" },
    EnglishCase { settings: "", keys: "jpg{down}g4", document: "", preedit: "jpgg4", cursor: 5, candidates: "" },
    EnglishCase { settings: "", keys: "app{down}{esc}le ", document: "apple ", preedit: "", cursor: 0, candidates: "" },
    // English already in the composition: the stretch the cursor is in or right after, whole
    EnglishCase { settings: "", keys: "su3app cl3{left}{left}{down}", document: "", preedit: "你app 好", cursor: 4, candidates: "[app] apple apply apples application" },
    EnglishCase { settings: "", keys: "su3app cl3{left}{left}{left}{left}{down}", document: "", preedit: "你app 好", cursor: 2, candidates: "[app] apple apply apples application" },
    EnglishCase { settings: "", keys: "su3app cl3{left}{left}{down}2", document: "", preedit: "你apple 好", cursor: 6, candidates: "" },
    EnglishCase { settings: "", keys: "su3app cl3{left}{left}{left}{down}2", document: "", preedit: "你apple 好", cursor: 3, candidates: "" },
    EnglishCase { settings: "cursor_after_choose = after_word", keys: "su3app cl3{left}{left}{left}{down}2", document: "", preedit: "你apple 好", cursor: 6, candidates: "" },
    // Next to a syllable the Chinese candidates open as before
    EnglishCase { settings: "", keys: "su3app cl3{left}{down}", document: "", preedit: "你app 好", cursor: 5, candidates: "[好]" },
    EnglishCase { settings: "", keys: "su3app{left}{left}{left}{down}", document: "", preedit: "你app", cursor: 1, candidates: "[你]" },
    // Settings
    EnglishCase { settings: "english_candidates = off", keys: "app{down}", document: "", preedit: "app", cursor: 3, candidates: "" },
    EnglishCase { settings: "english_candidates = off", keys: "app{down}le ", document: "apple ", preedit: "", cursor: 0, candidates: "" },
    EnglishCase { settings: "english_case_variants = all", keys: "hello{down}", document: "", preedit: "hello", cursor: 5, candidates: "[hello] hellos Hello HELLO" },
    EnglishCase { settings: "english_case_variants = off", keys: "iphone{down}", document: "", preedit: "iphone", cursor: 6, candidates: "[iphone]" },
    EnglishCase { settings: "english_case_variants = off", keys: "dont{down}", document: "", preedit: "dont", cursor: 4, candidates: "[don't]" },
    EnglishCase { settings: "english_case_variants = off", keys: "i{S-P}hone{down}{enter}", document: "", preedit: "iPhone", cursor: 6, candidates: "" },
    EnglishCase { settings: "english_case_variants = all", keys: "iphone{down}", document: "", preedit: "iphone", cursor: 6, candidates: "[iPhone] IPHONE" },
];

/// The completion offered for the English at the cursor and accepting it
/// (docs/adr/0038-english-word-selection.md decision 3), with the fixtures of [`EnglishCase`].
struct CompletionCase {
    settings: &'static str,
    keys: &'static str,
    document: &'static str,
    preedit: &'static str,
    /// Caret position in the preedit, in characters.
    cursor: usize,
    /// Empty when none is offered.
    completion: &'static str,
}

#[rustfmt::skip]
const COMPLETION_CASES: &[CompletionCase] = &[
    // English of two letters or more whose first candidate is longer than it
    CompletionCase { settings: "", keys: "appl", document: "", preedit: "appl", cursor: 4, completion: "apple" },
    CompletionCase { settings: "", keys: "hel", document: "", preedit: "hel", cursor: 3, completion: "hello" },
    CompletionCase { settings: "", keys: "win", document: "", preedit: "win", cursor: 3, completion: "window" },
    CompletionCase { settings: "", keys: "{S-W}in", document: "", preedit: "Win", cursor: 3, completion: "Window" },
    CompletionCase { settings: "", keys: "{S-W}{S-I}{S-N}", document: "", preedit: "WIN", cursor: 3, completion: "WINDOW" },
    CompletionCase { settings: "", keys: "iph", document: "", preedit: "iph", cursor: 3, completion: "iPhone" },
    CompletionCase { settings: "", keys: "dont", document: "", preedit: "dont", cursor: 4, completion: "don't" },
    // None when the English is itself the first candidate or starts no word
    CompletionCase { settings: "", keys: "app", document: "", preedit: "app", cursor: 3, completion: "" },
    CompletionCase { settings: "", keys: "hello", document: "", preedit: "hello", cursor: 5, completion: "" },
    CompletionCase { settings: "", keys: "jpg", document: "", preedit: "jpg", cursor: 3, completion: "" },
    // Tab, or → at the end of the composition, accepts it, settled as a chosen candidate is
    CompletionCase { settings: "", keys: "hel{tab}", document: "", preedit: "hello", cursor: 5, completion: "" },
    CompletionCase { settings: "", keys: "hel{right}", document: "", preedit: "hello", cursor: 5, completion: "" },
    CompletionCase { settings: "", keys: "hel{tab} ", document: "hello ", preedit: "", cursor: 0, completion: "" },
    CompletionCase { settings: "", keys: "su3hel{tab}cl3", document: "", preedit: "你hello好", cursor: 7, completion: "" },
    CompletionCase { settings: "", keys: "hel{tab}{bs}", document: "", preedit: "hell", cursor: 4, completion: "hello" },
    // Without one Tab still does nothing
    CompletionCase { settings: "", keys: "app{tab}", document: "", preedit: "app", cursor: 3, completion: "" },
    // English already in the composition has one with the cursor right after it; → there
    // moves the cursor, as it is not at the end of the composition
    CompletionCase { settings: "", keys: "su3hel cl3{left}{left}", document: "", preedit: "你hel 好", cursor: 4, completion: "hello" },
    CompletionCase { settings: "", keys: "su3hel cl3{left}{left}{tab}", document: "", preedit: "你hello 好", cursor: 6, completion: "" },
    CompletionCase { settings: "", keys: "su3hel cl3{left}{left}{right}", document: "", preedit: "你hel 好", cursor: 5, completion: "" },
    CompletionCase { settings: "", keys: "su3hel cl3{left}{left}{left}", document: "", preedit: "你hel 好", cursor: 3, completion: "" },
    // Not while the candidate list is open
    CompletionCase { settings: "", keys: "hel{down}", document: "", preedit: "hel", cursor: 3, completion: "" },
    // Settings
    CompletionCase { settings: "english_autocomplete = off", keys: "hel", document: "", preedit: "hel", cursor: 3, completion: "" },
    CompletionCase { settings: "english_autocomplete = off", keys: "hel{tab}", document: "", preedit: "hel", cursor: 3, completion: "" },
    CompletionCase { settings: "english_autocomplete = off", keys: "hel{right}", document: "", preedit: "hel", cursor: 3, completion: "" },
    CompletionCase { settings: "", keys: "{S-C}", document: "", preedit: "C", cursor: 1, completion: "" },
    CompletionCase { settings: "english_min_chars = 1", keys: "{S-C}", document: "", preedit: "C", cursor: 1, completion: "Cat" },
    CompletionCase { settings: "english_min_chars = 4", keys: "hel", document: "", preedit: "hel", cursor: 3, completion: "" },
    CompletionCase { settings: "english_min_chars = 4", keys: "appl", document: "", preedit: "appl", cursor: 4, completion: "apple" },
    CompletionCase { settings: "english_case_variants = off", keys: "i{S-P}h", document: "", preedit: "iPh", cursor: 3, completion: "iPhone" },
];

/// Keys bound in the settings file over the `pc` preset: an action answers to its own keys
/// only, a named key held with Shift is the key itself unless Shift has a binding of its own,
/// and a line an action cannot take is skipped (docs/adr/0035-keymap-actions-and-presets.md,
/// docs/adr/0039-keymap-default-preset-and-shift.md)
struct KeymapCase {
    settings: &'static str,
    keys: &'static str,
    document: &'static str,
    preedit: &'static str,
    candidates: &'static str,
}

#[rustfmt::skip]
const KEYMAP_CASES: &[KeymapCase] = &[
    // A composition key moved elsewhere leaves the old key like any key no action uses
    KeymapCase { settings: "key.comp.commit = ctrl+m", keys: "su3cl3{C-m}", document: "你好", preedit: "", candidates: "" },
    KeymapCase { settings: "key.comp.commit = ctrl+m", keys: "su3cl3{enter}", document: "", preedit: "你好", candidates: "" },
    KeymapCase { settings: "key.comp.commit = ctrl+m", keys: "{enter}", document: "\n", preedit: "", candidates: "" },
    KeymapCase { settings: "key.comp.commit = enter, insert", keys: "su3{enter}cl3{ins}", document: "你好", preedit: "", candidates: "" },
    KeymapCase { settings: "key.comp.cancel = f2", keys: "su3{f2}", document: "", preedit: "", candidates: "" },
    KeymapCase { settings: "key.comp.cancel = f2", keys: "su3{esc}", document: "", preedit: "你", candidates: "" },
    KeymapCase { settings: "key.comp.open_candidates = tab", keys: "w8 {tab}", document: "", preedit: "他", candidates: "[他] 她 它" },
    KeymapCase { settings: "key.comp.open_candidates = tab", keys: "w8 {down}", document: "", preedit: "他", candidates: "" },
    KeymapCase { settings: "key.comp.home = none", keys: "su3cl3{left}{home}{del}", document: "", preedit: "你", candidates: "" },
    // Without a Shift binding of its own, Shift+Left is Left
    KeymapCase { settings: "key.comp.mark_left = f3", keys: "su3cl3{S-left}{enter}", document: "你好", preedit: "", candidates: "" },
    KeymapCase { settings: "key.comp.mark_left = f3", keys: "su3cl3{f3}{enter}", document: "", preedit: "你好", candidates: "" },
    // A Shift binding its action cannot take now falls back too: Shift+Enter commits unmarked
    KeymapCase { settings: "key.comp.add_phrase = shift+enter", keys: "su3cl3{S-left}{S-enter}", document: "", preedit: "你好", candidates: "" },
    KeymapCase { settings: "key.comp.add_phrase = shift+enter", keys: "su3cl3{S-enter}", document: "你好", preedit: "", candidates: "" },
    KeymapCase { settings: "key.comp.add_phrase = shift+enter", keys: "su3cl3{S-left}{enter}", document: "你好", preedit: "", candidates: "" },
    // Candidate keys, a letter or a symbol included, which then no longer type
    KeymapCase { settings: "key.cand.page_next = minus, pagedown\nkey.cand.page_prev = equal, pageup", keys: "u4{down}-", document: "", preedit: "意", candidates: "[役] 譯" },
    KeymapCase { settings: "key.cand.page_next = minus, pagedown\nkey.cand.page_prev = equal, pageup", keys: "u4{down}-=", document: "", preedit: "意", candidates: "[意] 億 義 易 藝 議 異 益 亦" },
    KeymapCase { settings: "key.cand.page_next = minus, pagedown\nkey.cand.page_prev = equal, pageup", keys: "u4{down} ", document: "", preedit: "意 ", candidates: "" },
    KeymapCase { settings: "key.cand.commit = tab", keys: "w8 {down}{right}{tab}", document: "", preedit: "她", candidates: "" },
    KeymapCase { settings: "key.cand.commit = tab", keys: "w8 {down}{right}{enter}", document: "他", preedit: "", candidates: "" },
    KeymapCase { settings: "key.cand.next = j\nkey.cand.prev = k", keys: "w8 {down}jjk", document: "", preedit: "他", candidates: "他 [她] 它" },
    // Global keys, and `key.global.*` over `shift_toggle` and `punctuation_toggle_key` in any order
    KeymapCase { settings: "key.global.toggle_mode = f5", keys: "{f5}su3", document: "su3", preedit: "", candidates: "" },
    KeymapCase { settings: "key.global.toggle_mode = f5", keys: "{shift}su3", document: "", preedit: "你", candidates: "" },
    KeymapCase { settings: "shift_toggle = left\nkey.global.toggle_mode = tap:shift_r", keys: "{shift}su3", document: "", preedit: "你", candidates: "" },
    KeymapCase { settings: "key.global.toggle_mode = tap:shift_r\nshift_toggle = left", keys: "{rshift}su3", document: "su3", preedit: "", candidates: "" },
    KeymapCase { settings: "key.global.toggle_mode = tap:ctrl_l", keys: "{lctrl}su3", document: "su3", preedit: "", candidates: "" },
    KeymapCase { settings: "key.global.toggle_mode = tap:ctrl_l", keys: "{rctrl}su3", document: "", preedit: "你", candidates: "" },
    KeymapCase { settings: "key.global.toggle_punctuation = f6", keys: "su3{f6}{S-<}", document: "", preedit: "你,", candidates: "" },
    KeymapCase { settings: "punctuation_toggle_key = ctrl+.\nkey.global.toggle_punctuation = f6", keys: "su3{C-.}{S-<}", document: "", preedit: "你，", candidates: "" },
    // A required action left without a key keeps the preset's; a key the action's context
    // cannot take skips the line
    KeymapCase { settings: "key.comp.commit = none", keys: "su3{enter}", document: "你", preedit: "", candidates: "" },
    KeymapCase { settings: "key.comp.commit = a", keys: "su3{enter}", document: "你", preedit: "", candidates: "" },
    KeymapCase { settings: "key.global.toggle_mode = a", keys: "{shift}su3", document: "su3", preedit: "", candidates: "" },
];

/// The two built-in presets (docs/adr/0040-mac-keyboard-preset.md decision 2). Under `mac` each
/// Control key does what the plain key before it does, so every Control case follows its plain
/// twin with the same expectation; under `pc` the Control keys stay the application's and the
/// composition and the list are as they were.
#[rustfmt::skip]
const PRESET_CASES: &[KeymapCase] = &[
    // Composition: ⌃A Home, ⌃E End, ⌃B Left, ⌃F Right, ⌃H Backspace, ⌃D Delete, ⌃N Down
    KeymapCase { settings: "preset = mac", keys: "su3cl3{home}{del}", document: "", preedit: "好", candidates: "" },
    KeymapCase { settings: "preset = mac", keys: "su3cl3{C-a}{del}", document: "", preedit: "好", candidates: "" },
    KeymapCase { settings: "preset = mac", keys: "su3cl3{home}{end}{bs}", document: "", preedit: "你", candidates: "" },
    KeymapCase { settings: "preset = mac", keys: "su3cl3{home}{C-e}{bs}", document: "", preedit: "你", candidates: "" },
    KeymapCase { settings: "preset = mac", keys: "su3cl3{left}{del}", document: "", preedit: "你", candidates: "" },
    KeymapCase { settings: "preset = mac", keys: "su3cl3{C-b}{del}", document: "", preedit: "你", candidates: "" },
    KeymapCase { settings: "preset = mac", keys: "su3cl3{left}{C-d}", document: "", preedit: "你", candidates: "" },
    KeymapCase { settings: "preset = mac", keys: "su3cl3{left}{right}{bs}", document: "", preedit: "你", candidates: "" },
    KeymapCase { settings: "preset = mac", keys: "su3cl3{left}{C-f}{bs}", document: "", preedit: "你", candidates: "" },
    KeymapCase { settings: "preset = mac", keys: "su3cl3{bs}", document: "", preedit: "你", candidates: "" },
    KeymapCase { settings: "preset = mac", keys: "su3cl3{C-h}", document: "", preedit: "你", candidates: "" },
    // Shift+Backspace forgets only in the list; in the composition it is Backspace
    KeymapCase { settings: "preset = mac", keys: "su3cl3{S-bs}", document: "", preedit: "你", candidates: "" },
    KeymapCase { settings: "preset = mac", keys: "w8 {down}", document: "", preedit: "他", candidates: "[他] 她 它" },
    KeymapCase { settings: "preset = mac", keys: "w8 {C-n}", document: "", preedit: "他", candidates: "[他] 她 它" },
    // Candidate list: ⌃N and ⌃F next, ⌃P and ⌃B previous, ⌃A first, ⌃E last, ⌃V next page,
    // ⌃H and ⌃D close
    KeymapCase { settings: "preset = mac", keys: "w8 {down}{down}", document: "", preedit: "他", candidates: "他 [她] 它" },
    KeymapCase { settings: "preset = mac", keys: "w8 {down}{C-n}", document: "", preedit: "他", candidates: "他 [她] 它" },
    KeymapCase { settings: "preset = mac", keys: "w8 {down}{C-f}", document: "", preedit: "他", candidates: "他 [她] 它" },
    KeymapCase { settings: "preset = mac", keys: "w8 {down}{right}{up}", document: "", preedit: "他", candidates: "[他] 她 它" },
    KeymapCase { settings: "preset = mac", keys: "w8 {down}{right}{C-p}", document: "", preedit: "他", candidates: "[他] 她 它" },
    KeymapCase { settings: "preset = mac", keys: "w8 {down}{right}{C-b}", document: "", preedit: "他", candidates: "[他] 她 它" },
    KeymapCase { settings: "preset = mac", keys: "w8 {down}{end}", document: "", preedit: "他", candidates: "他 她 [它]" },
    KeymapCase { settings: "preset = mac", keys: "w8 {down}{C-e}", document: "", preedit: "他", candidates: "他 她 [它]" },
    KeymapCase { settings: "preset = mac", keys: "w8 {down}{end}{home}", document: "", preedit: "他", candidates: "[他] 她 它" },
    KeymapCase { settings: "preset = mac", keys: "w8 {down}{end}{C-a}", document: "", preedit: "他", candidates: "[他] 她 它" },
    KeymapCase { settings: "preset = mac", keys: "u4{down}{pgdn}", document: "", preedit: "意", candidates: "[役] 譯" },
    KeymapCase { settings: "preset = mac", keys: "u4{down}{C-v}", document: "", preedit: "意", candidates: "[役] 譯" },
    KeymapCase { settings: "preset = mac", keys: "u4{down}{C-v}{C-v}", document: "", preedit: "意", candidates: "[意] 億 義 易 藝 議 異 益 亦" },
    KeymapCase { settings: "preset = mac", keys: "w8 {down}{bs}", document: "", preedit: "他", candidates: "" },
    KeymapCase { settings: "preset = mac", keys: "w8 {down}{C-h}", document: "", preedit: "他", candidates: "" },
    KeymapCase { settings: "preset = mac", keys: "w8 {down}{del}", document: "", preedit: "他", candidates: "" },
    KeymapCase { settings: "preset = mac", keys: "w8 {down}{C-d}", document: "", preedit: "他", candidates: "" },
    // Other Control keys stay the application's; the composition and the list stay
    KeymapCase { settings: "preset = mac", keys: "su3cl3{C-k}", document: "", preedit: "你好", candidates: "" },
    KeymapCase { settings: "preset = mac", keys: "w8 {down}{C-k}", document: "", preedit: "他", candidates: "[他] 她 它" },
    // A key line replaces every key of its action, the Mac ones too
    KeymapCase { settings: "preset = mac\nkey.comp.home = home", keys: "su3cl3{home}{del}", document: "", preedit: "好", candidates: "" },
    KeymapCase { settings: "preset = mac\nkey.comp.home = home", keys: "su3cl3{C-a}{del}", document: "", preedit: "你好", candidates: "" },
    KeymapCase { settings: "preset = mac\nkey.cand.prev = up", keys: "w8 {down}{right}{up}", document: "", preedit: "他", candidates: "[他] 她 它" },
    KeymapCase { settings: "preset = mac\nkey.cand.prev = up", keys: "w8 {down}{right}{C-p}", document: "", preedit: "他", candidates: "他 [她] 它" },
    // `pc`: the Control keys do nothing, and the keys they would stand for still work
    KeymapCase { settings: "preset = pc", keys: "su3cl3{C-a}{del}", document: "", preedit: "你好", candidates: "" },
    KeymapCase { settings: "preset = pc", keys: "su3cl3{C-b}{del}", document: "", preedit: "你好", candidates: "" },
    KeymapCase { settings: "preset = pc", keys: "su3cl3{left}{C-d}", document: "", preedit: "你好", candidates: "" },
    KeymapCase { settings: "preset = pc", keys: "su3cl3{C-h}", document: "", preedit: "你好", candidates: "" },
    KeymapCase { settings: "preset = pc", keys: "su3cl3{home}{del}", document: "", preedit: "好", candidates: "" },
    KeymapCase { settings: "preset = pc", keys: "su3cl3{S-bs}", document: "", preedit: "你", candidates: "" },
    KeymapCase { settings: "preset = pc", keys: "w8 {C-n}", document: "", preedit: "他", candidates: "" },
    KeymapCase { settings: "preset = pc", keys: "w8 {down}{C-n}", document: "", preedit: "他", candidates: "[他] 她 它" },
    KeymapCase { settings: "preset = pc", keys: "w8 {down}{C-f}", document: "", preedit: "他", candidates: "[他] 她 它" },
    KeymapCase { settings: "preset = pc", keys: "w8 {down}{right}{C-p}", document: "", preedit: "他", candidates: "他 [她] 它" },
    KeymapCase { settings: "preset = pc", keys: "w8 {down}{C-e}", document: "", preedit: "他", candidates: "[他] 她 它" },
    KeymapCase { settings: "preset = pc", keys: "u4{down}{C-v}", document: "", preedit: "意", candidates: "[意] 億 義 易 藝 議 異 益 亦" },
    KeymapCase { settings: "preset = pc", keys: "w8 {down}{C-h}", document: "", preedit: "他", candidates: "[他] 她 它" },
    KeymapCase { settings: "preset = pc", keys: "w8 {down}{C-d}", document: "", preedit: "他", candidates: "[他] 她 它" },
    KeymapCase { settings: "preset = pc", keys: "w8 {down}{end}", document: "", preedit: "他", candidates: "他 她 [它]" },
];

/// Options of the candidate list and the mode switch over the dictionary engine
/// (docs/adr/0035-keymap-actions-and-presets.md decision 9).
struct OptionCase {
    settings: &'static str,
    keys: &'static str,
    document: &'static str,
    preedit: &'static str,
    /// Caret position in the preedit, in characters.
    cursor: usize,
    /// The open candidate page, each candidate after its label (`a.意`), the highlighted one in
    /// brackets; empty when no list is open.
    candidates: &'static str,
}

#[rustfmt::skip]
const OPTION_CASES: &[OptionCase] = &[
    // Select keys label the candidates and choose them, and a page holds as many
    OptionCase { settings: "", keys: "u4{down}", document: "", preedit: "意", cursor: 1, candidates: "1.[意] 2.億 3.義 4.易 5.藝 6.議 7.異 8.益 9.亦" },
    OptionCase { settings: "candidate_select_keys = asdf", keys: "u4{down}", document: "", preedit: "意", cursor: 1, candidates: "a.[意] s.億 d.義 f.易" },
    OptionCase { settings: "candidate_select_keys = asdf", keys: "u4{down}s", document: "", preedit: "億", cursor: 1, candidates: "" },
    OptionCase { settings: "candidate_select_keys = asdf", keys: "{caps}u4{down}s", document: "", preedit: "億", cursor: 1, candidates: "" },
    OptionCase { settings: "candidate_select_keys = asdf", keys: "u4{down} ", document: "", preedit: "意", cursor: 1, candidates: "a.[藝] s.議 d.異 f.益" },
    OptionCase { settings: "candidate_select_keys = asdf", keys: "u4{down}  s", document: "", preedit: "役", cursor: 1, candidates: "" },
    OptionCase { settings: "candidate_select_keys = asdf", keys: "u4{down}{pgup}", document: "", preedit: "意", cursor: 1, candidates: "a.[亦] s.役 d.譯" },
    OptionCase { settings: "candidate_select_keys = asdf", keys: "u4{down}{end}", document: "", preedit: "意", cursor: 1, candidates: "a.亦 s.役 d.[譯]" },
    // A digit that is not a select key closes the list and types, here Zhuyin
    OptionCase { settings: "candidate_select_keys = asdf", keys: "u4{down}2", document: "", preedit: "意2", cursor: 2, candidates: "" },
    OptionCase { settings: "candidate_select_keys = 123", keys: "u4{down}", document: "", preedit: "意", cursor: 1, candidates: "1.[意] 2.億 3.義" },
    // Where ↓ takes its words: after the cursor, before it, or after it when a syllable follows
    OptionCase { settings: "", keys: "su3cl3{down}", document: "", preedit: "你好", cursor: 2, candidates: "1.[你好] 2.好" },
    OptionCase { settings: "", keys: "su3cl3{left}{down}", document: "", preedit: "你好", cursor: 1, candidates: "1.[好]" },
    OptionCase { settings: "candidate_anchor = after", keys: "su3cl3{down}", document: "", preedit: "你好", cursor: 2, candidates: "1.[好]" },
    OptionCase { settings: "candidate_anchor = after", keys: "su3cl3{left}{down}", document: "", preedit: "你好", cursor: 1, candidates: "1.[好]" },
    OptionCase { settings: "candidate_anchor = after", keys: "su3cl3{home}{down}", document: "", preedit: "你好", cursor: 0, candidates: "1.[你好] 2.你" },
    OptionCase { settings: "candidate_anchor = before", keys: "su3cl3{down}", document: "", preedit: "你好", cursor: 2, candidates: "1.[你好] 2.好" },
    OptionCase { settings: "candidate_anchor = before", keys: "su3cl3{left}{down}", document: "", preedit: "你好", cursor: 1, candidates: "1.[你]" },
    OptionCase { settings: "candidate_anchor = before", keys: "su3cl3{home}{down}", document: "", preedit: "你好", cursor: 0, candidates: "1.[你]" },
    // The cursor after a choice: where it was, or after the chosen word
    OptionCase { settings: "", keys: "su3cl3{home}{down}2", document: "", preedit: "你好", cursor: 0, candidates: "" },
    OptionCase { settings: "cursor_after_choose = after_word", keys: "su3cl3{home}{down}2", document: "", preedit: "你好", cursor: 1, candidates: "" },
    OptionCase { settings: "cursor_after_choose = after_word", keys: "su3cl3{home}{down}{enter}", document: "", preedit: "你好", cursor: 2, candidates: "" },
    // The composition when a key switches the mode: kept, committed or cleared
    OptionCase { settings: "", keys: "su3cl3{shift}ok", document: "", preedit: "你好ok", cursor: 4, candidates: "" },
    OptionCase { settings: "mode_switch_composition = commit", keys: "su3cl3{shift}ok", document: "你好ok", preedit: "", cursor: 0, candidates: "" },
    OptionCase { settings: "mode_switch_composition = commit", keys: "su{shift}", document: "su", preedit: "", cursor: 0, candidates: "" },
    OptionCase { settings: "mode_switch_composition = commit", keys: "su3{down}{shift}", document: "你", preedit: "", cursor: 0, candidates: "" },
    OptionCase { settings: "mode_switch_composition = commit\nkey.global.toggle_mode = f5", keys: "su3{f5}ok", document: "你ok", preedit: "", cursor: 0, candidates: "" },
    OptionCase { settings: "mode_switch_composition = clear", keys: "su3cl3{shift}ok", document: "ok", preedit: "", cursor: 0, candidates: "" },
    OptionCase { settings: "mode_switch_composition = clear", keys: "{shift}ok{shift}su3", document: "ok", preedit: "你", cursor: 1, candidates: "" },
];

/// Learning (docs/adr/0025-user-dictionary-and-learning.md) with `tests/fixtures/mini-dict.tsv`
/// and an empty user dictionary of the case's own: a candidate chosen before the composition
/// commits wins its reading next time.
#[rustfmt::skip]
const LEARNING_CASES: &[Case] = &[
    // Learned when the composition commits, by Enter or by focus loss
    Case { keys: "w8 {down}2{enter}w8 ", document: "她", preedit: "她" },
    Case { keys: "w8 {down}3{enter}w8 {enter}", document: "它它", preedit: "" },
    Case { keys: "w8 {down}2{blur}w8 ", document: "她", preedit: "她" },
    // Not learned: deleted or discarded before the commit, or never chosen
    Case { keys: "w8 {down}2{bs}w8 {enter}w8 ", document: "他", preedit: "他" },
    Case { keys: "w8 {down}2{esc}w8 ", document: "", preedit: "他" },
    Case { keys: "w8 {down}{esc}{enter}w8 ", document: "他", preedit: "他" },
    // The latest choice wins, so choosing the dictionary's first word again undoes the learning
    Case { keys: "w8 {down}2{enter}w8 {down}2{enter}w8 ", document: "她他", preedit: "他" },
    // A learned word wins its own reading only: words of the dictionary across it stay
    Case { keys: "w8 {down}2{enter}w8 ap7", document: "她", preedit: "他們" },
    Case { keys: "w8 ap7{left}{left}{down}2{enter}w8 ap7", document: "她們", preedit: "她們" },
    Case { keys: "w8 ap7{left}{left}{down}2{enter}5k4w8 ap7", document: "她們", preedit: "這她們" },
    // Every choice in the composition is learned
    Case { keys: "w8 {down}2u4{down}3{enter}u4w8 ", document: "她義", preedit: "義她" },
];

/// Candidates after learning: words the user chose come first in their length, most recent
/// first, and are not listed twice.
#[rustfmt::skip]
const LEARNING_CANDIDATE_CASES: &[CandidateCase] = &[
    CandidateCase { keys: "w8 {down}3{enter}w8 {down}", document: "它", preedit: "它", cursor: 1, candidates: "[它] 他 她" },
    CandidateCase { keys: "w8 {down}3{enter}w8 {down}3{enter}w8 {down}", document: "它她", preedit: "她", cursor: 1, candidates: "[她] 它 他" },
    CandidateCase { keys: "w8 ap7{left}{left}{down}2{enter}w8 ap7{left}{left}{down}", document: "她們", preedit: "她們", cursor: 0, candidates: "[她們] 他們 他 她 它" },
];

/// Custom words (docs/adr/0025-user-dictionary-and-learning.md): a phrase in the user's file wins
/// its reading, also when the dictionary has no such word.
const CUSTOM_WORDS: &str = "\
# Custom words for the golden tests
妳好\tㄋㄧˇ ㄏㄠˇ
伊班\tㄧ ㄅㄢ
覅\tㄈㄧㄠˋ
";

#[rustfmt::skip]
const CUSTOM_WORD_CASES: &[Case] = &[
    Case { keys: "su3cl3", document: "", preedit: "妳好" },
    Case { keys: "u 10 ", document: "", preedit: "伊班" },
    Case { keys: "su3", document: "", preedit: "你" },
    Case { keys: "u 10 w8 ", document: "", preedit: "伊班他" },
    // A syllable the dictionary lacks is still Zhuyin when a custom word has it
    // (docs/adr/0026-forgetting-and-the-shared-folder.md)
    Case { keys: "zul4", document: "", preedit: "覅" },
];

/// Phrases of a data pack (docs/adr/0027-plugin-descriptor-and-data-packs.md): they fill in what
/// the dictionary lacks and never push its own words aside; the user's choices beat them.
const PACK_WORDS: &str = "\
# Pack phrases for the golden tests
妳們\tㄋㄧˇ ㄇㄣ˙
塔\tㄊㄚ
吃飯\tㄔ ㄈㄢˋ
";

#[rustfmt::skip]
const PACK_CASES: &[Case] = &[
    // A phrase of a reading the dictionary has no word for wins over the words it splits into
    Case { keys: "su3ap7", document: "", preedit: "妳們" },
    // The dictionary's own words for a reading come first
    Case { keys: "w8 ", document: "", preedit: "他" },
    // Its syllables are Zhuyin even when the dictionary has none of them
    Case { keys: "t z04", document: "", preedit: "吃飯" },
    // A word the user chose beats a pack phrase across it
    Case { keys: "su3ap7{left}{left}{down}2{enter}su3ap7", document: "你們", preedit: "你們" },
];

/// Candidates with a data pack: its phrases follow the dictionary's words of their length.
#[rustfmt::skip]
const PACK_CANDIDATE_CASES: &[CandidateCase] = &[
    CandidateCase { keys: "w8 {down}", document: "", preedit: "他", cursor: 1, candidates: "[他] 她 它 塔" },
    CandidateCase { keys: "su3ap7{left}{left}{down}", document: "", preedit: "妳們", cursor: 0, candidates: "[妳們] 你" },
];

/// Context (docs/adr/0031-word-bigram.md) with `tests/fixtures/mini-dict.tsv`, the words of
/// `tests/fixtures/mini-context-words.tsv` and the word pairs of `tests/fixtures/mini-pairs.txt`.
#[rustfmt::skip]
const CONTEXT_CASES: &[Case] = &[
    // The word before decides between homophones that the counts alone get wrong
    Case { keys: "eji42k7", document: "", preedit: "過得" },
    Case { keys: "eji42k7cp3cl3{enter}", document: "過得很好", preedit: "" },
    // Words are chosen together: neither is the most frequent word of its reading
    Case { keys: "294n03", document: "", preedit: "帶傘" },
    // The start of the composition is a word before of its own
    Case { keys: "y94", document: "", preedit: "在" },
    Case { keys: "w8 y94", document: "", preedit: "他在" },
    // After a space or English the conversion starts again from the start
    Case { keys: "eji4 2k7", document: "", preedit: "過 的" },
    Case { keys: "eji4{shift}ok{shift}2k7", document: "", preedit: "過ok的" },
    // A chosen word is the word before the next one, and 她 counts as 他
    Case { keys: "w8 {down}2y94", document: "", preedit: "她在" },
];

/// The same keys without the word pairs: each reading's most frequent word, as before.
#[rustfmt::skip]
const CONTEXT_CASES_WITHOUT_PAIRS: &[Case] = &[
    Case { keys: "eji42k7", document: "", preedit: "過的" },
    Case { keys: "eji42k7cp3cl3{enter}", document: "過的很好", preedit: "" },
    Case { keys: "294n03", document: "", preedit: "代散" },
    Case { keys: "y94", document: "", preedit: "再" },
    Case { keys: "w8 y94", document: "", preedit: "他再" },
    Case { keys: "eji4 2k7", document: "", preedit: "過 的" },
    Case { keys: "eji4{shift}ok{shift}2k7", document: "", preedit: "過ok的" },
    Case { keys: "w8 {down}2y94", document: "", preedit: "她再" },
];

/// Context with an empty user dictionary of the case's own.
#[rustfmt::skip]
const CONTEXT_LEARNING_CASES: &[Case] = &[
    // A learned word is the word before the next one too
    Case { keys: "w8 {down}2{enter}w8 y94", document: "她", preedit: "她在" },
    // A learned word keeps its reading, so the word before it is chosen without a pair
    Case { keys: "294n03{down}2{enter}294n03", document: "代散", preedit: "代散" },
];

/// A number next to Chinese is a word before or after it of its own (docs/adr/0045-number-word-pairs.md),
/// with the context dictionary and `tests/fixtures/mini-words.txt`.
#[rustfmt::skip]
const NUMBER_CONTEXT_CASES: &[Case] = &[
    // Without a number each reading's most frequent word, as the pairs have none for them
    Case { keys: "m06", document: "", preedit: "員" },
    Case { keys: "2u4au/6", document: "", preedit: "地明" },
    // After a number: typed as English keys, as a number syllable, or committed just before
    Case { keys: "1999m06", document: "", preedit: "1999元" },
    Case { keys: "su3 10 m06{enter}", document: "你 10 元", preedit: "" },
    Case { keys: "1999{enter}m06", document: "1999", preedit: "元" },
    // Before a number, also one still being typed
    Case { keys: "2u42au/6", document: "", preedit: "第2名" },
    Case { keys: "2u42", document: "", preedit: "第2" },
    // Spaces between change nothing; a number ending English is English
    Case { keys: "1999 m06", document: "1999 ", preedit: "元" },
    Case { keys: "win10 m06", document: "win10 ", preedit: "員" },
];

/// The same keys without the word pairs: the numbers change nothing.
#[rustfmt::skip]
const NUMBER_CONTEXT_CASES_WITHOUT_PAIRS: &[Case] = &[
    Case { keys: "1999m06", document: "", preedit: "1999員" },
    Case { keys: "su3 10 m06{enter}", document: "你 10 員", preedit: "" },
    Case { keys: "1999 m06", document: "1999 ", preedit: "員" },
    Case { keys: "2u42au/6", document: "", preedit: "地2明" },
];

/// Dictionary candidates follow the left-context score (docs/adr/0032-editing-keys-and-candidate-navigation.md).
#[rustfmt::skip]
const CONTEXT_CANDIDATE_CASES: &[CandidateCase] = &[
    CandidateCase { keys: "294n03{down}", document: "", preedit: "帶傘", cursor: 2, candidates: "[傘] 散" },
    CandidateCase { keys: "eji42k7{down}", document: "", preedit: "過得", cursor: 2, candidates: "[得] 的" },
    CandidateCase { keys: "y94{down}", document: "", preedit: "在", cursor: 1, candidates: "[在] 再" },
];

/// Keys → Zhuyin reading of the unfinished keys (the hint shown beside the preedit).
#[rustfmt::skip]
const READINGS: &[(&str, &str)] = &[
    ("5k", "ㄓㄜ"),
    ("5k4", ""),
    ("5kd", ""),
    ("1q", ""),
    ("1q{bs}", "ㄅ"),
    ("hello{bs}{bs}{bs}{bs}", "ㄘ"),
    ("su{S-A}", ""),
    ("su{S-A}{bs}", "ㄋㄧ"),
    ("su{S-A}b{bs}", ""),
    ("5k{bs}", "ㄓ"),
    ("su{shift}", "ㄋㄧ"),
    ("su{shift}o", ""),
    ("{caps}5k", "ㄓㄜ"),
    ("{caps}5k{bs}", "ㄓ"),
    ("{caps}suk{bs}", "ㄋㄧ"),
    ("5k{blur}", ""),
    ("gj z83{left}bj", "ㄖㄨ"),
];

/// Keys → reading shown while English keys end in what a tone key would split off, with
/// `tests/fixtures/mini-dict.tsv` and `tests/fixtures/mini-words.txt`
/// (docs/adr/0021-zhuyin-after-english.md): the tail's Zhuyin without its tone, from two keys.
#[rustfmt::skip]
const WORD_LIST_READINGS: &[(&str, &str)] = &[
    // After a listed word, with or without Shift in it, and after Chinese
    ("iphoneq9", "ㄆㄞ"),
    ("{S-I}phoneq9", "ㄆㄞ"),
    ("i{S-P}honeq9", "ㄆㄞ"),
    ("su3iphoneq9", "ㄆㄞ"),
    // After a number: the longest syllable that can still get a tone
    ("2026su", "ㄋㄧ"),
    ("2026su0", "ㄋㄧㄢ"),
    ("25l", "ㄓㄠ"),
    // A single key after the word shows nothing: it would flash in the middle of most words
    ("iphoneq", ""),
    ("iphoneu", ""),
    // The commonest syllable of any tone decides: ㄧˋ, so `cats` and one key, not `cat` and two
    ("catsu", ""),
    // No hint where the split does not happen: a letter typed with Shift in the tail, digit keys
    // only, a tail that is no syllable, a listed word as a whole
    ("iphone{S-Q}9", ""),
    ("win10", ""),
    ("xyzq9", ""),
    ("normal", ""),
    // After the split there is no English left, and Backspace leaves a single key after the word
    ("iphoneq9 ", ""),
    ("iphoneq9{bs}", ""),
    // Zhuyin that does not follow English shows its reading as before
    ("5k", "ㄓㄜ"),
];

fn shift(side: Side, released: bool, modifiers: Modifiers) -> KeyEvent {
    let key = Key::Shift(side);
    let event = if released {
        KeyEvent::release(key)
    } else {
        KeyEvent::press(key)
    };
    event.with_modifiers(modifiers)
}

/// Keys follow each other 10 ms apart; `{shift:N}` releases Shift N ms after pressing it.
const KEY_INTERVAL_MS: u32 = 10;

enum Step {
    Key(KeyEvent),
    Blur,
    TextField(bool, Vec<KeyEvent>),
}

/// A key the frontend reports with a text field, as it reads it from the keyboard state.
fn opening_key(c: char) -> KeyEvent {
    let shifted = c.is_ascii_uppercase() || "~!@#$%^&*()_+{}|:\"<>?".contains(c);
    let modifiers = if shifted {
        Modifiers::SHIFT
    } else {
        Modifiers::NONE
    };
    KeyEvent::press(Key::Char(c)).with_modifiers(modifiers)
}

#[derive(Default)]
struct Timeline {
    steps: Vec<Step>,
    clock: u32,
}

impl Timeline {
    fn push(&mut self, event: KeyEvent) {
        self.push_after(KEY_INTERVAL_MS, event);
    }

    fn push_after(&mut self, ms: u32, event: KeyEvent) {
        self.clock += ms;
        self.steps.push(Step::Key(event.at(self.clock)));
    }
}

fn parse(keys: &str) -> Vec<Step> {
    let mut timeline = Timeline::default();
    let mut lock = Modifiers::NONE;
    let mut chars = keys.chars();
    while let Some(c) = chars.next() {
        if c != '{' {
            let key = if c == ' ' { Key::Space } else { Key::Char(c) };
            timeline.push(KeyEvent::press(key).with_modifiers(lock));
            continue;
        }
        let token: String = chars.by_ref().take_while(|&c| c != '}').collect();
        let (token, hold) = match token.split_once(':') {
            Some((name @ ("shift" | "rshift"), ms)) => {
                (name, ms.parse().expect("hold must be in ms"))
            }
            _ => (token.as_str(), KEY_INTERVAL_MS),
        };
        // `}` ends the token, so `{S-}}` leaves the key itself to be read.
        let mut key_after = |prefix: &str| {
            token[prefix.len()..]
                .chars()
                .next()
                .or_else(|| chars.next())
                .unwrap_or_else(|| panic!("{prefix} needs a key"))
        };
        match token {
            "enter" => timeline.push(KeyEvent::press(Key::Enter).with_modifiers(lock)),
            "bs" => timeline.push(KeyEvent::press(Key::Backspace).with_modifiers(lock)),
            "del" => timeline.push(KeyEvent::press(Key::Delete).with_modifiers(lock)),
            "home" => timeline.push(KeyEvent::press(Key::Home).with_modifiers(lock)),
            "end" => timeline.push(KeyEvent::press(Key::End).with_modifiers(lock)),
            "pgup" => timeline.push(KeyEvent::press(Key::PageUp).with_modifiers(lock)),
            "pgdn" => timeline.push(KeyEvent::press(Key::PageDown).with_modifiers(lock)),
            "esc" => timeline.push(KeyEvent::press(Key::Escape).with_modifiers(lock)),
            "tab" => timeline.push(KeyEvent::press(Key::Tab).with_modifiers(lock)),
            "left" => timeline.push(KeyEvent::press(Key::Left).with_modifiers(lock)),
            "right" => timeline.push(KeyEvent::press(Key::Right).with_modifiers(lock)),
            "up" => timeline.push(KeyEvent::press(Key::Up).with_modifiers(lock)),
            "down" => timeline.push(KeyEvent::press(Key::Down).with_modifiers(lock)),
            "ins" => timeline.push(KeyEvent::press(Key::Insert).with_modifiers(lock)),
            "K-enter" => {
                timeline.push(KeyEvent::press(Key::Enter).with_modifiers(Modifiers::KEYPAD | lock))
            }
            t if t.len() > 1 && t.starts_with('f') && t[1..].parse::<u8>().is_ok() => {
                let number = t[1..].parse().expect("checked above");
                timeline.push(KeyEvent::press(Key::Function(number)).with_modifiers(lock));
            }
            "lctrl" | "rctrl" => {
                let key = Key::Control(if token == "lctrl" {
                    Side::Left
                } else {
                    Side::Right
                });
                // The press reports Control held, as Windows does for the key itself.
                timeline.push(KeyEvent::press(key).with_modifiers(Modifiers::CONTROL | lock));
                timeline.push(KeyEvent::release(key).with_modifiers(lock));
            }
            "caps" => {
                timeline.push(KeyEvent::press(Key::Modifier).with_modifiers(lock));
                lock = if lock.contains(Modifiers::CAPS_LOCK) {
                    Modifiers::NONE
                } else {
                    Modifiers::CAPS_LOCK
                };
                timeline.push(KeyEvent::release(Key::Modifier).with_modifiers(lock));
            }
            "shift" | "rshift" => {
                let side = if token == "shift" {
                    Side::Left
                } else {
                    Side::Right
                };
                timeline.push(shift(side, false, lock));
                timeline.push_after(hold, shift(side, true, lock));
            }
            "ctrl" => {
                timeline
                    .push(KeyEvent::press(Key::Modifier).with_modifiers(Modifiers::CONTROL | lock));
                timeline.push(KeyEvent::release(Key::Modifier).with_modifiers(lock));
            }
            "super" => {
                timeline
                    .push(KeyEvent::press(Key::Modifier).with_modifiers(Modifiers::SUPER | lock));
                timeline.push(KeyEvent::release(Key::Modifier).with_modifiers(lock));
            }
            "shift-down" => timeline.push(shift(Side::Left, false, lock)),
            "shift-up" => timeline.push(shift(Side::Left, true, lock)),
            "blur" => timeline.steps.push(Step::Blur),
            "game" => timeline.steps.push(Step::TextField(false, Vec::new())),
            "field" => timeline.steps.push(Step::TextField(true, Vec::new())),
            t if t.starts_with("field:") => {
                let opening = t["field:".len()..].chars().map(opening_key).collect();
                timeline.steps.push(Step::TextField(true, opening));
            }
            "CS-enter" => {
                timeline.push(shift(Side::Left, false, lock));
                timeline.push(
                    KeyEvent::press(Key::Enter)
                        .with_modifiers(Modifiers::CONTROL | Modifiers::SHIFT | lock),
                );
                timeline.push(shift(Side::Left, true, lock));
            }
            "S-space" | "S-left" | "S-right" | "S-del" | "S-bs" | "S-enter" => {
                let key = match token {
                    "S-space" => Key::Space,
                    "S-left" => Key::Left,
                    "S-right" => Key::Right,
                    "S-del" => Key::Delete,
                    "S-bs" => Key::Backspace,
                    "S-enter" => Key::Enter,
                    _ => unreachable!(),
                };
                timeline.push(shift(Side::Left, false, lock));
                timeline.push(KeyEvent::press(key).with_modifiers(Modifiers::SHIFT | lock));
                timeline.push(shift(Side::Left, true, lock));
            }
            t if t.starts_with("S-") => {
                let ch = key_after("S-");
                timeline.push(shift(Side::Left, false, lock));
                timeline
                    .push(KeyEvent::press(Key::Char(ch)).with_modifiers(Modifiers::SHIFT | lock));
                timeline.push(shift(Side::Left, true, lock));
            }
            t if t.starts_with("K-") => {
                let ch = key_after("K-");
                timeline
                    .push(KeyEvent::press(Key::Char(ch)).with_modifiers(Modifiers::KEYPAD | lock));
            }
            t if t.starts_with("CS-") => {
                let ch = key_after("CS-");
                timeline.push(shift(Side::Left, false, lock));
                timeline.push(
                    KeyEvent::press(Key::Char(ch))
                        .with_modifiers(Modifiers::CONTROL | Modifiers::SHIFT | lock),
                );
                timeline.push(shift(Side::Left, true, lock));
            }
            t if t.starts_with("C-") => {
                let ch = key_after("C-");
                timeline
                    .push(KeyEvent::press(Key::Char(ch)).with_modifiers(Modifiers::CONTROL | lock));
            }
            t if t.starts_with("AS-") => {
                let ch = key_after("AS-");
                timeline.push(shift(Side::Left, false, lock));
                timeline.push(
                    KeyEvent::press(Key::Char(ch))
                        .with_modifiers(Modifiers::ALT | Modifiers::SHIFT | lock),
                );
                timeline.push(shift(Side::Left, true, lock));
            }
            t if t.starts_with("A-") => {
                let ch = key_after("A-");
                timeline.push(KeyEvent::press(Key::Char(ch)).with_modifiers(Modifiers::ALT | lock));
            }
            t if t.starts_with("s-") => {
                let ch = key_after("s-");
                timeline
                    .push(KeyEvent::press(Key::Modifier).with_modifiers(Modifiers::SUPER | lock));
                timeline
                    .push(KeyEvent::press(Key::Char(ch)).with_modifiers(Modifiers::SUPER | lock));
                timeline.push(KeyEvent::release(Key::Modifier).with_modifiers(lock));
            }
            other => panic!("unknown key token {{{other}}}"),
        }
    }
    timeline.steps
}

/// The application side: Caps Lock uppercases letters typed without Shift.
fn typed_by_app(c: char, modifiers: Modifiers) -> char {
    if modifiers.contains(Modifiers::CAPS_LOCK) && !modifiers.contains(Modifiers::SHIFT) {
        c.to_ascii_uppercase()
    } else {
        c
    }
}

fn run(keys: &str) -> (String, Engine) {
    run_on(Engine::new(), keys)
}

fn run_on(mut engine: Engine, keys: &str) -> (String, Engine) {
    let mut document = String::new();
    let mut text_field = true;
    for step in parse(keys) {
        let mut event = match step {
            Step::Key(event) => event,
            Step::Blur => {
                engine.flush();
                if let Some(text) = engine.commit_text() {
                    document.push_str(text);
                }
                continue;
            }
            Step::TextField(present, opening) => {
                text_field = present;
                engine.set_text_field(present, &opening);
                continue;
            }
        };
        if !text_field {
            if !engine.in_game() && !matches!(event.key, Key::Shift(_) | Key::Control(_)) {
                if event.released {
                    continue;
                }
                event.key = Key::Modifier;
            }
            assert!(
                !engine.process_key(event),
                "a key taken without a text field"
            );
            assert_eq!(engine.commit_text(), None);
            continue;
        }
        let handled = engine.process_key(event);
        if let Some(text) = engine.commit_text() {
            document.push_str(text);
        }
        if handled || event.released || event.modifiers.has_shortcut_modifier() {
            continue;
        }
        match event.key {
            Key::Char(c) => document.push(typed_by_app(c, event.modifiers)),
            Key::Space => document.push(' '),
            Key::Enter => document.push('\n'),
            _ => {}
        }
    }
    (document, engine)
}

fn check(cases: &[Case], new_engine: fn() -> Engine) {
    for case in cases {
        let (document, engine) = run_on(new_engine(), case.keys);
        assert_eq!(
            (document.as_str(), engine.preedit().as_str()),
            (case.document, case.preedit),
            "keys: {}",
            case.keys
        );
    }
}

#[test]
fn golden_key_sequences() {
    check(CASES, Engine::new);
}

fn lowercase_caps_lock_engine() -> Engine {
    let mut engine = Engine::new();
    engine.set_caps_lock_case(CapsLockCase::Lower);
    engine
}

#[test]
fn golden_lowercase_caps_lock() {
    check(LOWERCASE_CAPS_LOCK_CASES, lowercase_caps_lock_engine);
}

fn dictionary_engine() -> Engine {
    static DICTIONARY: OnceLock<Arc<Dictionary>> = OnceLock::new();
    let dictionary = DICTIONARY.get_or_init(|| {
        let mut builder = Builder::new();
        builder
            .add_source(include_str!("fixtures/mini-dict.tsv"))
            .expect("fixture parses");
        let bytes = builder.build().expect("fixture builds");
        Arc::new(Dictionary::from_bytes(bytes).expect("fixture loads"))
    });
    let mut engine = Engine::new();
    engine.set_dictionary(Some(Arc::clone(dictionary)));
    engine
}

#[test]
fn golden_dictionary_conversion() {
    check(DICTIONARY_CASES, dictionary_engine);
}

#[test]
fn golden_punctuation() {
    check(PUNCTUATION_CASES, dictionary_engine);
}

fn no_chinese_punctuation_engine() -> Engine {
    let mut engine = dictionary_engine();
    engine.set_chinese_punctuation(false);
    engine
}

#[test]
fn golden_no_chinese_punctuation() {
    check(NO_CHINESE_PUNCTUATION_CASES, no_chinese_punctuation_engine);
}

fn half_width_marks_engine() -> Engine {
    let mut engine = dictionary_engine();
    engine.set_half_width_punctuation(MarkSet::parse("， （ ） ～ 「").expect("marks"));
    engine
}

#[test]
fn golden_half_width_marks() {
    check(HALF_WIDTH_MARKS_CASES, half_width_marks_engine);
    // With punctuation half-width, every mark is
    let mut engine = half_width_marks_engine();
    engine.set_chinese_punctuation(false);
    let (document, _) = run_on(engine, "{S-<}{S->}{S-?}]");
    assert_eq!(document, ",.?]");
}

fn toggle_engine(key: &str) -> Engine {
    let mut engine = dictionary_engine();
    engine.set_punctuation_toggle_key(Some(Hotkey::parse(key).expect("hotkey")));
    engine
}

fn ctrl_period_toggle_engine() -> Engine {
    toggle_engine("ctrl+.")
}

fn ctrl_shift_period_toggle_engine() -> Engine {
    toggle_engine("ctrl+shift+.")
}

fn shift_space_toggle_engine() -> Engine {
    toggle_engine("shift+space")
}

#[test]
fn golden_punctuation_toggle() {
    check(PUNCTUATION_TOGGLE_CASES, ctrl_period_toggle_engine);
    check(
        SHIFTED_PUNCTUATION_TOGGLE_CASES,
        ctrl_shift_period_toggle_engine,
    );
    check(
        SHIFT_SPACE_PUNCTUATION_TOGGLE_CASES,
        shift_space_toggle_engine,
    );
    // No key by default: Control+. stays the application's shortcut
    check(
        &[Case {
            keys: "su3{C-.}{S-<}",
            document: "",
            preedit: "你，",
        }],
        dictionary_engine,
    );
    // Marks kept half-width stay so whichever width the key switches to
    let mut engine = ctrl_period_toggle_engine();
    engine.set_half_width_punctuation(MarkSet::parse("（").expect("marks"));
    let (document, _) = run_on(engine, "{S-(}{C-.}{S-(}{S-<}{C-.}{S-(}{S-<}");
    assert_eq!(document, "((,(，");
    // The key goes before Control+punctuation
    let mut engine = ctrl_period_toggle_engine();
    engine.set_ctrl_punctuation(true);
    let (document, _) = run_on(engine, "{C-,}{C-.}{S-<}");
    assert_eq!(document, "，,");
}

fn ctrl_punctuation_engine() -> Engine {
    let mut engine = dictionary_engine();
    engine.set_ctrl_punctuation(true);
    engine
}

#[test]
fn golden_ctrl_punctuation() {
    check(CTRL_PUNCTUATION_CASES, ctrl_punctuation_engine);
    // Off by default: Control+symbols are shortcuts (requirement F-10)
    check(
        &[Case {
            keys: "su3{C-,}",
            document: "",
            preedit: "你",
        }],
        dictionary_engine,
    );
}

fn ctrl_punctuation_on_windows_engine() -> Engine {
    let mut engine = commit_on_shortcut_engine();
    engine.set_ctrl_punctuation(true);
    engine
}

#[test]
fn golden_ctrl_punctuation_on_windows() {
    check(
        CTRL_PUNCTUATION_ON_WINDOWS_CASES,
        ctrl_punctuation_on_windows_engine,
    );
}

fn commit_on_shortcut_engine() -> Engine {
    let mut engine = dictionary_engine();
    engine.set_commit_on_shortcut(true);
    engine
}

#[test]
fn golden_commit_on_shortcut() {
    check(COMMIT_ON_SHORTCUT_CASES, commit_on_shortcut_engine);
}

fn commit_on_super_press_engine() -> Engine {
    let mut engine = commit_on_shortcut_engine();
    engine.set_commit_on_super_press(true);
    engine
}

#[test]
fn golden_commit_on_super_press() {
    check(COMMIT_ON_SUPER_PRESS_CASES, commit_on_super_press_engine);
}

fn mini_word_list() -> Arc<WordList> {
    static WORD_LIST: OnceLock<Arc<WordList>> = OnceLock::new();
    Arc::clone(
        WORD_LIST
            .get_or_init(|| Arc::new(WordList::from_text(include_str!("fixtures/mini-words.txt")))),
    )
}

fn word_list_engine() -> Engine {
    let mut engine = dictionary_engine();
    engine.set_word_list(Some(mini_word_list()));
    engine
}

#[test]
fn golden_word_list() {
    check(WORD_LIST_CASES, word_list_engine);
    // The word list only adds splits: everything else stays as without it
    check(DICTIONARY_CASES, word_list_engine);
}

fn english_engine() -> Engine {
    static WORDS: OnceLock<Arc<EnglishWords>> = OnceLock::new();
    let words = WORDS.get_or_init(|| Arc::new(EnglishWords::from_tiers(&ENGLISH_TIERS)));
    let mut engine = word_list_engine();
    engine.set_english_words(Some(Arc::clone(words)));
    engine
}

#[test]
fn golden_english_candidates() {
    for case in ENGLISH_CASES {
        let mut engine = english_engine();
        engine.apply_settings(&Settings::parse(case.settings, Platform::Linux).settings);
        let (document, engine) = run_on(engine, case.keys);
        assert_eq!(
            (
                document.as_str(),
                engine.preedit().as_str(),
                engine.cursor(),
                shown_candidates(&engine).as_str()
            ),
            (case.document, case.preedit, case.cursor, case.candidates),
            "settings: {:?} keys: {}",
            case.settings,
            case.keys
        );
    }
    // English words only add candidates: everything else stays as without them
    check(DICTIONARY_CASES, english_engine);
    check(WORD_LIST_CASES, english_engine);
}

#[test]
fn golden_english_completion() {
    for case in COMPLETION_CASES {
        let mut engine = english_engine();
        engine.apply_settings(&Settings::parse(case.settings, Platform::Linux).settings);
        let (document, engine) = run_on(engine, case.keys);
        assert_eq!(
            (
                document.as_str(),
                engine.preedit().as_str(),
                engine.cursor(),
                engine.completion().unwrap_or_default().as_str()
            ),
            (case.document, case.preedit, case.cursor, case.completion),
            "settings: {:?} keys: {}",
            case.settings,
            case.keys
        );
    }
}

/// Asking whether Tab or → is wanted accepts nothing.
#[test]
fn golden_english_completion_is_never_probed() {
    let (_, engine) = run_on(english_engine(), "hel");
    assert!(engine.wants_key(KeyEvent::press(Key::Tab)));
    assert!(engine.wants_key(KeyEvent::press(Key::Right)));
    assert_eq!(engine.preedit(), "hel");
    assert_eq!(engine.completion().as_deref(), Some("hello"));
}

/// Asking about a key changes nothing, and Shift+Delete forgets no English word yet.
#[test]
fn golden_english_candidates_are_never_probed() {
    let (_, mut engine) = run_on(english_engine(), "app{down}");
    assert!(engine.wants_key(KeyEvent::press(Key::Char('2'))));
    assert!(engine.wants_key(KeyEvent::press(Key::Down)));
    assert_eq!(
        shown_candidates(&engine),
        "[app] apple apply apples application"
    );
    assert!(engine.process_key(KeyEvent::press(Key::Delete).with_modifiers(Modifiers::SHIFT)));
    assert_eq!(
        shown_candidates(&engine),
        "[app] apple apply apples application"
    );
    assert!(engine.choose_candidate(1));
    assert_eq!(engine.preedit(), "apple");
}

/// `tests/fixtures/mini-dict.tsv` plus Zhuyin symbols read as themselves, as McBopomofo lists
/// them, which the built-in dictionary therefore knows.
fn symbol_dictionary_engine() -> Engine {
    static DICTIONARY: OnceLock<Arc<Dictionary>> = OnceLock::new();
    let dictionary = DICTIONARY.get_or_init(|| {
        let mut builder = Builder::new();
        builder
            .add_source(include_str!("fixtures/mini-dict.tsv"))
            .expect("fixture parses");
        builder
            .add_source("ㄅ\tㄅ\t1\nㄇ\tㄇ\t1\nㄈ\tㄈ\t1\nㄏ\tㄏ\t1\n")
            .expect("symbols parse");
        let bytes = builder.build().expect("fixture builds");
        Arc::new(Dictionary::from_bytes(bytes).expect("fixture loads"))
    });
    let mut engine = Engine::new();
    engine.set_dictionary(Some(Arc::clone(dictionary)));
    engine
}

/// A key that is a bare initial, then Space, is English
/// (docs/adr/0019-split-english-before-zhuyin.md decision 8).
#[rustfmt::skip]
const BARE_INITIAL_CASES: &[Case] = &[
    Case { keys: "a ", document: "a ", preedit: "" },
    Case { keys: "c c ", document: "c c ", preedit: "" },
    Case { keys: "1 ", document: "1 ", preedit: "" },
    Case { keys: "a book ", document: "a book ", preedit: "" },
    Case { keys: "su3a cl3{enter}", document: "你a 好", preedit: "" },
    // Initials that are syllables on their own, and an initial with a rime, stay Zhuyin
    Case { keys: "t ", document: "", preedit: "吃" },
    Case { keys: "g ", document: "", preedit: "詩" },
    Case { keys: "z8 ", document: "", preedit: "發" },
];

/// The other choice, kept for a setting: a bare initial and Space type the symbol.
#[rustfmt::skip]
const BARE_INITIAL_ZHUYIN_CASES: &[Case] = &[
    Case { keys: "a ", document: "", preedit: "ㄇ" },
    Case { keys: "c c ", document: "", preedit: "ㄏㄏ" },
    Case { keys: "1 {enter}", document: "ㄅ", preedit: "" },
    Case { keys: "z8 ", document: "", preedit: "發" },
];

#[test]
fn golden_bare_initials() {
    check(BARE_INITIAL_CASES, symbol_dictionary_engine);
    check(BARE_INITIAL_ZHUYIN_CASES, || {
        let mut engine = symbol_dictionary_engine();
        engine.set_bare_initial(BareInitial::Zhuyin);
        engine
    });
}

/// The open page as `CandidateCase::candidates` writes it.
fn shown_candidates(engine: &Engine) -> String {
    let Some(page) = engine.candidates() else {
        return String::new();
    };
    assert!(page.texts.len() <= CANDIDATES_PER_PAGE);
    assert!(page.page < page.page_count);
    page.texts
        .iter()
        .enumerate()
        .map(|(i, text)| {
            if page.highlighted == Some(i) {
                format!("[{text}]")
            } else {
                (*text).to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn check_keymap(cases: &[KeymapCase]) {
    for case in cases {
        let mut engine = dictionary_engine();
        engine.apply_settings(&Settings::parse(case.settings, Platform::Linux).settings);
        let (document, engine) = run_on(engine, case.keys);
        assert_eq!(
            (
                document.as_str(),
                engine.preedit().as_str(),
                shown_candidates(&engine).as_str()
            ),
            (case.document, case.preedit, case.candidates),
            "settings: {:?} keys: {}",
            case.settings,
            case.keys
        );
    }
}

#[test]
fn golden_keymap() {
    check_keymap(KEYMAP_CASES);
}

#[test]
fn golden_presets() {
    check_keymap(PRESET_CASES);
}

fn with_settings(mut engine: Engine, settings: &str) -> Engine {
    engine.apply_settings(&Settings::parse(settings, Platform::Linux).settings);
    engine
}

/// The preedit and the open page of `engine` after `keys`.
fn state_after(engine: Engine, keys: &str) -> (String, String) {
    let (_, engine) = run_on(engine, keys);
    (engine.preedit(), shown_candidates(&engine))
}

/// A settings file without `preset` gets the keys of its platform, and one that names a preset
/// gets that one (docs/adr/0040-mac-keyboard-preset.md decision 3). ⌃A is Home only under `mac`.
#[test]
fn golden_preset_defaults_to_the_platform() {
    for (platform, settings, mac) in [
        (Platform::MacOs, "", true),
        (Platform::MacOs, "preset = mac", true),
        (Platform::MacOs, "preset = pc", false),
        (Platform::Windows, "", false),
        (Platform::Windows, "preset = pc", false),
        (Platform::Windows, "preset = mac", true),
        (Platform::Linux, "", false),
        (Platform::Linux, "preset = mac", true),
        // `default` is no preset any more: the line is skipped, and the platform's applies
        (Platform::MacOs, "preset = default", true),
        (Platform::Windows, "preset = default", false),
        (Platform::Linux, "preset = default", false),
    ] {
        let mut engine = dictionary_engine();
        engine.apply_settings(&Settings::parse(settings, platform).settings);
        let (_, engine) = run_on(engine, "su3cl3{C-a}{del}");
        assert_eq!(
            engine.preedit(),
            if mac { "好" } else { "你好" },
            "{platform:?} settings: {settings:?}"
        );
    }
    // An engine nothing was applied to has the `pc` keys, as it always had
    let (_, engine) = run("su3cl3{C-a}{del}");
    assert_eq!(engine.preedit(), "ㄋㄧˇㄏㄠˇ");
}

/// Without a composition every Control key goes to the application, whichever preset, and so
/// does Shift+Backspace (docs/adr/0040-mac-keyboard-preset.md decision 2).
#[test]
fn golden_mac_preset_takes_no_key_without_a_composition() {
    for settings in ["preset = pc", "preset = mac"] {
        let engine = with_settings(dictionary_engine(), settings);
        for letter in "abdefhnpv".chars() {
            let event = KeyEvent::press(Key::Char(letter)).with_modifiers(Modifiers::CONTROL);
            assert!(!engine.wants_key(event), "{settings}: ctrl+{letter}");
            let mut pressed = engine.clone();
            assert!(!pressed.process_key(event), "{settings}: ctrl+{letter}");
            assert_eq!(pressed.preedit(), "", "{settings}: ctrl+{letter}");
        }
        let forget = KeyEvent::press(Key::Backspace).with_modifiers(Modifiers::SHIFT);
        assert!(!engine.wants_key(forget), "{settings}: shift+backspace");
    }
}

/// Shift+Backspace forgets the highlighted learned word under `mac`, as Shift+Delete does under
/// both presets: the Delete key of a Mac keyboard is labelled "delete" and is Backspace here
/// (docs/adr/0040-mac-keyboard-preset.md decision 2). Under `pc` it is Backspace, which closes
/// the list and forgets nothing.
#[test]
fn golden_forget_key_follows_the_preset() {
    let state =
        |settings: &str, keys: &str| state_after(with_settings(learning_engine(), settings), keys);
    let owned = |preedit: &str, page: &str| (preedit.to_owned(), page.to_owned());
    // 她, chosen once, is learned and comes first when the list opens again
    let learned = "w8 {down}2{enter}w8 {down}";
    assert_eq!(state("", learned), owned("她", "[她] 他 它"));
    // Forgotten, 她 is the dictionary's again in the open list and in the next composition
    for (settings, key) in [
        ("preset = pc", "{S-del}"),
        ("preset = mac", "{S-del}"),
        ("preset = mac", "{S-bs}"),
    ] {
        let forgotten = [learned, key].concat();
        assert_eq!(
            state(settings, &forgotten),
            owned("他", "[他] 她 它"),
            "{settings} {key}"
        );
        let again = [forgotten.as_str(), "{esc}{esc}w8 "].concat();
        assert_eq!(state(settings, &again).0, "他", "{settings} {key}");
    }
    // `pc`: the list closes and the learned word stays
    let closed = [learned, "{S-bs}"].concat();
    assert_eq!(state("preset = pc", &closed), owned("她", ""));
    let again = [closed.as_str(), "{esc}w8 "].concat();
    assert_eq!(state("preset = pc", &again).0, "她");
    // Custom words are never forgotten: the key is taken and the list stays under `mac`, and
    // Backspace closes it under `pc`
    let custom = |settings: &str| {
        let engine = with_settings(custom_words_engine(), settings);
        state_after(engine, "su3cl3{down}{S-bs}")
    };
    assert_eq!(custom("preset = mac"), owned("妳好", "[妳好] 你好 好"));
    assert_eq!(custom("preset = pc"), owned("妳好", ""));
}

/// The engine as macOS runs it: a composition is committed before a shortcut (ISSUE-0008), with
/// the keys of the platform's default preset.
fn macos_engine() -> Engine {
    let mut engine = commit_on_super_press_engine();
    engine.apply_settings(&Settings::parse("", Platform::MacOs).settings);
    engine
}

fn macos_pc_engine() -> Engine {
    let mut engine = commit_on_super_press_engine();
    engine.apply_settings(&Settings::parse("preset = pc", Platform::MacOs).settings);
    engine
}

/// The Control keys of `mac` edit the composition instead of committing it first, as in
/// McBopomofo and vChewing (docs/adr/0040-mac-keyboard-preset.md decision 2); the other Control
/// keys, and every one with nothing composed, are the application's as before.
#[rustfmt::skip]
const MAC_PRESET_ON_MACOS_CASES: &[Case] = &[
    Case { keys: "su3cl3{C-a}{del}", document: "", preedit: "好" },
    Case { keys: "su3cl3{home}{C-e}{bs}", document: "", preedit: "你" },
    Case { keys: "su3cl3{C-h}", document: "", preedit: "你" },
    Case { keys: "w8 {C-n}", document: "", preedit: "他" },
    Case { keys: "w8 {down}{C-n}", document: "", preedit: "他" },
    Case { keys: "w8 {down}{C-h}", document: "", preedit: "他" },
    Case { keys: "su3cl3{C-k}", document: "你好", preedit: "" },
    Case { keys: "su3cl3{C-c}", document: "你好", preedit: "" },
    Case { keys: "w8 {down}{C-c}", document: "他", preedit: "" },
    Case { keys: "{C-a}su3", document: "", preedit: "你" },
];

/// Choosing `pc` on macOS gives the commit-before-shortcut behavior back.
#[rustfmt::skip]
const PC_PRESET_ON_MACOS_CASES: &[Case] = &[
    Case { keys: "su3cl3{C-a}", document: "你好", preedit: "" },
    Case { keys: "su3cl3{C-h}", document: "你好", preedit: "" },
    Case { keys: "w8 {down}{C-n}", document: "他", preedit: "" },
    Case { keys: "{C-a}su3", document: "", preedit: "你" },
];

#[test]
fn golden_mac_preset_on_macos() {
    check(MAC_PRESET_ON_MACOS_CASES, macos_engine);
    check(PC_PRESET_ON_MACOS_CASES, macos_pc_engine);
}

fn labeled_candidates(engine: &Engine) -> String {
    let Some(page) = engine.candidates() else {
        return String::new();
    };
    assert_eq!(page.labels.len(), page.texts.len());
    page.texts
        .iter()
        .zip(&page.labels)
        .enumerate()
        .map(|(i, (text, label))| {
            if page.highlighted == Some(i) {
                format!("{label}.[{text}]")
            } else {
                format!("{label}.{text}")
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn golden_options() {
    for case in OPTION_CASES {
        let mut engine = dictionary_engine();
        engine.apply_settings(&Settings::parse(case.settings, Platform::Linux).settings);
        let (document, engine) = run_on(engine, case.keys);
        assert_eq!(
            (
                document.as_str(),
                engine.preedit().as_str(),
                engine.cursor(),
                labeled_candidates(&engine).as_str()
            ),
            (case.document, case.preedit, case.cursor, case.candidates),
            "settings: {:?} keys: {}",
            case.settings,
            case.keys
        );
    }
}

#[test]
fn golden_candidates() {
    for case in CANDIDATE_CASES {
        let (document, engine) = run_on(dictionary_engine(), case.keys);
        assert_eq!(
            (
                document.as_str(),
                engine.preedit().as_str(),
                engine.cursor(),
                shown_candidates(&engine).as_str()
            ),
            (case.document, case.preedit, case.cursor, case.candidates),
            "keys: {}",
            case.keys
        );
    }
}

fn learning_engine() -> Engine {
    let mut engine = dictionary_engine();
    engine.set_user_dictionary(Some(Arc::new(UserDictionary::new())));
    engine
}

#[test]
fn golden_numbers() {
    check(NUMBER_CASES, word_list_engine);
    // Choosing the keys as typed is not learned
    for new_engine in [dictionary_engine as fn() -> Engine, learning_engine] {
        for case in NUMBER_CANDIDATE_CASES {
            let (document, engine) = run_on(new_engine(), case.keys);
            assert_eq!(
                (
                    document.as_str(),
                    engine.preedit().as_str(),
                    engine.cursor(),
                    shown_candidates(&engine).as_str()
                ),
                (case.document, case.preedit, case.cursor, case.candidates),
                "keys: {}",
                case.keys
            );
        }
    }
}

#[test]
fn golden_learning() {
    check(LEARNING_CASES, learning_engine);
    // An empty user dictionary changes nothing
    check(DICTIONARY_CASES, learning_engine);
    check(PUNCTUATION_CASES, learning_engine);
    for case in LEARNING_CANDIDATE_CASES.iter().chain(CANDIDATE_CASES) {
        let (document, engine) = run_on(learning_engine(), case.keys);
        assert_eq!(
            (
                document.as_str(),
                engine.preedit().as_str(),
                engine.cursor(),
                shown_candidates(&engine).as_str()
            ),
            (case.document, case.preedit, case.cursor, case.candidates),
            "keys: {}",
            case.keys
        );
    }
}

#[test]
fn golden_learning_is_shared_and_never_probed() {
    let user = Arc::new(UserDictionary::new());
    let with_user = || {
        let mut engine = dictionary_engine();
        engine.set_user_dictionary(Some(Arc::clone(&user)));
        engine
    };
    // Asking whether a key is wanted must not learn, even when the key would commit
    let (_, mut engine) = run_on(with_user(), "w8 {down}2");
    assert!(engine.wants_key(KeyEvent::press(Key::Enter)));
    engine.reset();
    let (_, engine) = run_on(engine, "w8 ");
    assert_eq!(engine.preedit(), "他");
    // Engines sharing a user dictionary learn from each other, as frontends share one per process
    let (document, _) = run_on(with_user(), "w8 {down}2{enter}");
    assert_eq!(document, "她");
    let (_, engine) = run_on(with_user(), "w8 ");
    assert_eq!(engine.preedit(), "她");
}

#[test]
fn golden_learning_can_be_turned_off() {
    let user = Arc::new(UserDictionary::new());
    let with_user = |learning: bool| {
        let mut engine = dictionary_engine();
        engine.set_user_dictionary(Some(Arc::clone(&user)));
        engine.set_learning(learning);
        engine
    };
    let (document, _) = run_on(with_user(true), "w8 {down}2{enter}");
    assert_eq!(document, "她");
    // Off: a new choice is not learned, and what was learned is still used
    let (document, engine) = run_on(with_user(false), "w8 {down}3{enter}w8 ");
    assert_eq!((document.as_str(), engine.preedit().as_str()), ("它", "她"));
    let (_, engine) = run_on(with_user(false), "w8 ");
    assert_eq!(engine.preedit(), "她");
}

fn custom_words_engine() -> Engine {
    let user = UserDictionary::new();
    let loaded = user.load_custom(CUSTOM_WORDS).expect("custom words load");
    assert_eq!((loaded.words, loaded.skipped), (3, Vec::new()));
    let mut engine = dictionary_engine();
    engine.set_user_dictionary(Some(Arc::new(user)));
    engine
}

#[test]
fn golden_custom_words() {
    check(CUSTOM_WORD_CASES, custom_words_engine);
    let (_, engine) = run_on(custom_words_engine(), "su3cl3{down}");
    assert_eq!(shown_candidates(&engine), "[妳好] 你好 好");
}

fn pack_engine() -> Engine {
    let user = UserDictionary::new();
    let loaded = user.load_pack(PACK_WORDS).expect("pack words load");
    assert_eq!((loaded.words, loaded.skipped), (3, Vec::new()));
    let mut engine = dictionary_engine();
    engine.set_user_dictionary(Some(Arc::new(user)));
    engine
}

fn context_dictionary(pairs: bool) -> Arc<Dictionary> {
    static WITH_PAIRS: OnceLock<Arc<Dictionary>> = OnceLock::new();
    static WITHOUT_PAIRS: OnceLock<Arc<Dictionary>> = OnceLock::new();
    let build = || {
        let mut builder = Builder::new();
        builder
            .add_source(include_str!("fixtures/mini-dict.tsv"))
            .expect("fixture parses");
        builder
            .add_source(include_str!("fixtures/mini-context-words.tsv"))
            .expect("fixture parses");
        if pairs {
            builder
                .add_pairs(include_str!("fixtures/mini-pairs.txt"))
                .expect("pairs parse");
        }
        let dictionary = Dictionary::from_bytes(builder.build().expect("fixture builds"))
            .expect("fixture loads");
        assert_eq!(dictionary.has_pairs(), pairs);
        Arc::new(dictionary)
    };
    let cell = if pairs { &WITH_PAIRS } else { &WITHOUT_PAIRS };
    Arc::clone(cell.get_or_init(build))
}

fn context_engine() -> Engine {
    let mut engine = Engine::new();
    engine.set_dictionary(Some(context_dictionary(true)));
    engine
}

fn context_engine_without_pairs() -> Engine {
    let mut engine = Engine::new();
    engine.set_dictionary(Some(context_dictionary(false)));
    engine
}

fn context_learning_engine() -> Engine {
    let mut engine = context_engine();
    engine.set_user_dictionary(Some(Arc::new(UserDictionary::new())));
    engine
}

fn context_word_list_engine(pairs: bool) -> Engine {
    let mut engine = Engine::new();
    engine.set_dictionary(Some(context_dictionary(pairs)));
    engine.set_word_list(Some(mini_word_list()));
    engine
}

#[test]
fn golden_number_context() {
    check(NUMBER_CONTEXT_CASES_WITHOUT_PAIRS, || {
        context_word_list_engine(false)
    });
    check(NUMBER_CONTEXT_CASES, || context_word_list_engine(true));
}

/// Learned words in context (docs/adr/0049-learned-words-in-context.md) with the context
/// dictionary and an empty user dictionary of the case's own.
#[rustfmt::skip]
const IN_CONTEXT_CASES: &[Case] = &[
    // One syllable chosen once: where the pairs say nothing it wins, where they favour
    // another word it yields
    Case { keys: "w8 y94{down}2{enter}eji4y94", document: "他再", preedit: "過再" },
    Case { keys: "w8 y94{down}2{enter}y94", document: "他再", preedit: "在" },
    Case { keys: "w8 y94{down}2{enter}w8 y94", document: "他再", preedit: "他再" },
    // A choice the next word's pair argues against holds when the same is typed again
    Case { keys: "294n03{home}{down}2{enter}294n03", document: "代散", preedit: "代散" },
];

/// The context dictionary with a word that reaches across a choice.
fn across_engine() -> Engine {
    static ACROSS: OnceLock<Arc<Dictionary>> = OnceLock::new();
    across_engine_with(&ACROSS, "他在\tㄊㄚ ㄗㄞˋ\t100\n")
}

fn across_engine_with(cache: &'static OnceLock<Arc<Dictionary>>, words: &str) -> Engine {
    let dictionary = cache.get_or_init(|| {
        let mut builder = Builder::new();
        for source in [
            include_str!("fixtures/mini-dict.tsv"),
            include_str!("fixtures/mini-context-words.tsv"),
            words,
        ] {
            builder.add_source(source).expect("fixture parses");
        }
        builder
            .add_pairs(include_str!("fixtures/mini-pairs.txt"))
            .expect("pairs parse");
        Arc::new(Dictionary::from_bytes(builder.build().expect("fixture builds")).expect("loads"))
    });
    let mut engine = Engine::new();
    engine.set_dictionary(Some(Arc::clone(dictionary)));
    engine.set_user_dictionary(Some(Arc::new(UserDictionary::new())));
    engine
}

#[test]
fn golden_learned_in_context() {
    check(IN_CONTEXT_CASES, context_learning_engine);
    // A choice that fights a word across it sticks
    let (_, engine) = run_on(across_engine(), "w8 y94{down}");
    assert_eq!(shown_candidates(&engine), "[他在] 在 再");
    let (document, engine) = run_on(across_engine(), "w8 y94{down}3{enter}w8 y94");
    assert_eq!(
        (document.as_str(), engine.preedit().as_str()),
        ("他再", "他再")
    );
}

/// One choice of a rare character does not take over its reading, a few do; one about as
/// common as the first takes one (docs/issues/0024-one-choice-spoils-other-sentences.md).
#[test]
fn golden_learned_rare_character_takes_over_gradually() {
    let after = |character: &str, times: usize| {
        let user = Arc::new(UserDictionary::new());
        let with_user = || {
            let mut engine = context_engine();
            engine.set_user_dictionary(Some(Arc::clone(&user)));
            engine
        };
        for _ in 0..times {
            let (_, listed) = run_on(with_user(), "w8 u4{down}");
            let place = shown_candidates(&listed)
                .split(' ')
                .position(|shown| shown.trim_matches(['[', ']']) == character)
                .expect("the character is on the first page");
            run_on(with_user(), &format!("w8 u4{{down}}{}{{enter}}", place + 1));
        }
        run_on(with_user(), "cp3u4").1.preedit()
    };
    assert_eq!(after("亦", 0), "很意");
    assert_eq!(after("義", 1), "很義");
    assert_eq!(after("亦", 1), "很意");
    assert_eq!(after("亦", 3), "很亦");
}

/// The word before alone does not carry a choice over to where something else follows
/// (docs/issues/0024-one-choice-spoils-other-sentences.md).
#[test]
fn golden_learned_word_yields_when_something_else_follows() {
    static BOTH: OnceLock<Arc<Dictionary>> = OnceLock::new();
    let engine = || across_engine_with(&BOTH, "他在\tㄊㄚ ㄗㄞˋ\t100\n他再\tㄊㄚ ㄗㄞˋ\t1\n");
    let (_, listed) = run_on(engine(), "w8 y94{down}");
    assert_eq!(shown_candidates(&listed), "[他在] 他再 在 再");
    let learn = "w8 y94{home}{right}{down}{down}{down}{down}{enter}{enter}";
    let (document, again) = run_on(engine(), &[learn, "w8 y94"].concat());
    assert_eq!(
        (document.as_str(), again.preedit().as_str()),
        ("他再", "他再")
    );
    let (_, other) = run_on(engine(), &[learn, "w8 y94eji4"].concat());
    assert_eq!(other.preedit(), "他在過");
}

/// A choice inside a word teaches the word, not the syllable
/// (docs/adr/0049-learned-words-in-context.md).
#[test]
fn golden_learned_whole_word() {
    let keys = "w8 ap7{left}{left}{down}4{enter}";
    let (document, engine) = run_on(learning_engine(), &[keys, "w8 "].concat());
    assert_eq!(
        (document.as_str(), engine.preedit().as_str()),
        ("她們", "他")
    );
    let (document, engine) = run_on(learning_engine(), &[keys, "w8 ap7"].concat());
    assert_eq!(
        (document.as_str(), engine.preedit().as_str()),
        ("她們", "她們")
    );
}

/// Forgetting the character a correction chose also forgets the word it taught
/// (docs/issues/0024-one-choice-spoils-other-sentences.md).
#[test]
fn golden_forgetting_a_character_forgets_its_whole_word() {
    let user = Arc::new(UserDictionary::new());
    let with_user = || {
        let mut engine = learning_engine();
        engine.set_user_dictionary(Some(Arc::clone(&user)));
        engine
    };
    let known = || {
        user.learned_text()
            .lines()
            .skip(1)
            .filter(|line| line.split('\t').nth(2) != Some("0"))
            .count()
    };
    run_on(with_user(), "w8 ap7{left}{left}{down}4{enter}");
    assert_eq!(known(), 2);

    // Another character of the reading was not what the word taught: nothing is forgotten
    let (_, engine) = run_on(with_user(), "w8 ap7{left}{left}{down}{down}{down}");
    assert_eq!(shown_candidates(&engine), "她們 他們 [他] 她 它");
    let (_, engine) = run_on(with_user(), "w8 ap7{left}{left}{down}{down}{down}{S-del}");
    assert_eq!(engine.preedit(), "她們");
    assert_eq!(known(), 2);

    let forget = "w8 ap7{left}{left}{down}{down}{down}{down}{S-del}";
    let (_, engine) = run_on(with_user(), forget);
    assert_eq!(engine.preedit(), "他們");
    assert_eq!(shown_candidates(&engine), "[他們] 她們 他 她 它");
    assert_eq!(known(), 0);
    let (_, engine) = run_on(with_user(), "w8 ap7");
    assert_eq!(engine.preedit(), "他們");
}

#[test]
fn golden_learned_next_is_forgotten_and_never_probed() {
    let user = Arc::new(UserDictionary::new());
    let with_user = || {
        let mut engine = context_engine();
        engine.set_user_dictionary(Some(Arc::clone(&user)));
        engine
    };
    let (_, mut engine) = run_on(with_user(), "w8 y94{down}2");
    assert!(engine.wants_key(KeyEvent::press(Key::Enter)));
    engine.reset();
    assert_eq!(user.learned_text().lines().count(), 1);

    run_on(with_user(), "w8 y94{down}2{enter}");
    assert!(user.learned_text().contains("\t<NEXT></s>\n"));
    run_on(with_user(), "w8 y94{down}{S-del}");
    let left: Vec<String> = user
        .learned_text()
        .lines()
        .skip(1)
        .filter(|line| line.split('\t').nth(2) != Some("0"))
        .map(str::to_owned)
        .collect();
    assert_eq!(left, Vec::<String>::new());
}

/// A word chosen right after English is remembered for right after English only, so the
/// start of a composition keeps its own (docs/adr/0046-learned-words-after-english.md).
#[test]
fn golden_learned_after_english() {
    let user = Arc::new(UserDictionary::new());
    let with_user = || {
        let mut engine = context_word_list_engine(true);
        engine.set_user_dictionary(Some(Arc::clone(&user)));
        engine
    };
    let typed = |keys: &str| {
        let (document, engine) = run_on(with_user(), keys);
        (document, engine.preedit(), shown_candidates(&engine))
    };
    let state = |document: &str, preedit: &str, candidates: &str| {
        (
            document.to_owned(),
            preedit.to_owned(),
            candidates.to_owned(),
        )
    };
    // Before any choice, after English is like the start
    assert_eq!(typed("win y94"), state("win ", "在", ""));
    assert_eq!(typed("y94"), state("", "在", ""));
    // Chosen after English committed just before
    assert_eq!(typed("win y94{down}2{enter}"), state("win 再", "", ""));
    for (keys, document, preedit) in [
        ("win y94", "win ", "再"),
        ("win10 y94", "win10 ", "再"),
        // English in the composition, with a space or split off without one
        ("su3 win y94", "", "你 win 再"),
        ("winy94", "", "win再"),
        // The start and after Chinese keep their own
        ("y94", "", "在"),
        ("su3 y94", "", "你 在"),
    ] {
        assert_eq!(typed(keys), state(document, preedit, ""), "keys: {keys}");
    }
    assert_eq!(typed("win y94{down}"), state("win ", "再", "[再] 在"));
    assert_eq!(typed("y94{down}"), state("", "在", "[在] 再"));
    // Forgetting it there brings back the dictionary's word
    assert_eq!(
        typed("win y94{down}{S-del}"),
        state("win ", "在", "[在] 再")
    );
    assert_eq!(typed("win y94"), state("win ", "在", ""));
}

#[test]
fn golden_context() {
    check(CONTEXT_CASES, context_engine);
    check(CONTEXT_CASES_WITHOUT_PAIRS, context_engine_without_pairs);
    check(CONTEXT_LEARNING_CASES, context_learning_engine);
    // Readings the pairs do not cover convert as without them
    check(DICTIONARY_CASES, context_engine);
    check(PUNCTUATION_CASES, context_engine);
    check(LEARNING_CASES, context_learning_engine);
    for case in CANDIDATE_CASES.iter().chain(CONTEXT_CANDIDATE_CASES) {
        let (document, engine) = run_on(context_engine(), case.keys);
        assert_eq!(
            (
                document.as_str(),
                engine.preedit().as_str(),
                engine.cursor(),
                shown_candidates(&engine).as_str()
            ),
            (case.document, case.preedit, case.cursor, case.candidates),
            "keys: {}",
            case.keys
        );
    }
    // Left-context candidate sorting never demotes a learned word below dictionary entries
    let (document, engine) = run_on(
        context_learning_engine(),
        "294n03{down}2{enter}294n03{down}",
    );
    assert_eq!(
        (
            document.as_str(),
            engine.preedit().as_str(),
            shown_candidates(&engine).as_str()
        ),
        ("代散", "代散", "[散] 傘")
    );
}

#[test]
fn golden_pack_words() {
    check(PACK_CASES, pack_engine);
    for case in PACK_CANDIDATE_CASES {
        let (document, engine) = run_on(pack_engine(), case.keys);
        assert_eq!(
            (
                document.as_str(),
                engine.preedit().as_str(),
                engine.cursor(),
                shown_candidates(&engine).as_str()
            ),
            (case.document, case.preedit, case.cursor, case.candidates),
            "keys: {}",
            case.keys
        );
    }
}

#[test]
fn golden_readings() {
    for &(keys, reading) in READINGS {
        let (_, engine) = run(keys);
        assert_eq!(engine.reading(), reading, "keys: {keys}");
    }
}

#[test]
fn golden_word_list_readings() {
    for &(keys, reading) in WORD_LIST_READINGS {
        let (_, engine) = run_on(word_list_engine(), keys);
        assert_eq!(engine.reading(), reading, "keys: {keys}");
    }
}

/// Some frameworks commit the visible preedit themselves when focus leaves (IBus
/// `PREEDIT_COMMIT`), others leave it to `Engine::flush`; both must commit the same text.
fn check_focus_out(cases: &[Case], new_engine: fn() -> Engine) {
    for case in cases {
        let (_, mut engine) = run_on(new_engine(), case.keys);
        let shown = engine.preedit();
        assert_eq!(engine.flush(), !shown.is_empty(), "keys: {}", case.keys);
        let committed = engine.commit_text().unwrap_or("");
        assert_eq!(committed, shown, "keys: {}", case.keys);
        assert_eq!(
            (engine.preedit().as_str(), engine.reading().as_str()),
            ("", ""),
            "keys: {}",
            case.keys
        );
    }
}

#[test]
fn focus_out_commits_what_is_shown() {
    check_focus_out(CASES, Engine::new);
    check_focus_out(LOWERCASE_CAPS_LOCK_CASES, lowercase_caps_lock_engine);
    check_focus_out(DICTIONARY_CASES, dictionary_engine);
    check_focus_out(PUNCTUATION_CASES, dictionary_engine);
    check_focus_out(NO_CHINESE_PUNCTUATION_CASES, no_chinese_punctuation_engine);
    check_focus_out(HALF_WIDTH_MARKS_CASES, half_width_marks_engine);
    check_focus_out(PUNCTUATION_TOGGLE_CASES, ctrl_period_toggle_engine);
    check_focus_out(
        SHIFTED_PUNCTUATION_TOGGLE_CASES,
        ctrl_shift_period_toggle_engine,
    );
    check_focus_out(
        SHIFT_SPACE_PUNCTUATION_TOGGLE_CASES,
        shift_space_toggle_engine,
    );
    check_focus_out(CTRL_PUNCTUATION_CASES, ctrl_punctuation_engine);
    check_focus_out(
        CTRL_PUNCTUATION_ON_WINDOWS_CASES,
        ctrl_punctuation_on_windows_engine,
    );
    check_focus_out(COMMIT_ON_SHORTCUT_CASES, commit_on_shortcut_engine);
    check_focus_out(COMMIT_ON_SUPER_PRESS_CASES, commit_on_super_press_engine);
    check_focus_out(MAC_PRESET_ON_MACOS_CASES, macos_engine);
    check_focus_out(PC_PRESET_ON_MACOS_CASES, macos_pc_engine);
    check_focus_out(WORD_LIST_CASES, word_list_engine);
    let candidate_cases: Vec<Case> = CANDIDATE_CASES
        .iter()
        .map(|c| Case {
            keys: c.keys,
            document: c.document,
            preedit: c.preedit,
        })
        .collect();
    check_focus_out(&candidate_cases, dictionary_engine);
}

#[test]
fn golden_adr_0033_context_override_decay_and_inplace_editing() {
    use te_core::Mode;
    use te_core::user_dict::{CUSTOM_FILE, forget_learned};

    // Context override: unigram learning still updates fallback, while (prev, reading) isolates
    // contexts; works both with plain dictionaries and bigram dictionaries.
    let (doc, engine) = run_on(
        learning_engine(),
        "w8 {down}2{enter}su3w8 {down}2{enter}w8 ",
    );
    assert_eq!((doc.as_str(), engine.preedit().as_str()), ("她你他", "她"));
    let (_, engine) = run_on(engine, "{esc}su3w8 ");
    assert_eq!(engine.preedit(), "你他");
    let (_, engine) = run_on(engine, "{esc}5k4w8 ");
    assert_eq!(engine.preedit(), "這他");

    // With bigram pairs: context override beats both dictionary bigram (過得) and newer unigram
    let (doc, engine) = run_on(
        context_learning_engine(),
        "eji42k7{down}2{enter}su32k7{down}2{enter}eji42k7",
    );
    assert_eq!(
        (doc.as_str(), engine.preedit().as_str()),
        ("過的你得", "過的")
    );
    let (_, engine) = run_on(engine, "{esc}su32k7");
    assert_eq!(engine.preedit(), "你得");

    // Candidate list puts context override before unigram, dictionary, and pack words
    let user = Arc::new(UserDictionary::new());
    user.load_pack("它\tㄊㄚ\n").unwrap();
    let mut engine = dictionary_engine();
    engine.set_user_dictionary(Some(Arc::clone(&user)));
    let (doc, engine) = run_on(engine, "w8 {down}2{enter}su3w8 {down}3{enter}su3w8 {down}");
    assert_eq!(doc, "她你它");
    assert_eq!(shown_candidates(&engine), "[它] 她 他");

    // Logical-clock quadratic decay: single choice fades after ~173 uses, while still remaining
    // at the front of the candidate list; count >= 2 resists 200 uses.
    let user = Arc::new(UserDictionary::new());
    let mut engine = dictionary_engine();
    engine.set_user_dictionary(Some(Arc::clone(&user)));
    let (_, engine) = run_on(engine, "w8 {down}2{enter}");
    let zhe_code = vec![
        "ㄓㄜˋ"
            .parse::<te_core::zhuyin::Syllable>()
            .unwrap()
            .code()
            .unwrap(),
    ];
    for _ in 0..200 {
        user.learn(&zhe_code, "這");
    }
    let (_, engine) = run_on(engine, "w8 ");
    assert_eq!(engine.preedit(), "他");
    let (_, engine) = run_on(engine, "{down}");
    assert_eq!(shown_candidates(&engine), "她 [他] 它");

    // Twice chosen persists across 200 unrelated choices
    let user2 = Arc::new(UserDictionary::new());
    let mut engine2 = dictionary_engine();
    engine2.set_user_dictionary(Some(Arc::clone(&user2)));
    let (_, engine2) = run_on(engine2, "w8 {down}2{enter}w8 {down}{enter}{enter}");
    for _ in 0..200 {
        user2.learn(&zhe_code, "這");
    }
    let (_, engine2) = run_on(engine2, "w8 ");
    assert_eq!(engine2.preedit(), "她");

    // In-place add phrase (Shift+Left/Right + Enter / Esc) and wants_key purity
    let dir = std::env::temp_dir().join(format!("te-golden-adr0033-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let shared_user = Arc::new(UserDictionary::open(&dir, true));
    let mut engine = dictionary_engine();
    engine.set_user_dictionary(Some(Arc::clone(&shared_user)));
    let (_, engine) = run_on(engine, "gj bj4z83{S-left}{S-left}");
    assert_eq!(engine.mode(), Mode::Smart);
    assert_eq!(engine.selection(), Some((1, 3)));
    assert!(engine.wants_key(KeyEvent::press(Key::Enter)));
    assert_eq!(engine.selection(), Some((1, 3)));
    assert!(!dir.join(CUSTOM_FILE).exists());
    let (doc, engine) = run_on(engine, "{enter}");
    assert_eq!(doc, "");
    assert_eq!(engine.preedit(), "輸入法");
    assert_eq!(engine.selection(), None);
    let custom_contents = std::fs::read_to_string(dir.join(CUSTOM_FILE)).unwrap();
    assert_eq!(custom_contents, "入法\tㄖㄨˋ ㄈㄚˇ\n");

    // Shift+Right marks forward from the cursor; moving back to the anchor drops the mark
    let (_, engine) = run_on(engine, "{esc}gj bj4z83{home}{S-right}");
    assert_eq!(engine.selection(), Some((0, 1)));
    let (_, engine) = run_on(engine, "{S-right}");
    assert_eq!(engine.selection(), Some((0, 2)));
    let (_, engine) = run_on(engine, "{S-left}{S-left}");
    assert_eq!(engine.selection(), None);
    assert_eq!(engine.cursor(), 0);
    let (_, engine) = run_on(engine, "{esc}");

    // Escape clears only the selection mark; second Escape clears composition
    let (_, engine) = run_on(engine, "{esc}su3cl3{S-left}{S-left}{esc}");
    assert_eq!(engine.preedit(), "你好");
    assert_eq!(engine.selection(), None);
    let (_, engine) = run_on(engine, "{esc}");
    assert_eq!(engine.preedit(), "");

    // Add converted phrase "你她" in place and verify it survives forgetting learned words
    let (doc, engine) = run_on(engine, "su3w8 {down}2{S-left}{S-left}{enter}{enter}");
    assert_eq!(doc, "你她");
    forget_learned(&dir, None).unwrap();
    assert!(shared_user.refresh());
    let (_, engine) = run_on(engine, "su3w8 ");
    assert_eq!(engine.preedit(), "你她");

    // Syllables shown as a number are not a phrase to add
    // (docs/adr/0044-numbers-in-smart-mode.md)
    let custom_before = std::fs::read_to_string(dir.join(CUSTOM_FILE)).unwrap();
    let (_, engine) = run_on(engine, "{esc}su31943{left}{S-left}{S-left}{enter}");
    assert_eq!(engine.preedit(), "你1943");
    assert_eq!(
        std::fs::read_to_string(dir.join(CUSTOM_FILE)).unwrap(),
        custom_before
    );

    // In-place delete learned word (Shift+Delete) + multi-process tombstone sync
    let other_user = Arc::new(UserDictionary::open(&dir, true));
    let mut engine_a = dictionary_engine();
    engine_a.set_user_dictionary(Some(Arc::clone(&shared_user)));
    let mut engine_b = dictionary_engine();
    engine_b.set_user_dictionary(Some(Arc::clone(&other_user)));
    let (_, engine_a) = run_on(engine_a, "w8 {down}2{enter}");
    assert!(other_user.refresh());
    let (_, engine_b) = run_on(engine_b, "w8 ");
    assert_eq!(engine_b.preedit(), "她");

    let (_, engine_a) = run_on(engine_a, "w8 {down}");
    assert!(engine_a.wants_key(KeyEvent::press(Key::Delete).with_modifiers(Modifiers::SHIFT)));
    assert_eq!(engine_a.preedit(), "她");
    let (_, engine_a) = run_on(engine_a, "{S-del}");
    assert_eq!(engine_a.mode(), Mode::Smart);
    assert_eq!(engine_a.preedit(), "他");
    assert_eq!(shown_candidates(&engine_a), "[他] 她 它");
    assert!(other_user.refresh());
    let (_, _engine_b) = run_on(engine_b, "{esc}w8 ");
    assert_eq!(_engine_b.preedit(), "他");
    let (_, engine_a) = run_on(engine_a, "{esc}{esc}w8 ");
    assert_eq!(engine_a.preedit(), "他");

    // Shift+Delete on custom words leaves them untouched
    let (_, custom_eng) = run_on(custom_words_engine(), "su3cl3{down}{S-del}");
    assert_eq!(custom_eng.preedit(), "妳好");
    assert_eq!(shown_candidates(&custom_eng), "[妳好] 你好 好");

    let _ = std::fs::remove_dir_all(&dir);
}

#[rustfmt::skip]
const ETEN41_CASES: &[KeymapCase] = &[
    KeymapCase { settings: "zhuyin_layout = eten41", keys: "ne3hz3{enter}", document: "你好", preedit: "", candidates: "" },
    KeymapCase { settings: "zhuyin_layout = eten41", keys: ". ", document: "", preedit: "吃", candidates: "" },
    KeymapCase { settings: "zhuyin_layout = eten41", keys: "/x ", document: "", preedit: "書", candidates: "" },
    // `punct.quote` cannot take over a Zhuyin key of the active layout (so `'` does not type `、`)
    KeymapCase { settings: "zhuyin_layout = eten41\npunct.quote = 、", keys: "' ", document: "' ", preedit: "", candidates: "" },
    KeymapCase { settings: "zhuyin_layout = eten41", keys: "hello world ", document: "hello world ", preedit: "", candidates: "" },
    KeymapCase { settings: "zhuyin_layout = eten41", keys: "apple ", document: "apple ", preedit: "", candidates: "" },
];

#[test]
fn golden_zhuyin_layouts_and_ibm_protection() {
    check_keymap(ETEN41_CASES);

    // Without a dictionary filter, `'` and `=` type Zhuyin `ㄘ` and `ㄦ` on ETen41 even if `punct.quote` is set
    let mut eten_raw = Engine::new();
    eten_raw.apply_settings(
        &Settings::parse("zhuyin_layout = eten41\npunct.quote = 、", Platform::Linux).settings,
    );
    let (_, eng) = run_on(eten_raw.clone(), "' ");
    assert_eq!(eng.preedit(), "ㄘ");
    let (_, eng) = run_on(eten_raw, "= ");
    assert_eq!(eng.preedit(), "ㄦ");

    // IBM layout with letter-tone protection (docs/adr/0041):
    // `m` is Tone 2 (`ˊ`). Words like `amazing`, `small`, `smart`, `omit`, `xml`, `optimism`,
    // `tourism`, `random`, `custom` must stay English while Chinese readings with `m` still work.
    let ibm_words = WordList::from_text(
        "am\namazing\ncustom\nomit\noptimism\nrandom\nrm\nsmall\nsmart\ntourism\nusmc\nxml\n",
    );
    let mut base = dictionary_engine();
    base.set_word_list(Some(Arc::new(ibm_words)));
    base.apply_settings(&Settings::parse("zhuyin_layout = ibm", Platform::Linux).settings);

    // Chinese readings: `如` = usm (deferred because `usmc` is longer), `名` = 3abm, `大` = 5f.
    let (doc, eng) = run_on(base.clone(), "usm{enter}");
    assert_eq!((doc.as_str(), eng.preedit().as_str()), ("如", ""));

    let (_, eng) = run_on(base.clone(), "usm");
    assert_eq!(eng.reading(), "ㄖㄨˊ");
    let (_, eng) = run_on(base.clone(), "usm{bs}");
    assert_eq!(eng.reading(), "ㄖㄨ");

    let (_, eng) = run_on(base.clone(), "usm5f.");
    assert_eq!(eng.preedit(), "如大");

    let (_, eng) = run_on(base.clone(), "3abm");
    assert_eq!(eng.preedit(), "名");

    // `rm` has no longer word in `ibm_words`, so without dictionary (or when known) it completes at once
    let mut no_dict = Engine::new();
    no_dict.set_word_list(Some(Arc::new(WordList::from_text(
        "am\namazing\nrm\nusmc\n",
    ))));
    no_dict.apply_settings(&Settings::parse("zhuyin_layout = ibm", Platform::Linux).settings);
    let (_, eng) = run_on(no_dict.clone(), "rm");
    assert_eq!(eng.preedit(), "ㄓˊ");
    let (doc, eng) = run_on(no_dict.clone(), "am{enter}");
    assert_eq!((doc.as_str(), eng.preedit().as_str()), ("ㄧˊ", ""));

    for word in [
        "amazing ",
        "small ",
        "smart ",
        "omit ",
        "xml ",
        "optimism ",
        "tourism ",
        "random ",
        "custom ",
    ] {
        let (doc, eng) = run_on(base.clone(), word);
        assert_eq!(
            (doc.as_str(), eng.preedit().as_str()),
            (word, ""),
            "word: {word}"
        );
    }

    // Custom layout loading and fallback on invalid custom layout
    let custom = "\
# te.ime keymap 1
b = ㄅ
p = ㄆ
m = ㄇ
f = ㄈ
d = ㄉ
t = ㄊ
n = ㄋ
l = ㄌ
v = ㄍ
k = ㄎ
h = ㄏ
g = ㄐ
7 = ㄑ
c = ㄒ
comma = ㄓ
period = ㄔ
slash = ㄕ
j = ㄖ
semicolon = ㄗ
quote = ㄘ
s = ㄙ
e = ㄧ
x = ㄨ
u = ㄩ
a = ㄚ
o = ㄛ
r = ㄜ
w = ㄝ
i = ㄞ
q = ㄟ
z = ㄠ
y = ㄡ
8 = ㄢ
9 = ㄣ
0 = ㄤ
minus = ㄥ
equal = ㄦ
2 = ˊ
3 = ˇ
4 = ˋ
1 = ˙
";
    let parsed_custom = ZhuyinLayout::parse_custom(custom).expect("valid custom keymap");
    let mut custom_eng = dictionary_engine();
    custom_eng.set_zhuyin_layout(Arc::new(parsed_custom));
    let (doc, _) = run_on(custom_eng, "ne3hz3{enter}");
    assert_eq!(doc, "你好");

    let mut invalid_settings = Settings::parse("zhuyin_layout = custom:broken", Platform::Linux);
    let temp = std::env::temp_dir().join(format!("te-golden-custom-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp);
    std::fs::create_dir_all(temp.join("keymaps")).unwrap();
    std::fs::write(
        temp.join("keymaps/broken.ini"),
        "# te.ime keymap 1\nb = ㄅ\n",
    )
    .unwrap();
    let problem = invalid_settings.settings.resolve_custom_layout(&temp);
    assert!(problem.is_some());
    assert_eq!(
        *invalid_settings.settings.effective_layout(),
        ZhuyinLayout::STANDARD
    );
    let _ = std::fs::remove_dir_all(&temp);

    // Changing zhuyin_layout clears any open composition
    let switching = dictionary_engine();
    let (_, mut switching) = run_on(switching, "su3");
    assert_eq!(switching.preedit(), "你");
    switching.apply_settings(&Settings::parse("zhuyin_layout = eten41", Platform::Linux).settings);
    assert_eq!(switching.preedit(), "");
    assert_eq!(switching.reading(), "");
    assert_eq!(BuiltInLayout::ALL.len(), 3);
}

#[rustfmt::skip]
const MAC_PUNCTUATION_CASES: &[Case] = &[
    // `\` types 、; `'` and `"` stay ASCII
    Case { keys: "\\", document: "、", preedit: "" },
    Case { keys: "su3\\", document: "", preedit: "你、" },
    Case { keys: "'", document: "'", preedit: "" },
    Case { keys: "{S-\"}", document: "\"", preedit: "" },
    Case { keys: "don't ", document: "don't ", preedit: "" },
    // Brackets, shifted marks, and `~`
    Case { keys: "[]{S-{}{S-}}", document: "「」『』", preedit: "" },
    Case { keys: "{S-<}{S->}{S-:}{S-?}{S-!}{S-(}{S-)}{S-~}", document: "，。：？！（）～", preedit: "" },
    // Option modifier punctuation
    Case { keys: "{A-;}{A--}{AS-,}{AS-.}", document: "；—《》", preedit: "" },
    Case { keys: "su3{A-;}{A--}", document: "", preedit: "你；—" },
    // In composition, Option+Shift reports shifted character on some platforms too
    Case { keys: "{AS-<}{AS->}", document: "《》", preedit: "" },
];

#[test]
fn golden_mac_punctuation_and_custom_maps() {
    // macOS defaults to `punctuation_preset = mac`
    let macos_default = || {
        let mut engine = dictionary_engine();
        engine.apply_settings(&Settings::parse("", Platform::MacOs).settings);
        engine
    };
    check(MAC_PUNCTUATION_CASES, macos_default);
    assert_eq!(
        Settings::defaults(Platform::MacOs).punctuation_preset,
        PunctuationPreset::Mac
    );
    assert_eq!(
        Settings::defaults(Platform::Windows).punctuation_preset,
        PunctuationPreset::Standard
    );

    // Individual half-width mark `、` on `\` and `chinese_punctuation = off`
    let mut half_dun = dictionary_engine();
    half_dun
        .apply_settings(&Settings::parse("half_width_punctuation = 、", Platform::MacOs).settings);
    let (doc, _) = run_on(half_dun, "\\{S-<}");
    assert_eq!(doc, "\\，");

    let mut all_half = dictionary_engine();
    all_half
        .apply_settings(&Settings::parse("chinese_punctuation = off", Platform::MacOs).settings);
    let (doc, _) = run_on(all_half, "\\{S-<}{S->}");
    assert_eq!(doc, "\\,.");

    // Switching back to `standard` on macOS restores `'` -> `、` and `"` -> `；`
    let mut mac_std = dictionary_engine();
    mac_std.apply_settings(
        &Settings::parse("punctuation_preset = standard", Platform::MacOs).settings,
    );
    let (doc, _) = run_on(mac_std, "'{S-\"}\\");
    assert_eq!(doc, "、；\\");

    // `punctuation_preset = mac` on Linux works identically
    let mut linux_mac = dictionary_engine();
    linux_mac
        .apply_settings(&Settings::parse("punctuation_preset = mac", Platform::Linux).settings);
    let (doc, _) = run_on(linux_mac, "\\'{A--}");
    assert_eq!(doc, "、'—");

    // Custom `punct.*` and `mod_punct.*` overrides (ADR-0037 + ADR-0041)
    let custom_cases: &[KeymapCase] = &[
        KeymapCase {
            settings: "punct.shift+backslash = ｜",
            keys: "{S-|}",
            document: "｜",
            preedit: "",
            candidates: "",
        },
        KeymapCase {
            settings: "punct.shift+backslash = ｜\nhalf_width_punctuation = ｜",
            keys: "{S-|}",
            document: "|",
            preedit: "",
            candidates: "",
        },
        KeymapCase {
            settings: "punct.shift+minus = ……|_",
            keys: "{S-_}",
            document: "……",
            preedit: "",
            candidates: "",
        },
        KeymapCase {
            settings: "punct.shift+minus = ……|_\nchinese_punctuation = off",
            keys: "{S-_}",
            document: "_",
            preedit: "",
            candidates: "",
        },
        KeymapCase {
            settings: "punct.quote = none",
            keys: "'",
            document: "'",
            preedit: "",
            candidates: "",
        },
        KeymapCase {
            settings: "punctuation_preset = mac\nmod_punct.alt+comma = ，\nmod_punct.alt+minus = none",
            keys: "{A-,}{A--}",
            document: "，",
            preedit: "",
            candidates: "",
        },
        // `key.global.toggle_punctuation` takes precedence over `mod_punct` on the same key
        KeymapCase {
            settings: "punctuation_preset = mac\nkey.global.toggle_punctuation = alt+shift+h\nmod_punct.alt+shift+h = ★",
            keys: "{AS-h}\\",
            document: "\\",
            preedit: "",
            candidates: "",
        },
    ];
    check_keymap(custom_cases);
}

#[test]
fn golden_code_mode_punctuation_and_identifiers() {
    let code_engine = || {
        let mut engine = english_engine();
        engine.apply_settings(
            &Settings::parse(
                "punctuation_preset = mac\nctrl_punctuation = on",
                Platform::MacOs,
            )
            .settings,
        );
        engine.set_code_mode(true);
        engine
    };

    // Standard keys and Shift+symbols output raw ASCII (not Chinese punctuation or `<` -> `,`),
    // while non-connector punctuation commits English and passes through for IDE auto-closing.
    let (doc, engine) = run_on(
        code_engine(),
        "{S-<}{S->}{S-:}'{S-\"}[]{S-(}{S-)}{S-{}{S-}}\\`{S-?}{S-!} foo, bar;",
    );
    assert_eq!(doc, "<>:'\"[](){}\\`?! foo, bar;");
    assert_eq!(engine.preedit(), "");

    // Modifier punctuation still types Chinese marks inside comments.
    let (doc, _) = run_on(code_engine(), "{A--}{A-;}{AS-<}{AS->}{C-,}");
    assert_eq!(doc, "—；《》，");

    // Code identifiers, paths, flags, operators, numbers, and camelCase stay ASCII.
    for (input, expected) in [
        ("user_id ", "user_id "),
        ("std{S-:}{S-:}vec ", "std::vec "),
        ("src/main.rs ", "src/main.rs "),
        ("foo.bar ", "foo.bar "),
        ("--flag ", "--flag "),
        ("a-{S->>}b ", "a->b "),
        ("v1.2 ", "v1.2 "),
        ("gpt4 ", "gpt4 "),
        ("k8s ", "k8s "),
        ("arr[10] ", "arr[10] "),
        ("fn foo{S-(}x{S-:} i32{S-)} ", "fn foo(x: i32) "),
        ("get{S-U}{S-R}{S-L} ", "getURL "),
    ] {
        let (doc, eng) = run_on(code_engine(), input);
        assert_eq!(doc, expected, "input: {input}");
        assert_eq!(eng.preedit(), "", "input: {input}");
    }

    // Comments after spaces, `//`, `#`, or quotes type Chinese normally; digit syllables like
    // `284` (大) still work when not inside an identifier token.
    let (doc, _) = run_on(code_engine(), "// su3cl3{enter}");
    assert_eq!(doc, "// 你好");
    let (doc, _) = run_on(code_engine(), "//su3cl3{enter}");
    assert_eq!(doc, "//你好");
    let (doc, _) = run_on(code_engine(), "{S-#}su3cl3{enter}");
    assert_eq!(doc, "#你好");
    let (doc, _) = run_on(code_engine(), "{S-\"}su3cl3{S-\"}");
    assert_eq!(doc, "\"你好\"");
    let (doc, _) = run_on(code_engine(), "284{enter}");
    assert_eq!(doc, "大");

    // Autocomplete Tab is suppressed in Code mode (does not fight IDE LSP/Copilot), while
    // explicit ↓ English candidates remain available.
    let (_, engine) = run_on(code_engine(), "hel");
    assert_eq!(engine.completion(), None);
    let (_, engine) = run_on(code_engine(), "hel{tab}");
    assert_eq!(engine.preedit(), "hel");
    let (_, engine) = run_on(code_engine(), "app{down}");
    assert_eq!(
        shown_candidates(&engine),
        "[app] apple apply apples application"
    );
}

#[test]
fn golden_code_mode_closing_pairs() {
    // An editor skips over the closing half it added only when it gets the key itself, so the
    // key ends a composition with Chinese too (docs/issues/0026-code-mode-closing-pair.md).
    let compose = |keys: &str| {
        let mut engine = english_engine();
        engine.set_code_mode(true);
        let (doc, engine) = run_on(engine, keys);
        assert_eq!(doc, "", "keys: {keys}");
        engine
    };
    for (keys, composed) in [
        ("su3cl3", "你好"),
        ("su3cl3{S-A}bc", "你好Abc"),
        ("su3cl", "你cl"),
    ] {
        for (c, shift) in [('"', true), (')', true), ('}', true), (']', false)] {
            let mut engine = compose(keys);
            assert_eq!(engine.preedit(), composed, "keys: {keys}");
            let mut event = KeyEvent::press(Key::Char(c));
            if shift {
                event = event.with_modifiers(Modifiers::SHIFT);
            }
            assert!(engine.wants_key(event), "{keys} {c}");
            assert!(!engine.process_key(event), "{keys} {c}");
            assert_eq!(engine.commit_text(), Some(composed), "{keys} {c}");
            assert_eq!(engine.preedit(), "", "{keys} {c}");
        }
    }

    // Other symbols stay with the Chinese text, whose words can still be changed.
    for (keys, composed) in [
        ("su3cl3{S-(}", "你好("),
        ("su3cl3{S-!}", "你好!"),
        ("su3cl3{S-?}", "你好?"),
    ] {
        assert_eq!(compose(keys).preedit(), composed, "keys: {keys}");
    }

    // The text comes out the same, also where the opening half was composed.
    for (keys, expected) in [
        ("{S-\"}su3cl3{S-\"}", "\"你好\""),
        ("su3cl3{S-(}su3{S-)}", "你好(你)"),
        ("{S-(}su3cl3{S-)}su3{enter}", "(你好)你"),
    ] {
        let mut engine = english_engine();
        engine.set_code_mode(true);
        let (doc, engine) = run_on(engine, keys);
        assert_eq!(doc, expected, "keys: {keys}");
        assert_eq!(engine.preedit(), "", "keys: {keys}");
    }

    // Outside Code mode these keys still type Chinese punctuation.
    let (doc, _) = run_on(english_engine(), "{S-(}su3cl3{S-)}{enter}");
    assert_eq!(doc, "（你好）");
}

#[test]
fn golden_code_mode_lone_symbol_keys() {
    // Without a dictionary every reading is a syllable, also the rare ones these keys type.
    let engine = |settings: &str, code_mode: bool| {
        let mut engine = english_engine();
        engine.set_dictionary(None);
        engine.apply_settings(&Settings::parse(settings, Platform::Windows).settings);
        engine.set_code_mode(code_mode);
        engine
    };
    // A symbol key alone and Space is the symbol, not ㄝ or ㄤ read in the first tone
    // (docs/issues/0027-code-mode-symbol-keys-as-zhuyin.md).
    for (keys, expected) in [
        (", ", ", "),
        ("; ", "; "),
        (". ", ". "),
        ("- ", "- "),
        ("/ ", "/ "),
        ("c[0], foo ", "c[0], foo "),
        ("f{S-(}{S-)}; foo ", "f(); foo "),
        ("{S-(}foo{S-)} - bar ", "(foo) - bar "),
        (
            "f{S-(}{S-\"}su3cl3{S-\"}{S-)}, foo ",
            "f(\"ㄋㄧˇㄏㄠˇ\"), foo ",
        ),
        ("su3, su3{enter}", "ㄋㄧˇ, ㄋㄧˇ"),
    ] {
        let (doc, end) = run_on(engine("", true), keys);
        assert_eq!(doc, expected, "keys: {keys}");
        assert_eq!(end.preedit(), "", "keys: {keys}");
    }
    // With a tone key it is Zhuyin, and so it is outside Code mode.
    assert_eq!(run_on(engine("", true), "-3").1.preedit(), "ㄦˇ");
    assert_eq!(run_on(engine("", false), ", ").1.preedit(), "ㄝ");

    // In ETen `,` is ㄓ, a syllable of its own that Chinese text needs (`之`).
    let eten = "zhuyin_layout = eten41";
    assert_eq!(run_on(engine(eten, true), "c[0], ").0, "c[0], ");
    let (_, end) = run_on(engine(eten, true), "ne3, ");
    assert_eq!(end.preedit(), "ㄋㄧˇㄓ");
}

#[test]
fn golden_code_mode_single_quotes() {
    let run = |keys: &str| {
        let mut engine = english_engine();
        engine.set_code_mode(true);
        run_on(engine, keys)
    };
    // The quote that closes a string goes to the editor, which skips the one it added
    // (docs/issues/0026-code-mode-closing-pair.md).
    for (keys, composed) in [("'abc", "abc"), ("'x", "x"), ("'su3{S-A}bc", "你Abc")] {
        let (doc, mut engine) = run(keys);
        assert_eq!(doc, "'", "keys: {keys}");
        assert_eq!(engine.preedit(), composed, "keys: {keys}");
        let event = KeyEvent::press(Key::Char('\''));
        assert!(engine.wants_key(event), "keys: {keys}");
        assert!(!engine.process_key(event), "keys: {keys}");
        assert_eq!(engine.commit_text(), Some(composed), "keys: {keys}");
        assert_eq!(engine.preedit(), "", "keys: {keys}");
    }
    // Elsewhere it is part of a word.
    for keys in ["don't", "foo 'a' don't"] {
        assert_eq!(run(keys).1.preedit(), "don't", "keys: {keys}");
    }
    // An apostrophe inside quotes leaves the end of its word English: `t` with Space and `s;`
    // are syllables on their own.
    for (keys, expected) in [
        ("'foo bar'", "'foo bar'"),
        ("'don't foo'", "'don't foo'"),
        ("'i'm foo'", "'i'm foo'"),
        (
            "'a long string of more than sixteen foo'",
            "'a long string of more than sixteen foo'",
        ),
        ("'foo' + 'bar' ", "'foo' + 'bar' "),
        ("'don't'", "'don't'"),
        ("'it's; foo'", "'it's; foo'"),
    ] {
        let (doc, engine) = run(keys);
        assert_eq!(doc, expected, "keys: {keys}");
        assert_eq!(engine.preedit(), "", "keys: {keys}");
    }
}

#[test]
fn golden_code_mode_single_letter_names() {
    // The built-in dictionary has these readings, which one or two keys of code type.
    let mut builder = Builder::new();
    builder
        .add_source(
            "資\tㄗ\t9\n姿\tㄗ\t1\n思\tㄙ\t9\n吃\tㄔ\t9\n一\tㄧ\t9\n喔\tㄛ\t9\n屋\tㄨ\t9\n\
             阿\tㄜ\t9\n日\tㄖ\t9\n桑\tㄙㄤ\t9\n幫\tㄅㄤ\t9\n料\tㄌㄧㄠˋ\t9\n個\tㄍㄜ˙\t9\n\
             你\tㄋㄧˇ\t9\n約\tㄩㄝ\t9\n耶\tㄧㄝ\t9\n",
        )
        .expect("source parses");
    let bytes = builder.build().expect("dictionary builds");
    let dictionary = Arc::new(Dictionary::from_bytes(bytes).expect("dictionary loads"));
    let engine = |settings: &str, code_mode: bool| {
        let mut engine = english_engine();
        engine.set_dictionary(Some(Arc::clone(&dictionary)));
        engine.apply_settings(&Settings::parse(settings, Platform::Windows).settings);
        engine.set_code_mode(code_mode);
        engine
    };
    // docs/issues/0027-code-mode-symbol-keys-as-zhuyin.md
    for keys in [
        // Readings that Chinese text hardly starts with are letters.
        "i ",
        "for i in k ",
        "i, j, k ",
        "let b = 1; ",
        "i += 1; ",
        // The others are where a name or a bracket and an operator come before them.
        "x, y ",
        "x, y, n ",
        "f(a) + y ",
        "a[0] = n ",
        "let x = y ",
        "x + y ",
        "x - y ",
        "x == y ",
        "x != y ",
        "x => y ",
        "x && y ",
        "for (let i = 0; i < n; i++) ",
        // An operator after one shows that it was a name.
        "y = foo; ",
        "y == foo; ",
        "(y + foo) ",
        "n += foo; ",
        "n -= foo; ",
        "n != foo; ",
        "if n < foo; ",
        "return n * f(n - x); ",
        "n / foo; ",
        "for n in foo ",
        "return n if foo ",
        // So does what ends a list of names, of which `m,` and `u,` are syllables too.
        "m, n = foo; ",
        "for u, v in foo ",
        "(u, v) ",
        "(m, n, k) ",
    ] {
        let typed: String = keys
            .chars()
            .map(|c| match c {
                '(' | ')' | '+' | '<' | '>' | '*' | '!' | '&' => format!("{{S-{c}}}"),
                c => c.to_string(),
            })
            .collect();
        let (doc, end) = run_on(engine("", true), &typed);
        assert_eq!(doc, keys, "keys: {keys}");
        assert_eq!(end.preedit(), "", "keys: {keys}");
    }
    // Chinese text still starts with these syllables.
    for (keys, expected) in [
        ("y xul4", "資料"),
        ("u ek7", "一個"),
        ("// y xul4", "// 資料"),
        ("// x, y xul4", "// x, 資料"),
        ("// i ", "// 喔"),
        ("{S-#} x = y xul4", "# x = 資料"),
        ("- y xul4", "- 資料"),
        ("fix{S-:} y xul4", "fix: 資料"),
        ("foo y xul4", "foo 資料"),
        ("foo, y xul4", "foo, 資料"),
        ("title = y xul4", "title = 資料"),
        ("{S-O}{S-K}, y xul4", "OK, 資料"),
        ("{S-A} - y xul4", "A - 資料"),
        ("{S-|} x {S-|} y xul4", "| x | 資料"),
        ("su3{enter}i ", "你喔"),
        ("su3i ", "你喔"),
        ("f{S-(}su3{S-)}, y xul4", "f(你), 資料"),
        ("f{S-(}x{S-)}, y xul4", "f(x), 資料"),
        ("m, y xul4", "約資料"),
        ("{S-(}m, {S-)}", "(約)"),
        ("t foo ", "吃foo "),
        ("{S-|}u {S-|}", "|一|"),
        ("{S-*}{S-*}u {S-*}{S-*}", "**一**"),
        ("{S-<}b{S->}u {S-<}/b{S->}", "<b>一</b>"),
        ("t {S-?}", "吃?"),
        ("t , ", "吃, "),
        ("y xul4=", "資料="),
    ] {
        let (doc, end) = run_on(engine("", true), keys);
        assert_eq!(format!("{doc}{}", end.preedit()), expected, "keys: {keys}");
    }
    // A chosen character is not a letter.
    let (doc, end) = run_on(engine("", true), "y {down}2=");
    assert_eq!(format!("{doc}{}", end.preedit()), "姿=");
    assert_eq!(run_on(engine("", true), "y =").0, "y =");
    // The key goes to the editor, after the letter.
    let (_, mut end) = run_on(engine("", true), "y ");
    assert_eq!(end.preedit(), "資");
    let event = KeyEvent::press(Key::Char('='));
    assert!(end.wants_key(event));
    assert!(!end.process_key(event));
    assert_eq!(end.commit_text(), Some("y "));
    assert_eq!(end.preedit(), "");
    // It goes by the reading, not the letter: in ETen `e` is 一 and `x` is 屋.
    let eten = "zhuyin_layout = eten41";
    assert_eq!(run_on(engine(eten, true), "e ").1.preedit(), "一");
    assert_eq!(run_on(engine(eten, true), "e = ").0, "e = ");
    assert_eq!(run_on(engine(eten, true), "x ").0, "x ");
    // Outside Code mode they are Zhuyin.
    assert_eq!(run_on(engine("", false), "i ").1.preedit(), "喔");
    assert_eq!(run_on(engine("", false), "x, y ").1.preedit(), "資");
    assert_eq!(run_on(engine("", false), "y =").0, "資=");
    // Without Smart English a letter is always Zhuyin.
    let chinese_only = "smart_english = off";
    assert_eq!(run_on(engine(chinese_only, true), "i ").1.preedit(), "喔");
}

#[test]
fn golden_code_mode_numbers_after_operators() {
    // The built-in dictionary has these readings, whose keys in code are a number.
    let mut builder = Builder::new();
    builder
        .add_source(
            "大\tㄉㄚˋ\t9\n愛\tㄞˋ\t9\n班\tㄅㄢ\t9\n安\tㄢ\t9\n知\tㄓ\t9\n二\tㄦˋ\t9\n鬥\tㄉㄡˋ\t9\n\
             正\tㄓㄥˋ\t9\n張\tㄓㄤ\t9\n帳\tㄓㄤˋ\t9\n幫\tㄅㄤ\t9\n誒\tㄝˋ\t9\n的\tㄉㄜ˙\t9\n家\tㄐㄧㄚ\t9\n\
             岸\tㄢˋ\t9\n赤\tㄔˋ\t9\n昌\tㄔㄤ\t9\n是\tㄕˋ\t9\n刀\tㄉㄠ\t9\n到\tㄉㄠˋ\t9\n至\tㄓˋ\t9\n知道\tㄓ ㄉㄠˋ\t9\n大家\tㄉㄚˋ ㄐㄧㄚ\t9\n好\tㄏㄠˇ\t9\n",
        )
        .expect("source parses");
    let bytes = builder.build().expect("dictionary builds");
    let dictionary = Arc::new(Dictionary::from_bytes(bytes).expect("dictionary loads"));
    let engine = |settings: &str, code_mode: bool| {
        let mut engine = english_engine();
        engine.set_dictionary(Some(Arc::clone(&dictionary)));
        engine.apply_settings(&Settings::parse(settings, Platform::Windows).settings);
        engine.set_code_mode(code_mode);
        engine
    };
    let shifted = |code: &str| -> String {
        code.chars()
            .map(|c| match c {
                '(' | ')' | '+' | '<' | '>' | '*' | '!' | '&' | '{' | '}' | '"' | '%' | '^'
                | '|' | ':' | '#' | '?' | '_' => format!("{{S-{c}}}"),
                c => c.to_string(),
            })
            .collect()
    };
    let typed = |engine: Engine, keys: &str| {
        let (doc, end) = run_on(engine, keys);
        format!("{doc}{}", end.preedit())
    };
    // docs/issues/0029-code-mode-number-after-operator.md
    for code in [
        "user_id = 284",
        "user_id = 284;",
        "x=284",
        "x == 284 ",
        "x += 284",
        "x => 284",
        "x >= 284",
        "x > 284",
        "x>284",
        "x ** 284",
        "x**284",
        "1 << 284",
        "flags |= 284",
        "x **= 284",
        "x ?? 284",
        "x ?= 284",
        "x %% 284",
        "x <- 284",
        "id <> 284",
        "n' = 284",
        "get(&94)",
        "x = +94",
        "f(a, &94)",
        "y .* 94",
        "y.^2; ",
        "x ? 284 : 94",
        "if (i<n && j>94)",
        "f(284)",
        "f(a, 284, 94)",
        "f(x=284)",
        "(284 + 94) * 94",
        "a[94]",
        "[284, 94]",
        "{284, 94}",
        // What ends a number does not make it a syllable.
        "for (let idx = 1; idx < 5; idx++)",
        "count = 5; ",
        "count = 31; ",
        "x = [1; 5]",
        "vec![1; 5]",
        "[94;84]",
        "\"-\"*84",
        "if(i<n){if(c>94)",
        "int *p = f(n*94)",
        "sum(94;84)",
        // Neither do its sign and the marks inside it.
        "x = -4",
        "x = 3-4",
        "f(-4, 94)",
        "x = 2.4",
        "x = 4_94",
        "x = 5/4",
        "f(3,4)",
        "f(a)-4",
        "a[0]-34",
        "f(a[0],4)",
        "('ab',4)",
        // The quotes before it are closed.
        "f(\"a b\", 284)",
        "f('ab', 284)",
        "x = \"\" + 284",
        "f(\"a//b\", 284)",
        "f(\"a\\\"b\", 284)",
        "f('\"', 284)",
        "f(f'{a}', 284)",
        "f(`a`, 284)",
        // Nor is it in a comment.
        "/* n */ x = 284",
        "#define n (284)",
        "https://a.b/c?d=284",
    ] {
        assert_eq!(typed(engine("", true), &shifted(code)), code);
    }
    // Text has no operator there: nothing or Chinese before it, a list or a quote of Markdown,
    // emphasis, a tag, a comment and what is in quotes.
    for (before, keys) in [
        ("", ""),
        ("foo ", "foo "),
        ("- ", "- "),
        ("* ", "{S-*} "),
        ("> ", "{S->} "),
        ("foo **", "foo {S-*}{S-*}"),
        ("<b>", "{S-<}b{S->}"),
        ("<b a=\"c\">", "{S-<}b a={S-\"}c{S-\"}{S->}"),
        ("| ", "{S-|} "),
        ("fix: ", "fix{S-:} "),
        ("C++ ", "{S-C}{S-+}{S-+} "),
        ("// x = ", "// x = "),
        ("# x = ", "{S-#} x = "),
        ("// foo of the longer bar = ", "// foo of the longer bar = "),
        (
            "/* foo of the longer bar, ",
            "/{S-*} foo of the longer bar, ",
        ),
        ("好(", "cl3{S-(}"),
        ("/**\n * @a b - ", "/{S-*}{S-*}{enter} {S-*} {S-@}a b - "),
        ("\"\"\"\na, ", "{S-\"}{S-\"}{S-\"}{enter}a, "),
        ("<!-- a, ", "{S-<}{S-!}-- a, "),
        ("-- a, ", "-- a, "),
        ("> - ", "{S->} - "),
        ("**foo** ", "{S-*}{S-*}foo{S-*}{S-*} "),
        ("**foo**", "{S-*}{S-*}foo{S-*}{S-*}"),
        ("(**", "{S-(}{S-*}{S-*}"),
        ("100% ", "100{S-%} "),
        ("100%", "100{S-%}"),
        ("<foo of-the-longer bar>", "{S-<}foo of-the-longer bar{S->}"),
        ("<a b=\"c\" >", "{S-<}a b={S-\"}c{S-\"} {S->}"),
        ("`a, ", "`a, "),
        ("`\na, ", "`{enter}a, "),
        ("(N'a, ", "{S-(}{S-N}'a, "),
        ("好 `a`, ", "cl3{enter} `a`, "),
        (
            "<b a={() => c && d} e>",
            "{S-<}b a={S-{}{S-(}{S-)} ={S->} c {S-&}{S-&} d{S-}} e{S->}",
        ),
        ("f(f'{a}, ", "f{S-(}f'{S-{}a{S-}}, "),
        ("f('don't, ", "f{S-(}'don't, "),
        ("f(\"a \\\"b, ", "f{S-(}{S-\"}a \\{S-\"}b, "),
        ("x = \"", "x = {S-\"}"),
        ("f(\"OK, ", "f{S-(}{S-\"}{S-O}{S-K}, "),
        ("f('OK, ", "f{S-(}'{S-O}{S-K}, "),
    ] {
        assert_eq!(
            typed(engine("", true), &format!("{keys}284")),
            format!("{before}大"),
            "keys: {keys}"
        );
    }
    // Correcting a comment or a string, pasting into it and committing with Enter do not end
    // it; the arrow keys may leave a string.
    for (keys, expected) in [
        ("// cl3{enter} a, 284", "// 好 a, 大"),
        ("{S-\"}foo{enter}, 284", "\"foo, 大"),
        ("/{S-*} foo{enter}{enter}a, 284", "/* foo\na, 大"),
        ("// foo {C-v} a, 284", "// foo  a, 大"),
        ("// foox {bs}{bs} a, 284", "// foox  a, 大"),
        ("'{bs}{S-\"}a{S-\"}, 284", "'\"a\", 284"),
        ("x = 3{bs}284", "x = 3284"),
        (
            "{S-\"}{S-\"}{S-\"}foo{enter}{enter}{S-\"}{S-\"}{S-\"}{enter}x = 284",
            "\"\"\"foo\n\"\"\"\nx = 284",
        ),
        ("// foo{left}{right} a, 284", "// foo a, 大"),
        ("{S-\"}foo {bs} a, 284", "\"foo  a, 大"),
        ("f{S-(}{S-\"}a {right} b, 284", "f(\"a  b, 284"),
    ] {
        assert_eq!(typed(engine("", true), keys), expected, "keys: {keys}");
    }
    // A bracket may end text as well as an operand.
    assert_eq!(
        typed(engine("", true), "cl3{enter} f{S-(}x{S-)}-4"),
        "好 f(x)二"
    );
    // A key of letters shows that it is Chinese, and Space still ends the first tone of a word.
    for (keys, expected) in [
        ("title = 2k7", "title = 的"),
        ("title = 5 2l4", "title = 知道"),
        // After a comma so do the marks of other numbers.
        ("{S-O}{S-K}, 5/4", "OK, 正"),
        ("{S-O}{S-K}, 1; ", "OK, 幫"),
        ("[5;4]", "[帳]"),
        ("title = 5;4", "title = 帳"),
        ("x = 10 ", "x = 10 "),
    ] {
        assert_eq!(typed(engine("", true), keys), expected, "keys: {keys}");
    }
    // It goes by the keys, not the layout: in ETen `84` is ㄢˋ and `/4` ㄕˋ, in IBM `5;` is ㄉㄠ
    // and its tones are marks.
    let eten = "zhuyin_layout = eten41";
    assert_eq!(typed(engine(eten, true), "x = 84"), "x = 84");
    assert_eq!(typed(engine(eten, true), "x = /4"), "x = 是");
    for code in ["x>=2", "x!=3", "x+=24"] {
        assert_eq!(typed(engine(eten, true), &shifted(code)), code);
    }
    assert_eq!(
        typed(engine(eten, true), "{S-<}b{S->}=4"),
        "<b>二",
        "the end of a tag"
    );
    assert_eq!(typed(engine(eten, true), "a{S-)},4"), "a)至");
    assert_eq!(typed(engine(eten, true), "x = -5.4"), "x = -5.4");
    assert_eq!(typed(engine(eten, true), "x = 1.0 "), "x = 1.0 ");
    let ibm = "zhuyin_layout = ibm";
    assert_eq!(typed(engine(ibm, true), "x = 5; "), "x = 5; ");
    assert_eq!(typed(engine(ibm, true), "x = 5;."), "x = 到");
    // Outside Code mode and without Smart English they are Zhuyin.
    assert_eq!(typed(engine("", false), "x = 284"), "x = 大");
    let chinese_only = "smart_english = off";
    assert!(typed(engine(chinese_only, true), "x = 284").ends_with('大'));
}

#[test]
fn golden_code_vim_mode_and_toggle() {
    let mut engine = english_engine();
    engine.apply_settings(
        &Settings::parse("key.global.toggle_code_mode = alt+shift+c", Platform::Linux).settings,
    );
    assert!(!engine.code_mode());

    // Without code_mode, idle Esc does not switch to English.
    assert!(!engine.process_key(KeyEvent::press(Key::Escape)));
    assert_eq!(engine.mode(), Mode::Smart);

    // Toggle into Code Smart mode; idle Esc passes through and switches to Mode::English.
    assert!(engine.process_key(
        KeyEvent::press(Key::Char('c')).with_modifiers(Modifiers::ALT | Modifiers::SHIFT)
    ));
    assert!(engine.code_mode());
    assert_eq!(engine.mode(), Mode::Smart);
    assert!(!engine.process_key(KeyEvent::press(Key::Escape)));
    assert_eq!(engine.mode(), Mode::English);
    assert!(engine.code_mode());

    // Switch back to Code Smart mode; Ctrl+[ also passes through and switches to English.
    engine.set_mode(Mode::Smart);
    assert!(
        !engine.process_key(KeyEvent::press(Key::Char('[')).with_modifiers(Modifiers::CONTROL))
    );
    assert_eq!(engine.mode(), Mode::English);

    // While composing or candidates are open, Esc cancels/closes and stays in Mode::Smart.
    engine.set_mode(Mode::Smart);
    let (_, mut composing) = run_on(engine.clone(), "su3");
    assert!(composing.process_key(KeyEvent::press(Key::Escape)));
    assert_eq!(composing.preedit(), "");
    assert_eq!(composing.mode(), Mode::Smart);

    let (_, mut cand_open) = run_on(engine.clone(), "w8 {down}");
    assert!(cand_open.process_key(KeyEvent::press(Key::Escape)));
    assert!(cand_open.candidates().is_none());
    assert_eq!(cand_open.preedit(), "他");
    assert_eq!(cand_open.mode(), Mode::Smart);

    // Disabling code_vim_mode keeps idle Esc from changing mode.
    engine.set_code_vim_mode(false);
    assert!(!engine.process_key(KeyEvent::press(Key::Escape)));
    assert_eq!(engine.mode(), Mode::Smart);

    // Toggle off stays toggleable in English mode too.
    engine.set_mode(Mode::English);
    assert!(engine.process_key(
        KeyEvent::press(Key::Char('c')).with_modifiers(Modifiers::ALT | Modifiers::SHIFT)
    ));
    assert!(!engine.code_mode());
    assert_eq!(engine.mode(), Mode::English);
}

#[test]
fn golden_commit_raw() {
    // Ctrl+Shift+Enter commits raw typed keys without Zhuyin conversion and without learning.
    let (doc, engine) = run_on(english_engine(), "up {CS-enter}");
    assert_eq!(doc, "up ");
    assert_eq!(engine.preedit(), "");

    let (doc, engine) = run_on(english_engine(), "su3cl3{CS-enter}");
    assert_eq!(doc, "su3cl3");
    assert_eq!(engine.preedit(), "");

    // Works with unfinished reading too.
    let (doc, engine) = run_on(english_engine(), "su{CS-enter}");
    assert_eq!(doc, "su");
    assert_eq!(engine.preedit(), "");

    // Custom binding `shift+enter` overrides default fallback when configured.
    let mut custom = english_engine();
    custom.apply_settings(
        &Settings::parse("key.comp.commit_raw = shift+enter", Platform::Linux).settings,
    );
    let (doc, engine) = run_on(custom, "up {S-enter}");
    assert_eq!(doc, "up ");
    assert_eq!(engine.preedit(), "");
}

/// ADR-0038 decision 6: English learning, `user-english.txt`, Shift+Delete forgetting, and
/// `forget_learned` across Chinese and English learned words.
#[test]
fn golden_english_learning_and_custom_words() {
    use te_core::user_dict::{CUSTOM_ENGLISH_FILE, forget_learned};

    let dir = std::env::temp_dir().join(format!("te-golden-en-learn-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join(CUSTOM_ENGLISH_FILE),
        "# custom English\nmyCustomWord\n",
    )
    .unwrap();

    let make = || {
        let mut engine = english_engine();
        engine.set_user_dictionary(Some(Arc::new(UserDictionary::open(&dir, true))));
        engine
    };

    // Custom English word appears in tier 1 candidates & completion and is never forgotten.
    let (_, engine) = run_on(make(), "mycu");
    assert_eq!(engine.completion().as_deref(), Some("myCustomWord"));
    let (_, mut engine) = run_on(make(), "mycu{down}");
    assert_eq!(shown_candidates(&engine), "[myCustomWord]");
    assert!(engine.process_key(KeyEvent::press(Key::Delete).with_modifiers(Modifiers::SHIFT)));
    assert_eq!(shown_candidates(&engine), "[myCustomWord]");

    // Choosing an English candidate and committing learns it; next time it ranks first.
    let (doc, _) = run_on(make(), "app{down}2{enter}");
    assert_eq!(doc, "apple");
    let (_, engine) = run_on(make(), "app{down}");
    assert!(
        shown_candidates(&engine).starts_with("apple "),
        "got {}",
        shown_candidates(&engine)
    );
    let (_, engine) = run_on(make(), "app");
    assert_eq!(engine.completion().as_deref(), Some("apple"));

    // Accepting a completion and committing with Space also learns it.
    let (doc, _) = run_on(make(), "hel{tab} ");
    assert_eq!(doc, "hello ");

    // Cancelling with Esc, committing raw, or turning off english_learning does not learn.
    let _ = run_on(make(), "app{down}3{esc}");
    let _ = run_on(make(), "app{down}3{CS-enter}");
    let mut no_en_learn = make();
    no_en_learn
        .apply_settings(&Settings::parse("english_learning = off", Platform::Linux).settings);
    let (doc, _) = run_on(no_en_learn, "app{down}3{enter}");
    assert_eq!(doc, "apply");
    let (_, engine) = run_on(make(), "app{down}");
    assert!(
        shown_candidates(&engine).starts_with("apple "),
        "apply should not have been learned: {}",
        shown_candidates(&engine)
    );

    // Shift+Delete forgets the highlighted learned English word immediately.
    let (_, engine) = run_on(make(), "app{down}{up}{S-del}");
    // After moving highlight to `apple` (index 0) and forgetting it, built-in order returns.
    assert!(
        shown_candidates(&engine).starts_with("[app] apple"),
        "got {}",
        shown_candidates(&engine)
    );
    // Re-learn `apple` and verify `forget_learned` counts and clears it while keeping custom.
    let (doc, _) = run_on(make(), "app{down}2{enter}");
    assert_eq!(doc, "apple");
    let forgotten = forget_learned(&dir, None).unwrap();
    assert!(
        forgotten.words >= 2,
        "expected >= 2 forgotten, got {}",
        forgotten.words
    );
    let (_, engine) = run_on(make(), "app{down}");
    assert_eq!(
        shown_candidates(&engine),
        "[app] apple apply apples application"
    );
    let (_, engine) = run_on(make(), "mycu");
    assert_eq!(engine.completion().as_deref(), Some("myCustomWord"));

    let _ = std::fs::remove_dir_all(&dir);
}

/// ADR-0038 decision 4: `english_popup_auto = on` opens English candidates automatically,
/// Space commits/inserts space instead of paging, and the select keys type until ↓ enters it.
#[test]
fn golden_english_popup_auto() {
    let make = |settings: &str| with_settings(english_engine(), settings);

    // Opens automatically once `english_min_chars` (default 2) is reached in an English stretch
    // (`he` is immediately English: ㄘ + ㄍ cannot form a syllable).
    let (_, engine) = run_on(make("english_popup_auto = on"), "he");
    assert!(
        shown_candidates(&engine).contains("hello"),
        "expected auto popup, got {:?}",
        shown_candidates(&engine)
    );
    // Space does not page an auto-opened popup; it commits the typed English + space.
    let (doc, engine) = run_on(make("english_popup_auto = on"), "app ");
    assert_eq!(doc, "app ");
    assert_eq!(engine.preedit(), "");
    assert!(engine.candidates().is_none());

    // The select keys keep typing, so Zhuyin on the number row follows English and numbers
    // follow letters; the rows show no select key and no highlight meanwhile.
    let auto = "english_popup_auto = on";
    let (_, engine) = run_on(make(auto), "app");
    let page = engine.candidates().expect("auto popup open");
    assert_eq!((page.labels.as_slice(), page.highlighted), (&[][..], None));
    assert_eq!(state_after(make(auto), "iphone5l4").0, "iphone照");
    let (doc, _) = run_on(make(auto), "win10 ");
    assert_eq!(doc, "win10 ");
    // ↓ enters the list at its first row: the select keys show and choose.
    let (_, engine) = run_on(make(auto), "app{down}");
    let page = engine.candidates().expect("auto popup open");
    assert_eq!(
        (page.labels.first().copied(), page.highlighted),
        (Some('1'), Some(0))
    );
    let (doc, _) = run_on(make(auto), "app{down}3{enter}");
    assert_eq!(doc, "apply");
    // So does Enter: until then it sends what was typed, not the first candidate.
    let (doc, engine) = run_on(make(auto), "hel{enter}");
    assert_eq!((doc.as_str(), engine.preedit().as_str()), ("hel", ""));
    let (doc, _) = run_on(make(auto), "hel{down}{enter}{enter}");
    assert_eq!(doc, "hello");
    let (doc, _) = run_on(make(auto), "hel{down}{down}{enter}{enter}");
    assert_eq!(doc, "hellos");
    // Space still does not page, and more typing leaves the list again.
    let (doc, _) = run_on(make(auto), "app{down} ");
    assert_eq!(doc, "app ");
    let (_, engine) = run_on(make(auto), "app{down}l");
    assert_eq!(engine.preedit(), "appl");
    assert_eq!(engine.candidates().expect("auto popup open").labels, []);

    // Letter select keys too type first and choose after ↓.
    let settings = "english_popup_auto = on\ncandidate_select_keys = asdfghjkl";
    let (_, engine) = run_on(make(settings), "appl");
    assert_eq!(engine.preedit(), "appl");
    assert_eq!(engine.candidates().expect("auto popup open").labels, []);
    let (doc, _) = run_on(make(settings), "app{down}s{enter}");
    assert_eq!(doc, "apple");
    // A list opened with ↓ shows and takes them at once.
    let (_, engine) = run_on(make(settings), "app{esc}{down}");
    let page = engine.candidates().expect("manual popup open");
    assert_eq!(page.labels.first().copied(), Some('a'));

    // Pressing Esc dismisses auto popup until more typing occurs.
    let (_, engine) = run_on(make("english_popup_auto = on"), "app{esc}");
    assert!(engine.candidates().is_none());
    assert_eq!(engine.preedit(), "app");

    // Backspace deletes a letter at every press, and the popup follows what is left.
    let on = || make("english_popup_auto = on");
    let (text, shown) = state_after(on(), "hello{bs}");
    assert_eq!(text, "hell");
    assert!(
        shown.contains("hello"),
        "popup should follow, got {shown:?}"
    );
    assert_eq!(state_after(on(), "hello{bs}{bs}").0, "hel");
    let (text, shown) = state_after(on(), "he{bs}");
    assert_eq!((text.as_str(), shown.as_str()), ("h", ""));
    // A list opened with ↓ still only closes.
    let (text, shown) = state_after(on(), "app{esc}{down}{bs}");
    assert_eq!((text.as_str(), shown.as_str()), ("app", ""));

    // Suppressed in Code mode.
    let mut code = make("english_popup_auto = on");
    code.set_code_mode(true);
    let (_, engine) = run_on(code, "app");
    assert!(engine.candidates().is_none());
}

/// ADR-0038 decision 7: `english_select_append_space` (`off`, `smart`, `on`).
#[test]
fn golden_english_select_append_space() {
    let make = |settings: &str| with_settings(english_engine(), settings);

    // `on`: appends a space immediately after choosing or accepting completion.
    let (doc, _) = run_on(make("english_select_append_space = on"), "hel{tab}{enter}");
    assert_eq!(doc, "hello ");
    let (doc, _) = run_on(
        make("english_select_append_space = on"),
        "app{down}2{enter}",
    );
    assert_eq!(doc, "apple ");

    // `smart`: inserts space when the next token becomes English, not before Chinese/punctuation/space.
    let (doc, _) = run_on(
        make("english_select_append_space = smart"),
        "hel{tab}apple ",
    );
    assert_eq!(doc, "hello apple ");
    let (doc, _) = run_on(
        make("english_select_append_space = smart"),
        "hel{tab}{S-A}pple ",
    );
    assert_eq!(doc, "hello Apple ");
    let (doc, _) = run_on(
        make("english_select_append_space = smart"),
        "hel{tab}su3cl3{enter}",
    );
    assert_eq!(doc, "hello你好");
    let (doc, _) = run_on(make("english_select_append_space = smart"), "hel{tab} ");
    assert_eq!(doc, "hello ");
    let (doc, _) = run_on(
        make("english_select_append_space = smart"),
        "hel{tab}{S-<}{enter}",
    );
    assert_eq!(doc, "hello，");
}

/// ADR-0038 decision 7: `english_in_english_mode = on` composes and offers candidates/completion
/// in English mode (suppressed in Code mode).
#[test]
fn golden_english_in_english_mode() {
    let make = || {
        let mut engine = with_settings(english_engine(), "english_in_english_mode = on");
        engine.set_mode(Mode::English);
        engine
    };

    let (_, engine) = run_on(make(), "hel");
    assert_eq!(engine.preedit(), "hel");
    assert_eq!(engine.completion().as_deref(), Some("hello"));
    let (doc, engine) = run_on(make(), "hel{tab} ");
    assert_eq!(doc, "hello ");
    assert_eq!(engine.preedit(), "");

    let (doc, _) = run_on(make(), "app{down}2{enter}");
    assert_eq!(doc, "apple");

    // A non-letter ends the composed English and is committed with it.
    let (doc, engine) = run_on(make(), "hel!");
    assert_eq!(doc, "hel!");
    assert_eq!(engine.preedit(), "");

    // In Code mode, English mode stays pass-through.
    let mut code = make();
    code.set_code_mode(true);
    let (doc, engine) = run_on(code, "hel");
    assert_eq!(doc, "hel");
    assert_eq!(engine.preedit(), "");
}

/// ISSUE-0022: the character that ends a composition is committed as its last one
/// instead of being handed back, because IMM32 applications never get a key back that the input
/// method had asked for. Without a composition the application still types the key itself.
#[test]
fn golden_key_ending_a_composition_is_committed_with_it() {
    /// Types `keys`, then `last` alone: whether the engine took it, and what it committed.
    fn ending(engine: Engine, keys: &str, last: KeyEvent) -> (bool, Option<String>) {
        let (_, mut engine) = run_on(engine, keys);
        assert_eq!(engine.wants_key(last), engine.is_composing(), "{keys}");
        let handled = engine.process_key(last);
        assert_eq!(engine.preedit(), "", "{keys}");
        (handled, engine.commit_text().map(str::to_owned))
    }
    let press = KeyEvent::press;
    let shifted = |c| press(Key::Char(c)).with_modifiers(Modifiers::SHIFT);
    let committed = |text: &str| (true, Some(text.to_owned()));
    let passed = (false, None);

    // English mode with `english_in_english_mode = on`, with and without the popup.
    for settings in [
        "english_in_english_mode = on",
        "english_in_english_mode = on\nenglish_popup_auto = on",
    ] {
        let make = || {
            let mut engine = with_settings(english_engine(), settings);
            engine.set_mode(Mode::English);
            engine
        };
        assert_eq!(ending(make(), "tp", press(Key::Space)), committed("tp "));
        assert_eq!(
            ending(make(), "su", press(Key::Char('3'))),
            committed("su3")
        );
        assert_eq!(ending(make(), "hel", shifted('!')), committed("hel!"));
        assert_eq!(
            ending(make(), "don't", press(Key::Char(','))),
            committed("don't,")
        );
        assert_eq!(ending(make(), "", press(Key::Space)), passed);
        assert_eq!(ending(make(), "", press(Key::Char('3'))), passed);

        let (doc, _) = run_on(make(), "su3cl3 tp 100 64 100{enter}");
        assert_eq!(doc, "su3cl3 tp 100 64 100\n");
    }

    // What is typed with nothing composed still counts as the text before the next
    // composition: `win10` is English, `1999` a number (ADR-0045).
    for (keys, preedit) in [("win10{shift}m06", "員"), ("1999{shift}m06", "元")] {
        let mut engine = with_settings(
            context_word_list_engine(true),
            "english_in_english_mode = on",
        );
        engine.set_mode(Mode::English);
        assert_eq!(run_on(engine, keys).1.preedit(), preedit, "{keys}");
    }

    // Space after English in Smart mode, also in Code mode.
    let code = || {
        let mut engine = english_engine();
        engine.set_code_mode(true);
        engine
    };
    assert_eq!(
        ending(english_engine(), "hello", press(Key::Space)),
        committed("hello ")
    );
    assert_eq!(ending(english_engine(), "", press(Key::Space)), passed);
    assert_eq!(ending(code(), "git", press(Key::Space)), committed("git "));

    // Keys that are neither Zhuyin nor Chinese punctuation, after Chinese or an unfinished reading.
    for c in ['=', '\\', '`'] {
        let last = press(Key::Char(c));
        assert_eq!(
            ending(english_engine(), "su3cl3", last),
            committed(&format!("你好{c}"))
        );
        assert_eq!(
            ending(english_engine(), "5k", last),
            committed(&format!("5k{c}"))
        );
        assert_eq!(ending(english_engine(), "", last), passed);
    }
    for c in ['\'', '[', ']'] {
        let plain = with_settings(english_engine(), "chinese_punctuation = off");
        assert_eq!(
            ending(plain, "su3", press(Key::Char(c))),
            committed(&format!("你{c}"))
        );
    }

    // An IDE closes the brackets it receives as keys itself (ADR-0042), so they are handed back.
    assert_eq!(
        ending(code(), "foo", shifted('(')),
        (false, Some("foo".to_owned()))
    );
    assert_eq!(
        ending(code(), "su3", press(Key::Char('['))),
        (false, Some("你".to_owned()))
    );

    // So are shortcuts: they type nothing.
    let mut english = with_settings(english_engine(), "english_in_english_mode = on");
    english.set_mode(Mode::English);
    let (_, mut english) = run_on(english, "hel");
    let copy = press(Key::Char('c')).with_modifiers(Modifiers::CONTROL);
    assert!(!english.process_key(copy));
}

/// ADR-0038 decision 8: `smart_english = off` disables automatic English detection and
/// English-before-Zhuyin splitting; Zhuyin keys replace the same slot as in McBopomofo/libchewing,
/// invalid readings clear on completion, and Shift+letter still starts capitalized English.
#[test]
fn golden_smart_english_off() {
    let make = || with_settings(english_engine(), "smart_english = off");

    // Same-slot replacement (`1` ㄅ then `q` ㄆ -> ㄆ), no switch to English.
    let (_, engine) = run_on(make(), "1q");
    assert_eq!(engine.preedit(), "q");
    assert_eq!(engine.reading(), "ㄆ");

    // Normal Chinese works as usual.
    let (doc, _) = run_on(make(), "su3cl3{enter}");
    assert_eq!(doc, "你好");

    // Invalid reading clears on Space/tone rather than becoming English.
    let (doc, engine) = run_on(make(), "12 ");
    assert_eq!(doc, "");
    assert_eq!(engine.preedit(), "");

    // Shift+letter still types English, but English-before-Zhuyin splitting is off.
    let (doc, _) = run_on(make(), "{S-H}i ");
    assert_eq!(doc, "Hi ");
    let (doc, _) = run_on(make(), "{S-S}ession1u/4{enter}");
    assert_eq!(doc, "Session1u/4");

    // `bare_initial = zhuyin` works through Settings as well.
    let mut bare_zhuyin = symbol_dictionary_engine();
    bare_zhuyin.apply_settings(&Settings::parse("bare_initial = zhuyin", Platform::Linux).settings);
    let (_, engine) = run_on(bare_zhuyin, "a ");
    assert_eq!(engine.preedit(), "ㄇ");
}

/// ADR-0043: data packs may provide `english_phrases` (with or without Chinese `phrases`).
/// Built-in English words stay ahead of pack words, user words stay ahead of both, and
/// disabling or removing the pack drops its words on refresh.
#[test]
fn golden_english_data_pack() {
    let dir = std::env::temp_dir().join(format!("te-ime-golden-en-pack-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let src = dir.join("staging-tech-src");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(
        src.join("plugin.ini"),
        "format = 1\n\
         id = tech-terms\n\
         name = 科技詞表\n\
         version = 1.0.0\n\
         kind = data\n\
         license = CC0-1.0\n\
         author = te.ime\n\
         homepage = https://github.com/Twcat0503/te.ime-plugins\n\
         english_phrases = english.txt\n\
         description = 測試用科技英文詞表\n",
    )
    .unwrap();
    std::fs::write(
        src.join("english.txt"),
        "# Tech terms\nKubernetes\nkubectl\nappwrite\napple\n",
    )
    .unwrap();

    let installed = te_core::plugins::install_from_folder(&dir, &src, false).unwrap();
    assert_eq!(installed.id, "tech-terms");
    assert_eq!(installed.author.as_deref(), Some("te.ime"));
    assert_eq!(
        installed.homepage.as_deref(),
        Some("https://github.com/Twcat0503/te.ime-plugins")
    );

    let user = Arc::new(UserDictionary::open(&dir, true));
    let make = || {
        let mut engine = english_engine();
        engine.set_user_dictionary(Some(Arc::clone(&user)));
        engine
    };

    // Shorter key comes first among pack longer matches; built-in list still wins when present.
    let (_, engine) = run_on(make(), "kube{down}");
    assert_eq!(shown_candidates(&engine), "[kubectl] Kubernetes");
    let (_, engine) = run_on(make(), "kuber");
    assert_eq!(engine.completion().as_deref(), Some("Kubernetes"));
    let (_, engine) = run_on(make(), "app{down}");
    assert_eq!(
        shown_candidates(&engine),
        "[app] apple apply apples application appwrite"
    );

    // Disabling the pack drops its unlearned words on refresh.
    assert!(user.set_disabled_plugins(&["tech-terms".to_owned()]));
    assert!(user.refresh());
    let (_, engine) = run_on(make(), "kube{down}");
    assert_eq!(shown_candidates(&engine), "");
    let (_, engine) = run_on(make(), "kuber");
    assert_eq!(engine.completion(), None);

    // Re-enabling brings them back.
    assert!(user.set_disabled_plugins(&[]));
    assert!(user.refresh());
    let (_, engine) = run_on(make(), "kube{down}");
    assert_eq!(shown_candidates(&engine), "[kubectl] Kubernetes");

    // Choosing or accepting a pack word learns it into user English words, promoting it ahead of
    // both built-in and remaining pack words.
    let (doc, _) = run_on(make(), "kuber{tab}{enter}");
    assert_eq!(doc, "Kubernetes");
    let (_, engine) = run_on(make(), "kube{down}");
    assert_eq!(shown_candidates(&engine), "[Kubernetes] kubectl");
    let (doc, _) = run_on(make(), "app{down}6{enter}");
    assert_eq!(doc, "appwrite");
    let (_, engine) = run_on(make(), "app{down}");
    assert_eq!(
        shown_candidates(&engine),
        "appwrite [app] apple apply apples application"
    );

    // Removing the plugin deletes it and drops its unlearned words on refresh (learned words stay).
    assert!(te_core::plugins::remove(&dir, "tech-terms").unwrap());
    assert!(user.refresh());
    let (_, engine) = run_on(make(), "kubec{down}");
    assert_eq!(shown_candidates(&engine), "");
    let (_, engine) = run_on(make(), "kube{down}");
    assert_eq!(shown_candidates(&engine), "[Kubernetes]");

    let _ = std::fs::remove_dir_all(&dir);
}

/// ADR-0047: English words with digits that the user added (`user-english.txt`) or an installed
/// data pack lists stay English in Smart mode. A tone key that continues one is English, Space
/// does not split one, and Zhuyin right after one splits off as after a listed word. Without
/// such words nothing changes, and Code mode is unaffected.
#[test]
fn golden_abbreviations_with_digits() {
    use te_core::user_dict::CUSTOM_ENGLISH_FILE;

    let root = std::env::temp_dir().join(format!("te-golden-abbrev-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let open = |name: &str, words: &str| {
        let dir = root.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(CUSTOM_ENGLISH_FILE), words).unwrap();
        Arc::new(UserDictionary::open(&dir, true))
    };
    let with_user = |mut engine: Engine, user: &Arc<UserDictionary>| {
        engine.set_user_dictionary(Some(Arc::clone(user)));
        engine
    };
    let text = |engine: Engine, keys: &str| {
        let (doc, engine) = run_on(engine, keys);
        (doc, engine.preedit(), engine.reading())
    };
    let shown = |doc: &str, preedit: &str, reading: &str| {
        (doc.to_owned(), preedit.to_owned(), reading.to_owned())
    };

    // Without such words, nothing changes.
    let none = open("none", "# letters only\nmyCustomWord\n");
    let plain = || with_user(english_engine(), &none);
    assert_eq!(text(plain(), "jpg4"), shown("", "jp是", ""));
    assert_eq!(text(plain(), "su3"), shown("", "你", ""));
    assert_eq!(text(plain(), "q9 "), shown("", "拍", ""));
    assert_eq!(text(plain(), "iphoneq9"), shown("", "iphoneq9", "ㄆㄞ"));
    assert_eq!(text(plain(), "iphoneq9 "), shown("", "iphone拍", ""));

    // A word with digits, in any case: the tone key that ends it is English, Space does not
    // split it, and Zhuyin right after it splits off.
    let jpg = open("jpg", "# abbreviations\nJPG4\n");
    let make = || with_user(english_engine(), &jpg);
    assert_eq!(text(make(), "jpg4"), shown("", "jpg4", ""));
    assert_eq!(text(make(), "jpg4 "), shown("jpg4 ", "", ""));
    assert_eq!(text(make(), "jpg4{enter}"), shown("jpg4", "", ""));
    assert_eq!(text(make(), "jpg45l4"), shown("", "jpg4照", ""));
    assert_eq!(text(make(), "jpg4q9 "), shown("", "jpg4拍", ""));
    assert_eq!(text(make(), "su3jpg45l4{enter}"), shown("你jpg4照", "", ""));
    assert_eq!(text(make(), "jpg4{bs}4"), shown("", "jpg4", ""));
    assert_eq!(text(make(), "{S-J}{S-P}{S-G}4 "), shown("JPG4 ", "", ""));
    // It is a candidate and a completion as written, and choosing it does not learn it.
    let (_, engine) = run_on(make(), "jpg4{down}");
    assert_eq!(shown_candidates(&engine), "[JPG4]");
    let (_, engine) = run_on(make(), "jpg");
    assert_eq!(engine.completion().as_deref(), Some("JPG4"));
    assert_eq!(text(make(), "jpg{tab}{enter}"), shown("JPG4", "", ""));
    assert_eq!(jpg.words().english_learned_count(), 0);
    // Other Zhuyin is read as before.
    assert_eq!(text(make(), "su3cl3"), shown("", "你好", ""));
    assert_eq!(text(make(), "jpq9 "), shown("", "jp拍", ""));

    // A word that is Zhuyin itself: those keys no longer type the reading, and what follows splits
    // off after it.
    let zhuyin = open("zhuyin", "su3\nq9\niphoneq9\n");
    let make = || with_user(english_engine(), &zhuyin);
    assert_eq!(text(make(), "su3"), shown("", "su3", ""));
    assert_eq!(text(make(), "su3 "), shown("su3 ", "", ""));
    assert_eq!(text(make(), "su3{enter}"), shown("su3", "", ""));
    assert_eq!(text(make(), "su3cl3"), shown("", "su3好", ""));
    assert_eq!(text(make(), "q9"), shown("", "q9", "ㄆㄞ"));
    assert_eq!(text(make(), "q9 "), shown("q9 ", "", ""));
    assert_eq!(text(make(), "iphoneq9"), shown("", "iphoneq9", ""));
    assert_eq!(text(make(), "iphoneq9 "), shown("iphoneq9 ", "", ""));
    assert_eq!(text(make(), "5l4"), shown("", "照", ""));

    // The start of such a word is English too; the word's end decides nothing more.
    let prefix = open("prefix", "su3d\n");
    let make = || with_user(english_engine(), &prefix);
    assert_eq!(text(make(), "su3"), shown("", "su3", ""));
    assert_eq!(text(make(), "su3 "), shown("su3 ", "", ""));
    assert_eq!(text(make(), "su3d "), shown("su3d ", "", ""));
    assert_eq!(text(make(), "q9 "), shown("", "拍", ""));

    // Code mode is unaffected.
    for keys in ["su3", "su3 ", "jpg4", "jpg45l4", "q9 "] {
        let mut code = with_user(english_engine(), &zhuyin);
        code.set_code_mode(true);
        let mut code_plain = plain();
        code_plain.set_code_mode(true);
        assert_eq!(text(code, keys), text(code_plain, keys), "keys: {keys}");
    }

    // A data pack's words count as the user's own, while it is on.
    let pack_dir = root.join("pack");
    let src = root.join("pack-src");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(
        src.join("plugin.ini"),
        "format = 1\nid = dev-terms\nname = 開發者縮寫\nversion = 1.0.0\nkind = data\n\
         license = Apache-2.0\nenglish_phrases = english.txt\n",
    )
    .unwrap();
    std::fs::write(src.join("english.txt"), "# abbreviations\njpg4\n").unwrap();
    te_core::plugins::install_from_folder(&pack_dir, &src, false).unwrap();
    let pack = Arc::new(UserDictionary::open(&pack_dir, true));
    let make = || with_user(english_engine(), &pack);
    assert_eq!(text(make(), "jpg4"), shown("", "jpg4", ""));
    assert_eq!(text(make(), "jpg45l4"), shown("", "jpg4照", ""));
    let (_, engine) = run_on(make(), "jpg{down}");
    assert_eq!(shown_candidates(&engine), "[jpg4]");
    assert!(pack.set_disabled_plugins(&["dev-terms".to_owned()]));
    assert!(pack.refresh());
    assert_eq!(text(make(), "jpg4"), shown("", "jp是", ""));

    // Other layouts: ETen 41 (tones on digits) and IBM (a letter tone key).
    let eten = open("eten", "ne3\n");
    let make = |user: &Arc<UserDictionary>| {
        with_settings(with_user(english_engine(), user), "zhuyin_layout = eten41")
    };
    assert_eq!(text(make(&none), "ne3"), shown("", "你", ""));
    assert_eq!(text(make(&eten), "ne3"), shown("", "ne3", ""));
    assert_eq!(text(make(&eten), "ne3 "), shown("ne3 ", "", ""));
    let ibm = open("ibm", "3abm\nusm5\n");
    let make = |user: &Arc<UserDictionary>| {
        let mut engine = with_user(dictionary_engine(), user);
        engine.set_word_list(Some(Arc::new(WordList::from_text("am\nusmc\n"))));
        with_settings(engine, "zhuyin_layout = ibm")
    };
    assert_eq!(text(make(&none), "3abm"), shown("", "名", ""));
    assert_eq!(text(make(&ibm), "3abm"), shown("", "3abm", ""));
    assert_eq!(text(make(&none), "usm{enter}"), shown("如", "", ""));
    assert_eq!(text(make(&ibm), "usm"), shown("", "usm", ""));
    assert_eq!(text(make(&ibm), "usm5 "), shown("usm5 ", "", ""));

    let _ = std::fs::remove_dir_all(&root);
}

/// ADR-0047 decision 1 as extended by ISSUE-0028: English words of letters alone that the user or
/// an installed data pack lists count as listed words where Zhuyin splits off English. Typed
/// whole they stay whole, and Zhuyin right after one splits off. They take no reading away, and
/// learned words do not count.
#[test]
fn golden_listed_words_of_letters_are_not_split() {
    use te_core::user_dict::CUSTOM_ENGLISH_FILE;

    let root = std::env::temp_dir().join(format!("te-golden-listed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let open = |name: &str, words: &str| {
        let dir = root.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(CUSTOM_ENGLISH_FILE), words).unwrap();
        Arc::new(UserDictionary::open(&dir, true))
    };
    let text = |user: &Arc<UserDictionary>, code: bool, keys: &str| {
        let mut engine = english_engine();
        engine.set_user_dictionary(Some(Arc::clone(user)));
        engine.set_code_mode(code);
        let (doc, engine) = run_on(engine, keys);
        (doc, engine.preedit())
    };
    let shown = |doc: &str, preedit: &str| (doc.to_owned(), preedit.to_owned());

    let none = open("none", "");
    let listed = open("listed", "iPhoneUp\nup\n");
    for code in [false, true] {
        assert_eq!(
            text(&none, code, "iphoneup "),
            shown("", "iphone音"),
            "code {code}"
        );
        assert_eq!(
            text(&listed, code, "iphoneup "),
            shown("iphoneup ", ""),
            "code {code}"
        );
    }
    assert_eq!(
        text(&listed, false, "{S-I}phoneup "),
        shown("Iphoneup ", "")
    );
    assert_eq!(text(&listed, false, "iphoneup5l4"), shown("", "iphoneup照"));
    // Other words split as before, and a listed word that is Zhuyin still types its reading.
    assert_eq!(text(&listed, false, "iphone5l4"), shown("", "iphone照"));
    assert_eq!(text(&listed, false, "up "), shown("", "音"));

    // Learned from a candidate only: not a word the user listed.
    let learned = open("learned", "");
    learned.learn_english("iphoneup");
    assert_eq!(text(&learned, false, "iphoneup "), shown("", "iphone音"));

    let _ = std::fs::remove_dir_all(&root);
}

/// ADR-0053 decisions 2 and 6: after a panic the frontend has the engine start over, with the
/// mode kept; from the third one on every key belongs to the application.
#[test]
fn golden_recovering_drops_the_composition_and_then_gives_up() {
    let mut engine = dictionary_engine();
    engine.set_mode(Mode::English);
    engine.recover();
    assert_eq!(engine.mode(), Mode::English);

    let (_, mut engine) = run_on(dictionary_engine(), "su3cl3{down}");
    assert!(engine.candidates().is_some());
    engine.recover();
    assert_eq!(engine.preedit(), "");
    assert_eq!(engine.reading(), "");
    assert!(engine.candidates().is_none() && engine.commit_text().is_none());
    let (document, mut engine) = run_on(engine, "su3{enter}");
    assert_eq!(document, "你");

    engine.recover();
    assert!(!engine.gave_up());
    engine.recover();
    assert!(engine.gave_up());
    assert!(!engine.wants_key(KeyEvent::press(Key::Char('s'))));
    let (document, engine) = run_on(engine, "su3");
    assert_eq!((document.as_str(), engine.preedit().as_str()), ("su3", ""));
}

fn game_engine() -> Engine {
    let mut engine = dictionary_engine();
    engine.set_game_mode(true);
    engine
}

/// The document, preedit and mode `keys` leave.
fn game_state(engine: Engine, keys: &str) -> (String, String, Mode) {
    let (document, engine) = run_on(engine, keys);
    (document, engine.preedit(), engine.mode())
}

fn shown_mode(document: &str, preedit: &str, mode: Mode) -> (String, String, Mode) {
    (document.to_owned(), preedit.to_owned(), mode)
}

/// docs/adr/0048-game-mode-minecraft.md: outside a text field every key is the game's, and the
/// text field a command key opened starts in English.
#[test]
fn golden_game_mode() {
    use Mode::{English, Smart};
    let in_english = |mut engine: Engine| {
        engine.set_mode(English);
        engine
    };

    // Decision 2: in the game a lone Shift or Control tap (crouching, sprinting) does nothing,
    // and no key composes or reaches the document.
    assert_eq!(
        game_state(game_engine(), "{game}{shift}{rshift}{shift:100}"),
        shown_mode("", "", Smart)
    );
    assert_eq!(
        game_state(in_english(game_engine()), "{game}{shift}"),
        shown_mode("", "", English)
    );
    let ctrl_tap = "key.global.toggle_mode = tap:ctrl_l";
    assert_eq!(
        game_state(with_settings(game_engine(), ctrl_tap), "{game}{lctrl}"),
        shown_mode("", "", Smart)
    );
    assert_eq!(
        game_state(game_engine(), "{game}wasd1 su3{enter}"),
        shown_mode("", "", Smart)
    );
    let mut engine = game_engine();
    engine.set_text_field(false, &[]);
    assert!(!engine.wants_key(KeyEvent::press(Key::Char('w'))));
    assert!(!engine.process_key(KeyEvent::press(Key::Char('s'))));
    assert_eq!(engine.preedit(), "");

    // Decision 3: a text field the command key opened starts in English, any other in Smart
    // mode; the last key in the game decides, once.
    assert_eq!(
        game_state(game_engine(), "{game}w/{field}tp 100 64 100{enter}"),
        shown_mode("tp 100 64 100\n", "", English)
    );
    assert_eq!(
        game_state(game_engine(), "{game}wt{field}su3cl3{enter}"),
        shown_mode("你好", "", Smart)
    );
    assert_eq!(
        game_state(in_english(game_engine()), "{game}t{field}su3cl3{enter}"),
        shown_mode("你好", "", Smart)
    );
    assert_eq!(
        game_state(in_english(game_engine()), "{game}{field}su3{enter}"),
        shown_mode("你", "", Smart)
    );
    assert_eq!(
        game_state(game_engine(), "{game}/w{field}su3{enter}"),
        shown_mode("你", "", Smart)
    );
    assert_eq!(
        game_state(
            game_engine(),
            "{game}/{field}tp{enter}{game}{field}su3{enter}"
        ),
        shown_mode("tp\n你", "", Smart)
    );
    let keys = "game_command_keys = period, t";
    assert_eq!(
        game_state(with_settings(game_engine(), keys), "{game}t{field}"),
        shown_mode("", "", English)
    );
    assert_eq!(
        game_state(with_settings(game_engine(), keys), "{game}/{field}"),
        shown_mode("", "", Smart)
    );
    assert_eq!(
        game_state(
            with_settings(in_english(game_engine()), "game_command_keys = none"),
            "{game}/{field}"
        ),
        shown_mode("", "", Smart)
    );

    // In a text field te.ime works as usual, Shift included; a composition the game takes away
    // with its text field is dropped.
    assert_eq!(
        game_state(game_engine(), "{game}t{field}{shift}ok{shift}su3{enter}"),
        shown_mode("ok你", "", Smart)
    );
    assert_eq!(
        game_state(game_engine(), "{game}t{field}su3{game}"),
        shown_mode("", "", Smart)
    );

    // Decision 4: a game that keeps the input method open never leaves its text field, and game
    // mode changes nothing there.
    assert_eq!(
        game_state(game_engine(), "su3cl3{enter}{shift}ok"),
        shown_mode("你好ok", "", English)
    );

    // Without game mode nothing changes: a Shift tap outside a text field switches the mode,
    // and opening a text field keeps it.
    assert_eq!(
        game_state(dictionary_engine(), "{game}{shift}"),
        shown_mode("", "", English)
    );
    assert_eq!(
        game_state(in_english(dictionary_engine()), "{game}t{field}"),
        shown_mode("", "", English)
    );
    assert_eq!(
        game_state(
            with_settings(dictionary_engine(), ctrl_tap),
            "{game}{lctrl}"
        ),
        shown_mode("", "", English)
    );

    // The toggle key turns game mode on and off in a text field; in the game it is the game's.
    let toggle = KeyEvent::press(Key::Char('g')).with_modifiers(Modifiers::ALT | Modifiers::SHIFT);
    let mut engine = with_settings(
        dictionary_engine(),
        "key.global.toggle_game_mode = alt+shift+g",
    );
    assert!(engine.process_key(toggle));
    assert!(engine.game_mode());
    engine.set_text_field(false, &[]);
    assert!(!engine.process_key(toggle));
    assert!(engine.game_mode());
    engine.set_text_field(true, &[]);
    assert!(engine.process_key(toggle));
    assert!(!engine.game_mode());
}

/// docs/adr/0048-game-mode-minecraft.md decision 3A, 2026-12-20: a game that keeps its keys from
/// the input method (Minecraft 26.3 on, IMBlocker) shows the engine no key in play. The keys the
/// frontend reports with the text field, released or still held as it opened, decide instead.
#[test]
fn golden_game_mode_unseen_keys() {
    use Mode::{English, Smart};
    let in_english = |mut engine: Engine| {
        engine.set_mode(English);
        engine
    };

    assert_eq!(
        game_state(game_engine(), "{game}{field:/}tp 100 64 100{enter}"),
        shown_mode("tp 100 64 100\n", "", English)
    );
    assert_eq!(
        game_state(in_english(game_engine()), "{game}{field:t}su3cl3{enter}"),
        shown_mode("你好", "", Smart)
    );
    // Walking (W held) while pressing the command key.
    assert_eq!(
        game_state(game_engine(), "{game}{field:w/}tp{enter}"),
        shown_mode("tp\n", "", English)
    );
    // Crouching: with Shift held the command key reads as `?`, and the game opens commands all
    // the same; the last key seen in the game is compared the same way.
    assert_eq!(
        game_state(game_engine(), "{game}{field:?}tp{enter}"),
        shown_mode("tp\n", "", English)
    );
    assert_eq!(
        game_state(game_engine(), "{game}{S-?}{field}tp{enter}"),
        shown_mode("tp\n", "", English)
    );
    assert_eq!(
        game_state(game_engine(), "{game}{field:T}su3{enter}"),
        shown_mode("你", "", Smart)
    );
    // Modifier keys held as the text field opens (crouching, sprinting) are not openers.
    let mut engine = in_english(game_engine());
    engine.set_text_field(false, &[]);
    let held = [
        KeyEvent::press(Key::Shift(Side::Left)),
        KeyEvent::press(Key::Control(Side::Left)),
    ];
    assert!(engine.set_text_field(true, &held));
    assert_eq!(engine.mode(), Smart);
    let keys = "game_command_keys = none";
    assert_eq!(
        game_state(
            with_settings(in_english(game_engine()), keys),
            "{game}{field:/}"
        ),
        shown_mode("", "", Smart)
    );
    let keys = "game_command_keys = period, t";
    assert_eq!(
        game_state(with_settings(game_engine(), keys), "{game}{field:t}"),
        shown_mode("", "", English)
    );
    let keys = "game_command_keys = shift+t";
    assert_eq!(
        game_state(with_settings(game_engine(), keys), "{game}{field:T}"),
        shown_mode("", "", English)
    );

    // The keys count only when a text field opens in game mode.
    assert_eq!(
        game_state(game_engine(), "{field:/}su3{enter}"),
        shown_mode("你", "", Smart)
    );
    assert_eq!(
        game_state(game_engine(), "{game}t{field}{field:/}su3{enter}"),
        shown_mode("你", "", Smart)
    );
    assert_eq!(
        game_state(in_english(dictionary_engine()), "{game}{field:t}"),
        shown_mode("", "", English)
    );
    assert_eq!(
        game_state(dictionary_engine(), "{game}{field:/}su3{enter}"),
        shown_mode("你", "", Smart)
    );
}

/// Decisions 5 and 6: which applications are in game mode.
#[test]
fn golden_game_apps() {
    use te_core::game_mode::{code_mode_beside, matches_game_app};
    let list = |items: &[&str]| {
        items
            .iter()
            .map(|item| (*item).to_owned())
            .collect::<Vec<_>>()
    };
    // Built in: Bedrock by name, Java by its command line, only while `game_mode_auto` is on.
    assert!(matches_game_app(
        Some("Minecraft.Windows.exe"),
        false,
        true,
        &[],
        &[]
    ));
    assert!(matches_game_app(Some("javaw.exe"), true, true, &[], &[]));
    assert!(!matches_game_app(Some("javaw.exe"), false, true, &[], &[]));
    assert!(!matches_game_app(
        Some("Minecraft.Windows.exe"),
        false,
        false,
        &[],
        &[]
    ));
    // Users add and exclude applications; exclusions win.
    let apps = list(&["mygame.exe"]);
    assert!(matches_game_app(
        Some(r"D:\Games\MyGame.exe"),
        false,
        false,
        &apps,
        &[]
    ));
    assert!(!matches_game_app(
        Some("mygame.exe"),
        false,
        true,
        &apps,
        &apps
    ));
    assert!(!matches_game_app(
        Some("Minecraft.Windows.exe"),
        false,
        true,
        &[],
        &list(&["minecraft.windows.exe"])
    ));
    // Game mode wins where Code mode matched as well.
    assert!(!code_mode_beside(true, true));
    assert!(code_mode_beside(false, true));
}

fn auto_space_engine() -> Engine {
    let mut engine = word_list_engine();
    let parsed = Settings::parse("auto_space = on", Platform::Linux);
    assert!(parsed.problems.is_empty(), "{:?}", parsed.problems);
    engine.apply_settings(&parsed.settings);
    engine
}

/// Spaces between Chinese and English, shown as they are committed
/// (docs/adr/0057-space-between-chinese-and-english.md).
#[test]
fn golden_auto_space() {
    #[rustfmt::skip]
    let cases = [
        // On both sides, in the preedit already.
        Case { keys: "su3iphoneq9 ", document: "", preedit: "你 iphone 拍" },
        Case { keys: "su3iphoneq9 {enter}", document: "你 iphone 拍", preedit: "" },
        Case { keys: "su3cl3{left}{S-A}", document: "", preedit: "你 A 好" },
        // Digits as well as letters.
        Case { keys: "su32026", document: "", preedit: "你 2026" },
        // Not next to a space the user typed, and never two.
        Case { keys: "su3{S-A} cl3{enter}", document: "你 A 好", preedit: "" },
        // Keys that may still turn into Chinese do not jump; committed as they are, they are text.
        Case { keys: "su3c", document: "", preedit: "你c" },
        Case { keys: "su3c{enter}", document: "你 c", preedit: "" },
        Case { keys: "su320", document: "", preedit: "你20" },
        Case { keys: "su320{enter}", document: "你 20", preedit: "" },
        // Marks need none.
        Case { keys: "su3{S-<}iphone{enter}", document: "你，iphone", preedit: "" },
        // Deleting takes the space with the letters.
        Case { keys: "su3{S-A}{bs}", document: "", preedit: "你" },
        Case { keys: "su3{S-A}{bs}cl3", document: "", preedit: "你好" },
    ];
    check(&cases, auto_space_engine);
    // The keys as typed stay as typed.
    let (_, mut engine) = run_on(auto_space_engine(), "su3{S-A}");
    let raw = KeyEvent::press(Key::Enter).with_modifiers(Modifiers::CONTROL | Modifiers::SHIFT);
    assert!(engine.process_key(raw));
    assert_eq!(engine.commit_text(), Some("su3A"));
    // Off by default, and in Code mode.
    let (_, engine) = run_on(word_list_engine(), "su3iphoneq9 ");
    assert_eq!(engine.preedit(), "你iphone拍");
    let mut code = auto_space_engine();
    code.set_code_mode(true);
    let (_, engine) = run_on(code, "su3{S-A}");
    assert_eq!(engine.preedit(), "你A");
}

/// The caret stays before a space it is next to, and a marked phrase leaves the spaces out.
#[test]
fn golden_auto_space_caret_and_selection() {
    #[rustfmt::skip]
    let cases = [
        ("su3iphoneq9 ", "你 iphone 拍", 10, None),
        ("su3iphoneq9 {left}", "你 iphone 拍", 8, None),
        ("su3iphoneq9 {home}", "你 iphone 拍", 0, None),
        ("su3iphoneq9 {home}{right}", "你 iphone 拍", 1, None),
        ("su3iphoneq9 {home}{right}{right}", "你 iphone 拍", 3, None),
        // English typed between two characters.
        ("su3cl3{left}{S-A}", "你 A 好", 3, None),
        ("su3cl3{home}{S-A}{end}{S-left}{S-left}", "A 你好", 2, Some((2, 4))),
        ("su3cl3{S-A}{left}{S-left}{S-left}", "你好 A", 0, Some((0, 2))),
    ];
    for (keys, preedit, cursor, selection) in cases {
        let (_, engine) = run_on(auto_space_engine(), keys);
        assert_eq!(
            (
                engine.preedit().as_str(),
                engine.cursor(),
                engine.selection()
            ),
            (preedit, cursor, selection),
            "keys: {keys}"
        );
    }
}

/// A word of the dictionary keeps the way it is written.
#[test]
fn golden_auto_space_leaves_words_alone() {
    let mut engine = auto_space_engine();
    let mut builder = Builder::new();
    builder.add_source("T恤\tㄊㄧˋ ㄒㄩˋ\t9\n").unwrap();
    engine.set_dictionary(Some(Arc::new(
        Dictionary::from_bytes(builder.build().unwrap()).unwrap(),
    )));
    let (_, engine) = run_on(engine, "wu4vm4");
    assert_eq!(engine.preedit(), "T恤");
}
