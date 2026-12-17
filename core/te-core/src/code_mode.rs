//! Developer Code mode: app detection, built-in IDE matching, session overrides, and in-memory
//! recent applications (docs/adr/0042-code-mode.md).

use std::collections::BTreeMap;

use crate::engine::Mode;

/// Maximum number of recently focused non-generic application identifiers kept in memory.
pub const MAX_RECENT_APPS: usize = 10;

/// Result of checking which rule currently governs an application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeAppRuleStatus {
    /// Not matched by any rule.
    None,
    /// Enabled automatically by `BUILTIN_IDE_APPS` or terminal detection.
    BuiltIn,
    /// Explicitly included in `code_mode_apps` (with optional per-app entry override).
    Included(Option<CodeModeEntry>),
    /// Explicitly excluded by `code_mode_exclude_apps`.
    Excluded,
}

/// Mutation to apply to an app entry across `code_mode_apps` and `code_mode_exclude_apps`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeAppRuleAction {
    /// Include in `code_mode_apps` with an optional per-app entry override, removing from exclude.
    Include(Option<CodeModeEntry>),
    /// Add to `code_mode_exclude_apps`, removing from include.
    Exclude,
    /// Remove matching rules from both lists.
    Clear,
}

/// A parsed entry in `code_mode_apps`: `<pattern>` or `<pattern>:<smart|english>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeAppRule {
    pub pattern: String,
    pub entry: Option<CodeModeEntry>,
}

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
/// Patterns are lowercase; `*` matches any substring. Compared against both the full app ID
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
    "com.google.android.studio",
    "com.google.antigravity",
    "com.trae.app",
    "dev.kiro.ide",
    "com.posit.positron",
    "com.jetbrains.*",
    "com.sublimetext.*",
    "com.neovide.neovide",
    "org.vim.macvim",
    "org.gnu.emacs",
    "dev.lapce.lapce",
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
    "io.tabby",
    "com.raphaelamorim.rio",
    "dev.commandline.waveterm",
    "com.termius-dmg.mac",
    "org.python.idle",
    // Windows executables
    "code.exe",
    "code - insiders.exe",
    "codium.exe",
    "cursor.exe",
    "windsurf.exe",
    "antigravity.exe",
    "zed.exe",
    "devenv.exe",
    "studio64.exe",
    "idea64.exe",
    "pycharm64.exe",
    "clion64.exe",
    "rustrover64.exe",
    "webstorm64.exe",
    "goland64.exe",
    "rider64.exe",
    "datagrip64.exe",
    "phpstorm64.exe",
    "rubymine64.exe",
    "fleet.exe",
    "trae.exe",
    "kiro.exe",
    "positron.exe",
    "sublime_text.exe",
    "notepad++.exe",
    "neovide.exe",
    "gvim.exe",
    "nvim.exe",
    "nvim-qt.exe",
    "emacs.exe",
    "runemacs.exe",
    "hx.exe",
    "lapce.exe",
    "windowsterminal.exe",
    "wt.exe",
    "wezterm-gui.exe",
    "alacritty.exe",
    "ghostty.exe",
    "kitty.exe",
    "tabby.exe",
    "rio.exe",
    "waveterm.exe",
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
    "antigravity",
    "zed",
    "zed-editor",
    "android-studio",
    "studio",
    "studio.sh",
    "trae",
    "kiro",
    "positron",
    "fleet",
    "jetbrains-*",
    "subl",
    "sublime_text",
    "neovide",
    "nvim",
    "nvim-qt",
    "gvim",
    "vim",
    "hx",
    "helix",
    "lapce",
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
    "tabby",
    "rio",
    "waveterm",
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

