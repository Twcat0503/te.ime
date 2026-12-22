//! Checks of the keys bound to actions, for the settings windows and shortcut recording
//! (docs/adr/0035-keymap-actions-and-presets.md decision 6). They only inform: the settings
//! file still applies whatever keys it can.

use crate::key::Modifiers;
use crate::keymap::{Action, BindKey, Context, KeyTrigger, Keymap, SelectKeys};
use crate::punctuation::PunctuationMap;
use crate::settings::{Platform, Settings};

/// How much a finding matters, worst first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    /// Breaks decision 5 or 7: settings windows do not save it.
    Forbidden,
    /// Another action answers to the same key: settings windows offer to move the key.
    Conflict,
    /// The system or the input method framework usually takes the key first: a warning the
    /// user can confirm.
    Reserved,
    /// The key stops doing something else: a note.
    Shadowed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Issue {
    /// The key cannot be bound in the action's context (decision 5).
    NotAllowed,
    /// A required action has no key it can take, so it keeps its preset's (decision 7).
    NoKey,
    /// Another action of the same context has the key; the first in table order gets it.
    SameKey(Action),
    /// A candidate select key, which no longer chooses.
    SelectKey,
    Reserved(Reserver),
    /// A global key the action of another context also has and never gets.
    Hides(Action),
    /// The global action has the key too and gets it first.
    HiddenBy(Action),
    /// A key that types, which it no longer does while the candidate list is open.
    StopsTyping,
    /// A shortcut applications commonly have, which they do not get while the action can run.
    AppShortcut,
    /// A global key hides an active `mod_punct.*` or Mac Option punctuation mark.
    HidesModPunct,
}

/// Who usually takes a key before te.ime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reserver {
    WindowsInputSwitch,
    WindowsChineseIme,
    WindowsEmoji,
    MacInputSource,
    MacSpotlight,
    MacCharacterViewer,
    LinuxInputSwitch,
    Fcitx5Toggle,
    /// Fcitx5's `AltTriggerKeys` (docs/issues/0004-fcitx5-shift-trigger-conflict.md).
    Fcitx5ShiftLeft,
}

struct Reservation {
    platform: Platform,
    keys: &'static [&'static str],
    by: Reserver,
}

/// Default shortcuts, read 2026-12-14: Microsoft Support "Keyboard shortcuts in Windows", Apple
/// Support "Mac keyboard shortcuts" (102650), fcitx5 `src/lib/fcitx/globalconfig.cpp`; GNOME
/// and IBus from docs/research/02-linux-ime-frameworks.md. Linux lists every framework, as
/// the settings program does not know which one is running.
const RESERVED: [Reservation; 9] = [
    Reservation {
        platform: Platform::Windows,
        keys: &["super+space", "super+shift+space", "ctrl+super+space"],
        by: Reserver::WindowsInputSwitch,
    },
    Reservation {
        platform: Platform::Windows,
        keys: &["ctrl+space"],
        by: Reserver::WindowsChineseIme,
    },
    Reservation {
        platform: Platform::Windows,
        keys: &["super+period", "super+semicolon"],
        by: Reserver::WindowsEmoji,
    },
    Reservation {
        platform: Platform::MacOs,
        keys: &["ctrl+space", "ctrl+alt+space"],
        by: Reserver::MacInputSource,
    },
    Reservation {
        platform: Platform::MacOs,
        keys: &["super+space"],
        by: Reserver::MacSpotlight,
    },
    Reservation {
        platform: Platform::MacOs,
        keys: &["ctrl+super+space"],
        by: Reserver::MacCharacterViewer,
    },
    Reservation {
        platform: Platform::Linux,
        keys: &["super+space"],
        by: Reserver::LinuxInputSwitch,
    },
    Reservation {
        platform: Platform::Linux,
        keys: &["ctrl+space"],
        by: Reserver::Fcitx5Toggle,
    },
    Reservation {
        platform: Platform::Linux,
        keys: &["tap:shift_l"],
        by: Reserver::Fcitx5ShiftLeft,
    },
];

