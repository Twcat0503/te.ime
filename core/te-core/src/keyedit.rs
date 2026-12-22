//! Adding and removing the keys of an action, for the settings windows: what has to be asked
//! or refused first (docs/adr/0036-settings-tabs-and-shortcut-recording.md decision 3).

use crate::keycheck::{Finding, Issue, Level};
use crate::keymap::{Action, KeyTrigger};
use crate::settings::{Platform, Settings};

/// What adding a recorded key to an action needs first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Adding {
    /// The action has the key already.
    Nothing,
    Refused(String),
    /// Ask first; yes takes the key away from `take_from`.
    Ask {
        warnings: Vec<String>,
        question: String,
        take_from: Vec<Action>,
    },
    Add,
}

impl Settings {
    /// What adding `key` to `action` would do, from what the checks find
    /// (docs/adr/0036-settings-tabs-and-shortcut-recording.md decision 3): forbidden keys are not
    /// added, a key of another action is moved if the user agrees, and warnings are confirmed.
    pub fn adding_key(&self, action: Action, key: KeyTrigger, platform: Platform) -> Adding {
        let keymap = self.keymap();
        let current = keymap.keys(action);
        if current.iter().any(|k| k.overlaps(key)) {
            return Adding::Nothing;
        }
        let mut keys = current.to_vec();
        keys.push(key);
        let findings: Vec<Finding> = self
            .check_keys(action, &keys, platform)
            .into_iter()
            .filter(|finding| finding.key == Some(key))
            .collect();
        let label = key.label(platform);
        if let Some(forbidden) = findings.iter().find(|f| f.level() == Level::Forbidden) {
            return Adding::Refused(format!(
                "「{label}」不能給「{}」：{}。",
                action.label(),
                forbidden.describe()
            ));
        }
        let take_from: Vec<Action> = findings
            .iter()
            .filter_map(|finding| match finding.issue {
                Issue::SameKey(other) => Some(other),
                _ => None,
            })
            .collect();
        for other in &take_from {
            let left = keymap.keys(*other).iter().any(|k| k.without(key).is_some());
            if other.required() && !left {
                return Adding::Refused(format!(
                    "「{label}」是「{}」唯一的按鍵，請先給它其他按鍵。",
                    other.label()
                ));
            }
        }
        let warnings: Vec<String> = findings
            .iter()
            .filter(|finding| !matches!(finding.issue, Issue::SameKey(_)))
            .map(|finding| format!("{}。", finding.describe()))
            .collect();
        if warnings.is_empty() && take_from.is_empty() {
            return Adding::Add;
        }
        let question = if take_from.is_empty() {
            format!("仍要把「{label}」給「{}」？", action.label())
        } else {
            let owners: Vec<String> = take_from
                .iter()
                .map(|other| format!("「{}」", other.label()))
                .collect();
            format!(
                "「{label}」已用於{}，要改給「{}」？",
                owners.join("、"),
                action.label()
            )
        };
        Adding::Ask {
            warnings,
            question,
            take_from,
        }
    }

    /// Gives `action` the key, after its current keys, and takes it from `take_from`, which keep
    /// the other Shift when only one side of a tap is taken.
    pub fn add_key(&mut self, action: Action, key: KeyTrigger, take_from: &[Action]) {
        let keymap = self.keymap();
        for other in take_from {
            let mut left: Vec<KeyTrigger> = Vec::new();
            for kept in keymap.keys(*other).iter().filter_map(|k| k.without(key)) {
                // What is left of a tap of either Shift may be a key it has already.
                if !left.contains(&kept) {
                    left.push(kept);
                }
            }
            self.keys.set(*other, left);
        }
        let mut keys = keymap.keys(action).to_vec();
        keys.push(key);
        self.keys.set(action, keys);
    }

