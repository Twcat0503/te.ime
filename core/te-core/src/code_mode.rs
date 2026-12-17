//! Developer Code mode: app detection, built-in IDE matching, session overrides, and in-memory
//! recent applications (docs/adr/0042-code-mode.md).

use std::collections::BTreeMap;

use crate::engine::Mode;

/// Maximum number of recently focused non-generic application identifiers kept in memory.
pub const MAX_RECENT_APPS: usize = 10;

/// What mode entering a matched Code application sets when switching from a non-Code app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CodeModeEntry {
    /// Keep Smart mode (with Code punctuation & identifier protection).
    #[default]
    Smart,
    /// Start in plain English mode and restore the previous mode on leaving for a non-Code app.
    English,
}

impl CodeModeEntry {
    pub const ALL: [CodeModeEntry; 2] = [CodeModeEntry::Smart, CodeModeEntry::English];

    pub fn name(self) -> &'static str {
        match self {
            CodeModeEntry::Smart => "smart",
            CodeModeEntry::English => "english",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            CodeModeEntry::Smart => "Code 智慧模式（可中英混打，半形標點）",
            CodeModeEntry::English => "進 IDE 自動切純英文（離開後還原）",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "smart" => Some(CodeModeEntry::Smart),
            "english" => Some(CodeModeEntry::English),
            _ => None,
        }
    }
}

/// Common IDEs, code editors, and terminals matched automatically when `code_mode_auto_ide = on`.
/// Patterns are lowercase; trailing `*` matches a prefix. Compared against both the full app ID
/// and its basename after `/` or `\`.
pub const BUILTIN_IDE_APPS: &[&str] = &[
    // macOS bundle IDs
    "com.microsoft.vscode",
    "com.microsoft.vscodeinsiders",
    "com.vscodium",
    "com.todesktop.230313mzl4w4u92", // Cursor
    "com.exafunction.windsurf",
    "dev.zed.zed",
    "com.apple.dt.xcode",
    "com.jetbrains.*",
    "com.sublimetext.*",
    "com.neovide.neovide",
    "org.vim.macvim",
    "com.panic.nova",
    "com.barebones.bbedit",
    "com.apple.terminal",
    "com.googlecode.iterm2",
    "com.mitchellh.ghostty",
    "io.alacritty",
    "org.alacritty",
    "net.kovidgoyal.kitty",
    "com.github.wez.wezterm",
    "dev.warp.warp-stable",
    "co.zeit.hyper",
    "org.python.idle",
    // Windows executables
    "code.exe",
    "code - insiders.exe",
    "codium.exe",
    "cursor.exe",
    "windsurf.exe",
    "zed.exe",
    "devenv.exe",
    "idea64.exe",
    "pycharm64.exe",
    "clion64.exe",
    "rustrover64.exe",
    "webstorm64.exe",
    "goland64.exe",
    "rider64.exe",
    "sublime_text.exe",
    "notepad++.exe",
    "neovide.exe",
    "gvim.exe",
    "windowsterminal.exe",
    "wt.exe",
    "wezterm-gui.exe",
    "alacritty.exe",
    "mintty.exe",
    "pwsh.exe",
    "powershell.exe",
    "cmd.exe",
    "idle.exe",
    // Linux programs / IBus client names (after stripping gtk*-im:)
    "code",
    "code-insiders",
    "codium",
    "cursor",
    "windsurf",
    "zed",
    "zed-editor",
    "jetbrains-*",
    "subl",
    "sublime_text",
    "neovide",
    "nvim",
    "nvim-qt",
    "gvim",
    "vim",
    "emacs",
    "kate",
    "gnome-terminal",
    "gnome-terminal-server",
    "org.gnome.terminal",
    "org.gnome.console",
    "kgx",
    "konsole",
    "alacritty",
    "kitty",
    "wezterm",
    "wezterm-gui",
    "ghostty",
    "foot",
    "tilix",
    "terminator",
    "xfce4-terminal",
    "xterm",
    "urxvt",
    "warp-terminal",
    "idle",
    "idle3",
];