/// Letters that with Ctrl (⌘ on macOS) select all, copy, find, open a new window or file, print,
/// save, open a tab, paste, close, cut, undo or redo in most applications.
const APP_SHORTCUT_LETTERS: &str = "acfnopstvwxz";

impl Reserver {
    pub fn describe(self) -> &'static str {
        match self {
            Reserver::WindowsInputSwitch => "Windows 用來切換輸入法",
            Reserver::WindowsChineseIme => "Windows 用來開關輸入法",
            Reserver::WindowsEmoji => "Windows 的表情符號面板",
            Reserver::MacInputSource => "macOS 用來切換輸入來源",
            Reserver::MacSpotlight => "macOS 的 Spotlight",
            Reserver::MacCharacterViewer => "macOS 的表情與符號",
            Reserver::LinuxInputSwitch => "GNOME、IBus、Fcitx5 用來切換輸入法",
            Reserver::Fcitx5Toggle => "Fcitx5 用來開關輸入法",
            Reserver::Fcitx5ShiftLeft => "Fcitx5 用來暫時切換輸入法",
        }
    }
}

impl Issue {
    pub fn level(self) -> Level {
        match self {
            Issue::NotAllowed | Issue::NoKey => Level::Forbidden,
            Issue::SameKey(_) | Issue::SelectKey => Level::Conflict,
            Issue::Reserved(_) => Level::Reserved,
            Issue::Hides(_)
            | Issue::HiddenBy(_)
            | Issue::StopsTyping
            | Issue::AppShortcut
            | Issue::HidesModPunct => Level::Shadowed,
        }
    }
}

/// One thing a check found about one key of an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Finding {
    pub action: Action,
    /// `None` for [`Issue::NoKey`].
    pub key: Option<KeyTrigger>,
    pub issue: Issue,
}

impl Finding {
    pub fn level(&self) -> Level {
        self.issue.level()
    }

    /// A line that stands on its own: how much it matters, the key and why.
    pub fn summary(&self, platform: Platform) -> String {
        let level = match self.level() {
            Level::Forbidden => "不能用",
            Level::Conflict => "衝突",
            Level::Reserved => "系統保留",
            Level::Shadowed => "注意",
        };
        match self.key {
            Some(key) => format!("{level}　{}：{}", key.label(platform), self.describe()),
            None => format!("{level}　{}", self.describe()),
        }
    }

    /// What the settings windows show beside the key.
    pub fn describe(&self) -> String {
        match self.issue {
            Issue::NotAllowed => match (self.key, self.action.context()) {
                (Some(KeyTrigger::Tap(_)), _) => "單按修飾鍵只能用在全域動作".to_owned(),
                (_, Context::Global) => "全域動作要用組合鍵、F 鍵或單按修飾鍵".to_owned(),
                _ => "組字時要用這個鍵打字".to_owned(),
            },
            Issue::NoKey => "至少要有一個按鍵，已用預設".to_owned(),
            Issue::SameKey(other) => format!("「{}」也用這個鍵", other.label()),
            Issue::SelectKey => "和選字鍵重複，不再用來選字".to_owned(),
            Issue::Reserved(by) => format!("{}，可能收不到", by.describe()),
            Issue::Hides(other) => {
                format!("「{}」也用這個鍵，會先做這個動作", other.label())
            }
            Issue::HiddenBy(global) => {
                format!("全域的「{}」也用這個鍵，會先做那個動作", global.label())
            }
            Issue::StopsTyping => "選字時不再用來打字".to_owned(),
            Issue::AppShortcut => "和常見快捷鍵相同".to_owned(),
            Issue::HidesModPunct => "和修飾鍵標點重複，會先做這個動作".to_owned(),
        }
    }
}

impl Settings {
    /// What the checks find about the keys of every action: worst first, then in table order.
    pub fn key_findings(&self, platform: Platform) -> Vec<Finding> {
        let punct = self.punctuation_map();
        findings(&self.keymap(), self.candidate_select_keys, &punct, platform)
    }

