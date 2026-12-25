//! The user settings file every frontend reads (docs/adr/0023-user-settings.md): one UTF-8
//! `key = value` file per user, parsed here so all platforms accept and reject the same text.

use std::borrow::Cow;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use crate::code_mode::{
    CodeAppRuleAction, CodeModeEntry, apply_app_rule, format_app_list, matches_app, parse_app_list,
    parse_code_apps_list,
};
use crate::engine::{
    BareInitial, CandidateAnchor, CapsLockCase, CursorAfterChoose, DEFAULT_ENGLISH_MIN_CHARS,
    DEFAULT_SHIFT_TAP_TIMEOUT_MS, Engine, EnglishAppendSpace, Mode, ModeSwitchComposition,
    ShiftToggle, default_game_command_keys,
};
use crate::english::CaseVariants;
use crate::game_mode::{GameAppRuleAction, apply_game_app_rule, remove_game_app};
use crate::key::Hotkey;
use crate::keymap::{
    Action, Bindings, KeyTrigger, Keymap, Preset, SelectKeys, list_to_text, parse_list,
};
use crate::log_target;
use crate::plugins::valid_id;
use std::collections::BTreeMap;

use crate::punctuation::{
    MarkSet, ModPunctKey, ModPunctOverride, PunctOverride, PunctuationMap, PunctuationPreset,
    format_mod_punct_override, format_punct_key, format_punct_override, parse_mod_punct_override,
    parse_punct_key, parse_punct_override,
};
use crate::user_files::{Lock, hold};
use crate::zhuyin::{KEYMAPS_DIR, ZhuyinLayout, ZhuyinLayoutSpec};

mod transfer;

pub use transfer::{
    EXPORT_MAGIC, EXPORT_SECTIONS, ImportError, ImportPreview, export_sections, import,
    import_question, preview_import, read_import,
};

/// Folder under the platform's per-user settings folder.
pub const DIR_NAME: &str = "te.ime";
pub const FILE_NAME: &str = "settings.ini";
/// `settings.lock`: an empty file whose lock every save of the settings file holds.
const LOCK_EXTENSION: &str = "lock";
/// `settings.ini.bak`: the file as it was before the last [`reset_all`].
pub const BACKUP_EXTENSION: &str = "ini.bak";
/// Larger files are not settings anyone wrote by hand; they are ignored whole.
pub const MAX_FILE_BYTES: u64 = 64 * 1024;
pub const SHIFT_TAP_TIMEOUT_RANGE_MS: RangeInclusive<u32> = 0..=5000;
pub const FONT_SCALE_RANGE: RangeInclusive<u32> = 50..=300;
pub const ENGLISH_MIN_CHARS_RANGE: RangeInclusive<u32> = 1..=5;

const HEADER: &str = "# te.ime 設定：一行一個「名稱 = 值」，# 開頭的是註解。\n\
# 存檔後切換到其他視窗再切回來就會生效。\n\
# 說明：https://github.com/Twcat0503/te.ime/blob/main/docs/settings.md";

/// Where defaults differ: macOS follows Mac conventions for Caps Lock and for the keys of
/// actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Windows,
    MacOs,
    Linux,
}

impl Platform {
    pub const ALL: [Platform; 3] = [Platform::Windows, Platform::MacOs, Platform::Linux];

    pub const fn current() -> Self {
        if cfg!(windows) {
            Platform::Windows
        } else if cfg!(target_os = "macos") {
            Platform::MacOs
        } else {
            Platform::Linux
        }
    }

    /// As exports write it.
    pub fn name(self) -> &'static str {
        match self {
            Platform::Windows => "windows",
            Platform::MacOs => "macos",
            Platform::Linux => "linux",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Platform::Windows => "Windows",
            Platform::MacOs => "macOS",
            Platform::Linux => "Linux",
        }
    }

    fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|platform| platform.name().eq_ignore_ascii_case(name.trim()))
    }
}

/// The page of the settings windows a setting is on, and the parts an export can take
/// (docs/adr/0036-settings-tabs-and-shortcut-recording.md decisions 1 and 7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    General,
    Keys,
    Punctuation,
    Dictionary,
    Plugins,
}

impl Section {
    pub const ALL: [Section; 5] = [
        Section::General,
        Section::Keys,
        Section::Punctuation,
        Section::Dictionary,
        Section::Plugins,
    ];

    /// As exports write it.
    pub fn name(self) -> &'static str {
        match self {
            Section::General => "general",
            Section::Keys => "keys",
            Section::Punctuation => "punctuation",
            Section::Dictionary => "dictionary",
            Section::Plugins => "plugins",
        }
    }

    fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|section| section.name().eq_ignore_ascii_case(name.trim()))
    }

    /// The tab of the settings windows.
    pub fn label(self) -> &'static str {
        match self {
            Section::General => "一般",
            Section::Keys => "按鍵",
            Section::Punctuation => "標點",
            Section::Dictionary => "詞庫與英文",
            Section::Plugins => "外掛",
        }
    }

    /// The section of setting `key`; `None` for a key the settings file does not have.
    pub fn of(key: &str) -> Option<Self> {
        Field::named(key).map(Field::section)
    }
}

/// Whether one input mode is shared by every application or each keeps its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModeScope {
    #[default]
    Global,
    App,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub shift_toggle: ShiftToggle,
    /// 0 means no limit.
    pub shift_tap_timeout_ms: u32,
    pub caps_lock_case: CapsLockCase,
    /// Applied by frontends: how they keep the mode.
    pub mode_scope: ModeScope,
    /// Applied by frontends: the mode when te.ime starts, or when an application is first
    /// focused with [`ModeScope::App`].
    pub default_mode: Mode,
    /// Smart mode starts with full-width punctuation (docs/adr/0034-punctuation-width.md).
    pub chinese_punctuation: bool,
    /// Marks typed half-width even while punctuation is full-width.
    pub half_width_punctuation: MarkSet,
    /// The key that switches the width of punctuation; none by default.
    pub punctuation_toggle_key: Option<Hotkey>,
    pub ctrl_punctuation: bool,
    /// 41-key Zhuyin layout (`standard`, `eten41`, `ibm`, or `custom:<name>`).
    pub zhuyin_layout: ZhuyinLayoutSpec,
    custom_layout: Option<Arc<ZhuyinLayout>>,
    /// Built-in Smart-mode punctuation key table (`standard` or `mac`).
    pub punctuation_preset: PunctuationPreset,
    /// Custom `punct.<key>` overrides.
    pub punct_overrides: BTreeMap<char, PunctOverride>,
    /// Custom `mod_punct.<combo>` overrides.
    pub mod_punct_overrides: BTreeMap<ModPunctKey, ModPunctOverride>,
    /// Applied by frontends that draw their own popups: their font size in percent.
    pub font_scale: u32,
    /// Chosen candidates are learned (docs/adr/0025-user-dictionary-and-learning.md).
    pub learning: bool,
    /// IDs of plugins the user turned off, sorted, without repeats
    /// (docs/adr/0027-plugin-descriptor-and-data-packs.md).
    pub disabled_plugins: Vec<String>,
    /// The built-in keys, `mac` on macOS by default and `pc` elsewhere
    /// (docs/adr/0035-keymap-actions-and-presets.md, docs/adr/0040-mac-keyboard-preset.md).
    pub preset: Preset,
    /// Keys written for actions (`key.*`); the other actions keep the preset's, and the global
    /// ones `shift_toggle` and `punctuation_toggle_key`.
    pub keys: Bindings,
    pub candidate_select_keys: SelectKeys,
    pub candidate_anchor: CandidateAnchor,
    pub cursor_after_choose: CursorAfterChoose,
    pub mode_switch_composition: ModeSwitchComposition,
    /// Applied by frontends: the mode and the width shown next to the cursor when they change.
    pub switch_notice: bool,
    /// ↓ lists English words for English in the composition
    /// (docs/adr/0038-english-word-selection.md).
    pub english_candidates: bool,
    /// One completion for English, accepted with Tab (docs/adr/0038-english-word-selection.md).
    pub english_autocomplete: bool,
    /// Automatically opens English candidates once the stretch reaches `english_min_chars`.
    pub english_popup_auto: bool,
    pub english_min_chars: u32,
    pub english_case_variants: CaseVariants,
    pub english_select_append_space: EnglishAppendSpace,
    pub english_learning: bool,
    /// A space between Chinese and English next to each other
    /// (docs/adr/0057-space-between-chinese-and-english.md).
    pub auto_space: bool,
    pub english_in_english_mode: bool,
    pub smart_english: bool,
    pub bare_initial: BareInitial,
    /// Automatically turns on Code mode in known IDEs, editors, and terminals
    /// (docs/adr/0042-code-mode.md).
    pub code_mode_auto_ide: bool,
    /// Mode set when automatically entering a Code application (`smart` or `english`).
    pub code_mode_entry: CodeModeEntry,
    /// Switches back to English on idle Esc / Ctrl+[ in Code Smart mode.
    pub code_vim_mode: bool,
    /// Additional apps that turn on Code mode (bundle IDs, `.exe`, program names, trailing `*`).
    pub code_mode_apps: Vec<String>,
    /// Apps excluded from automatic Code mode.
    pub code_mode_exclude_apps: Vec<String>,
    /// Turns on game mode in the built-in games (docs/adr/0048-game-mode-minecraft.md).
    pub game_mode_auto: bool,
    /// Apps the user put in game mode, as `code_mode_apps` writes them.
    pub game_mode_apps: Vec<String>,
    /// Apps never in game mode, before the two above.
    pub game_mode_exclude_apps: Vec<String>,
    /// Keys that open a text field for commands in a game, which then starts in English.
    pub game_command_keys: Vec<KeyTrigger>,
}

impl Settings {
    /// Applies `action` for `app_id` to the Code mode lists. Including it also removes it from
    /// `game_mode_apps`: one application is not a rule of both
    /// (docs/adr/0048-game-mode-minecraft.md decision 6). `false` for an invalid identifier.
    pub fn apply_code_app_rule(&mut self, app_id: &str, action: CodeAppRuleAction) -> bool {
        if !apply_app_rule(
            &mut self.code_mode_apps,
            &mut self.code_mode_exclude_apps,
            app_id,
            action,
        ) {
            return false;
        }
        if matches!(action, CodeAppRuleAction::Include(_)) {
            remove_game_app(&mut self.game_mode_apps, app_id);
        }
        true
    }

    /// Like [`Settings::apply_code_app_rule`], for game mode.
    pub fn apply_game_app_rule(&mut self, app_id: &str, action: GameAppRuleAction) -> bool {
        apply_game_app_rule(
            &mut self.game_mode_apps,
            &mut self.game_mode_exclude_apps,
            &mut self.code_mode_apps,
            app_id,
            action,
        )
    }

    pub fn defaults(platform: Platform) -> Self {
        Self {
            shift_toggle: ShiftToggle::Both,
            shift_tap_timeout_ms: DEFAULT_SHIFT_TAP_TIMEOUT_MS,
            caps_lock_case: match platform {
                Platform::MacOs => CapsLockCase::Lower,
                Platform::Windows | Platform::Linux => CapsLockCase::Upper,
            },
            mode_scope: ModeScope::Global,
            default_mode: Mode::Smart,
            chinese_punctuation: true,
            half_width_punctuation: MarkSet::EMPTY,
            punctuation_toggle_key: None,
            ctrl_punctuation: false,
            zhuyin_layout: ZhuyinLayoutSpec::Standard,
            custom_layout: None,
            punctuation_preset: match platform {
                Platform::MacOs => PunctuationPreset::Mac,
                Platform::Windows | Platform::Linux => PunctuationPreset::Standard,
            },
            punct_overrides: BTreeMap::new(),
            mod_punct_overrides: BTreeMap::new(),
            font_scale: 100,
            learning: true,
            disabled_plugins: Vec::new(),
            preset: match platform {
                Platform::MacOs => Preset::Mac,
                Platform::Windows | Platform::Linux => Preset::Pc,
            },
            keys: Bindings::default(),
            candidate_select_keys: SelectKeys::default(),
            candidate_anchor: CandidateAnchor::Auto,
            cursor_after_choose: CursorAfterChoose::Stay,
            mode_switch_composition: ModeSwitchComposition::Keep,
            switch_notice: true,
            english_candidates: true,
            english_autocomplete: true,
            english_popup_auto: false,
            english_min_chars: DEFAULT_ENGLISH_MIN_CHARS as u32,
            english_case_variants: CaseVariants::Canonical,
            english_select_append_space: EnglishAppendSpace::Off,
            english_learning: true,
            auto_space: false,
            english_in_english_mode: false,
            smart_english: true,
            bare_initial: BareInitial::English,
            code_mode_auto_ide: true,
            code_mode_entry: CodeModeEntry::Smart,
            code_vim_mode: true,
            code_mode_apps: Vec::new(),
            code_mode_exclude_apps: Vec::new(),
            game_mode_auto: true,
            game_mode_apps: Vec::new(),
            game_mode_exclude_apps: Vec::new(),
            game_command_keys: default_game_command_keys(),
        }
    }

    /// The resolved 41-key Zhuyin layout (`standard` when a custom keymap could not be loaded).
    pub fn effective_layout(&self) -> Arc<ZhuyinLayout> {
        match &self.zhuyin_layout {
            ZhuyinLayoutSpec::Standard => Arc::new(ZhuyinLayout::STANDARD),
            ZhuyinLayoutSpec::Eten41 => Arc::new(ZhuyinLayout::ETEN41),
            ZhuyinLayoutSpec::Ibm => Arc::new(ZhuyinLayout::IBM),
            ZhuyinLayoutSpec::Custom(_) => self
                .custom_layout
                .clone()
                .unwrap_or_else(|| Arc::new(ZhuyinLayout::STANDARD)),
        }
    }

    /// The resolved Smart-mode punctuation tables for the current layout, preset, and overrides.
    pub fn punctuation_map(&self) -> PunctuationMap {
        PunctuationMap::new(
            &self.effective_layout(),
            self.punctuation_preset,
            &self.punct_overrides,
            &self.mod_punct_overrides,
            self.ctrl_punctuation,
        )
    }

    /// Whether `app_id` or `is_terminal` should enable Code mode under the current settings.
    pub fn matches_code_app(&self, app_id: Option<&str>, is_terminal: bool) -> bool {
        matches_app(
            app_id,
            is_terminal,
            self.code_mode_auto_ide,
            &self.code_mode_apps,
            &self.code_mode_exclude_apps,
        )
    }

    /// Loads `custom:<name>` from `<dir>/keymaps/<name>.ini` when `zhuyin_layout` selects one.
    /// Falls back to `Standard` and returns a `Problem` if the keymap cannot be used.
    pub fn resolve_custom_layout(&mut self, dir: &Path) -> Option<Problem> {
        let ZhuyinLayoutSpec::Custom(name) = &self.zhuyin_layout else {
            self.custom_layout = None;
            return None;
        };
        match ZhuyinLayout::load_custom(dir, name) {
            Ok(layout) => {
                self.custom_layout = Some(Arc::new(layout));
                None
            }
            Err(error) => {
                self.custom_layout = None;
                log::warn!(target: log_target::CONFIG, "custom keymap ignored: {error:?}");
                Some(Problem::new(0, "zhuyin_layout", ProblemKind::InvalidKeymap))
            }
        }
    }