fn wildcard_match(text: &str, pattern: &str) -> bool {
    if !pattern.chars().any(|c| c != '*') {
        return false;
    }
    if !pattern.contains('*') {
        return text == pattern;
    }
    let t: Vec<char> = text.chars().collect();
    let p: Vec<char> = pattern.chars().collect();
    let (mut ti, mut pi) = (0usize, 0usize);
    let mut star_pi: Option<usize> = None;
    let mut star_ti = 0usize;
    while ti < t.len() {
        if pi < p.len() && p[pi] == '*' {
            star_pi = Some(pi);
            star_ti = ti;
            pi += 1;
        } else if pi < p.len() && p[pi] == t[ti] {
            ti += 1;
            pi += 1;
        } else if let Some(sp) = star_pi {
            pi = sp + 1;
            star_ti += 1;
            ti = star_ti;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

fn pattern_matches(candidate: &str, pattern: &str) -> bool {
    let candidate = candidate.trim().to_ascii_lowercase();
    let pattern = pattern.trim().to_ascii_lowercase();
    if candidate.is_empty() || pattern.is_empty() {
        return false;
    }
    let basename = candidate.rsplit(['/', '\\']).next().unwrap_or(&candidate);
    wildcard_match(&candidate, &pattern) || wildcard_match(basename, &pattern)
}

/// Parses one entry of `code_mode_apps`, accepting optional `:smart` or `:english` suffix.
pub fn parse_app_rule(raw: &str) -> Option<CodeAppRule> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control() || c == '=') {
        return None;
    }
    if let Some((prefix, suffix)) = trimmed.rsplit_once(':') {
        let suffix_trimmed = suffix.trim();
        if suffix_trimmed.eq_ignore_ascii_case("smart")
            || suffix_trimmed.eq_ignore_ascii_case("english")
        {
            let pattern = prefix.trim();
            if pattern.is_empty() || !pattern.chars().any(|c| c != '*') {
                return None;
            }
            return Some(CodeAppRule {
                pattern: pattern.to_owned(),
                entry: CodeModeEntry::parse(suffix_trimmed),
            });
        }
    }
    if !trimmed.chars().any(|c| c != '*') {
        return None;
    }
    Some(CodeAppRule {
        pattern: trimmed.to_owned(),
        entry: None,
    })
}

pub fn format_app_rule(pattern: &str, entry: Option<CodeModeEntry>) -> String {
    match entry {
        Some(mode) => format!("{pattern}:{}", mode.name()),
        None => pattern.to_owned(),
    }
}

/// Whether `app_id` matches an entry in [`BUILTIN_IDE_APPS`].
pub fn matches_builtin_ide(app_id: &str) -> bool {
    let Some(id) = normalize_app_id(app_id) else {
        return false;
    };
    BUILTIN_IDE_APPS.iter().any(|pat| pattern_matches(&id, pat))
}

/// Returns the effective [`CodeModeEntry`] when the current target should activate Code mode,
/// or `None` when Code mode should not automatically activate.
pub fn match_app_entry(
    app_id: Option<&str>,
    is_terminal: bool,
    auto_ide: bool,
    apps: &[String],
    exclude_apps: &[String],
    default_entry: CodeModeEntry,
) -> Option<CodeModeEntry> {
    let normalized = app_id.and_then(normalize_app_id);
    if let Some(id) = normalized.as_deref()
        && exclude_apps.iter().any(|pat| pattern_matches(id, pat))
    {
        return None;
    }
    if let Some(id) = normalized.as_deref()
        && let Some(rule) = apps
            .iter()
            .filter_map(|raw| parse_app_rule(raw))
            .find(|rule| pattern_matches(id, &rule.pattern))
    {
        return Some(rule.entry.unwrap_or(default_entry));
    }
    if !auto_ide {
        return None;
    }
    if is_terminal
        || normalized
            .as_deref()
            .is_some_and(|id| BUILTIN_IDE_APPS.iter().any(|pat| pattern_matches(id, pat)))
    {
        return Some(default_entry);
    }
    None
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
    match_app_entry(
        app_id,
        is_terminal,
        auto_ide,
        apps,
        exclude_apps,
        CodeModeEntry::Smart,
    )
    .is_some()
}

/// Reports which rule currently applies to `app_id` / `is_terminal`.
pub fn app_rule_status(
    app_id: Option<&str>,
    is_terminal: bool,
    auto_ide: bool,
    apps: &[String],
    exclude_apps: &[String],
) -> CodeAppRuleStatus {
    let normalized = app_id.and_then(normalize_app_id);
    if let Some(id) = normalized.as_deref()
        && exclude_apps.iter().any(|pat| pattern_matches(id, pat))
    {
        return CodeAppRuleStatus::Excluded;
    }
    if let Some(id) = normalized.as_deref()
        && let Some(rule) = apps
            .iter()
            .filter_map(|raw| parse_app_rule(raw))
            .find(|rule| pattern_matches(id, &rule.pattern))
    {
        return CodeAppRuleStatus::Included(rule.entry);
    }
    if auto_ide
        && (is_terminal
            || normalized
                .as_deref()
                .is_some_and(|id| BUILTIN_IDE_APPS.iter().any(|pat| pattern_matches(id, pat))))
    {
        return CodeAppRuleStatus::BuiltIn;
    }
    CodeAppRuleStatus::None
}

fn canonical_rule(raw_app_id: &str) -> Option<CodeAppRule> {
    let normalized = normalize_app_id(raw_app_id)?;
    let trimmed = if normalized.contains(['/', '\\']) {
        normalized
            .rsplit(['/', '\\'])
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or(&normalized)
            .to_owned()
    } else {
        normalized
    };
    let rule = parse_app_rule(&trimmed)?;
    if is_generic_client(&rule.pattern) {
        return None;
    }
    Some(rule)
}

/// Mutates `apps` and `exclude_apps` mutually exclusively for `raw_app_id`.
/// Returns `false` if `raw_app_id` is empty, generic, or invalid.
pub fn apply_app_rule(
    apps: &mut Vec<String>,
    exclude_apps: &mut Vec<String>,
    raw_app_id: &str,
    action: CodeAppRuleAction,
) -> bool {
    let Some(rule) = canonical_rule(raw_app_id) else {
        return false;
    };
    apps.retain(|existing| {
        parse_app_rule(existing)
            .is_none_or(|existing_rule| !existing_rule.pattern.eq_ignore_ascii_case(&rule.pattern))
    });
    exclude_apps.retain(|existing| !existing.trim().eq_ignore_ascii_case(&rule.pattern));
    match action {
        CodeAppRuleAction::Include(entry) => {
            apps.push(format_app_rule(&rule.pattern, entry.or(rule.entry)));
        }
        CodeAppRuleAction::Exclude => exclude_apps.push(rule.pattern),
        CodeAppRuleAction::Clear => {}
    }
    true
}

/// Parses a comma-separated list of application IDs or patterns from settings text. Returns
/// `None` if an entry contains control characters or `=`, or is bare `*`. Empty or `none` clears.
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
        if item.chars().any(|c| c.is_control() || c == '=') || !item.chars().any(|c| c != '*') {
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

/// Parses a comma-separated `code_mode_apps` list supporting `:smart` / `:english` suffixes.
pub fn parse_code_apps_list(text: &str) -> Option<Vec<String>> {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
        return Some(Vec::new());
    }
    let mut rules: Vec<CodeAppRule> = Vec::new();
    for raw in trimmed.split(',') {
        if raw.trim().is_empty() {
            continue;
        }
        let rule = parse_app_rule(raw)?;
        if let Some(existing) = rules
            .iter_mut()
            .find(|r| r.pattern.eq_ignore_ascii_case(&rule.pattern))
        {
            *existing = rule;
        } else {
            rules.push(rule);
        }
    }
    Some(
        rules
            .into_iter()
            .map(|r| format_app_rule(&r.pattern, r.entry))
            .collect(),
    )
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

    /// Clears any session-only manual Code mode override for the current application.
    pub fn clear_manual_override(&mut self, app_id: Option<&str>, is_terminal: bool) {
        if let Some(key) = Self::override_key(app_id, is_terminal) {
            self.manual_overrides.remove(&key);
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

        let matched_entry =
            match_app_entry(app_id, is_terminal, auto_ide, apps, exclude_apps, entry);
        let matched = matched_entry.is_some();
        let manual = Self::override_key(app_id, is_terminal)
            .and_then(|k| self.manual_overrides.get(&k).copied());
        let code_mode = manual.unwrap_or(matched);
        let effective_entry = matched_entry.unwrap_or(entry);

        let mut force_mode = None;
        if app_scope {
            self.saved_global_mode = None;
            self.in_auto_english = false;
            if code_mode && effective_entry == CodeModeEntry::English && app_mode_uninitialized {
                force_mode = Some(Mode::English);
            }
        } else if code_mode && effective_entry == CodeModeEntry::English {
            if !self.in_auto_english {
                self.saved_global_mode = Some(current_mode);
                self.in_auto_english = true;
                force_mode = Some(Mode::English);
            }
        } else if self.in_auto_english {
            force_mode = self.saved_global_mode.take();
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

    #[test]
    fn general_wildcards_per_app_entries_and_rule_mutations() {
        assert!(matches_app(
            Some("io.github.foo.terminal.app"),
            false,
            true,
            &["*terminal*".to_owned()],
            &[],
        ));
        assert!(matches_app(
            Some("code-canary"),
            false,
            true,
            &["code-*".to_owned()],
            &[],
        ));
        assert!(!matches_app(
            Some("com.apple.Safari"),
            false,
            true,
            &["*".to_owned()],
            &[],
        ));

        let parsed = parse_code_apps_list(
            " com.example.A:ENGLISH , com.example.b:smart , com.example.A:smart , foo* ",
        )
        .unwrap();
        assert_eq!(
            parsed,
            vec!["com.example.A:smart", "com.example.b:smart", "foo*"]
        );

        let mut tracker = CodeModeTracker::new();
        let apps = vec![
            "com.apple.Terminal:english".to_owned(),
            "com.microsoft.VSCode:smart".to_owned(),
        ];
        // Enter Terminal -> forced English while saving Smart.
        assert_eq!(
            tracker.focus_app(
                Some("com.apple.Terminal"),
                false,
                true,
                CodeModeEntry::Smart,
                &apps,
                &[],
                Mode::Smart,
                false,
                false,
            ),
            AppFocusDecision {
                code_mode: true,
                force_mode: Some(Mode::English),
            }
        );
        // Move directly to VSCode:smart (with same settings) -> restores Smart while keeping code_mode = true.
        assert_eq!(
            tracker.focus_app(
                Some("com.microsoft.VSCode"),
                false,
                true,
                CodeModeEntry::Smart,
                &apps,
                &[],
                Mode::English,
                false,
                false,
            ),
            AppFocusDecision {
                code_mode: true,
                force_mode: Some(Mode::Smart),
            }
        );

        let mut inc = vec!["com.example.Editor:english".to_owned()];
        let mut exc = Vec::new();
        assert!(!apply_app_rule(
            &mut inc,
            &mut exc,
            "*",
            CodeAppRuleAction::Exclude
        ));
        assert!(!apply_app_rule(
            &mut inc,
            &mut exc,
            "xim",
            CodeAppRuleAction::Include(None)
        ));
        assert!(apply_app_rule(
            &mut inc,
            &mut exc,
            "com.example.Editor",
            CodeAppRuleAction::Exclude
        ));
        assert!(inc.is_empty());
        assert_eq!(exc, vec!["com.example.Editor"]);
        assert_eq!(
            app_rule_status(Some("com.example.Editor"), false, true, &inc, &exc),
            CodeAppRuleStatus::Excluded
        );
        assert!(apply_app_rule(
            &mut inc,
            &mut exc,
            "com.example.Editor",
            CodeAppRuleAction::Clear
        ));
        assert!(inc.is_empty() && exc.is_empty());
        assert!(apply_app_rule(
            &mut inc,
            &mut exc,
            "com.apple.Terminal:english",
            CodeAppRuleAction::Include(None)
        ));
        assert_eq!(inc, vec!["com.apple.Terminal:english"]);
        assert!(apply_app_rule(
            &mut inc,
            &mut exc,
            "com.apple.Terminal",
            CodeAppRuleAction::Include(None)
        ));
        assert_eq!(inc, vec!["com.apple.Terminal"]);
        assert_eq!(
            app_rule_status(Some("com.microsoft.VSCode"), false, true, &inc, &exc),
            CodeAppRuleStatus::BuiltIn
        );
    }
}
