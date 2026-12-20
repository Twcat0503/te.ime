//! Game mode: which applications are games, the user's rules for them, and session overrides
//! (docs/adr/0048-game-mode-minecraft.md). What game mode does to keys is the engine's.

use std::collections::BTreeMap;

use crate::code_mode::{canonical_rule, normalize_app_id, parse_app_rule, pattern_matches};

/// Games recognized by their identifier when `game_mode_auto = on`; patterns as in Code mode.
pub const BUILTIN_GAME_APPS: &[&str] = &[
    // Minecraft Bedrock Edition (Microsoft Store).
    "minecraft.windows.exe",
];

/// Java runtimes: every Java program runs as one of them, so Minecraft Java Edition is told
/// apart by its command line instead (decision 5).
pub const JAVA_LAUNCHERS: &[&str] = &["javaw.exe", "java.exe"];

/// Fixed strings of a Minecraft Java Edition command line: the vanilla main class, and a game
/// argument that mod loaders keep when they replace the main class. The command line holds the
/// player's sign-in token, so it is only searched for these and never stored or logged.
const MINECRAFT_COMMAND_LINE_MARKERS: &[&str] = &["net.minecraft.client.main.Main", "--assetIndex"];

/// Whether `app_id` is a Java runtime whose command line [`is_minecraft_command_line`] decides.
pub fn is_java_launcher(app_id: &str) -> bool {
    normalize_app_id(app_id)
        .is_some_and(|id| JAVA_LAUNCHERS.iter().any(|pat| pattern_matches(&id, pat)))
}

pub fn is_minecraft_command_line(command_line: &str) -> bool {
    MINECRAFT_COMMAND_LINE_MARKERS
        .iter()
        .any(|marker| command_line.contains(marker))
}

/// Which rule decides game mode for an application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameAppRuleStatus {
    None,
    /// A built-in game, while `game_mode_auto = on`.
    BuiltIn,
    /// In `game_mode_apps`.
    Included,
    /// In `game_mode_exclude_apps`.
    Excluded,
}

/// A change to the rules of one application across `game_mode_apps` and
/// `game_mode_exclude_apps`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameAppRuleAction {
    Include,
    Exclude,
    Clear,
}

/// `recognized` is a built-in game the frontend told by something other than `app_id`: the
/// Minecraft Java Edition command line. Exclusions win, then the user's apps, then the
/// built-in games.
pub fn game_app_rule_status(
    app_id: Option<&str>,
    recognized: bool,
    auto: bool,
    apps: &[String],
    exclude_apps: &[String],
) -> GameAppRuleStatus {
    let normalized = app_id.and_then(normalize_app_id);
    let matches_any = |patterns: &[String]| {
        normalized
            .as_deref()
            .is_some_and(|id| patterns.iter().any(|pat| pattern_matches(id, pat)))
    };
    if matches_any(exclude_apps) {
        return GameAppRuleStatus::Excluded;
    }
    if matches_any(apps) {
        return GameAppRuleStatus::Included;
    }
    let builtin = recognized
        || normalized
            .as_deref()
            .is_some_and(|id| BUILTIN_GAME_APPS.iter().any(|pat| pattern_matches(id, pat)));
    if auto && builtin {
        return GameAppRuleStatus::BuiltIn;
    }
    GameAppRuleStatus::None
}

pub fn matches_game_app(
    app_id: Option<&str>,
    recognized: bool,
    auto: bool,
    apps: &[String],
    exclude_apps: &[String],
) -> bool {
    matches!(
        game_app_rule_status(app_id, recognized, auto, apps, exclude_apps),
        GameAppRuleStatus::BuiltIn | GameAppRuleStatus::Included
    )
}

/// Code mode beside game mode: off where game mode is on, whatever turned it on, since both
/// matching one application means game mode.
pub fn code_mode_beside(game_mode: bool, code_mode: bool) -> bool {
    code_mode && !game_mode
}

/// Removes every rule for `pattern` from a list, a `:smart` / `:english` suffix of Code mode
/// notwithstanding.
fn remove_rules(list: &mut Vec<String>, pattern: &str) {
    list.retain(|existing| {
        parse_app_rule(existing).is_none_or(|rule| !rule.pattern.eq_ignore_ascii_case(pattern))
    });
}

/// Applies `action` for `raw_app_id` to the game mode lists. Including it also removes it from
/// `code_mode_apps`: one application is not a rule of both (decision 6). `false`, changing
/// nothing, for an empty, generic or invalid identifier.
pub fn apply_game_app_rule(
    apps: &mut Vec<String>,
    exclude_apps: &mut Vec<String>,
    code_mode_apps: &mut Vec<String>,
    raw_app_id: &str,
    action: GameAppRuleAction,
) -> bool {
    let Some(rule) = canonical_rule(raw_app_id) else {
        return false;
    };
    remove_rules(apps, &rule.pattern);
    remove_rules(exclude_apps, &rule.pattern);
    match action {
        GameAppRuleAction::Include => {
            remove_rules(code_mode_apps, &rule.pattern);
            apps.push(rule.pattern);
        }
        GameAppRuleAction::Exclude => exclude_apps.push(rule.pattern),
        GameAppRuleAction::Clear => {}
    }
    true
}