    /// Reads settings file text over the platform defaults. Lines that cannot be used are
    /// reported and skipped; the rest still apply.
    pub fn parse(text: &str, platform: Platform) -> Parsed {
        Self::parse_in_dir(text, platform, None)
    }

    pub(crate) fn parse_in_dir(text: &str, platform: Platform, dir: Option<&Path>) -> Parsed {
        let mut settings = Settings::defaults(platform);
        let mut problems = Vec::new();
        let mut deferred_half_width: Vec<(usize, &str, &str)> = Vec::new();
        let mut punct_lines: Vec<(usize, &str, char)> = Vec::new();
        for (index, line) in strip_bom(text).lines().enumerate() {
            let line_number = index + 1;
            let Some(entry) = entry(line) else {
                continue;
            };
            let Some((key, value)) = entry else {
                problems.push(Problem::new(line_number, "", ProblemKind::Malformed));
                continue;
            };
            let Some(field) = Field::named(key) else {
                problems.push(Problem::new(line_number, key, ProblemKind::UnknownKey));
                continue;
            };
            if field == Field::HalfWidthPunctuation {
                deferred_half_width.push((line_number, key, value));
                continue;
            }
            if !field.set(&mut settings, value) {
                let kind = match field {
                    Field::Key(action) if action.required() => ProblemKind::RequiredKeys,
                    _ => ProblemKind::InvalidValue,
                };
                problems.push(Problem::new(line_number, key, kind));
            } else if let Field::Punct(ch) = field {
                punct_lines.push((line_number, key, ch));
            }
        }
        if let Some(dir) = dir
            && let Some(problem) = settings.resolve_custom_layout(dir)
        {
            problems.push(problem);
        }
        let layout = settings.effective_layout();
        for (line_number, key, ch) in punct_lines {
            if layout.uses_key(ch) {
                problems.push(Problem::new(
                    line_number,
                    key,
                    ProblemKind::PunctuationOnZhuyinKey,
                ));
            }
        }
        for (line_number, key, value) in deferred_half_width {
            if !Field::HalfWidthPunctuation.set(&mut settings, value) {
                problems.push(Problem::new(line_number, key, ProblemKind::InvalidValue));
            }
        }
        Parsed { settings, problems }
    }

    /// `original` with these settings written into it: lines of known keys get the new
    /// values, everything else (comments, unknown keys) stays as it was. A setting with no
    /// line is added, commented out while it has its default value, so the file still lists
    /// every option without pinning defaults that later versions may change; keys of actions are
    /// added only where these settings give them their own.
    pub fn write_into(&self, original: &str, platform: Platform) -> String {
        self.write_fields_into(original, platform, &all_fields_for(self, None))
    }

    /// [`Settings::write_into`] for the settings in `fields` only: lines of other known keys
    /// stay as the user wrote them, `yes` or a value out of range included.
    fn write_fields_into(&self, original: &str, platform: Platform, fields: &[Field]) -> String {
        self.write_fields_with_missing(original, platform, fields, true)
    }

    fn write_fields_with_missing(
        &self,
        original: &str,
        platform: Platform,
        fields: &[Field],
        add_all_missing: bool,
    ) -> String {
        let defaults = Settings::defaults(platform);
        let newline = if original.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let body = strip_bom(original);
        let lines: Vec<&str> = body.lines().collect();
        let active: Vec<Field> = lines
            .iter()
            .filter_map(|line| entry(line).flatten())
            .filter_map(|(key, _)| Field::named(key))
            .collect();
        let mut written = Vec::new();
        let mut out: Vec<String> = Vec::new();
        for line in &lines {
            if let Some(Some((key, _))) = entry(line)
                && let Some(field) = Field::named(key)
                && fields.contains(&field)
            {
                let line = field.line(self, comment_of(line));
                // An action back on its preset's keys keeps no line pinning them.
                out.push(if field.listed(self) {
                    line
                } else {
                    format!("# {line}")
                });
                written.push(field);
                continue;
            }
            if let Some(field) = example_field(line)
                && fields.contains(&field)
                && !active.contains(&field)
                && !written.contains(&field)
                && field.value(self) != field.value(&defaults)
            {
                out.push(field.line(self, None));
                written.push(field);
                continue;
            }
            out.push((*line).to_owned());
        }
        let missing: Vec<Field> = if add_all_missing {
            all_fields_for(self, None)
                .into_iter()
                .filter(|field| field.listed(self))
                .filter(|field| {
                    !active.contains(field)
                        && !written.contains(field)
                        && !lines.iter().any(|l| example_field(l) == Some(*field))
                })
                .collect()
        } else {
            fields
                .iter()
                .copied()
                .filter(|field| field.listed(self))
                .filter(|field| !active.contains(field) && !written.contains(field))
                .collect()
        };
        if !missing.is_empty() {
            if add_all_missing && out.iter().all(|line| line.trim().is_empty()) {
                out.clear();
                out.extend(HEADER.lines().map(str::to_owned));
            }
            for field in missing {
                if add_all_missing {
                    out.push(String::new());
                    out.push(field.comment().into_owned());
                }
                let line = field.line(self, None);
                let is_default = match field {
                    Field::Punct(k) => !self.punct_overrides.contains_key(&k),
                    Field::ModPunct(k) => !self.mod_punct_overrides.contains_key(&k),
                    _ => field.value(self) == field.value(&defaults),
                };
                if is_default {
                    if add_all_missing {
                        out.push(format!("# {line}"));
                    }
                } else {
                    out.push(line);
                }
            }
        }
        let bom = if original.starts_with('\u{feff}') {
            "\u{feff}"
        } else {
            ""
        };
        let mut text = out.join(newline);
        text.push_str(newline);
        format!("{bom}{text}")
    }

    /// Setting `key` as the settings file writes it (`"both"`, `"250"`, `"on"`); `None` for
    /// a key the file does not have.
    pub fn value(&self, key: &str) -> Option<String> {
        Field::named(key).map(|field| field.value(self))
    }

    /// Sets `key` from text as the settings file takes it. False, changing nothing, for an
    /// unknown key or a value the key does not take.
    pub fn set_value(&mut self, key: &str, value: &str) -> bool {
        Field::named(key).is_some_and(|field| field.set(self, value.trim()))
    }

    /// The keys of every action: the preset's, the global ones from `shift_toggle` and
    /// `punctuation_toggle_key`, then the keys written for each action. Keys an action cannot
    /// take are left out, so a required action keeps the preset's.
    pub fn keymap(&self) -> Keymap {
        let toggle_punctuation = self.punctuation_toggle_key.map(KeyTrigger::from);
        let mut keymap = Keymap::preset(
            self.preset,
            self.shift_toggle.keys(),
            toggle_punctuation.into_iter().collect(),
        );
        for action in Action::ALL {
            if let Some(keys) = self.keys.get(action)
                && action.takes(keys)
            {
                keymap.set(action, keys.to_vec());
            }
        }
        keymap
    }

    /// Whether setting `key` changes anything while the others are as they are: settings windows
    /// grey out one that does not. True for a key the file does not have.
    pub fn applies(&self, key: &str) -> bool {
        let presets_keys =
            |action: Action| self.keys.get(action).is_none_or(|keys| !action.takes(keys));
        let chooses_english = self.english_candidates || self.english_autocomplete;
        match Field::named(key) {
            Some(Field::ShiftToggle) => presets_keys(Action::ToggleMode),
            Some(Field::PunctuationToggleKey) => presets_keys(Action::TogglePunctuation),
            Some(Field::ShiftTapTimeout) => {
                let keymap = self.keymap();
                Action::ALL.into_iter().any(|action| {
                    let mut keys = keymap.keys(action).iter();
                    keys.any(|key| matches!(key, KeyTrigger::Tap(_)))
                })
            }
            Some(Field::BareInitial) => self.smart_english,
            Some(Field::EnglishPopupAuto) => self.english_candidates,
            Some(Field::EnglishMinChars) => {
                self.english_autocomplete || (self.english_candidates && self.english_popup_auto)
            }
            Some(Field::EnglishCaseVariants | Field::EnglishSelectAppendSpace) => chooses_english,
            Some(Field::EnglishLearning) => self.learning && chooses_english,
            _ => true,
        }
    }

    /// Puts setting `key` back to its default, and the keys of an action back to the preset's
    /// (docs/adr/0035-keymap-actions-and-presets.md decision 8): saving then turns the action's
    /// line into a comment. False, changing nothing, for an unknown key.
    pub fn reset_value(&mut self, key: &str, platform: Platform) -> bool {
        let Some(field) = Field::named(key) else {
            return false;
        };
        match field {
            Field::Key(action) => self.keys.clear(action),
            Field::Punct(k) => {
                self.punct_overrides.remove(&k);
            }
            Field::ModPunct(k) => {
                self.mod_punct_overrides.remove(&k);
            }
            _ => {
                let reset = field.set(self, &field.value(&Settings::defaults(platform)));
                debug_assert!(reset, "{} takes its default", field.key());
            }
        }
        true
    }

    /// Puts the keys of every action and the candidate select keys back to the preset's.
    pub fn reset_keys(&mut self) {
        self.keys = Bindings::default();
        self.candidate_select_keys = SelectKeys::default();
    }

    /// Turns plugin `id` on or off. IDs of plugins not installed keep their place, so a plugin
    /// taken out and put back stays off. False, changing nothing, for text that is not an ID.
    pub fn set_plugin_enabled(&mut self, id: &str, on: bool) -> bool {
        if !valid_id(id) {
            return false;
        }
        self.disabled_plugins.retain(|disabled| disabled != id);
        if !on {
            self.disabled_plugins.push(id.to_owned());
            self.disabled_plugins.sort();
        }
        true
    }
}

/// Writes `settings` into the file at `path`, created with its folder if needed, keeping the
/// user's own lines ([`Settings::write_into`]). The text goes beside it first and is then
/// moved over it, so no reader sees half a file; `before_replace` gets that new file first.
/// Every save holds the lock beside the file throughout, so processes saving at once take
/// turns instead of one putting back what the other just wrote.
pub fn save(
    path: &Path,
    settings: &Settings,
    platform: Platform,
    before_replace: impl FnOnce(&Path),
) -> io::Result<()> {
    let _lock = lock(path)?;
    let original = read_original(path)?;
    replace(
        path,
        &settings.write_into(&original, platform),
        before_replace,
    )
}

/// Sets one setting in the file at `path` as [`save`] writes it, leaving every other line as
/// the file has it now, e.g. the width of punctuation the toggle key switched
/// (docs/adr/0034-punctuation-width.md). Returns the settings the file then holds; an unknown
/// key or a value it does not take is `InvalidInput`, and the file is not touched.
pub fn save_value(
    path: &Path,
    key: &str,
    value: &str,
    platform: Platform,
    before_replace: impl FnOnce(&Path),
) -> io::Result<Settings> {
    let field = Field::named(key).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "not a setting and value of the settings file",
        )
    })?;
    let _lock = lock(path)?;
    let original = read_original(path)?;
    let mut settings = Settings::parse_in_dir(&original, platform, path.parent()).settings;
    if !field.set(&mut settings, value.trim()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "not a setting and value of the settings file",
        ));
    }
    replace(
        path,
        &settings.write_fields_into(&original, platform, &[field]),
        before_replace,
    )?;
    Ok(settings)
}

/// Updates `code_mode_apps` / `code_mode_exclude_apps` mutually exclusively on disk under the
/// settings lock, preserving unrelated settings and user comments.
pub fn save_code_app_rule(
    path: &Path,
    app_id: &str,
    action: CodeAppRuleAction,
    platform: Platform,
    before_replace: impl FnOnce(&Path),
) -> io::Result<Settings> {
    let _lock = lock(path)?;
    let original = read_original(path)?;
    let mut settings = Settings::parse_in_dir(&original, platform, path.parent()).settings;
    if !settings.apply_code_app_rule(app_id, action) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "not a valid application identifier for Code mode",
        ));
    }
    let fields = [
        Field::CodeModeApps,
        Field::CodeModeExcludeApps,
        Field::GameModeApps,
    ];
    replace(
        path,
        &settings.write_fields_into(&original, platform, &fields),
        before_replace,
    )?;
    Ok(settings)
}

/// Updates `game_mode_apps` / `game_mode_exclude_apps` as [`save_code_app_rule`] does Code
/// mode's; including an application also removes it from `code_mode_apps`.
pub fn save_game_app_rule(
    path: &Path,
    app_id: &str,
    action: GameAppRuleAction,
    platform: Platform,
    before_replace: impl FnOnce(&Path),
) -> io::Result<Settings> {
    let _lock = lock(path)?;
    let original = read_original(path)?;
    let mut settings = Settings::parse_in_dir(&original, platform, path.parent()).settings;
    if !settings.apply_game_app_rule(app_id, action) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "not a valid application identifier for game mode",
        ));
    }
    let fields = [
        Field::GameModeApps,
        Field::GameModeExcludeApps,
        Field::CodeModeApps,
    ];
    replace(
        path,
        &settings.write_fields_into(&original, platform, &fields),
        before_replace,
    )?;
    Ok(settings)
}

/// Writes the settings that differ between `edited` and `base`, the settings a window started
/// from, into the file at `path` as [`save`] does; the rest stay as the file has them now, so a
/// window open meanwhile does not put back what the toggle key or another window saved.
/// Returns the settings the file then holds.
pub fn save_changes(
    path: &Path,
    edited: &Settings,
    base: &Settings,
    platform: Platform,
    before_replace: impl FnOnce(&Path),
) -> io::Result<Settings> {
    let changed: Vec<Field> = all_fields_for(edited, Some(base))
        .into_iter()
        .filter(|field| field.differs(edited, base))
        .collect();
    let _lock = lock(path)?;
    let original = read_original(path)?;
    let mut settings = Settings::parse_in_dir(&original, platform, path.parent()).settings;
    for field in &changed {
        match field {
            Field::Key(action) if edited.keys.get(*action).is_none() => {
                settings.keys.clear(*action);
                continue;
            }
            Field::Punct(k) if !edited.punct_overrides.contains_key(k) => {
                settings.punct_overrides.remove(k);
                continue;
            }
            Field::ModPunct(k) if !edited.mod_punct_overrides.contains_key(k) => {
                settings.mod_punct_overrides.remove(k);
                continue;
            }
            _ => {}
        }
        if !field.set(&mut settings, &field.value(edited)) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "a setting does not read back as written",
            ));
        }
    }
    replace(
        path,
        &settings.write_fields_into(&original, platform, &changed),
        before_replace,
    )?;
    Ok(settings)
}

/// Replaces the file at `path` with one of every default, as a new file lists them, after
/// copying it to `settings.ini.bak` beside it (docs/adr/0035-keymap-actions-and-presets.md
/// decision 8); custom and learned words are other files and stay. Returns the defaults.
pub fn reset_all(
    path: &Path,
    platform: Platform,
    before_replace: impl FnOnce(&Path),
) -> io::Result<Settings> {
    let _lock = lock(path)?;
    back_up(path)?;
    let defaults = Settings::defaults(platform);
    replace(path, &defaults.write_into("", platform), before_replace)?;
    Ok(defaults)
}

/// Copies the file at `path`, if there is one, to `settings.ini.bak` beside it; the caller
/// holds the lock.
fn back_up(path: &Path) -> io::Result<()> {
    match fs::copy(path, path.with_extension(BACKUP_EXTENSION)) {
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

/// The lock beside the settings file at `path`, made with its folder if needed.
fn lock(path: &Path) -> io::Result<Lock> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path.with_extension(LOCK_EXTENSION))?;
    hold(file)
}