    /// What the checks would find about `action` with `keys` in place of its own, as when
    /// the user records or removes a key; the other actions keep theirs.
    pub fn check_keys(
        &self,
        action: Action,
        keys: &[KeyTrigger],
        platform: Platform,
    ) -> Vec<Finding> {
        let mut keymap = self.keymap();
        keymap.set(action, keys.to_vec());
        let punct = self.punctuation_map();
        findings(&keymap, self.candidate_select_keys, &punct, platform)
            .into_iter()
            .filter(|finding| finding.action == action)
            .collect()
    }
}

fn findings(
    keymap: &Keymap,
    select_keys: SelectKeys,
    punct: &PunctuationMap,
    platform: Platform,
) -> Vec<Finding> {
    let mut found: Vec<Finding> = Vec::new();
    let mut add = |action, key, issue| {
        let finding = Finding { action, key, issue };
        if !found.contains(&finding) {
            found.push(finding);
        }
    };
    // Keys an action cannot take never reach it, so only the others are compared.
    let mut usable = keymap.clone();
    for action in Action::ALL {
        let keys = keymap.keys(action);
        for &key in keys.iter().filter(|key| !key.allowed_in(action.context())) {
            add(action, Some(key), Issue::NotAllowed);
        }
        let allowed: Vec<KeyTrigger> = keys
            .iter()
            .copied()
            .filter(|key| key.allowed_in(action.context()))
            .collect();
        if action.required() && allowed.is_empty() {
            add(action, None, Issue::NoKey);
        }
        usable.set(action, allowed);
    }
    for action in Action::ALL {
        let context = action.context();
        for &key in usable.keys(action) {
            for other in Action::ALL {
                if other != action
                    && other.context() == context
                    && !shares_keys(action, other)
                    && usable.keys(other).iter().any(|k| k.overlaps(key))
                {
                    add(action, Some(key), Issue::SameKey(other));
                }
            }
            if context == Context::Candidates
                && let KeyTrigger::Press {
                    key: BindKey::Char(c),
                    modifiers,
                } = key
            {
                if modifiers == Modifiers::NONE && select_keys.index_of(c).is_some() {
                    add(action, Some(key), Issue::SelectKey);
                } else if modifiers.bits() & !Modifiers::SHIFT.bits() == 0 {
                    add(action, Some(key), Issue::StopsTyping);
                }
            }
            for reservation in RESERVED.iter().filter(|r| r.platform == platform) {
                if reservation
                    .keys
                    .iter()
                    .any(|text| KeyTrigger::parse(text).is_some_and(|k| k.overlaps(key)))
                {
                    add(action, Some(key), Issue::Reserved(reservation.by));
                }
            }
            if context != Context::Global
                && let Some(event) = key.event()
                && let Some((global, global_key)) =
                    usable.find_key(Context::Global, event, |_| true)
            {
                add(action, Some(key), Issue::HiddenBy(global));
                add(global, Some(global_key), Issue::Hides(action));
            }
            if app_shortcut(key, platform) {
                add(action, Some(key), Issue::AppShortcut);
            }
            if context == Context::Global
                && let KeyTrigger::Press {
                    key: BindKey::Char(c),
                    modifiers,
                } = key
                && punct.lookup_mod(c, modifiers).is_some()
            {
                add(action, Some(key), Issue::HidesModPunct);
            }
        }
    }
    found.sort_by_key(|finding| (finding.level(), finding.action as usize));
    found
}

/// Enter adds a marked phrase and otherwise commits: the one pair meant to share keys
/// (docs/adr/0039-keymap-default-preset-and-shift.md decision 3).
fn shares_keys(a: Action, b: Action) -> bool {
    matches!(
        (a, b),
        (Action::AddPhrase, Action::Commit) | (Action::Commit, Action::AddPhrase)
    )
}