const GENERIC_CLIENTS: &[&str] = &[
    "xim",
    "qibusinputcontext",
    "ibus-x11",
    "ibus-wayland",
    "qt",
    "gtk-im",
    "gtk2-im",
    "gtk3-im",
    "gtk4-im",
    "fake",
    "unknown",
];

const IM_PREFIXES: &[&str] = &["gtk4-im:", "gtk3-im:", "gtk2-im:", "gtk-im:"];

/// Cleans an application identifier reported by a frontend (trims whitespace and strips IBus's
/// toolkit prefix such as `gtk3-im:`).
pub fn normalize_app_id(raw: &str) -> Option<String> {
    let mut trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    for prefix in IM_PREFIXES {
        if lower.starts_with(prefix) {
            trimmed = trimmed[prefix.len()..].trim();
            break;
        }
    }
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

/// Whether `id` is a generic toolkit name that does not identify a single application.
pub fn is_generic_client(id: &str) -> bool {
    let lower = id.trim().to_ascii_lowercase();
    GENERIC_CLIENTS.iter().any(|&g| g == lower)
}

fn pattern_matches(candidate: &str, pattern: &str) -> bool {
    let candidate = candidate.trim().to_ascii_lowercase();
    let pattern = pattern.trim().to_ascii_lowercase();
    if candidate.is_empty() || pattern.is_empty() {
        return false;
    }
    let basename = candidate.rsplit(['/', '\\']).next().unwrap_or(&candidate);
    if let Some(prefix) = pattern.strip_suffix('*') {
        !prefix.is_empty() && (candidate.starts_with(prefix) || basename.starts_with(prefix))
    } else {
        candidate == pattern || basename == pattern
    }
}

/// Whether the current target is a Code application under `exclude_apps`, `apps`, `auto_ide`,
/// and `is_terminal`.
pub fn matches_app(
    app_id: Option<&str>,
    is_terminal: bool,
    auto_ide: bool,
    apps: &[String],
    exclude_apps: &[String],
) -> bool {
    let normalized = app_id.and_then(normalize_app_id);
    if let Some(id) = normalized.as_deref()
        && exclude_apps.iter().any(|pat| pattern_matches(id, pat))
    {
        return false;
    }
    if let Some(id) = normalized.as_deref()
        && apps.iter().any(|pat| pattern_matches(id, pat))
    {
        return true;
    }
    if !auto_ide {
        return false;
    }
    if is_terminal {
        return true;
    }
    normalized
        .as_deref()
        .is_some_and(|id| BUILTIN_IDE_APPS.iter().any(|pat| pattern_matches(id, pat)))
}

/// Parses a comma-separated list of application IDs or patterns from settings text. Returns
/// `None` if an entry contains control characters or `=`. Empty or `none` clears the list.
pub fn parse_app_list(text: &str) -> Option<Vec<String>> {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
        return Some(Vec::new());
    }
    let mut items: Vec<String> = Vec::new();
    for raw in trimmed.split(',') {
        let item = raw.trim();
        if item.is_empty() {
            continue;
        }
        if item.chars().any(|c| c.is_control() || c == '=') {
            return None;
        }
        if !items
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(item))
        {
            items.push(item.to_owned());
        }
    }
    Some(items)
}

pub fn format_app_list(apps: &[String]) -> String {
    apps.join(", ")
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SettingsSignature {
    auto_ide: bool,
    entry: CodeModeEntry,
    apps: Vec<String>,
    exclude_apps: Vec<String>,
}

/// Outcome of focusing an application for Code mode and automatic mode switching.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppFocusDecision {
    pub code_mode: bool,
    /// When `Some`, update the engine's `Mode` accordingly.
    pub force_mode: Option<Mode>,
}

/// Tracks in-memory per-app manual Code mode overrides, recent non-generic apps, and
/// save/restore state for `code_mode_entry = english` (privacy: never logs or writes to disk).
#[derive(Debug, Default)]
pub struct CodeModeTracker {
    recent_apps: Vec<String>,
    manual_overrides: BTreeMap<String, bool>,
    last_settings: Option<SettingsSignature>,
    saved_global_mode: Option<Mode>,
    in_auto_english: bool,
}

impl CodeModeTracker {
    pub const fn new() -> Self {
        Self {
            recent_apps: Vec::new(),
            manual_overrides: BTreeMap::new(),
            last_settings: None,
            saved_global_mode: None,
            in_auto_english: false,
        }
    }