/// Holds the lock every save of the settings file at `path` takes, until the value is dropped,
/// for programs that replace the file whole, as te-sync does. Waits as saves do, then fails
/// with `WouldBlock`.
pub fn hold_lock(path: &Path) -> io::Result<impl Sized + use<>> {
    lock(path)
}

/// Whether `key` is a valid setting key in `settings.ini` (listed keys, `key.*`, `punct.*`,
/// or `mod_punct.*`).
pub fn is_valid_key(key: &str) -> bool {
    Field::named(key.trim()).is_some()
}

fn copy_field(src: &Settings, dst: &mut Settings, field: Field) {
    match field {
        Field::HalfWidthPunctuation => dst.half_width_punctuation = src.half_width_punctuation,
        Field::DisabledPlugins => dst.disabled_plugins.clone_from(&src.disabled_plugins),
        Field::Key(action) => match src.keys.get(action) {
            Some(keys) => dst.keys.set(action, keys.to_vec()),
            None => dst.keys.clear(action),
        },
        Field::Punct(k) => match src.punct_overrides.get(&k) {
            Some(ov) => {
                dst.punct_overrides.insert(k, ov.clone());
            }
            None => {
                dst.punct_overrides.remove(&k);
            }
        },
        Field::ModPunct(k) => match src.mod_punct_overrides.get(&k) {
            Some(ov) => {
                dst.mod_punct_overrides.insert(k, ov.clone());
            }
            None => {
                dst.mod_punct_overrides.remove(&k);
            }
        },
        _ => {
            let _ = field.set(dst, &field.value(src));
        }
    }
}

fn local_field_list(local_keys: &[String]) -> Vec<Field> {
    let mut fields = vec![Field::DisabledPlugins];
    for key in local_keys {
        if let Some(field) = Field::named(key.trim())
            && !fields.contains(&field)
        {
            fields.push(field);
        }
    }
    fields
}

/// Applies `local_text`'s values for `disabled_plugins` and every valid key in `local_keys` onto
/// `remote_text`, preserving all unrelated remote settings, comments, and formatting.
pub fn merge_local_keys(
    remote_text: &str,
    local_text: &str,
    local_keys: &[String],
    platform: Platform,
) -> String {
    let remote = Settings::parse(remote_text, platform).settings;
    let local = Settings::parse(local_text, platform).settings;
    let fields = local_field_list(local_keys);
    let mut merged = remote.clone();
    let mut changed = Vec::new();
    for field in fields {
        copy_field(&local, &mut merged, field);
        if field.differs(&merged, &remote) {
            changed.push(field);
        }
    }
    if changed.is_empty() {
        return remote_text.to_owned();
    }
    merged.write_fields_with_missing(remote_text, platform, &changed, false)
}

/// Canonicalizes `text` with `disabled_plugins` and `local_keys` reset to `platform` defaults so
/// `te-sync` change detection ignores device-local settings.
pub fn normalize_for_sync_hash(text: &str, local_keys: &[String], platform: Platform) -> String {
    let defaults = Settings::defaults(platform);
    let mut settings = Settings::parse(text, platform).settings;
    for field in local_field_list(local_keys) {
        copy_field(&defaults, &mut settings, field);
    }
    settings.write_into("", platform)
}