fn app_shortcut(key: KeyTrigger, platform: Platform) -> bool {
    let KeyTrigger::Press {
        key: BindKey::Char(c),
        modifiers,
    } = key
    else {
        return false;
    };
    let primary = match platform {
        Platform::MacOs => Modifiers::SUPER,
        Platform::Windows | Platform::Linux => Modifiers::CONTROL,
    };
    let redo = match platform {
        Platform::MacOs => 'z',
        Platform::Windows | Platform::Linux => 'y',
    };
    (modifiers == primary && (APP_SHORTCUT_LETTERS.contains(c) || c == redo))
        || (modifiers == primary | Modifiers::SHIFT && c == 'z')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymap::Preset;

    fn key(text: &str) -> KeyTrigger {
        KeyTrigger::parse(text).unwrap()
    }

    fn keys(text: &str) -> Vec<KeyTrigger> {
        crate::keymap::parse_list(text).unwrap()
    }

    fn settings(lines: &[(&str, &str)]) -> Settings {
        let mut settings = Settings::defaults(Platform::Windows);
        for (name, value) in lines {
            assert!(settings.set_value(name, value), "{name} = {value}");
        }
        settings
    }

    fn issues(findings: &[Finding]) -> Vec<(Action, Option<String>, Issue)> {
        findings
            .iter()
            .map(|f| (f.action, f.key.map(KeyTrigger::to_text), f.issue))
            .collect()
    }

    fn one(action: Action, key: &str, issue: Issue) -> (Action, Option<String>, Issue) {
        (action, Some(key.to_owned()), issue)
    }

    #[test]
    fn a_summary_gives_the_level_the_key_and_the_reason() {
        let finding = |key, issue| Finding {
            action: Action::Commit,
            key,
            issue,
        };
        let spotlight = finding(
            Some(key("super+space")),
            Issue::Reserved(Reserver::MacSpotlight),
        );
        assert_eq!(
            spotlight.summary(Platform::MacOs),
            "系統保留　⌘Space：macOS 的 Spotlight，可能收不到"
        );
        assert_eq!(
            finding(Some(key("f2")), Issue::SelectKey).summary(Platform::Linux),
            "衝突　F2：和選字鍵重複，不再用來選字"
        );
        assert_eq!(
            finding(Some(key("f2")), Issue::StopsTyping).summary(Platform::Windows),
            "注意　F2：選字時不再用來打字"
        );
        assert_eq!(
            finding(None, Issue::NoKey).summary(Platform::Windows),
            "不能用　至少要有一個按鍵，已用預設"
        );
    }

    #[test]
    fn the_default_keys_find_nothing_but_the_fcitx5_left_shift() {
        let defaults = Settings::defaults(Platform::Windows);
        assert!(defaults.key_findings(Platform::Windows).is_empty());
        assert!(defaults.key_findings(Platform::MacOs).is_empty());
        assert_eq!(
            issues(&defaults.key_findings(Platform::Linux)),
            [one(
                Action::ToggleMode,
                "tap:shift",
                Issue::Reserved(Reserver::Fcitx5ShiftLeft)
            )]
        );
        let right = settings(&[("shift_toggle", "right")]);
        assert!(right.key_findings(Platform::Linux).is_empty());
    }

    #[test]
    fn keys_out_of_their_context_and_required_actions_without_keys_are_forbidden() {
        let defaults = Settings::defaults(Platform::Windows);
        let check = |action, text: &str| {
            defaults
                .check_keys(action, &keys(text), Platform::Windows)
                .into_iter()
                .map(|f| (f.key.map(KeyTrigger::to_text), f.issue, f.level()))
                .collect::<Vec<_>>()
        };
        let not_allowed = |text: &str| (Some(text.to_owned()), Issue::NotAllowed, Level::Forbidden);
        assert_eq!(
            check(Action::ToggleMode, "a, enter, shift+a, f5"),
            [
                not_allowed("a"),
                not_allowed("enter"),
                not_allowed("shift+a")
            ]
        );
        assert_eq!(
            check(Action::Home, "x, space, tap:ctrl_l, ctrl+h"),
            [
                not_allowed("x"),
                not_allowed("space"),
                not_allowed("tap:ctrl_l")
            ]
        );
        assert_eq!(
            check(Action::Commit, "none"),
            [(None, Issue::NoKey, Level::Forbidden)]
        );
        assert_eq!(
            check(Action::CandidateClose, "tap:shift"),
            [
                not_allowed("tap:shift"),
                (None, Issue::NoKey, Level::Forbidden)
            ]
        );
        assert!(check(Action::Home, "none").is_empty());
    }

    #[test]
    fn a_key_two_actions_of_one_context_share_conflicts() {
        let defaults = Settings::defaults(Platform::Windows);
        assert_eq!(
            issues(&defaults.check_keys(
                Action::CandidateClose,
                &keys("escape, space"),
                Platform::Windows
            )),
            [one(
                Action::CandidateClose,
                "space",
                Issue::SameKey(Action::CandidatePageNext)
            )]
        );
        // Enter adds a marked phrase and otherwise commits.
        assert!(
            defaults
                .check_keys(Action::AddPhrase, &keys("enter"), Platform::Windows)
                .is_empty()
        );
        // Another context's key, or the same key with Shift, is not the same key.
        assert_eq!(
            defaults.check_keys(
                Action::Cancel,
                &keys("escape, shift+enter, home"),
                Platform::Windows
            ),
            [Finding {
                action: Action::Cancel,
                key: Some(key("home")),
                issue: Issue::SameKey(Action::Home)
            }]
        );
        let taps = settings(&[
            ("key.global.toggle_mode", "tap:shift"),
            ("key.global.toggle_punctuation", "tap:shift_r"),
        ]);
        assert_eq!(
            issues(&taps.key_findings(Platform::Windows)),
            [
                one(
                    Action::ToggleMode,
                    "tap:shift",
                    Issue::SameKey(Action::TogglePunctuation)
                ),
                one(
                    Action::TogglePunctuation,
                    "tap:shift_r",
                    Issue::SameKey(Action::ToggleMode)
                ),
            ]
        );
    }

    #[test]
    fn candidate_keys_that_type_or_choose_are_reported() {
        let asdf = settings(&[("candidate_select_keys", "asdf")]);
        assert_eq!(
            issues(&asdf.check_keys(
                Action::CandidatePageNext,
                &keys("space, a, j, minus, shift+s, 5"),
                Platform::Windows
            )),
            [
                one(Action::CandidatePageNext, "a", Issue::SelectKey),
                one(Action::CandidatePageNext, "j", Issue::StopsTyping),
                one(Action::CandidatePageNext, "minus", Issue::StopsTyping),
                one(Action::CandidatePageNext, "shift+s", Issue::StopsTyping),
                one(Action::CandidatePageNext, "5", Issue::StopsTyping),
            ]
        );
        let digits = Settings::defaults(Platform::Windows);
        assert_eq!(
            issues(&digits.check_keys(
                Action::CandidateFirst,
                &keys("1, ctrl+a"),
                Platform::Windows
            )),
            [
                one(Action::CandidateFirst, "1", Issue::SelectKey),
                one(Action::CandidateFirst, "ctrl+a", Issue::AppShortcut),
            ]
        );
    }

    #[test]
    fn reserved_keys_follow_the_platform() {
        let defaults = Settings::defaults(Platform::Windows);
        let reserved = |platform, text: &str| {
            defaults
                .check_keys(Action::TogglePunctuation, &keys(text), platform)
                .into_iter()
                .filter_map(|f| match f.issue {
                    Issue::Reserved(by) => Some((f.key.map(KeyTrigger::to_text), by)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let all = "super+space, ctrl+space, ctrl+alt+space, ctrl+super+space, super+period, tap:shift_l, tap:shift_r";
        let found = |pairs: &[(&str, Reserver)]| {
            pairs
                .iter()
                .map(|(text, by)| (Some((*text).to_owned()), *by))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            reserved(Platform::Windows, all),
            found(&[
                ("super+space", Reserver::WindowsInputSwitch),
                ("ctrl+space", Reserver::WindowsChineseIme),
                ("ctrl+super+space", Reserver::WindowsInputSwitch),
                ("super+period", Reserver::WindowsEmoji),
            ])
        );
        assert_eq!(
            reserved(Platform::MacOs, all),
            found(&[
                ("super+space", Reserver::MacSpotlight),
                ("ctrl+space", Reserver::MacInputSource),
                ("ctrl+alt+space", Reserver::MacInputSource),
                ("ctrl+super+space", Reserver::MacCharacterViewer),
            ])
        );
        assert_eq!(
            reserved(Platform::Linux, all),
            found(&[
                ("super+space", Reserver::LinuxInputSwitch),
                ("ctrl+space", Reserver::Fcitx5Toggle),
                ("tap:shift_l", Reserver::Fcitx5ShiftLeft),
            ])
        );
        assert_eq!(
            reserved(Platform::Windows, "ctrl+space")[0].1.describe(),
            "Windows 用來開關輸入法"
        );
    }

    #[test]
    fn global_keys_hide_the_same_keys_of_other_contexts() {
        let shift_space = settings(&[("key.global.toggle_punctuation", "shift+space")]);
        assert_eq!(
            issues(&shift_space.key_findings(Platform::Windows)),
            [
                one(
                    Action::TogglePunctuation,
                    "shift+space",
                    Issue::Hides(Action::CandidatePagePrevious)
                ),
                one(
                    Action::CandidatePagePrevious,
                    "shift+space",
                    Issue::HiddenBy(Action::TogglePunctuation)
                ),
            ]
        );
        // Shift+F5 runs the action bound to F5 when no global action takes Shift+F5.
        let f5 = settings(&[
            ("key.global.toggle_mode", "f5"),
            ("key.comp.open_candidates", "down, shift+f5"),
        ]);
        assert_eq!(
            issues(&f5.key_findings(Platform::Windows)),
            [
                one(
                    Action::ToggleMode,
                    "f5",
                    Issue::Hides(Action::OpenCandidates)
                ),
                one(
                    Action::OpenCandidates,
                    "shift+f5",
                    Issue::HiddenBy(Action::ToggleMode)
                ),
            ]
        );
        let recorded = f5.check_keys(Action::CandidateLast, &keys("end, f5"), Platform::Windows);
        assert_eq!(
            issues(&recorded),
            [one(
                Action::CandidateLast,
                "f5",
                Issue::HiddenBy(Action::ToggleMode)
            )]
        );
        assert_eq!(
            recorded[0].describe(),
            "全域的「切換中英」也用這個鍵，會先做那個動作"
        );
    }

    #[test]
    fn common_application_shortcuts_follow_the_platform() {
        assert!(app_shortcut(key("ctrl+c"), Platform::Windows));
        assert!(app_shortcut(key("ctrl+y"), Platform::Linux));
        assert!(app_shortcut(key("ctrl+shift+z"), Platform::Linux));
        assert!(app_shortcut(key("super+v"), Platform::MacOs));
        assert!(app_shortcut(key("super+shift+z"), Platform::MacOs));
        assert!(!app_shortcut(key("ctrl+c"), Platform::MacOs));
        assert!(!app_shortcut(key("super+v"), Platform::Windows));
        assert!(!app_shortcut(key("ctrl+alt+c"), Platform::Windows));
        assert!(!app_shortcut(key("ctrl+period"), Platform::Windows));
        assert!(!app_shortcut(key("ctrl+y"), Platform::MacOs));
    }

    /// docs/adr/0040-mac-keyboard-preset.md decision 4: the Control keys take no ⌘ shortcut on
    /// macOS, so the preset's own keys are no finding there.
    #[test]
    fn the_mac_keys_find_nothing_on_macos() {
        let defaults = Settings::defaults(Platform::MacOs);
        assert_eq!(defaults.preset, Preset::Mac);
        assert!(defaults.key_findings(Platform::MacOs).is_empty());
        let chosen = settings(&[("preset", "mac")]);
        assert!(chosen.key_findings(Platform::MacOs).is_empty());
        let pc = settings(&[("preset", "pc")]);
        assert!(pc.key_findings(Platform::MacOs).is_empty());
    }

    /// Where Ctrl is the application shortcut key, the preset's keys that are also those
    /// shortcuts are noted: the ones of letters `APP_SHORTCUT_LETTERS` does not have (Ctrl+H, D,
    /// E and B) are not.
    #[test]
    fn the_mac_keys_on_other_platforms_are_noted_only_where_applications_take_them() {
        let mac = settings(&[("preset", "mac")]);
        let noted = |action, key| one(action, key, Issue::AppShortcut);
        let expected = [
            noted(Action::Home, "ctrl+a"),
            noted(Action::Right, "ctrl+f"),
            noted(Action::OpenCandidates, "ctrl+n"),
            noted(Action::CandidateNext, "ctrl+n"),
            noted(Action::CandidateNext, "ctrl+f"),
            noted(Action::CandidatePrevious, "ctrl+p"),
            noted(Action::CandidateFirst, "ctrl+a"),
            noted(Action::CandidatePageNext, "ctrl+v"),
        ];
        let on_windows = mac.key_findings(Platform::Windows);
        assert_eq!(issues(&on_windows), expected);
        assert!(on_windows.iter().all(|f| f.level() == Level::Shadowed));
        // Linux adds only what the pc keys have there too
        let on_linux = issues(&mac.key_findings(Platform::Linux));
        let fcitx5 = one(
            Action::ToggleMode,
            "tap:shift",
            Issue::Reserved(Reserver::Fcitx5ShiftLeft),
        );
        assert_eq!(on_linux[0], fcitx5);
        assert_eq!(on_linux[1..], expected);
        // The same findings say why in words the settings windows show
        assert_eq!(on_windows[0].describe(), "和常見快捷鍵相同");
    }

    #[test]
    fn the_mac_keys_never_repeat_across_one_context() {
        let mac = settings(&[("preset", "mac")]);
        let found = mac.key_findings(Platform::Windows);
        assert!(found.iter().all(|f| !matches!(
            f.issue,
            Issue::SameKey(_) | Issue::NotAllowed | Issue::NoKey
        )));
        // The one key two actions of different contexts share is no conflict
        let keymap = mac.keymap();
        let ctrl_n = key("ctrl+n");
        assert!(keymap.keys(Action::OpenCandidates).contains(&ctrl_n));
        assert!(keymap.keys(Action::CandidateNext).contains(&ctrl_n));
    }

    #[test]
    fn findings_come_worst_first_then_in_table_order() {
        let mixed = settings(&[
            ("key.global.toggle_mode", "ctrl+space"),
            ("key.global.toggle_punctuation", "ctrl+c"),
            ("key.cand.first", "home, minus"),
            ("key.cand.last", "end, minus"),
        ]);
        let levels: Vec<(Action, Level)> = mixed
            .key_findings(Platform::Windows)
            .iter()
            .map(|f| (f.action, f.level()))
            .collect();
        assert_eq!(
            levels,
            [
                (Action::CandidateFirst, Level::Conflict),
                (Action::CandidateLast, Level::Conflict),
                (Action::ToggleMode, Level::Reserved),
                (Action::TogglePunctuation, Level::Shadowed),
                (Action::CandidateFirst, Level::Shadowed),
                (Action::CandidateLast, Level::Shadowed),
            ]
        );
    }

    #[test]
    fn hides_mod_punct_is_noted_and_mac_defaults_have_none() {
        assert!(
            Settings::defaults(Platform::MacOs)
                .key_findings(Platform::MacOs)
                .is_empty()
        );
        let conflict = settings(&[
            ("punctuation_preset", "mac"),
            ("key.global.toggle_punctuation", "alt+semicolon"),
        ]);
        assert_eq!(
            issues(&conflict.key_findings(Platform::MacOs)),
            [one(
                Action::TogglePunctuation,
                "alt+semicolon",
                Issue::HidesModPunct
            )]
        );
    }
}