    /// Most recent first, capped at [`MAX_RECENT_APPS`].
    pub fn recent_apps(&self) -> &[String] {
        &self.recent_apps
    }

    fn override_key(app_id: Option<&str>, is_terminal: bool) -> Option<String> {
        if let Some(id) = app_id.and_then(normalize_app_id) {
            return Some(format!("app:{}", id.to_ascii_lowercase()));
        }
        is_terminal.then(|| "__terminal__".to_owned())
    }

    fn record_recent(&mut self, app_id: Option<&str>) {
        let Some(id) = app_id.and_then(normalize_app_id) else {
            return;
        };
        if is_generic_client(&id) {
            return;
        }
        let lower = id.to_ascii_lowercase();
        let entry = if id.contains(['/', '\\']) {
            id.rsplit(['/', '\\'])
                .next()
                .filter(|base| !base.is_empty())
                .unwrap_or(&id)
        } else {
            &id
        }
        .to_owned();
        self.recent_apps.retain(|existing| {
            existing.to_ascii_lowercase() != lower && !existing.eq_ignore_ascii_case(&entry)
        });
        self.recent_apps.insert(0, entry);
        self.recent_apps.truncate(MAX_RECENT_APPS);
    }

    /// Clears manual overrides when settings changed so edited Code mode lists apply immediately.
    pub fn sync_settings(
        &mut self,
        auto_ide: bool,
        entry: CodeModeEntry,
        apps: &[String],
        exclude_apps: &[String],
    ) {
        let next = SettingsSignature {
            auto_ide,
            entry,
            apps: apps.to_vec(),
            exclude_apps: exclude_apps.to_vec(),
        };
        if let Some(prev) = &self.last_settings {
            if prev.auto_ide != next.auto_ide
                || prev.apps != next.apps
                || prev.exclude_apps != next.exclude_apps
            {
                self.manual_overrides.clear();
            }
            if prev.entry != next.entry {
                self.saved_global_mode = None;
                self.in_auto_english = false;
            }
        }
        self.last_settings = Some(next);
    }

    /// Records an explicit manual Code mode toggle by the user for the current application.
    pub fn record_manual_toggle(&mut self, app_id: Option<&str>, is_terminal: bool, on: bool) {
        if let Some(key) = Self::override_key(app_id, is_terminal) {
            self.manual_overrides.insert(key, on);
        }
    }