    /// Takes `key` from `action`, or every key for `None`; an action that must keep one refuses,
    /// and the error is the text to show.
    pub fn remove_key(&mut self, action: Action, key: Option<KeyTrigger>) -> Result<(), String> {
        let left: Vec<KeyTrigger> = match key {
            Some(key) => self
                .keymap()
                .keys(action)
                .iter()
                .copied()
                .filter(|k| *k != key)
                .collect(),
            None => Vec::new(),
        };
        if !action.takes(&left) {
            return Err(format!("「{}」至少要有一個按鍵。", action.label()));
        }
        self.keys.set(action, left);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymap::parse_list;

    fn key(text: &str) -> KeyTrigger {
        KeyTrigger::parse(text).unwrap()
    }

    fn keys(text: &str) -> Vec<KeyTrigger> {
        parse_list(text).unwrap()
    }

    #[test]
    fn a_recorded_key_is_added_after_the_actions_keys() {
        let mut settings = Settings::defaults(Platform::Windows);
        let adding =
            |settings: &Settings| settings.adding_key(Action::Commit, key("f8"), Platform::Windows);
        assert_eq!(adding(&settings), Adding::Add);
        settings.add_key(Action::Commit, key("f8"), &[]);
        assert_eq!(
            settings.keys.get(Action::Commit),
            Some(keys("enter, f8").as_slice())
        );
        assert_eq!(adding(&settings), Adding::Nothing);
    }

    #[test]
    fn keys_an_action_cannot_take_are_refused() {
        let settings = Settings::defaults(Platform::Windows);
        let adding = |action, text: &str| settings.adding_key(action, key(text), Platform::Windows);
        assert_eq!(
            adding(Action::Commit, "a"),
            Adding::Refused("「A」不能給「送出」：組字時要用這個鍵打字。".to_owned())
        );
        assert!(matches!(
            adding(Action::ToggleMode, "a"),
            Adding::Refused(_)
        ));
        assert!(matches!(
            adding(Action::Commit, "tap:shift_l"),
            Adding::Refused(_)
        ));
    }

    #[test]
    fn a_key_of_another_action_moves_when_the_user_agrees() {
        let mut settings = Settings::defaults(Platform::Windows);
        assert_eq!(
            settings.adding_key(Action::Commit, key("ctrl+g"), Platform::Windows),
            Adding::Add
        );
        settings.keys.set(Action::Cancel, keys("escape, ctrl+g"));
        let adding = settings.adding_key(Action::Commit, key("ctrl+g"), Platform::Windows);
        assert_eq!(
            adding,
            Adding::Ask {
                warnings: Vec::new(),
                question: "「Ctrl＋G」已用於「清除標記或組字」，要改給「送出」？".to_owned(),
                take_from: vec![Action::Cancel],
            }
        );
        settings.add_key(Action::Commit, key("ctrl+g"), &[Action::Cancel]);
        assert_eq!(
            settings.keys.get(Action::Cancel),
            Some(keys("escape").as_slice())
        );
        assert!(
            settings
                .keymap()
                .keys(Action::Commit)
                .contains(&key("ctrl+g"))
        );
        // Escape is all Cancel has left: it cannot be taken.
        assert_eq!(
            settings.adding_key(Action::Home, key("escape"), Platform::Windows),
            Adding::Refused("「Esc」是「清除標記或組字」唯一的按鍵，請先給它其他按鍵。".to_owned())
        );
    }

    /// Gives `taken` to the punctuation toggle after the question, as the settings windows do.
    fn move_to_punctuation(settings: &mut Settings, taken: &str) {
        let adding = settings.adding_key(Action::TogglePunctuation, key(taken), Platform::MacOs);
        let Adding::Ask { take_from, .. } = adding else {
            panic!("{taken}: {adding:?}");
        };
        assert_eq!(take_from, [Action::ToggleMode]);
        settings.add_key(Action::TogglePunctuation, key(taken), &take_from);
        assert!(
            settings
                .keymap()
                .keys(Action::TogglePunctuation)
                .contains(&key(taken))
        );
    }

    #[test]
    fn taking_one_shift_leaves_the_other() {
        for (taken, left) in [
            ("tap:shift_l", "tap:shift_r"),
            ("tap:shift_r", "tap:shift_l"),
        ] {
            // The mode key comes from shift_toggle until it has a line of its own.
            let mut settings = Settings::defaults(Platform::MacOs);
            assert!(settings.keys.get(Action::ToggleMode).is_none());
            move_to_punctuation(&mut settings, taken);
            assert_eq!(
                settings.keys.get(Action::ToggleMode),
                Some(keys(left).as_slice())
            );
            settings.keys.clear(Action::ToggleMode);
            assert_eq!(
                settings.keymap().keys(Action::ToggleMode),
                keys("tap:shift")
            );
        }
    }

    #[test]
    fn other_taps_are_taken_whole() {
        for (had, taken, left) in [
            ("tap:shift", "tap:shift", ""),
            ("tap:shift_l, ctrl+f8", "tap:shift", "ctrl+f8"),
            ("tap:shift_r, ctrl+f8", "tap:shift", "ctrl+f8"),
            ("tap:shift_l, tap:shift_r", "tap:shift_l", "tap:shift_r"),
            ("tap:shift, tap:shift_l", "tap:shift_r", "tap:shift_l"),
            ("tap:ctrl_l, tap:ctrl_r", "tap:ctrl_l", "tap:ctrl_r"),
        ] {
            let mut settings = Settings::defaults(Platform::MacOs);
            settings.keys.set(Action::ToggleMode, keys(had));
            move_to_punctuation(&mut settings, taken);
            let left = if left.is_empty() {
                Vec::new()
            } else {
                keys(left)
            };
            assert_eq!(settings.keymap().keys(Action::ToggleMode), left, "{had}");
        }
    }

    #[test]
    fn warnings_are_confirmed() {
        let settings = Settings::defaults(Platform::Windows);
        assert_eq!(
            settings.adding_key(Action::ToggleMode, key("ctrl+space"), Platform::Windows),
            Adding::Ask {
                warnings: vec!["Windows 用來開關輸入法，可能收不到。".to_owned()],
                question: "仍要把「Ctrl＋Space」給「切換中英」？".to_owned(),
                take_from: Vec::new(),
            }
        );
    }

    #[test]
    fn removing_keys_keeps_one_for_required_actions() {
        let mut settings = Settings::defaults(Platform::Windows);
        let refused = Err("「送出」至少要有一個按鍵。".to_owned());
        assert_eq!(settings.remove_key(Action::Commit, None), refused);
        assert_eq!(
            settings.remove_key(Action::Commit, Some(key("enter"))),
            refused
        );
        assert!(settings.keys.get(Action::Commit).is_none());
        settings
            .remove_key(Action::CandidateNext, Some(key("right")))
            .unwrap();
        assert_eq!(
            settings.keys.get(Action::CandidateNext),
            Some(keys("down").as_slice())
        );
        settings.remove_key(Action::OpenCandidates, None).unwrap();
        assert_eq!(settings.keys.get(Action::OpenCandidates), Some(&[][..]));
        // Removing the mode key also covers the Shift taps that came from shift_toggle.
        settings.remove_key(Action::ToggleMode, None).unwrap();
        assert!(settings.keymap().keys(Action::ToggleMode).is_empty());
        assert_eq!(Action::ToggleMode.taps().len(), 5);
        assert!(Action::Commit.taps().is_empty());
    }

    #[test]
    fn a_key_macos_reserves_is_confirmed_with_mac_labels() {
        let settings = Settings::defaults(Platform::MacOs);
        assert_eq!(
            settings.adding_key(Action::ToggleMode, key("ctrl+space"), Platform::MacOs),
            Adding::Ask {
                warnings: vec!["macOS 用來切換輸入來源，可能收不到。".to_owned()],
                question: "仍要把「⌃Space」給「切換中英」？".to_owned(),
                take_from: Vec::new(),
            }
        );
    }

    #[test]
    fn removing_a_mac_preset_key_keeps_the_others() {
        let mut settings = Settings::defaults(Platform::MacOs);
        assert_eq!(
            settings.keymap().keys(Action::Backspace),
            keys("backspace, ctrl+h")
        );
        settings
            .remove_key(Action::Backspace, Some(key("ctrl+h")))
            .unwrap();
        assert_eq!(
            settings.keys.get(Action::Backspace),
            Some(keys("backspace").as_slice())
        );
        assert_eq!(
            settings.remove_key(Action::Backspace, Some(key("backspace"))),
            Err("「刪除前一個字」至少要有一個按鍵。".to_owned())
        );
        assert_eq!(settings.keymap().keys(Action::Backspace), keys("backspace"));
        assert_eq!(
            settings.remove_key(Action::Commit, Some(key("enter"))),
            Err("「送出」至少要有一個按鍵。".to_owned())
        );
        assert!(settings.keys.get(Action::Commit).is_none());
    }

    #[test]
    fn a_mac_preset_key_of_another_action_moves() {
        let mut settings = Settings::defaults(Platform::MacOs);
        let adding = settings.adding_key(Action::Home, key("ctrl+d"), Platform::MacOs);
        assert_eq!(
            adding,
            Adding::Ask {
                warnings: Vec::new(),
                question: "「⌃D」已用於「刪除後一個字」，要改給「游標到開頭」？".to_owned(),
                take_from: vec![Action::Delete],
            }
        );
        settings.add_key(Action::Home, key("ctrl+d"), &[Action::Delete]);
        assert_eq!(settings.keymap().keys(Action::Delete), keys("delete"));
        assert_eq!(
            settings.keymap().keys(Action::Home),
            keys("home, ctrl+a, ctrl+d")
        );
    }
}