/// The text of the file at `path`, or "" when there is none.
fn read_original(path: &Path) -> io::Result<String> {
    match fs::metadata(path) {
        Ok(metadata) if metadata.len() <= MAX_FILE_BYTES => {
            Ok(String::from_utf8_lossy(&fs::read(path)?).into_owned())
        }
        // Readers ignore a file this large; a fresh one is read again.
        Ok(_) => Ok(String::new()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(error),
    }
}

/// Writes `text` beside `path` and moves it over the file, so no reader sees half of it; the
/// caller holds the lock, so no other process writes the same new file meanwhile.
fn replace(path: &Path, text: &str, before_replace: impl FnOnce(&Path)) -> io::Result<()> {
    let temporary = path.with_extension("ini.new");
    fs::write(&temporary, text)?;
    before_replace(&temporary);
    fs::rename(&temporary, path).inspect_err(|_| {
        let _ = fs::remove_file(&temporary);
    })
}

impl Engine {
    /// Applies the settings the engine handles; the frontend handles `mode_scope`,
    /// `default_mode` and `font_scale`. The current mode is kept, and so is the composition
    /// unless the Zhuyin layout changed ([`Engine::set_zhuyin_layout`]).
    pub fn apply_settings(&mut self, settings: &Settings) {
        self.set_shift_toggle(settings.shift_toggle);
        self.set_shift_tap_timeout(settings.shift_tap_timeout_ms);
        self.set_caps_lock_case(settings.caps_lock_case);
        self.set_zhuyin_layout(settings.effective_layout());
        self.set_chinese_punctuation(settings.chinese_punctuation);
        self.set_half_width_punctuation(settings.half_width_punctuation);
        self.set_punctuation_toggle_key(settings.punctuation_toggle_key);
        self.set_ctrl_punctuation(settings.ctrl_punctuation);
        self.set_punctuation_map(Arc::new(settings.punctuation_map()));
        self.set_learning(settings.learning);
        self.set_keymap(Arc::new(settings.keymap()));
        self.set_candidate_select_keys(settings.candidate_select_keys);
        self.set_candidate_anchor(settings.candidate_anchor);
        self.set_cursor_after_choose(settings.cursor_after_choose);
        self.set_mode_switch_composition(settings.mode_switch_composition);
        self.set_switch_notice(settings.switch_notice);
        self.set_english_candidates(settings.english_candidates);
        self.set_english_autocomplete(settings.english_autocomplete);
        self.set_english_popup_auto(settings.english_popup_auto);
        self.set_english_min_chars(settings.english_min_chars as usize);
        self.set_english_case_variants(settings.english_case_variants);
        self.set_english_select_append_space(settings.english_select_append_space);
        self.set_english_learning(settings.english_learning);
        self.set_auto_space(settings.auto_space);
        self.set_english_in_english_mode(settings.english_in_english_mode);
        self.set_smart_english(settings.smart_english);
        self.set_bare_initial(settings.bare_initial);
        self.set_code_vim_mode(settings.code_vim_mode);
        self.set_game_command_keys(settings.game_command_keys.clone());
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed {
    pub settings: Settings,
    pub problems: Vec<Problem>,
}

/// A line that was skipped. `key` is empty for a line without `=`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub line: usize,
    pub key: String,
    pub kind: ProblemKind,
}

impl Problem {
    fn new(line: usize, key: &str, kind: ProblemKind) -> Self {
        // Keys go to the log and settings windows: anything longer than a real key is cut, as
        // it is not one.
        let key = key.chars().take(32).collect();
        Self { line, key, kind }
    }

    /// What settings windows list: where the line is and why it was skipped.
    pub fn summary(&self) -> String {
        let what = self.kind.describe();
        match (self.line, self.key.as_str()) {
            (0, _) => what.to_owned(),
            (line, "") => format!("第 {line} 行：{what}"),
            (line, key) => format!("第 {line} 行 {key}：{what}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProblemKind {
    Malformed,
    UnknownKey,
    InvalidValue,
    /// A required action without a key it can take: it keeps the preset's keys
    /// (docs/adr/0035-keymap-actions-and-presets.md decision 7).
    RequiredKeys,
    /// The file is over [`MAX_FILE_BYTES`] and was not read; line 0.
    TooLarge,
    /// The file could not be read; line 0.
    Unreadable,
    /// Custom Zhuyin keymap file could not be read or was invalid; line 0.
    InvalidKeymap,
    /// Custom `punct.*` targets a key used by the active Zhuyin layout.
    PunctuationOnZhuyinKey,
}

impl ProblemKind {
    /// What settings windows show for the line, without its text
    /// (docs/architecture/logging.md).
    pub fn describe(self) -> &'static str {
        match self {
            ProblemKind::Malformed => "沒有「=」",
            ProblemKind::UnknownKey => "不認得的設定",
            ProblemKind::InvalidValue => "值不正確",
            ProblemKind::RequiredKeys => "至少要有一個按鍵，已用預設",
            ProblemKind::TooLarge => "檔案超過 64 KiB，全部用預設值",
            ProblemKind::Unreadable => "讀不到設定檔，全部用預設值",
            ProblemKind::InvalidKeymap => "自訂注音鍵位有誤，改用大千",
            ProblemKind::PunctuationOnZhuyinKey => "這個鍵是注音鍵，自訂標點無效",
        }
    }
}

/// The settings file at `path`, read again only when it appears, disappears or changes size
/// or modification time, so frontends can call [`SettingsFile::refresh`] on every focus change.
#[derive(Debug)]
pub struct SettingsFile {
    path: Option<PathBuf>,
    platform: Platform,
    settings: Settings,
    /// The lines of the last read that were not used.
    problems: Vec<Problem>,
    /// `None` until the first refresh; then `Some(None)` while there is no file.
    stamp: Option<Option<Stamp>>,
    keymap_stamp: Option<(String, Option<Stamp>)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stamp {
    modified: Option<SystemTime>,
    len: u64,
}

fn file_stamp(path: &Path) -> Option<Stamp> {
    fs::metadata(path)
        .ok()
        .filter(|m| m.is_file())
        .map(|m| Stamp {
            modified: m.modified().ok(),
            len: m.len(),
        })
}

impl SettingsFile {
    /// `None` for a platform where no settings folder was found: defaults only.
    pub fn new(path: Option<PathBuf>, platform: Platform) -> Self {
        Self {
            path,
            platform,
            settings: Settings::defaults(platform),
            problems: Vec::new(),
            stamp: None,
            keymap_stamp: None,
        }
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn platform(&self) -> Platform {
        self.platform
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// What the last read of the file could not use, by line.
    pub fn problems(&self) -> &[Problem] {
        &self.problems
    }

    /// Reads the file even if its size and modification time look the same, as right after
    /// saving it: a write may keep the size and land within the same tick of the clock.
    pub fn reload(&mut self) -> bool {
        self.stamp = None;
        self.keymap_stamp = None;
        self.refresh()
    }

    /// Re-reads the file if needed; true when the settings differ from before the call.
    pub fn refresh(&mut self) -> bool {
        let Some(path) = &self.path else {
            self.stamp = Some(None);
            self.keymap_stamp = None;
            return false;
        };
        let stamp = file_stamp(path);
        let keymap_stamp = match (&self.settings.zhuyin_layout, path.parent()) {
            (ZhuyinLayoutSpec::Custom(name), Some(dir)) => Some((
                name.clone(),
                file_stamp(&dir.join(KEYMAPS_DIR).join(format!("{name}.ini"))),
            )),
            _ => None,
        };
        if self.stamp == Some(stamp) && self.keymap_stamp == keymap_stamp {
            return false;
        }
        self.stamp = Some(stamp);
        let whole_file = |kind| vec![Problem::new(0, "", kind)];
        let (settings, problems) = match stamp {
            None => (Settings::defaults(self.platform), Vec::new()),
            Some(stamp) if stamp.len > MAX_FILE_BYTES => {
                log::warn!(
                    target: log_target::CONFIG,
                    "settings file ignored: {} bytes is over {MAX_FILE_BYTES}",
                    stamp.len
                );
                (
                    Settings::defaults(self.platform),
                    whole_file(ProblemKind::TooLarge),
                )
            }
            Some(_) => match fs::read(path) {
                Ok(bytes) => {
                    let parsed = Settings::parse_in_dir(
                        &String::from_utf8_lossy(&bytes),
                        self.platform,
                        path.parent(),
                    );
                    for problem in &parsed.problems {
                        log::warn!(
                            target: log_target::CONFIG,
                            "settings line {} skipped: {:?} {:?}",
                            problem.line,
                            problem.kind,
                            problem.key
                        );
                    }
                    (parsed.settings, parsed.problems)
                }
                Err(error) => {
                    log::warn!(target: log_target::CONFIG, "settings file unreadable: {}", error.kind());
                    (
                        Settings::defaults(self.platform),
                        whole_file(ProblemKind::Unreadable),
                    )
                }
            },
        };
        self.keymap_stamp = match (&settings.zhuyin_layout, path.parent()) {
            (ZhuyinLayoutSpec::Custom(name), Some(dir)) => Some((
                name.clone(),
                file_stamp(&dir.join(KEYMAPS_DIR).join(format!("{name}.ini"))),
            )),
            _ => None,
        };
        self.problems = problems;
        let changed = settings != self.settings;
        if changed {
            log::info!(target: log_target::CONFIG, "settings loaded");
        }
        self.settings = settings;
        changed
    }
}

/// `<folder>/te.ime/settings.ini` in the per-user settings folder of the running platform,
/// found from the environment: `%APPDATA%`, `~/Library/Application Support`, or
/// `$XDG_CONFIG_HOME` / `~/.config`.
pub fn default_path() -> Option<PathBuf> {
    path_from_env(Platform::current(), |name| std::env::var_os(name))
}

fn path_from_env(platform: Platform, var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let absolute = |name: &str| {
        var(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    let folder = match platform {
        Platform::Windows => absolute("APPDATA")?,
        Platform::MacOs => absolute("HOME")?
            .join("Library")
            .join("Application Support"),
        Platform::Linux => {
            absolute("XDG_CONFIG_HOME").or_else(|| Some(absolute("HOME")?.join(".config")))?
        }
    };
    Some(folder.join(DIR_NAME).join(FILE_NAME))
}

fn strip_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

/// `None` for blank and comment lines, `Some(None)` for a line without `=`, otherwise the
/// trimmed key and value with any trailing `#` comment removed.
fn entry(line: &str) -> Option<Option<(&str, &str)>> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
        return None;
    }
    let content = line.split('#').next().unwrap_or_default();
    Some(
        content
            .split_once('=')
            .map(|(key, value)| (key.trim(), value.trim())),
    )
}

/// The trailing `# comment` of an entry line, kept when the value is rewritten.
fn comment_of(line: &str) -> Option<&str> {
    line.find('#').map(|at| line[at..].trim_end())
}

/// A commented-out entry such as `# font_scale = 100`, as [`Settings::write_into`] adds.
fn example_field(line: &str) -> Option<Field> {
    let rest = line.trim().strip_prefix('#')?;
    let (key, _) = rest.split_once('=')?;
    Field::named(key.trim())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Field {
    ShiftToggle,
    ShiftTapTimeout,
    CapsLock,
    ModeScope,
    DefaultMode,
    PunctuationPreset,
    ChinesePunctuation,
    HalfWidthPunctuation,
    PunctuationToggleKey,
    CtrlPunctuation,
    FontScale,
    Learning,
    DisabledPlugins,
    Preset,
    ZhuyinLayout,
    CandidateSelectKeys,
    CandidateAnchor,
    CursorAfterChoose,
    ModeSwitchComposition,
    SwitchNotice,
    EnglishCandidates,
    EnglishAutocomplete,
    EnglishPopupAuto,
    EnglishMinChars,
    EnglishCaseVariants,
    EnglishSelectAppendSpace,
    EnglishLearning,
    AutoSpace,
    EnglishInEnglishMode,
    SmartEnglish,
    BareInitial,
    CodeModeAutoIde,
    CodeModeEntry,
    CodeVimMode,
    CodeModeApps,
    CodeModeExcludeApps,
    GameModeAuto,
    GameModeApps,
    GameModeExcludeApps,
    GameCommandKeys,
    Key(Action),
    Punct(char),
    ModPunct(ModPunctKey),
}

/// The settings a new file lists, each with its comment. Keys of actions and `punct.*` /
/// `mod_punct.*` overrides are written only where set
/// (docs/adr/0035-keymap-actions-and-presets.md decision 2).
const LISTED: [Field; 40] = [
    Field::ShiftToggle,
    Field::ShiftTapTimeout,
    Field::CapsLock,
    Field::ModeScope,
    Field::DefaultMode,
    Field::PunctuationPreset,
    Field::ChinesePunctuation,
    Field::HalfWidthPunctuation,
    Field::PunctuationToggleKey,
    Field::CtrlPunctuation,
    Field::FontScale,
    Field::Learning,
    Field::DisabledPlugins,
    Field::Preset,
    Field::ZhuyinLayout,
    Field::CandidateSelectKeys,
    Field::CandidateAnchor,
    Field::CursorAfterChoose,
    Field::ModeSwitchComposition,
    Field::SwitchNotice,
    Field::EnglishCandidates,
    Field::EnglishAutocomplete,
    Field::EnglishPopupAuto,
    Field::EnglishMinChars,
    Field::EnglishCaseVariants,
    Field::EnglishSelectAppendSpace,
    Field::EnglishLearning,
    Field::AutoSpace,
    Field::EnglishInEnglishMode,
    Field::SmartEnglish,
    Field::BareInitial,
    Field::CodeModeAutoIde,
    Field::CodeModeEntry,
    Field::CodeVimMode,
    Field::CodeModeApps,
    Field::CodeModeExcludeApps,
    Field::GameModeAuto,
    Field::GameModeApps,
    Field::GameModeExcludeApps,
    Field::GameCommandKeys,
];

pub(crate) fn all_fields_for(a: &Settings, b: Option<&Settings>) -> Vec<Field> {
    let mut fields: Vec<Field> = LISTED
        .into_iter()
        .chain(Action::ALL.into_iter().map(Field::Key))
        .collect();
    let mut punct_keys: Vec<char> = a.punct_overrides.keys().copied().collect();
    let mut mod_keys: Vec<ModPunctKey> = a.mod_punct_overrides.keys().copied().collect();
    if let Some(b) = b {
        punct_keys.extend(b.punct_overrides.keys().copied());
        mod_keys.extend(b.mod_punct_overrides.keys().copied());
    }
    punct_keys.sort_unstable();
    punct_keys.dedup();
    mod_keys.sort_unstable();
    mod_keys.dedup();
    fields.extend(punct_keys.into_iter().map(Field::Punct));
    fields.extend(mod_keys.into_iter().map(Field::ModPunct));
    fields
}

impl Field {
    pub(crate) fn named(key: &str) -> Option<Self> {
        LISTED
            .into_iter()
            .find(|field| field.key().eq_ignore_ascii_case(key))
            .or_else(|| Action::named(key).map(Field::Key))
            .or_else(|| {
                key.get(..6)
                    .is_some_and(|p| p.eq_ignore_ascii_case("punct."))
                    .then(|| parse_punct_key(&key[6..]).map(Field::Punct))
                    .flatten()
            })
            .or_else(|| {
                key.get(..10)
                    .is_some_and(|p| p.eq_ignore_ascii_case("mod_punct."))
                    .then(|| ModPunctKey::parse(&key[10..]).map(Field::ModPunct))
                    .flatten()
            })
    }

    pub(crate) fn section(self) -> Section {
        match self {
            Field::ShiftToggle
            | Field::ShiftTapTimeout
            | Field::CapsLock
            | Field::ModeScope
            | Field::DefaultMode
            | Field::FontScale
            | Field::ModeSwitchComposition
            | Field::SwitchNotice
            | Field::CodeModeAutoIde
            | Field::CodeModeEntry
            | Field::CodeVimMode
            | Field::CodeModeApps
            | Field::CodeModeExcludeApps
            | Field::GameModeAuto
            | Field::GameModeApps
            | Field::GameModeExcludeApps
            | Field::GameCommandKeys => Section::General,
            Field::Preset
            | Field::ZhuyinLayout
            | Field::CandidateSelectKeys
            | Field::CandidateAnchor
            | Field::CursorAfterChoose
            | Field::Key(_) => Section::Keys,
            Field::PunctuationPreset
            | Field::ChinesePunctuation
            | Field::HalfWidthPunctuation
            | Field::PunctuationToggleKey
            | Field::CtrlPunctuation
            | Field::Punct(_)
            | Field::ModPunct(_) => Section::Punctuation,
            Field::Learning
            | Field::EnglishCandidates
            | Field::EnglishAutocomplete
            | Field::EnglishPopupAuto
            | Field::EnglishMinChars
            | Field::EnglishCaseVariants
            | Field::EnglishSelectAppendSpace
            | Field::EnglishLearning
            | Field::AutoSpace
            | Field::EnglishInEnglishMode
            | Field::SmartEnglish
            | Field::BareInitial => Section::Dictionary,
            Field::DisabledPlugins => Section::Plugins,
        }
    }

    /// Whether a file without a line for it gets one.
    pub(crate) fn listed(self, settings: &Settings) -> bool {
        match self {
            Field::Key(action) => settings.keys.get(action).is_some(),
            Field::Punct(key) => settings.punct_overrides.contains_key(&key),
            Field::ModPunct(key) => settings.mod_punct_overrides.contains_key(&key),
            _ => true,
        }
    }

    /// Whether `a` and `b` write this setting differently. Keys count by what each gave the
    /// action itself, so changing `shift_toggle` does not also write `key.global.toggle_mode`,
    /// while going back to the preset's keys does.
    pub(crate) fn differs(self, a: &Settings, b: &Settings) -> bool {
        match self {
            Field::Key(action) => a.keys.get(action) != b.keys.get(action),
            Field::Punct(key) => a.punct_overrides.get(&key) != b.punct_overrides.get(&key),
            Field::ModPunct(key) => {
                a.mod_punct_overrides.get(&key) != b.mod_punct_overrides.get(&key)
            }
            _ => self.value(a) != self.value(b),
        }
    }

    pub(crate) fn key(self) -> Cow<'static, str> {
        Cow::Borrowed(match self {
            Field::ShiftToggle => "shift_toggle",
            Field::ShiftTapTimeout => "shift_tap_timeout_ms",
            Field::CapsLock => "caps_lock",
            Field::ModeScope => "mode_scope",
            Field::DefaultMode => "default_mode",
            Field::PunctuationPreset => "punctuation_preset",
            Field::ChinesePunctuation => "chinese_punctuation",
            Field::HalfWidthPunctuation => "half_width_punctuation",
            Field::PunctuationToggleKey => "punctuation_toggle_key",
            Field::CtrlPunctuation => "ctrl_punctuation",
            Field::FontScale => "font_scale",
            Field::Learning => "learning",
            Field::DisabledPlugins => "disabled_plugins",
            Field::Preset => "preset",
            Field::ZhuyinLayout => "zhuyin_layout",
            Field::CandidateSelectKeys => "candidate_select_keys",
            Field::CandidateAnchor => "candidate_anchor",
            Field::CursorAfterChoose => "cursor_after_choose",
            Field::ModeSwitchComposition => "mode_switch_composition",
            Field::SwitchNotice => "switch_notice",
            Field::EnglishCandidates => "english_candidates",
            Field::EnglishAutocomplete => "english_autocomplete",
            Field::EnglishPopupAuto => "english_popup_auto",
            Field::EnglishMinChars => "english_min_chars",
            Field::EnglishCaseVariants => "english_case_variants",
            Field::EnglishSelectAppendSpace => "english_select_append_space",
            Field::EnglishLearning => "english_learning",
            Field::AutoSpace => "auto_space",
            Field::EnglishInEnglishMode => "english_in_english_mode",
            Field::SmartEnglish => "smart_english",
            Field::BareInitial => "bare_initial",
            Field::CodeModeAutoIde => "code_mode_auto_ide",
            Field::CodeModeEntry => "code_mode_entry",
            Field::CodeVimMode => "code_vim_mode",
            Field::CodeModeApps => "code_mode_apps",
            Field::CodeModeExcludeApps => "code_mode_exclude_apps",
            Field::GameModeAuto => "game_mode_auto",
            Field::GameModeApps => "game_mode_apps",
            Field::GameModeExcludeApps => "game_mode_exclude_apps",
            Field::GameCommandKeys => "game_command_keys",
            Field::Key(action) => action.name(),
            Field::Punct(key) => return Cow::Owned(format!("punct.{}", format_punct_key(key))),
            Field::ModPunct(key) => return Cow::Owned(format!("mod_punct.{}", key.to_text())),
        })
    }

    fn comment(self) -> Cow<'static, str> {
        Cow::Borrowed(match self {
            Field::ShiftToggle => {
                "# 單按哪一個 Shift 切換中英：both（左右皆可）、left、right、off（不切換）"
            }
            Field::ShiftTapTimeout => "# Shift 按住多久（毫秒）以內放開才算單按，0–5000；0 是不限",
            Field::CapsLock => {
                "# Caps Lock：upper（只鎖定大寫，照樣打注音）、lower（一律打英文小寫）"
            }
            Field::ModeScope => "# 模式範圍：global（所有應用程式共用）、app（每個應用程式分開）",
            Field::DefaultMode => "# 預設模式：smart（智慧注音）、english（英文）",
            Field::PunctuationPreset => {
                "# 標點風格：standard（小麥／新酷音）、mac（Apple 內建注音，macOS 的預設）"
            }
            Field::ChinesePunctuation => {
                "# 智慧注音用符號鍵打全形標點（，。「」）：on、off（半形 , . [ ]）"
            }
            Field::HalfWidthPunctuation => {
                "# 全形標點時仍打半形的符號，例如 （ ） ～；寫全形、半形或按鍵的字元都可以，空白是全部全形"
            }
            Field::PunctuationToggleKey => {
                "# 全形／半形標點的切換鍵，例如 ctrl+.、ctrl+shift+.、alt+shift+h；空白是不使用"
            }
            Field::CtrlPunctuation => {
                "# Ctrl＋, . ' ; / 與 Ctrl＋Shift＋1 打「，。、；？！」：on、off（交給應用程式當快捷鍵）"
            }
            Field::FontScale => {
                "# 提示框、候選窗與切換提示的字級（百分比，50–300；Windows 與 macOS）"
            }
            Field::Learning => {
                "# 記住選過的詞，下次優先使用：on、off（不再記新的詞，已記住的照樣使用）"
            }
            Field::DisabledPlugins => {
                "# 停用的外掛：plugins 資料夾裡的資料夾名稱，以逗號分隔；空白是全部啟用"
            }
            Field::Preset => "# 按鍵風格：pc、mac（macOS 的預設）；key. 開頭的設定改掉其中的按鍵",
            Field::ZhuyinLayout => {
                "# 注音鍵盤：standard（大千）、eten41（倚天 41 鍵）、ibm（IBM）或 custom:<檔名>（keymaps/<檔名>.ini）"
            }
            Field::CandidateSelectKeys => {
                "# 選字鍵：1–9 個不重複的字母或數字連著寫，例如 asdfghjkl；個數就是每頁的候選數"
            }
            Field::CandidateAnchor => {
                "# 按 ↓ 列出：auto（游標後是注音就列游標之後，否則列游標之前）、after（游標之後）、before（游標之前）"
            }
            Field::CursorAfterChoose => "# 選字後的游標：stay（不動）、after_word（移到詞後）",
            Field::ModeSwitchComposition => {
                "# 切換時的組字：keep（保留）、commit（送出）、clear（清除）"
            }
            Field::SwitchNotice => {
                "# 切換提示：切換中英、全形／半形或 Code 模式時，在游標旁顯示「中」「英」「全」「半」「碼」「常」：on、off"
            }
            Field::EnglishCandidates => {
                "# 在組字中的英文按 ↓ 列出英文候選：on、off（不列出，英文照樣保留）"
            }
            Field::EnglishAutocomplete => {
                "# 打英文時顯示補全，按 Tab 或在組字結尾按 → 接受：on、off"
            }
            Field::EnglishPopupAuto => {
                "# 英文打到 english_min_chars 個字母時自動跳出候選（Space 不翻頁，按 ↓ 後選字鍵與 Enter 才選字）：on、off"
            }
            Field::EnglishMinChars => "# 英文打到幾個字母才顯示補全或自動跳出候選，1–5",
            Field::EnglishCaseVariants => {
                "# 英文候選的大小寫：canonical（詞表寫法，如 iPhone）、all（再加開頭大寫與全大寫）、off（照輸入）"
            }
            Field::EnglishSelectAppendSpace => {
                "# 選英文候選或接受補全後加空白：off（不加）、smart（接英文時才加）、on（一律加）"
            }
            Field::EnglishLearning => {
                "# 記住選過與補全的英文詞（learning = off 時也不記）：on、off"
            }
            Field::AutoSpace => "# 中文與相鄰的英文、數字之間加空白：on、off",
            Field::EnglishInEnglishMode => {
                "# 英文模式也組字，提供英文候選與補全（終端機、密碼欄的行為會改變）：on、off"
            }
            Field::SmartEnglish => {
                "# 智慧注音自動把不成讀音的按鍵判斷成英文，英文後可以直接接注音：on、off（關閉後同格取代注音）"
            }
            Field::BareInitial => "# 單一聲母加 Space：english（英文，預設）、zhuyin（注音符號）",
            Field::CodeModeAutoIde => {
                "# 切換到常見的程式編輯器或終端機時自動開啟 Code 模式：on、off"
            }
            Field::CodeModeEntry => {
                "# 自動開啟 Code 模式時的起始模式：smart（智慧注音）、english（英文，離開後還原）"
            }
            Field::CodeVimMode => "# Code 模式沒有組字時按 Esc（或 Ctrl+[）切回英文：on、off",
            Field::CodeModeApps => {
                "# 額外自動開啟 Code 模式的應用程式（以逗號分隔，支援 * 萬用字元與 :smart／:english，如 com.example.Editor:english、foo*）"
            }
            Field::CodeModeExcludeApps => "# 不自動開啟 Code 模式的應用程式（以逗號分隔）",
            Field::GameModeAuto => {
                "# 切換到 Minecraft（Java 版與基岩版）時自動開啟遊戲模式：on、off"
            }
            Field::GameModeApps => {
                "# 額外開啟遊戲模式的應用程式（以逗號分隔，支援 * 萬用字元，如 game.exe）"
            }
            Field::GameModeExcludeApps => "# 不開啟遊戲模式的應用程式（以逗號分隔）",
            Field::GameCommandKeys => {
                "# 遊戲中用哪些鍵打開文字欄位時以英文開始，以逗號分隔，例如 slash；none 是不用"
            }
            Field::Key(action) => {
                return Cow::Owned(format!(
                    "# 「{}」的按鍵，以逗號分隔，例如 ctrl+m, f2；none 是不用按鍵",
                    action.label()
                ));
            }
            Field::Punct(key) => {
                return Cow::Owned(format!(
                    "# 自訂標點（{}）：<全形> 或 <全形>|<半形>，none 關閉",
                    format_punct_key(key)
                ));
            }
            Field::ModPunct(key) => {
                return Cow::Owned(format!(
                    "# 自訂修飾鍵標點（{}）：文字，或 none 關閉",
                    key.to_text()
                ));
            }
        })
    }

    fn line(self, settings: &Settings, comment: Option<&str>) -> String {
        let line = format!("{} = {}", self.key(), self.value(settings));
        match comment {
            Some(comment) => format!("{line} {comment}"),
            None => line,
        }
    }

    pub(crate) fn value(self, settings: &Settings) -> String {
        let on_off = |on: bool| if on { "on" } else { "off" };
        match self {
            Field::ShiftToggle => match settings.shift_toggle {
                ShiftToggle::Both => "both",
                ShiftToggle::Left => "left",
                ShiftToggle::Right => "right",
                ShiftToggle::Off => "off",
            }
            .to_owned(),
            Field::ShiftTapTimeout => settings.shift_tap_timeout_ms.to_string(),
            Field::CapsLock => match settings.caps_lock_case {
                CapsLockCase::Upper => "upper",
                CapsLockCase::Lower => "lower",
            }
            .to_owned(),
            Field::ModeScope => match settings.mode_scope {
                ModeScope::Global => "global",
                ModeScope::App => "app",
            }
            .to_owned(),
            Field::DefaultMode => match settings.default_mode {
                Mode::Smart => "smart",
                Mode::English => "english",
            }
            .to_owned(),
            Field::PunctuationPreset => settings.punctuation_preset.name().to_owned(),
            Field::ChinesePunctuation => on_off(settings.chinese_punctuation).to_owned(),
            Field::HalfWidthPunctuation => settings
                .punctuation_map()
                .format_half_width(settings.half_width_punctuation),
            Field::PunctuationToggleKey => settings
                .punctuation_toggle_key
                .map(Hotkey::to_text)
                .unwrap_or_default(),
            Field::CtrlPunctuation => on_off(settings.ctrl_punctuation).to_owned(),
            Field::FontScale => settings.font_scale.to_string(),
            Field::Learning => on_off(settings.learning).to_owned(),
            Field::DisabledPlugins => settings.disabled_plugins.join(","),
            Field::Preset => settings.preset.name().to_owned(),
            Field::ZhuyinLayout => settings.zhuyin_layout.to_text(),
            Field::CandidateSelectKeys => settings.candidate_select_keys.to_text(),
            Field::CandidateAnchor => match settings.candidate_anchor {
                CandidateAnchor::Auto => "auto",
                CandidateAnchor::After => "after",
                CandidateAnchor::Before => "before",
            }
            .to_owned(),
            Field::CursorAfterChoose => match settings.cursor_after_choose {
                CursorAfterChoose::Stay => "stay",
                CursorAfterChoose::AfterWord => "after_word",
            }
            .to_owned(),
            Field::ModeSwitchComposition => match settings.mode_switch_composition {
                ModeSwitchComposition::Keep => "keep",
                ModeSwitchComposition::Commit => "commit",
                ModeSwitchComposition::Clear => "clear",
            }
            .to_owned(),
            Field::SwitchNotice => on_off(settings.switch_notice).to_owned(),
            Field::EnglishCandidates => on_off(settings.english_candidates).to_owned(),
            Field::EnglishAutocomplete => on_off(settings.english_autocomplete).to_owned(),
            Field::EnglishPopupAuto => on_off(settings.english_popup_auto).to_owned(),
            Field::EnglishMinChars => settings.english_min_chars.to_string(),
            Field::EnglishCaseVariants => match settings.english_case_variants {
                CaseVariants::Canonical => "canonical",
                CaseVariants::All => "all",
                CaseVariants::Off => "off",
            }
            .to_owned(),
            Field::EnglishSelectAppendSpace => match settings.english_select_append_space {
                EnglishAppendSpace::Off => "off",
                EnglishAppendSpace::Smart => "smart",
                EnglishAppendSpace::On => "on",
            }
            .to_owned(),
            Field::EnglishLearning => on_off(settings.english_learning).to_owned(),
            Field::AutoSpace => on_off(settings.auto_space).to_owned(),
            Field::EnglishInEnglishMode => on_off(settings.english_in_english_mode).to_owned(),
            Field::SmartEnglish => on_off(settings.smart_english).to_owned(),
            Field::BareInitial => match settings.bare_initial {
                BareInitial::English => "english",
                BareInitial::Zhuyin => "zhuyin",
            }
            .to_owned(),
            Field::CodeModeAutoIde => on_off(settings.code_mode_auto_ide).to_owned(),
            Field::CodeModeEntry => settings.code_mode_entry.name().to_owned(),
            Field::CodeVimMode => on_off(settings.code_vim_mode).to_owned(),
            Field::CodeModeApps => format_app_list(&settings.code_mode_apps),
            Field::CodeModeExcludeApps => format_app_list(&settings.code_mode_exclude_apps),
            Field::GameModeAuto => on_off(settings.game_mode_auto).to_owned(),
            Field::GameModeApps => format_app_list(&settings.game_mode_apps),
            Field::GameModeExcludeApps => format_app_list(&settings.game_mode_exclude_apps),
            Field::GameCommandKeys => list_to_text(&settings.game_command_keys),
            Field::Key(action) => list_to_text(settings.keymap().keys(action)),
            Field::Punct(key) => settings
                .punct_overrides
                .get(&key)
                .map_or_else(|| "none".to_owned(), |ov| format_punct_override(ov, key)),
            Field::ModPunct(key) => settings.mod_punct_overrides.get(&key).map_or_else(
                || "none".to_owned(),
                |ov| format_mod_punct_override(ov).to_owned(),
            ),
        }
    }

    /// False, changing nothing, for a value this key does not take.
    pub(crate) fn set(self, settings: &mut Settings, raw: &str) -> bool {
        let raw = raw.trim();
        let value = raw.to_ascii_lowercase();
        let value = value.as_str();
        let number =
            |range: RangeInclusive<u32>| value.parse::<u32>().ok().filter(|n| range.contains(n));
        let on_off = match value {
            "on" | "true" | "yes" | "1" => Some(true),
            "off" | "false" | "no" | "0" => Some(false),
            _ => None,
        };
        match self {
            Field::ShiftToggle => assign(
                &mut settings.shift_toggle,
                match value {
                    "both" => Some(ShiftToggle::Both),
                    "left" => Some(ShiftToggle::Left),
                    "right" => Some(ShiftToggle::Right),
                    "off" => Some(ShiftToggle::Off),
                    _ => None,
                },
            ),
            Field::ShiftTapTimeout => assign(
                &mut settings.shift_tap_timeout_ms,
                number(SHIFT_TAP_TIMEOUT_RANGE_MS),
            ),
            Field::CapsLock => assign(
                &mut settings.caps_lock_case,
                match value {
                    "upper" => Some(CapsLockCase::Upper),
                    "lower" => Some(CapsLockCase::Lower),
                    _ => None,
                },
            ),
            Field::ModeScope => assign(
                &mut settings.mode_scope,
                match value {
                    "global" => Some(ModeScope::Global),
                    "app" => Some(ModeScope::App),
                    _ => None,
                },
            ),
            Field::DefaultMode => assign(
                &mut settings.default_mode,
                match value {
                    "smart" => Some(Mode::Smart),
                    "english" => Some(Mode::English),
                    _ => None,
                },
            ),
            Field::PunctuationPreset => assign(
                &mut settings.punctuation_preset,
                PunctuationPreset::parse(value),
            ),
            Field::ChinesePunctuation => assign(&mut settings.chinese_punctuation, on_off),
            Field::HalfWidthPunctuation => {
                let parsed = settings.punctuation_map().parse_half_width(raw);
                assign(&mut settings.half_width_punctuation, parsed)
            }
            Field::PunctuationToggleKey => assign(
                &mut settings.punctuation_toggle_key,
                match value {
                    "" | "none" | "off" => Some(None),
                    _ => Hotkey::parse(value).map(Some),
                },
            ),
            Field::CtrlPunctuation => assign(&mut settings.ctrl_punctuation, on_off),
            Field::FontScale => assign(&mut settings.font_scale, number(FONT_SCALE_RANGE)),
            Field::Learning => assign(&mut settings.learning, on_off),
            Field::DisabledPlugins => assign(&mut settings.disabled_plugins, plugin_ids(value)),
            Field::Preset => assign(&mut settings.preset, Preset::named(value)),
            Field::ZhuyinLayout => match ZhuyinLayoutSpec::parse(raw) {
                Some(spec) => {
                    settings.zhuyin_layout = spec;
                    if !matches!(settings.zhuyin_layout, ZhuyinLayoutSpec::Custom(_)) {
                        settings.custom_layout = None;
                    }
                    true
                }
                None => false,
            },
            Field::CandidateSelectKeys => assign(
                &mut settings.candidate_select_keys,
                SelectKeys::parse(value),
            ),
            Field::CandidateAnchor => assign(
                &mut settings.candidate_anchor,
                match value {
                    "auto" => Some(CandidateAnchor::Auto),
                    "after" => Some(CandidateAnchor::After),
                    "before" => Some(CandidateAnchor::Before),
                    _ => None,
                },
            ),
            Field::CursorAfterChoose => assign(
                &mut settings.cursor_after_choose,
                match value {
                    "stay" => Some(CursorAfterChoose::Stay),
                    "after_word" => Some(CursorAfterChoose::AfterWord),
                    _ => None,
                },
            ),
            Field::ModeSwitchComposition => assign(
                &mut settings.mode_switch_composition,
                match value {
                    "keep" => Some(ModeSwitchComposition::Keep),
                    "commit" => Some(ModeSwitchComposition::Commit),
                    "clear" => Some(ModeSwitchComposition::Clear),
                    _ => None,
                },
            ),
            Field::SwitchNotice => assign(&mut settings.switch_notice, on_off),
            Field::EnglishCandidates => assign(&mut settings.english_candidates, on_off),
            Field::EnglishAutocomplete => assign(&mut settings.english_autocomplete, on_off),
            Field::EnglishPopupAuto => assign(&mut settings.english_popup_auto, on_off),
            Field::EnglishMinChars => assign(
                &mut settings.english_min_chars,
                number(ENGLISH_MIN_CHARS_RANGE),
            ),
            Field::EnglishCaseVariants => assign(
                &mut settings.english_case_variants,
                match value {
                    "canonical" => Some(CaseVariants::Canonical),
                    "all" => Some(CaseVariants::All),
                    "off" => Some(CaseVariants::Off),
                    _ => None,
                },
            ),
            Field::EnglishSelectAppendSpace => assign(
                &mut settings.english_select_append_space,
                match value {
                    "off" => Some(EnglishAppendSpace::Off),
                    "smart" => Some(EnglishAppendSpace::Smart),
                    "on" => Some(EnglishAppendSpace::On),
                    _ => None,
                },
            ),
            Field::EnglishLearning => assign(&mut settings.english_learning, on_off),
            Field::AutoSpace => assign(&mut settings.auto_space, on_off),
            Field::EnglishInEnglishMode => assign(&mut settings.english_in_english_mode, on_off),
            Field::SmartEnglish => assign(&mut settings.smart_english, on_off),
            Field::BareInitial => assign(
                &mut settings.bare_initial,
                match value {
                    "english" => Some(BareInitial::English),
                    "zhuyin" => Some(BareInitial::Zhuyin),
                    _ => None,
                },
            ),
            Field::CodeModeAutoIde => assign(&mut settings.code_mode_auto_ide, on_off),
            Field::CodeModeEntry => {
                assign(&mut settings.code_mode_entry, CodeModeEntry::parse(value))
            }
            Field::CodeVimMode => assign(&mut settings.code_vim_mode, on_off),
            Field::CodeModeApps => assign(&mut settings.code_mode_apps, parse_code_apps_list(raw)),
            Field::CodeModeExcludeApps => {
                assign(&mut settings.code_mode_exclude_apps, parse_app_list(raw))
            }
            Field::GameModeAuto => assign(&mut settings.game_mode_auto, on_off),
            Field::GameModeApps => assign(&mut settings.game_mode_apps, parse_app_list(raw)),
            Field::GameModeExcludeApps => {
                assign(&mut settings.game_mode_exclude_apps, parse_app_list(raw))
            }
            // A tap is no key that opens a text field.
            Field::GameCommandKeys => assign(
                &mut settings.game_command_keys,
                parse_list(value)
                    .filter(|keys| keys.iter().all(|key| !matches!(key, KeyTrigger::Tap(_)))),
            ),
            Field::Key(action) => match parse_list(value).filter(|keys| action.takes(keys)) {
                Some(keys) => {
                    settings.keys.set(action, keys);
                    true
                }
                None => false,
            },
            Field::Punct(key) => match parse_punct_override(raw, key) {
                Some(ov) => {
                    settings.punct_overrides.insert(key, ov);
                    true
                }
                None => false,
            },
            Field::ModPunct(key) => match parse_mod_punct_override(raw) {
                Some(ov) => {
                    settings.mod_punct_overrides.insert(key, ov);
                    true
                }
                None => false,
            },
        }
    }
}

/// Comma-separated plugin IDs, sorted and without repeats; `None` if any is not an ID.
fn plugin_ids(value: &str) -> Option<Vec<String>> {
    let mut ids: Vec<String> = value
        .split(',')
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(|id| valid_id(id).then(|| id.to_owned()))
        .collect::<Option<_>>()?;
    ids.sort();
    ids.dedup();
    Some(ids)
}

fn assign<T>(slot: &mut T, value: Option<T>) -> bool {
    match value {
        Some(value) => {
            *slot = value;
            true
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_problem_summary_names_the_line_and_the_setting_it_has() {
        let summary = |line, key| Problem::new(line, key, ProblemKind::InvalidValue).summary();
        assert_eq!(summary(0, ""), "值不正確");
        assert_eq!(summary(3, ""), "第 3 行：值不正確");
        assert_eq!(summary(4, "font_scale"), "第 4 行 font_scale：值不正確");
    }

    fn parse(text: &str) -> Parsed {
        Settings::parse(text, Platform::Windows)
    }

    #[test]
    fn empty_text_gives_the_platform_defaults() {
        let windows = parse("").settings;
        assert_eq!(windows, Settings::defaults(Platform::Windows));
        assert_eq!(windows.caps_lock_case, CapsLockCase::Upper);
        let mac = Settings::parse("", Platform::MacOs).settings;
        assert_eq!(mac.caps_lock_case, CapsLockCase::Lower);
        // The keys follow the platform too (docs/adr/0040-mac-keyboard-preset.md decision 3)
        assert_eq!(windows.preset, Preset::Pc);
        assert_eq!(mac.preset, Preset::Mac);
        assert_eq!(windows.punctuation_preset, PunctuationPreset::Standard);
        assert_eq!(mac.punctuation_preset, PunctuationPreset::Mac);
        assert_eq!(windows.zhuyin_layout, ZhuyinLayoutSpec::Standard);
        assert_eq!(
            Settings::parse("", Platform::Linux).settings.preset,
            Preset::Pc
        );
        assert_eq!(windows.font_scale, 100);
        assert!(windows.chinese_punctuation && !windows.ctrl_punctuation);
        assert!(windows.learning);
    }

    #[test]
    fn reads_every_key() {
        let text = "shift_toggle = right\nshift_tap_timeout_ms = 400\ncaps_lock = lower\n\
                    mode_scope = app\ndefault_mode = english\nchinese_punctuation = off\n\
                    punctuation_preset = mac\n\
                    half_width_punctuation = ( ) ～\npunctuation_toggle_key = Ctrl+Shift+.\n\
                    ctrl_punctuation = on\nfont_scale = 150\nlearning = off\n\
                    disabled_plugins = sync, places,places\n\
                    preset = Mac\nzhuyin_layout = eten41\ncandidate_select_keys = ASDFghjkl\n\
                    candidate_anchor = before\ncursor_after_choose = after_word\n\
                    mode_switch_composition = commit\n\
                    switch_notice = off\nenglish_candidates = off\nenglish_autocomplete = off\n\
                    english_popup_auto = on\nenglish_min_chars = 4\nenglish_case_variants = all\n\
                    english_select_append_space = smart\nenglish_learning = off\n\
                    auto_space = on\n\
                    english_in_english_mode = on\nsmart_english = off\nbare_initial = zhuyin\n\
                    code_mode_auto_ide = off\ncode_mode_entry = english\ncode_vim_mode = off\n\
                    code_mode_apps = com.example.Editor, foo*\ncode_mode_exclude_apps = bar\n\
                    game_mode_auto = off\ngame_mode_apps = Game.exe, game2*\n\
                    game_mode_exclude_apps = javaw.exe\ngame_command_keys = slash, period\n";
        let parsed = parse(text);
        assert_eq!(parsed.problems, []);
        assert_eq!(
            parsed.settings,
            Settings {
                shift_toggle: ShiftToggle::Right,
                shift_tap_timeout_ms: 400,
                caps_lock_case: CapsLockCase::Lower,
                mode_scope: ModeScope::App,
                default_mode: Mode::English,
                chinese_punctuation: false,
                half_width_punctuation: MarkSet::parse("（）～").unwrap(),
                punctuation_toggle_key: Hotkey::parse("ctrl+shift+."),
                ctrl_punctuation: true,
                zhuyin_layout: ZhuyinLayoutSpec::Eten41,
                custom_layout: None,
                punctuation_preset: PunctuationPreset::Mac,
                punct_overrides: BTreeMap::new(),
                mod_punct_overrides: BTreeMap::new(),
                font_scale: 150,
                learning: false,
                disabled_plugins: vec!["places".to_owned(), "sync".to_owned()],
                preset: Preset::Mac,
                keys: Bindings::default(),
                candidate_select_keys: SelectKeys::parse("asdfghjkl").unwrap(),
                candidate_anchor: CandidateAnchor::Before,
                cursor_after_choose: CursorAfterChoose::AfterWord,
                mode_switch_composition: ModeSwitchComposition::Commit,
                switch_notice: false,
                english_candidates: false,
                english_autocomplete: false,
                english_popup_auto: true,
                english_min_chars: 4,
                english_case_variants: CaseVariants::All,
                english_select_append_space: EnglishAppendSpace::Smart,
                english_learning: false,
                auto_space: true,
                english_in_english_mode: true,
                smart_english: false,
                bare_initial: BareInitial::Zhuyin,
                code_mode_auto_ide: false,
                code_mode_entry: CodeModeEntry::English,
                code_vim_mode: false,
                code_mode_apps: vec!["com.example.Editor".to_owned(), "foo*".to_owned()],
                code_mode_exclude_apps: vec!["bar".to_owned()],
                game_mode_auto: false,
                game_mode_apps: vec!["Game.exe".to_owned(), "game2*".to_owned()],
                game_mode_exclude_apps: vec!["javaw.exe".to_owned()],
                game_command_keys: parse_list("/, .").unwrap(),
            }
        );
        assert!(parse("disabled_plugins =\n").problems.is_empty());
        assert!(
            !parse("game_command_keys = tap:shift_l\n")
                .problems
                .is_empty()
        );
        assert!(
            parse("game_command_keys = none\n")
                .settings
                .game_command_keys
                .is_empty()
        );
        assert_eq!(
            parse("disabled_plugins = ../x\n").problems,
            [Problem::new(
                1,
                "disabled_plugins",
                ProblemKind::InvalidValue
            )]
        );
    }

    #[test]
    fn candidate_options_skip_values_they_do_not_take() {
        let parsed = parse(
            "candidate_select_keys = aab\ncandidate_anchor = left\ncursor_after_choose = end\n\
             mode_switch_composition = send\nswitch_notice = maybe\nenglish_candidates = maybe\n\
             english_case_variants = upper\nenglish_autocomplete = maybe\nenglish_min_chars = 0\n\
             english_min_chars = 6\nenglish_popup_auto = maybe\nenglish_select_append_space = always\n\
             english_learning = maybe\nenglish_in_english_mode = maybe\nsmart_english = maybe\n\
             bare_initial = both\nauto_space = maybe\n",
        );
        let skipped: Vec<_> = parsed.problems.iter().map(|p| p.kind).collect();
        assert_eq!(skipped, [ProblemKind::InvalidValue; 17]);
        assert_eq!(parsed.settings, Settings::defaults(Platform::Windows));
        let written = parse("candidate_select_keys = JKL\n")
            .settings
            .write_into("", Platform::Windows);
        assert!(written.contains("\ncandidate_select_keys = jkl\n"));
        assert!(written.contains("\n# switch_notice = on\n"));
    }

    #[test]
    fn punctuation_keys_and_marks_read_back_as_written() {
        let parsed = parse("half_width_punctuation = ，、\npunctuation_toggle_key = shift+space\n");
        assert_eq!(parsed.problems, []);
        let settings = parsed.settings;
        assert!(settings.half_width_punctuation.contains('<'));
        assert!(settings.half_width_punctuation.contains('\''));
        assert_eq!(
            settings.value("half_width_punctuation").as_deref(),
            Some("， 、")
        );
        assert_eq!(
            settings.value("punctuation_toggle_key").as_deref(),
            Some("shift+space")
        );
        let text = settings.write_into("", Platform::Windows);
        assert!(text.contains("\nhalf_width_punctuation = ， 、\n"));
        assert!(text.contains("\npunctuation_toggle_key = shift+space\n"));
        assert_eq!(parse(&text).settings, settings);
        // No key by default, and the file lists the option commented out
        let defaults = Settings::defaults(Platform::Windows);
        assert_eq!(defaults.punctuation_toggle_key, None);
        assert!(defaults.half_width_punctuation.is_empty());
        let text = defaults.write_into("", Platform::Windows);
        assert!(text.contains("\n# punctuation_toggle_key = \n"));
        for none in ["", "none", "OFF"] {
            let line =
                format!("punctuation_toggle_key = shift+space\npunctuation_toggle_key = {none}\n");
            assert_eq!(
                parse(&line).settings.punctuation_toggle_key,
                None,
                "{none:?}"
            );
        }
        assert_eq!(
            parse("punctuation_toggle_key = .\nhalf_width_punctuation = @\n").problems,
            [
                Problem::new(1, "punctuation_toggle_key", ProblemKind::InvalidValue),
                Problem::new(2, "half_width_punctuation", ProblemKind::InvalidValue),
            ]
        );
    }

    #[test]
    fn tolerates_bom_crlf_case_spacing_and_comments() {
        let text = "\u{feff}# comment\r\n; also a comment\r\n\r\n  Shift_Toggle=LEFT  # trailing\r\n\
                    ctrl_punctuation\t=\tyes\r\n";
        let parsed = parse(text);
        assert_eq!(parsed.problems, []);
        assert_eq!(parsed.settings.shift_toggle, ShiftToggle::Left);
        assert!(parsed.settings.ctrl_punctuation);
    }

    #[test]
    fn skips_bad_lines_and_keeps_the_rest() {
        let text = "shift_toggle = sideways\nwhat is this\nfont_size = 12\nfont_scale = 20\n\
                    shift_tap_timeout_ms = -1\ncaps_lock = lower\n";
        let parsed = parse(text);
        assert_eq!(
            parsed.problems,
            [
                Problem::new(1, "shift_toggle", ProblemKind::InvalidValue),
                Problem::new(2, "", ProblemKind::Malformed),
                Problem::new(3, "font_size", ProblemKind::UnknownKey),
                Problem::new(4, "font_scale", ProblemKind::InvalidValue),
                Problem::new(5, "shift_tap_timeout_ms", ProblemKind::InvalidValue),
            ]
        );
        let mut expected = Settings::defaults(Platform::Windows);
        expected.caps_lock_case = CapsLockCase::Lower;
        assert_eq!(parsed.settings, expected);
    }

    #[test]
    fn the_last_line_of_a_key_wins() {
        assert_eq!(
            parse("font_scale = 125\nfont_scale = 175\n")
                .settings
                .font_scale,
            175
        );
    }

    #[test]
    fn problem_keys_are_cut_for_the_log() {
        let long = "k".repeat(100);
        let parsed = parse(&format!("{long} = 1\n"));
        assert_eq!(parsed.problems[0].key.chars().count(), 32);
    }

    #[test]
    fn writing_into_nothing_lists_every_option_and_reads_back() {
        let mut settings = Settings::defaults(Platform::Windows);
        settings.shift_toggle = ShiftToggle::Right;
        let text = settings.write_into("", Platform::Windows);
        assert!(text.starts_with("# te.ime 設定"));
        assert!(text.contains("\nshift_toggle = right\n"));
        // Defaults stay commented out
        assert!(text.contains("\n# font_scale = 100\n"));
        for field in LISTED {
            assert!(text.contains(&*field.key()), "{}", field.key());
        }
        let parsed = parse(&text);
        assert_eq!(parsed.problems, []);
        assert_eq!(parsed.settings, settings);
    }

    #[test]
    fn writing_keeps_comments_unknown_keys_and_line_endings() {
        let original = "# mine\r\nshift_toggle = left # my comment\r\nmystery = 1\r\n";
        let mut settings = parse(original).settings;
        settings.shift_toggle = ShiftToggle::Off;
        settings.font_scale = 200;
        let text = settings.write_into(original, Platform::Windows);
        assert!(text.starts_with("# mine\r\nshift_toggle = off # my comment\r\nmystery = 1\r\n"));
        assert!(text.contains("\r\nfont_scale = 200\r\n"));
        assert!(!text.replace("\r\n", "").contains('\n'));
        assert_eq!(parse(&text).settings, settings);
    }

    #[test]
    fn writing_twice_changes_nothing_more() {
        let mut settings = Settings::defaults(Platform::Windows);
        settings.ctrl_punctuation = true;
        let once = settings.write_into("", Platform::Windows);
        assert_eq!(settings.write_into(&once, Platform::Windows), once);
    }

    #[test]
    fn a_changed_default_uncomments_its_example_and_back() {
        let defaults = Settings::defaults(Platform::Windows);
        let file = defaults.write_into("", Platform::Windows);
        let mut settings = defaults.clone();
        settings.font_scale = 125;
        let changed = settings.write_into(&file, Platform::Windows);
        assert!(changed.contains("\nfont_scale = 125\n"));
        assert!(!changed.contains("# font_scale"));
        // Once written, the line stays and takes the default value back
        let back = defaults.write_into(&changed, Platform::Windows);
        assert!(back.contains("\nfont_scale = 100\n"));
        assert_eq!(parse(&back).settings, defaults);
    }

    #[test]
    fn writing_keeps_a_bom() {
        let text =
            Settings::defaults(Platform::Windows).write_into("\u{feff}# x\n", Platform::Windows);
        assert!(text.starts_with("\u{feff}# x\n"));
    }

    #[test]
    fn paths_follow_each_platform() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| OsString::from(*value))
            }
        };
        let root = if cfg!(windows) {
            "C:\\Users\\u"
        } else {
            "/home/u"
        };
        let joined = |parts: &[&str]| {
            parts
                .iter()
                .fold(PathBuf::from(root), |p, part| p.join(part))
        };
        let home: &'static [(&str, &str)] = if cfg!(windows) {
            &[("HOME", "C:\\Users\\u"), ("APPDATA", "C:\\Users\\u")]
        } else {
            &[("HOME", "/home/u"), ("APPDATA", "/home/u")]
        };
        assert_eq!(
            path_from_env(Platform::Windows, env(home)),
            Some(joined(&["te.ime", "settings.ini"]))
        );
        assert_eq!(
            path_from_env(Platform::MacOs, env(home)),
            Some(joined(&[
                "Library",
                "Application Support",
                "te.ime",
                "settings.ini"
            ]))
        );
        assert_eq!(
            path_from_env(Platform::Linux, env(home)),
            Some(joined(&[".config", "te.ime", "settings.ini"]))
        );
        // A relative folder is not used
        assert_eq!(
            path_from_env(Platform::Linux, env(&[("HOME", "relative")])),
            None
        );
        assert_eq!(path_from_env(Platform::Windows, env(&[])), None);
    }

    #[test]
    fn the_file_is_read_again_only_when_it_changes() {
        let dir = std::env::temp_dir().join(format!("te-ime-settings-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(FILE_NAME);
        let _ = fs::remove_file(&path);
        let mut file = SettingsFile::new(Some(path.clone()), Platform::Windows);
        // No file: defaults, and nothing changed
        assert!(!file.refresh());
        assert_eq!(file.settings(), &Settings::defaults(Platform::Windows));
        fs::write(&path, "font_scale = 150\n").unwrap();
        assert!(file.refresh());
        assert_eq!(file.settings().font_scale, 150);
        assert!(!file.refresh());
        // A different size is a change even within the same modification time
        fs::write(&path, "font_scale = 1755\n").unwrap();
        assert!(file.refresh());
        assert_eq!(file.settings().font_scale, 100);
        fs::write(&path, vec![b'#'; MAX_FILE_BYTES as usize + 1]).unwrap();
        file.refresh();
        assert_eq!(file.settings(), &Settings::defaults(Platform::Windows));
        fs::remove_file(&path).unwrap();
        file.refresh();
        assert_eq!(file.settings(), &Settings::defaults(Platform::Windows));
        fs::remove_dir(&dir).unwrap();
        assert!(!SettingsFile::new(None, Platform::Linux).refresh());
    }

    #[test]
    fn single_settings_read_and_write_as_the_file_does() {
        let mut settings = Settings::defaults(Platform::MacOs);
        assert_eq!(settings.value("caps_lock").as_deref(), Some("lower"));
        assert_eq!(settings.value("Font_Scale").as_deref(), Some("100"));
        assert_eq!(settings.value("disabled_plugins").as_deref(), Some(""));
        assert_eq!(settings.value("nope"), None);
        assert!(settings.set_value("shift_toggle", " Right "));
        assert!(settings.set_value("learning", "no"));
        assert!(settings.set_value("disabled_plugins", "b, a"));
        assert!(!settings.set_value("font_scale", "999"));
        assert!(!settings.set_value("nope", "1"));
        assert_eq!(settings.value("shift_toggle").as_deref(), Some("right"));
        assert_eq!(settings.value("learning").as_deref(), Some("off"));
        assert_eq!(settings.value("disabled_plugins").as_deref(), Some("a,b"));
        assert_eq!(settings.font_scale, 100);
    }

    #[test]
    fn plugins_turn_on_and_off_keeping_the_others() {
        let mut settings = Settings::defaults(Platform::Linux);
        settings.disabled_plugins = vec!["gone".to_owned()];
        assert!(settings.set_plugin_enabled("places", false));
        assert_eq!(settings.disabled_plugins, ["gone", "places"]);
        assert!(settings.set_plugin_enabled("places", false));
        assert_eq!(settings.disabled_plugins, ["gone", "places"]);
        assert!(settings.set_plugin_enabled("places", true));
        assert_eq!(settings.disabled_plugins, ["gone"]);
        assert!(!settings.set_plugin_enabled("a,b", false));
        assert_eq!(settings.disabled_plugins, ["gone"]);
    }

    #[test]
    fn saving_replaces_the_file_and_keeps_the_users_lines() {
        let dir = std::env::temp_dir().join(format!("te-ime-settings-save-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join(FILE_NAME);
        let mut settings = Settings::defaults(Platform::MacOs);
        settings.font_scale = 125;
        let mut seen = None;
        save(&path, &settings, Platform::MacOs, |new| {
            seen = Some(new.to_path_buf())
        })
        .unwrap();
        assert_eq!(seen, Some(path.with_extension("ini.new")));
        assert!(!path.with_extension("ini.new").exists());
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# te.ime 設定"));
        assert_eq!(Settings::parse(&text, Platform::MacOs).settings, settings);
        fs::write(&path, "# mine\r\nfont_scale = 90 # small\r\nzoom = 2\r\n").unwrap();
        save(&path, &settings, Platform::MacOs, |_| {}).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# mine\r\nfont_scale = 125 # small\r\nzoom = 2\r\n"));
        fs::remove_dir_all(&dir).unwrap();
    }

    /// The toggle key and a settings window opened before it both write the file
    /// (docs/adr/0034-punctuation-width.md): each writes only what it changed.
    #[test]
    fn saving_changes_keeps_what_others_wrote_meanwhile() {
        let dir =
            std::env::temp_dir().join(format!("te-ime-settings-changes-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(FILE_NAME);
        fs::write(&path, "# mine\nfont_scale = 125\n").unwrap();
        let read = || Settings::parse(&fs::read_to_string(&path).unwrap(), Platform::Linux);
        let base = read().settings;
        let written = save_value(&path, "chinese_punctuation", "off", Platform::Linux, |_| {});
        assert!(!written.unwrap().chinese_punctuation);
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# mine\nfont_scale = 125\n"));
        assert!(text.contains("\nchinese_punctuation = off\n"));
        let mut edited = base.clone();
        edited.learning = false;
        let saved = save_changes(&path, &edited, &base, Platform::Linux, |_| {}).unwrap();
        assert!(!saved.chinese_punctuation);
        assert!(!saved.learning);
        assert_eq!(saved.font_scale, 125);
        assert_eq!(read().settings, saved);
        // Nothing changed still writes a missing file, with every option listed
        fs::remove_file(&path).unwrap();
        let saved = save_changes(&path, &base, &base, Platform::Linux, |_| {}).unwrap();
        assert_eq!(saved, Settings::defaults(Platform::Linux));
        assert!(
            fs::read_to_string(&path)
                .unwrap()
                .contains("\n# chinese_punctuation = on\n")
        );
        for (key, value) in [("zoom", "2"), ("chinese_punctuation", "maybe")] {
            let error = save_value(&path, key, value, Platform::Linux, |_| {}).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        }
        assert_eq!(read().settings, saved);
        fs::remove_dir_all(&dir).unwrap();
    }

    /// The toggle key saves on every press; lines of other settings stay as the user wrote them
    /// rather than being rewritten to the forms the file uses or to defaults.
    #[test]
    fn saving_some_settings_leaves_the_other_lines_as_written() {
        let dir =
            std::env::temp_dir().join(format!("te-ime-settings-lines-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(FILE_NAME);
        let mine = "shift_toggle = LEFT\nlearning = yes\nfont_scale = 999\n\
                    chinese_punctuation = on # mine\n";
        fs::write(&path, mine).unwrap();
        let saved =
            save_value(&path, "chinese_punctuation", "off", Platform::Linux, |_| {}).unwrap();
        assert!(!saved.chinese_punctuation);
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.starts_with(
            "shift_toggle = LEFT\nlearning = yes\nfont_scale = 999\n\
             chinese_punctuation = off # mine\n"
        ));
        let base = Settings::parse(&text, Platform::Linux).settings;
        let mut edited = base.clone();
        edited.learning = false;
        save_changes(&path, &edited, &base, Platform::Linux, |_| {}).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.starts_with(
            "shift_toggle = LEFT\nlearning = off\nfont_scale = 999\n\
             chinese_punctuation = off # mine\n"
        ));
        // A changed setting with only an example line takes it over
        assert!(text.contains("\n# ctrl_punctuation = off\n"));
        let mut edited = Settings::parse(&text, Platform::Linux).settings;
        let base = edited.clone();
        edited.ctrl_punctuation = true;
        save_changes(&path, &edited, &base, Platform::Linux, |_| {}).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("\nctrl_punctuation = on\n"));
        assert!(!text.contains("# ctrl_punctuation"));
        assert!(text.starts_with("shift_toggle = LEFT\nlearning = off\nfont_scale = 999\n"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn saves_wait_their_turn_for_the_lock() {
        let dir = std::env::temp_dir().join(format!("te-ime-settings-lock-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join(FILE_NAME);
        // Held by another writer past the wait: nothing is written
        let held = lock(&path).unwrap();
        let error = save_value(&path, "learning", "off", Platform::Linux, |_| {}).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::WouldBlock);
        assert!(!path.exists());
        drop(held);
        assert!(path.with_extension(LOCK_EXTENSION).exists());
        // Writers at once each keep what the others wrote
        let writes = [
            ("learning", "off"),
            ("ctrl_punctuation", "on"),
            ("caps_lock", "lower"),
            ("font_scale", "150"),
            ("default_mode", "english"),
            ("chinese_punctuation", "off"),
        ];
        let start = std::sync::Barrier::new(writes.len());
        std::thread::scope(|scope| {
            for (key, value) in writes {
                let (path, start) = (&path, &start);
                scope.spawn(move || {
                    start.wait();
                    loop {
                        match save_value(path, key, value, Platform::Linux, |_| {}) {
                            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
                            saved => break saved.unwrap(),
                        }
                    }
                });
            }
        });
        let text = fs::read_to_string(&path).unwrap();
        let settings = Settings::parse(&text, Platform::Linux).settings;
        for (key, value) in writes {
            assert_eq!(settings.value(key).as_deref(), Some(value), "{key}");
        }
        assert!(!path.with_extension("ini.new").exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn reloading_reads_a_file_that_looks_unchanged() {
        let dir =
            std::env::temp_dir().join(format!("te-ime-settings-reload-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(FILE_NAME);
        fs::write(&path, "font_scale = 125\n").unwrap();
        let mut file = SettingsFile::new(Some(path.clone()), Platform::Windows);
        assert!(file.refresh());
        let modified = fs::metadata(&path).unwrap().modified().unwrap();
        fs::write(&path, "font_scale = 150\n").unwrap();
        fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(modified)
            .unwrap();
        assert!(!file.refresh());
        assert_eq!(file.settings().font_scale, 125);
        assert!(file.reload());
        assert_eq!(file.settings().font_scale, 150);
        assert!(!file.reload());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn keys_of_actions_read_over_the_preset() {
        let parsed = parse(
            "key.cand.page_next = Minus, PgDn\nkey.comp.home = none\n\
             key.global.toggle_mode = tap:shift_r\nshift_toggle = left\npreset = PC\n",
        );
        assert_eq!(parsed.problems, []);
        let settings = parsed.settings;
        let value = |settings: &Settings, key| settings.value(key);
        assert_eq!(
            value(&settings, "key.cand.page_next").as_deref(),
            Some("minus, pagedown")
        );
        assert_eq!(value(&settings, "key.comp.home").as_deref(), Some("none"));
        assert_eq!(
            value(&settings, "key.global.toggle_mode").as_deref(),
            Some("tap:shift_r")
        );
        assert_eq!(value(&settings, "preset").as_deref(), Some("pc"));
        // Actions without a line keep the preset's keys, the global ones the older settings'
        assert_eq!(
            value(&settings, "key.cand.prev").as_deref(),
            Some("up, left")
        );
        let older = parse("shift_toggle = off\npunctuation_toggle_key = ctrl+.\n").settings;
        assert_eq!(
            value(&older, "key.global.toggle_mode").as_deref(),
            Some("none")
        );
        assert_eq!(
            value(&older, "key.global.toggle_punctuation").as_deref(),
            Some("ctrl+period")
        );
        assert_eq!(
            value(
                &Settings::defaults(Platform::Linux),
                "key.global.toggle_mode"
            )
            .as_deref(),
            Some("tap:shift")
        );
    }

    #[test]
    fn keys_an_action_cannot_take_skip_the_line() {
        let parsed = parse(
            "key.comp.commit = none\nkey.cand.cancel = escape, sideways\n\
             key.global.toggle_mode = a\nkey.comp.home = space\nkey.cand.nope = f2\n\
             preset = asus\n",
        );
        assert_eq!(
            parsed.problems,
            [
                Problem::new(1, "key.comp.commit", ProblemKind::RequiredKeys),
                Problem::new(2, "key.cand.cancel", ProblemKind::RequiredKeys),
                Problem::new(3, "key.global.toggle_mode", ProblemKind::InvalidValue),
                Problem::new(4, "key.comp.home", ProblemKind::InvalidValue),
                Problem::new(5, "key.cand.nope", ProblemKind::UnknownKey),
                Problem::new(6, "preset", ProblemKind::InvalidValue),
            ]
        );
        assert_eq!(parsed.settings, Settings::defaults(Platform::Windows));
        // An earlier line the action could take stays
        let settings = parse("key.comp.commit = ctrl+m\nkey.comp.commit = none\n").settings;
        assert_eq!(settings.value("key.comp.commit").as_deref(), Some("ctrl+m"));
        // Keys set some other way than the file still never leave a required action without one
        let mut settings = Settings::defaults(Platform::Windows);
        settings.keys.set(Action::Commit, Vec::new());
        assert_eq!(settings.value("key.comp.commit").as_deref(), Some("enter"));
    }

    /// `default` was the first preset's name and is no alias
    /// (docs/adr/0040-mac-keyboard-preset.md decision 1): the line is a problem and the
    /// platform's preset applies, as for any value a setting does not take.
    #[test]
    fn default_is_no_preset() {
        for (platform, preset) in [
            (Platform::Windows, Preset::Pc),
            (Platform::Linux, Preset::Pc),
            (Platform::MacOs, Preset::Mac),
        ] {
            let parsed = Settings::parse("preset = default\n", platform);
            assert_eq!(
                parsed.problems,
                [Problem::new(1, "preset", ProblemKind::InvalidValue)],
                "{platform:?}"
            );
            assert_eq!(
                parsed.settings,
                Settings::defaults(platform),
                "{platform:?}"
            );
            assert_eq!(parsed.settings.preset, preset, "{platform:?}");
            // A line before it that names a preset keeps it
            let chosen = Settings::parse("preset = mac\npreset = default\n", platform);
            assert_eq!(chosen.settings.preset, Preset::Mac, "{platform:?}");
            let chosen = Settings::parse("preset = pc\npreset = default\n", platform);
            assert_eq!(chosen.settings.preset, Preset::Pc, "{platform:?}");
        }
        let mut settings = Settings::defaults(Platform::Linux);
        assert!(!settings.set_value("preset", "default"));
        assert_eq!(settings.preset, Preset::Pc);
    }

    #[test]
    fn the_preset_is_written_as_a_line_only_where_it_is_not_the_platforms() {
        let comment = "# 按鍵風格：pc、mac（macOS 的預設）；key. 開頭的設定改掉其中的按鍵";
        for (platform, own, other) in [
            (Platform::Windows, Preset::Pc, Preset::Mac),
            (Platform::Linux, Preset::Pc, Preset::Mac),
            (Platform::MacOs, Preset::Mac, Preset::Pc),
        ] {
            let text = Settings::defaults(platform).write_into("", platform);
            let example = format!("\n{comment}\n# preset = {}\n", own.name());
            assert!(text.contains(&example), "{platform:?}");
            let mut settings = Settings::defaults(platform);
            settings.preset = other;
            let text = settings.write_into("", platform);
            assert!(
                text.contains(&format!("\npreset = {}\n", other.name())),
                "{platform:?}"
            );
            assert_eq!(
                Settings::parse(&text, platform).settings,
                settings,
                "{platform:?}"
            );
        }
        // No line leaves the choice to the reader's platform, as with a file te-sync brings from
        // another one; a line is the choice, whichever platform reads it
        let saved_on_mac = Settings::defaults(Platform::MacOs).write_into("", Platform::MacOs);
        let read_on_windows = Settings::parse(&saved_on_mac, Platform::Windows).settings;
        assert_eq!(read_on_windows.preset, Preset::Pc);
        let pc_on_mac = Settings::parse("preset = pc", Platform::MacOs).settings;
        let pinned = pc_on_mac.write_into("", Platform::MacOs);
        assert_eq!(
            Settings::parse(&pinned, Platform::MacOs).settings.preset,
            Preset::Pc
        );
    }

    #[test]
    fn the_preset_goes_back_to_the_platforms() {
        for (platform, preset, other) in [
            (Platform::Windows, Preset::Pc, Preset::Mac),
            (Platform::Linux, Preset::Pc, Preset::Mac),
            (Platform::MacOs, Preset::Mac, Preset::Pc),
        ] {
            let mut settings = Settings::defaults(platform);
            settings.preset = other;
            assert!(settings.reset_value("preset", platform), "{platform:?}");
            assert_eq!(settings.preset, preset, "{platform:?}");
            assert_eq!(settings, Settings::defaults(platform), "{platform:?}");
        }
    }

    #[test]
    fn only_keys_the_user_chose_are_written() {
        let defaults = Settings::defaults(Platform::Windows);
        let text = defaults.write_into("", Platform::Windows);
        assert!(text.contains("\n# preset = pc\n"));
        let key_lines = |text: &str| {
            text.lines()
                .filter(|line| line.trim_start_matches("# ").starts_with("key."))
                .count()
        };
        assert_eq!(key_lines(&text), 0);
        let mut settings = defaults.clone();
        assert!(settings.set_value("key.cand.page_next", "minus, pagedown"));
        // The preset's own keys stay an example
        assert!(settings.set_value("key.comp.commit", "Enter"));
        assert!(!settings.set_value("key.comp.commit", "a"));
        let text = settings.write_into("", Platform::Windows);
        assert!(text.contains("\nkey.cand.page_next = minus, pagedown\n"));
        assert!(text.contains("\n# key.comp.commit = enter\n"));
        assert!(text.contains("\n# 「送出」的按鍵，以逗號分隔"));
        assert_eq!(parse(&text).problems, []);
        assert_eq!(parse(&text).settings.keymap(), settings.keymap());
    }

    #[test]
    fn saving_changes_writes_keys_only_where_chosen() {
        let dir = std::env::temp_dir().join(format!("te-ime-settings-keys-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(FILE_NAME);
        fs::write(&path, "# mine\n").unwrap();
        let read = || fs::read_to_string(&path).unwrap();
        let base = Settings::parse(&read(), Platform::Linux).settings;
        let mut edited = base.clone();
        edited.shift_toggle = ShiftToggle::Right;
        edited
            .keys
            .set(Action::CandidatePageNext, parse_list("minus").unwrap());
        let saved = save_changes(&path, &edited, &base, Platform::Linux, |_| {}).unwrap();
        let text = read();
        assert!(text.starts_with("# mine\n"));
        assert!(text.contains("\nshift_toggle = right\n"));
        assert!(text.contains("\nkey.cand.page_next = minus\n"));
        assert!(!text.contains("key.global"));
        assert_eq!(saved.keymap(), edited.keymap());
        // A key line changes in place
        let mut edited = saved.clone();
        edited.keys.set(
            Action::CandidatePageNext,
            parse_list("equal, pagedown").unwrap(),
        );
        save_changes(&path, &edited, &saved, Platform::Linux, |_| {}).unwrap();
        let text = read();
        assert_eq!(text.matches("key.cand.page_next").count(), 1);
        assert!(text.contains("\nkey.cand.page_next = equal, pagedown\n"));
        // One key setting on its own, refused when the action cannot take it
        let saved = save_value(&path, "key.comp.commit", "ctrl+m", Platform::Linux, |_| {});
        assert_eq!(
            saved.unwrap().value("key.comp.commit").as_deref(),
            Some("ctrl+m")
        );
        let error =
            save_value(&path, "key.comp.commit", "none", Platform::Linux, |_| {}).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        assert!(read().contains("\nkey.comp.commit = ctrl+m\n"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn settings_go_back_to_their_defaults_one_by_one_or_all_keys() {
        let text = "shift_toggle = right\nshift_tap_timeout_ms = 400\ncaps_lock = lower\n\
             mode_scope = app\ndefault_mode = english\npunctuation_preset = mac\n\
             chinese_punctuation = off\n\
             half_width_punctuation = ，\npunctuation_toggle_key = ctrl+.\nctrl_punctuation = on\n\
             font_scale = 150\nlearning = off\ndisabled_plugins = a\nzhuyin_layout = ibm\n\
             candidate_select_keys = asdf\ncandidate_anchor = before\n\
             cursor_after_choose = after_word\nmode_switch_composition = clear\n\
             switch_notice = off\nenglish_candidates = off\nenglish_autocomplete = off\n\
             english_popup_auto = on\nenglish_min_chars = 3\nenglish_case_variants = off\n\
             english_select_append_space = on\nenglish_learning = off\nauto_space = on\n\
             english_in_english_mode = on\nsmart_english = off\nbare_initial = zhuyin\n\
             code_mode_auto_ide = off\ncode_mode_entry = english\ncode_vim_mode = off\n\
             code_mode_apps = a\ncode_mode_exclude_apps = b\n\
             game_mode_auto = off\ngame_mode_apps = c\ngame_mode_exclude_apps = d\n\
             game_command_keys = t\n\
             key.cand.page_next = minus\nkey.comp.commit = ctrl+m\n";
        let parsed = parse(text);
        assert_eq!(parsed.problems, []);
        let mut settings = parsed.settings;
        for field in LISTED {
            assert!(
                field.differs(&settings, &Settings::defaults(Platform::Windows))
                    || field == Field::Preset
            );
            assert!(settings.reset_value(&field.key(), Platform::Windows));
        }
        assert!(settings.reset_value("Key.Cand.Page_Next", Platform::Windows));
        assert!(!settings.reset_value("nope", Platform::Windows));
        let mut expected = Settings::defaults(Platform::Windows);
        expected
            .keys
            .set(Action::Commit, parse_list("ctrl+m").unwrap());
        assert_eq!(settings, expected);
        settings.candidate_select_keys = SelectKeys::parse("jkl").unwrap();
        settings.reset_keys();
        assert_eq!(settings, Settings::defaults(Platform::Windows));
    }

    #[test]
    fn keys_put_back_to_the_preset_leave_their_line_as_a_comment() {
        let dir =
            std::env::temp_dir().join(format!("te-ime-settings-reset-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(FILE_NAME);
        fs::write(
            &path,
            "key.cand.page_next = minus # mine\nfont_scale = 150\nkey.comp.home = home\n",
        )
        .unwrap();
        let read = || fs::read_to_string(&path).unwrap();
        let base = Settings::parse(&read(), Platform::Linux).settings;
        let mut edited = base.clone();
        assert!(edited.reset_value("key.cand.page_next", Platform::Linux));
        assert!(edited.reset_value("font_scale", Platform::Linux));
        let saved = save_changes(&path, &edited, &base, Platform::Linux, |_| {}).unwrap();
        assert_eq!(saved, edited);
        assert!(read().starts_with(
            "# key.cand.page_next = space, pagedown # mine\nfont_scale = 100\n\
             key.comp.home = home\n"
        ));
        // The keys the preset gives anyway count as the user's own until reset
        let mut edited = saved.clone();
        edited.reset_keys();
        save_changes(&path, &edited, &saved, Platform::Linux, |_| {}).unwrap();
        assert!(read().contains("\n# key.comp.home = home\n"));
        assert_eq!(
            Settings::parse(&read(), Platform::Linux).settings,
            Settings::defaults(Platform::Linux)
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_setting_applies_only_while_the_ones_it_needs_do() {
        // The setting, what turns it off, and what brings it back on top of that.
        for (key, off, on) in [
            ("shift_toggle", "key.global.toggle_mode = f9", ""),
            ("shift_toggle", "key.global.toggle_mode = none", ""),
            (
                "punctuation_toggle_key",
                "key.global.toggle_punctuation = f8",
                "",
            ),
            (
                "shift_tap_timeout_ms",
                "shift_toggle = off",
                "key.global.toggle_code_mode = tap:ctrl_l",
            ),
            (
                "shift_tap_timeout_ms",
                "key.global.toggle_mode = ctrl+space",
                "",
            ),
            ("bare_initial", "smart_english = off", ""),
            ("english_popup_auto", "english_candidates = off", ""),
            (
                "english_min_chars",
                "english_autocomplete = off",
                "english_popup_auto = on",
            ),
            (
                "english_min_chars",
                "english_autocomplete = off\nenglish_candidates = off\nenglish_popup_auto = on",
                "english_autocomplete = on",
            ),
            (
                "english_case_variants",
                "english_autocomplete = off\nenglish_candidates = off",
                "english_candidates = on",
            ),
            (
                "english_select_append_space",
                "english_autocomplete = off\nenglish_candidates = off",
                "english_autocomplete = on",
            ),
            ("english_learning", "learning = off", "learning = on"),
            (
                "english_learning",
                "english_autocomplete = off\nenglish_candidates = off",
                "english_candidates = on",
            ),
        ] {
            assert!(parse("").settings.applies(key), "{key} by default");
            let parsed = parse(off);
            assert!(parsed.problems.is_empty(), "{off}: {:?}", parsed.problems);
            assert!(!parsed.settings.applies(key), "{key} with {off}");
            if !on.is_empty() {
                let text = format!("{off}\n{on}");
                assert!(parse(&text).settings.applies(key), "{key} with {text}");
            }
        }
        assert!(parse("").settings.applies("no_such_setting"));
    }

    #[test]
    fn resetting_everything_keeps_the_old_file_as_a_backup() {
        let dir = std::env::temp_dir().join(format!("te-ime-settings-all-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join(FILE_NAME);
        let backup = path.with_extension(BACKUP_EXTENSION);
        // No file yet: nothing to keep
        let reset = reset_all(&path, Platform::MacOs, |_| {}).unwrap();
        assert_eq!(reset, Settings::defaults(Platform::MacOs));
        assert!(!backup.exists());
        fs::write(&path, "# mine\nfont_scale = 150\nzoom = 2\n").unwrap();
        reset_all(&path, Platform::MacOs, |_| {}).unwrap();
        assert_eq!(
            fs::read_to_string(&backup).unwrap(),
            "# mine\nfont_scale = 150\nzoom = 2\n"
        );
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# te.ime 設定"));
        assert!(!text.contains("zoom"));
        assert_eq!(
            Settings::parse(&text, Platform::MacOs).settings,
            Settings::defaults(Platform::MacOs)
        );
        assert_eq!(backup.file_name().unwrap(), "settings.ini.bak");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_file_keeps_the_problems_of_its_last_read() {
        let dir =
            std::env::temp_dir().join(format!("te-ime-settings-problems-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(FILE_NAME);
        let mut file = SettingsFile::new(Some(path.clone()), Platform::Windows);
        file.refresh();
        assert_eq!(file.problems(), []);
        fs::write(&path, "font_scale = 1000\n\nkey.comp.cancel = none\n").unwrap();
        file.refresh();
        assert_eq!(
            file.problems(),
            [
                Problem::new(1, "font_scale", ProblemKind::InvalidValue),
                Problem::new(3, "key.comp.cancel", ProblemKind::RequiredKeys),
            ]
        );
        assert_eq!(
            file.problems()[1].kind.describe(),
            "至少要有一個按鍵，已用預設"
        );
        fs::write(&path, vec![b'#'; MAX_FILE_BYTES as usize + 1]).unwrap();
        file.refresh();
        assert_eq!(
            file.problems(),
            [Problem::new(0, "", ProblemKind::TooLarge)]
        );
        fs::remove_file(&path).unwrap();
        file.refresh();
        assert_eq!(file.problems(), []);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn engines_take_the_settings_they_handle() {
        let mut settings = Settings::defaults(Platform::Windows);
        settings.shift_toggle = ShiftToggle::Off;
        settings.learning = false;
        settings.chinese_punctuation = false;
        let mut engine = Engine::new();
        assert!(engine.learning());
        engine.apply_settings(&settings);
        assert_eq!(engine.shift_toggle(), ShiftToggle::Off);
        assert!(!engine.learning());
        assert!(!engine.full_width_punctuation());
    }

    #[test]
    fn deferred_half_width_and_custom_punct_round_trip() {
        let parsed = Settings::parse(
            "half_width_punctuation = ｜\npunct.shift+backslash = ｜\npunctuation_preset = mac\n\
             mod_punct.alt+comma = ，\nmod_punct.alt+minus = none\n",
            Platform::Windows,
        );
        assert_eq!(parsed.problems, []);
        assert!(parsed.settings.half_width_punctuation.contains('|'));
        let written = parsed.settings.write_into("", Platform::Windows);
        assert_eq!(
            Settings::parse(&written, Platform::Windows).settings,
            parsed.settings
        );

        let conflict = Settings::parse(
            "zhuyin_layout = eten41\npunct.quote = 、\n",
            Platform::Linux,
        );
        assert_eq!(
            conflict.problems,
            [Problem::new(
                2,
                "punct.quote",
                ProblemKind::PunctuationOnZhuyinKey
            )]
        );
    }

    #[test]
    fn save_code_app_rule_mutates_only_code_app_fields_under_lock() {
        let dir =
            std::env::temp_dir().join(format!("te-ime-settings-code-apps-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(FILE_NAME);
        fs::write(&path, "# custom comment\nfont_scale = 125\n").unwrap();

        let saved = save_code_app_rule(
            &path,
            "com.example.Editor",
            CodeAppRuleAction::Include(Some(CodeModeEntry::English)),
            Platform::MacOs,
            |_| {},
        )
        .unwrap();
        assert_eq!(
            saved.code_mode_apps,
            vec!["com.example.Editor:english".to_owned()]
        );

        let excluded = save_code_app_rule(
            &path,
            "com.example.Editor",
            CodeAppRuleAction::Exclude,
            Platform::MacOs,
            |_| {},
        )
        .unwrap();
        assert!(excluded.code_mode_apps.is_empty());
        assert_eq!(
            excluded.code_mode_exclude_apps,
            vec!["com.example.Editor".to_owned()]
        );

        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("# custom comment"));
        assert!(text.contains("font_scale = 125"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn game_and_code_rules_of_one_app_exclude_each_other() {
        let dir =
            std::env::temp_dir().join(format!("te-ime-settings-game-apps-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(FILE_NAME);
        fs::write(
            &path,
            "# mine\ncode_mode_apps = game.exe:english, code.exe\n",
        )
        .unwrap();
        let read = || fs::read_to_string(&path).unwrap();

        let saved = save_game_app_rule(
            &path,
            r"C:\Games\Game.exe",
            GameAppRuleAction::Include,
            Platform::Windows,
            |_| {},
        )
        .unwrap();
        assert_eq!(saved.game_mode_apps, ["Game.exe"]);
        assert_eq!(saved.code_mode_apps, ["code.exe"]);
        assert!(read().contains("# mine\ncode_mode_apps = code.exe\n"));

        let saved = save_code_app_rule(
            &path,
            "game.exe",
            CodeAppRuleAction::Include(None),
            Platform::Windows,
            |_| {},
        )
        .unwrap();
        assert!(saved.game_mode_apps.is_empty());
        assert_eq!(saved.code_mode_apps, ["code.exe", "game.exe"]);

        // Excluding from one leaves the other alone.
        let saved = save_game_app_rule(
            &path,
            "code.exe",
            GameAppRuleAction::Exclude,
            Platform::Windows,
            |_| {},
        )
        .unwrap();
        assert_eq!(saved.game_mode_exclude_apps, ["code.exe"]);
        assert_eq!(saved.code_mode_apps, ["code.exe", "game.exe"]);
        let error = save_game_app_rule(
            &path,
            "  ",
            GameAppRuleAction::Include,
            Platform::Windows,
            |_| {},
        )
        .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sync_local_key_helpers_preserve_remote_and_ignore_local_in_hash() {
        assert!(is_valid_key("font_scale"));
        assert!(is_valid_key("KEY.COMP.COMMIT"));
        assert!(is_valid_key("punct.comma"));
        assert!(is_valid_key("mod_punct.alt+comma"));
        assert!(!is_valid_key("not_a_setting"));

        let local_keys = vec![
            "font_scale".to_owned(),
            "preset".to_owned(),
            "key.comp.commit".to_owned(),
        ];
        let remote = "# remote note\nshift_tap_timeout_ms = 350\nfont_scale = 200\n\
                      disabled_plugins = sync\nkey.comp.commit = ctrl+m\n";
        let local = "font_scale = 150\ndisabled_plugins = places\n";
        let merged = merge_local_keys(remote, local, &local_keys, Platform::Windows);
        assert!(merged.contains("# remote note"));
        assert!(merged.contains("shift_tap_timeout_ms = 350"));
        assert!(merged.contains("font_scale = 150"));
        assert!(merged.contains("disabled_plugins = places"));
        assert!(merged.contains("# key.comp.commit = "));
        assert!(!merged.contains("\nkey.comp.commit = ctrl+m"));

        // Minimal remote with missing local override appends only the changed local key.
        let minimal = merge_local_keys(
            "shift_tap_timeout_ms = 350\n",
            "font_scale = 150\n",
            &local_keys,
            Platform::Windows,
        );
        assert_eq!(minimal, "shift_tap_timeout_ms = 350\nfont_scale = 150\n");

        // Changing only local keys leaves normalize_for_sync_hash identical.
        let h1 = normalize_for_sync_hash(
            "shift_tap_timeout_ms = 350\nfont_scale = 150\ndisabled_plugins = places\n",
            &local_keys,
            Platform::Windows,
        );
        let h2 = normalize_for_sync_hash(
            "shift_tap_timeout_ms = 350\nfont_scale = 200\ndisabled_plugins = sync\n",
            &local_keys,
            Platform::Windows,
        );
        let h3 = normalize_for_sync_hash(
            "shift_tap_timeout_ms = 400\nfont_scale = 150\ndisabled_plugins = places\n",
            &local_keys,
            Platform::Windows,
        );
        assert_eq!(h1, h2);
        assert_ne!(h1, h3);
    }
}