    /// Computes effective `code_mode` and optional mode change when focusing an app.
    ///
    /// - `app_mode_uninitialized`: under `mode_scope = app`, whether this app does not yet have a
    ///   stored mode in the host process.
    #[allow(clippy::too_many_arguments)]
    pub fn focus_app(
        &mut self,
        app_id: Option<&str>,
        is_terminal: bool,
        auto_ide: bool,
        entry: CodeModeEntry,
        apps: &[String],
        exclude_apps: &[String],
        current_mode: Mode,
        app_scope: bool,
        app_mode_uninitialized: bool,
    ) -> AppFocusDecision {
        self.sync_settings(auto_ide, entry, apps, exclude_apps);
        self.record_recent(app_id);

        let matched = matches_app(app_id, is_terminal, auto_ide, apps, exclude_apps);
        let manual = Self::override_key(app_id, is_terminal)
            .and_then(|k| self.manual_overrides.get(&k).copied());
        let code_mode = manual.unwrap_or(matched);

        let mut force_mode = None;
        if app_scope {
            self.saved_global_mode = None;
            self.in_auto_english = false;
            if code_mode && entry == CodeModeEntry::English && app_mode_uninitialized {
                force_mode = Some(Mode::English);
            }
        } else if entry == CodeModeEntry::English {
            if code_mode {
                if !self.in_auto_english {
                    self.saved_global_mode = Some(current_mode);
                    self.in_auto_english = true;
                    force_mode = Some(Mode::English);
                }
            } else if self.in_auto_english {
                force_mode = self.saved_global_mode.take();
                self.in_auto_english = false;
            }
        } else {
            self.saved_global_mode = None;
            self.in_auto_english = false;
        }

        AppFocusDecision {
            code_mode,
            force_mode,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_builtin_wildcards_paths_and_exclusions() {
        assert!(matches_app(
            Some("com.microsoft.VSCode"),
            false,
            true,
            &[],
            &[]
        ));
        assert!(matches_app(
            Some("com.jetbrains.rustrover"),
            false,
            true,
            &[],
            &[]
        ));
        assert!(matches_app(
            Some(r"C:\Users\dev\AppData\Local\Programs\cursor\Cursor.exe"),
            false,
            true,
            &[],
            &[]
        ));
        assert!(matches_app(
            Some("gtk3-im:gnome-terminal-server"),
            false,
            true,
            &[],
            &[]
        ));
        assert!(matches_app(Some("anything"), true, true, &[], &[]));
        assert!(!matches_app(
            Some("com.apple.Safari"),
            false,
            true,
            &[],
            &[]
        ));

        // Exclusions override both built-in IDEs and custom apps.
        assert!(!matches_app(
            Some("com.microsoft.VSCode"),
            false,
            true,
            &["com.microsoft.VSCode".to_owned()],
            &["com.microsoft.vscode".to_owned()],
        ));
        assert!(!matches_app(
            Some("gnome-terminal"),
            true,
            true,
            &[],
            &["gnome-terminal".to_owned()],
        ));
        // Custom list still matches when `auto_ide = false`.
        assert!(matches_app(
            Some("org.obsidian.md"),
            false,
            false,
            &["org.obsidian.md".to_owned()],
            &[],
        ));
    }

    #[test]
    fn app_list_round_trips_and_deduplicates() {
        let parsed = parse_app_list(" com.example.Editor , COM.EXAMPLE.EDITOR , foo* ").unwrap();
        assert_eq!(parsed, vec!["com.example.Editor", "foo*"]);
        assert_eq!(format_app_list(&parsed), "com.example.Editor, foo*");
        assert_eq!(parse_app_list("none"), Some(Vec::new()));
        assert_eq!(parse_app_list("bad=value"), None);
    }

    #[test]
    fn tracker_remembers_recent_apps_manual_overrides_and_english_restore() {
        let mut tracker = CodeModeTracker::new();
        // Enter VS Code with entry=English from Smart mode -> switches to English and saves Smart.
        let d1 = tracker.focus_app(
            Some("com.microsoft.VSCode"),
            false,
            true,
            CodeModeEntry::English,
            &[],
            &[],
            Mode::Smart,
            false,
            false,
        );
        assert_eq!(
            d1,
            AppFocusDecision {
                code_mode: true,
                force_mode: Some(Mode::English)
            }
        );

        // Leave to Safari -> restores Smart mode.
        let d2 = tracker.focus_app(
            Some("com.apple.Safari"),
            false,
            true,
            CodeModeEntry::English,
            &[],
            &[],
            Mode::English,
            false,
            false,
        );
        assert_eq!(
            d2,
            AppFocusDecision {
                code_mode: false,
                force_mode: Some(Mode::Smart)
            }
        );

        // Manual override in Safari sticks on subsequent focus.
        tracker.record_manual_toggle(Some("com.apple.Safari"), false, true);
        let d3 = tracker.focus_app(
            Some("com.apple.Safari"),
            false,
            true,
            CodeModeEntry::Smart,
            &[],
            &[],
            Mode::Smart,
            false,
            false,
        );
        assert!(d3.code_mode);

        // Generic clients are skipped in recent_apps, and recent_apps caps at MAX_RECENT_APPS.
        tracker.focus_app(
            Some("xim"),
            false,
            true,
            CodeModeEntry::Smart,
            &[],
            &[],
            Mode::Smart,
            false,
            false,
        );
        assert!(!tracker.recent_apps().iter().any(|a| a == "xim"));
        for i in 0..15 {
            tracker.focus_app(
                Some(&format!("com.example.app{i}")),
                false,
                true,
                CodeModeEntry::Smart,
                &[],
                &[],
                Mode::Smart,
                false,
                false,
            );
        }
        assert_eq!(tracker.recent_apps().len(), MAX_RECENT_APPS);
        assert_eq!(tracker.recent_apps()[0], "com.example.app14");
    }
}