/// Removes `raw_app_id` from `game_mode_apps` when it becomes a Code mode rule.
pub fn remove_game_app(apps: &mut Vec<String>, raw_app_id: &str) {
    if let Some(rule) = canonical_rule(raw_app_id) {
        remove_rules(apps, &rule.pattern);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SettingsSignature {
    auto: bool,
    apps: Vec<String>,
    exclude_apps: Vec<String>,
}

/// Game mode turned on or off by hand for an application, kept in memory until the settings
/// change, as Code mode keeps its own.
#[derive(Debug, Default)]
pub struct GameModeTracker {
    manual_overrides: BTreeMap<String, bool>,
    last_settings: Option<SettingsSignature>,
}

impl GameModeTracker {
    pub const fn new() -> Self {
        Self {
            manual_overrides: BTreeMap::new(),
            last_settings: None,
        }
    }

    fn override_key(app_id: Option<&str>) -> Option<String> {
        app_id
            .and_then(normalize_app_id)
            .map(|id| id.to_ascii_lowercase())
    }

    /// Whether game mode is on for the application now focused.
    pub fn focus_app(
        &mut self,
        app_id: Option<&str>,
        recognized: bool,
        auto: bool,
        apps: &[String],
        exclude_apps: &[String],
    ) -> bool {
        let next = SettingsSignature {
            auto,
            apps: apps.to_vec(),
            exclude_apps: exclude_apps.to_vec(),
        };
        if self
            .last_settings
            .as_ref()
            .is_some_and(|prev| *prev != next)
        {
            self.manual_overrides.clear();
        }
        self.last_settings = Some(next);
        let manual = Self::override_key(app_id).and_then(|key| self.manual_overrides.get(&key));
        manual
            .copied()
            .unwrap_or_else(|| matches_game_app(app_id, recognized, auto, apps, exclude_apps))
    }

    pub fn record_manual_toggle(&mut self, app_id: Option<&str>, on: bool) {
        if let Some(key) = Self::override_key(app_id) {
            self.manual_overrides.insert(key, on);
        }
    }

    pub fn clear_manual_override(&mut self, app_id: Option<&str>) {
        if let Some(key) = Self::override_key(app_id) {
            self.manual_overrides.remove(&key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| (*item).to_owned()).collect()
    }

    #[test]
    fn recognizes_minecraft_by_name_or_command_line() {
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
        assert!(is_java_launcher(r"C:\Program Files\Java\bin\javaw.exe"));
        assert!(is_java_launcher("JAVA.EXE"));
        assert!(!is_java_launcher("notepad.exe"));
        assert!(is_minecraft_command_line(
            "javaw.exe -Xmx4G net.minecraft.client.main.Main --username x"
        ));
        assert!(is_minecraft_command_line(
            "javaw.exe cpw.mods.bootstraplauncher.BootstrapLauncher --assetIndex 5"
        ));
        assert!(!is_minecraft_command_line("javaw.exe -jar tool.jar"));
    }

    #[test]
    fn user_rules_win_over_the_built_in_games() {
        let apps = list(&["game*.exe"]);
        let excluded = list(&["minecraft.windows.exe"]);
        assert_eq!(
            game_app_rule_status(Some("Game2.exe"), false, false, &apps, &[]),
            GameAppRuleStatus::Included
        );
        assert_eq!(
            game_app_rule_status(Some("Minecraft.Windows.exe"), false, true, &[], &excluded),
            GameAppRuleStatus::Excluded
        );
        assert_eq!(
            game_app_rule_status(Some("javaw.exe"), true, true, &[], &list(&["javaw.exe"])),
            GameAppRuleStatus::Excluded
        );
        assert_eq!(
            game_app_rule_status(Some("notepad.exe"), false, true, &apps, &excluded),
            GameAppRuleStatus::None
        );
    }

    #[test]
    fn rules_move_between_lists_and_leave_code_mode() {
        let mut apps = Vec::new();
        let mut excluded = Vec::new();
        let mut code = list(&["game.exe:english", "code.exe"]);
        assert!(apply_game_app_rule(
            &mut apps,
            &mut excluded,
            &mut code,
            r"C:\Games\Game.exe",
            GameAppRuleAction::Include
        ));
        assert_eq!(
            (apps.clone(), code.clone()),
            (list(&["Game.exe"]), list(&["code.exe"]))
        );
        assert!(apply_game_app_rule(
            &mut apps,
            &mut excluded,
            &mut code,
            "game.exe",
            GameAppRuleAction::Exclude
        ));
        assert_eq!(
            (apps.clone(), excluded.clone()),
            (Vec::new(), list(&["game.exe"]))
        );
        assert!(apply_game_app_rule(
            &mut apps,
            &mut excluded,
            &mut code,
            "GAME.EXE",
            GameAppRuleAction::Clear
        ));
        assert!(apps.is_empty() && excluded.is_empty());
        assert!(!apply_game_app_rule(
            &mut apps,
            &mut excluded,
            &mut code,
            "*",
            GameAppRuleAction::Include
        ));
        let mut game = list(&["code.exe", "other.exe"]);
        remove_game_app(&mut game, "Code.exe");
        assert_eq!(game, list(&["other.exe"]));
    }

    #[test]
    fn manual_toggles_last_until_the_settings_change() {
        let mut tracker = GameModeTracker::new();
        assert!(tracker.focus_app(Some("Minecraft.Windows.exe"), false, true, &[], &[]));
        tracker.record_manual_toggle(Some("Minecraft.Windows.exe"), false);
        assert!(!tracker.focus_app(Some("minecraft.windows.exe"), false, true, &[], &[]));
        tracker.record_manual_toggle(Some("notepad.exe"), true);
        assert!(tracker.focus_app(Some("notepad.exe"), false, true, &[], &[]));
        assert!(!tracker.focus_app(Some("notepad.exe"), false, false, &[], &[]));
        assert!(tracker.focus_app(Some("Minecraft.Windows.exe"), false, true, &[], &[]));
        tracker.record_manual_toggle(Some("Minecraft.Windows.exe"), false);
        tracker.clear_manual_override(Some("Minecraft.Windows.exe"));
        assert!(tracker.focus_app(Some("Minecraft.Windows.exe"), false, true, &[], &[]));
    }
}
