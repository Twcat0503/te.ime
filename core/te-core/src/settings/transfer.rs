//! Settings written out to move to another device or keep aside, and read back in
//! (docs/adr/0036-settings-tabs-and-shortcut-recording.md decision 7). Learned and custom words
//! are other files and never part of it.

use std::fmt;
use std::fs;
use std::io;
use std::path::Path;

use super::{
    Field, MAX_FILE_BYTES, Platform, Problem, ProblemKind, Section, Settings, all_fields_for,
    back_up, entry, lock, read_original, replace, strip_bom,
};
use crate::key::Modifiers;
use crate::keycheck::Finding;
use crate::keymap::{Action, KeyTrigger};

/// The first line of an export.
pub const EXPORT_MAGIC: &str = "# te.ime settings 1";
const MAGIC_PREFIX: &str = "# te.ime settings ";
const PLATFORM_PREFIX: &str = "# platform:";
const SECTIONS_PREFIX: &str = "# sections:";

/// The sections an export takes unless the user asks for more: plugins are installed per
/// device.
pub const EXPORT_SECTIONS: [Section; 4] = [
    Section::General,
    Section::Keys,
    Section::Punctuation,
    Section::Dictionary,
];

/// The sections an export takes: only the keys and punctuation when `only_keys`, else
/// [`EXPORT_SECTIONS`]; `plugins` adds which ones are turned off.
pub fn export_sections(only_keys: bool, plugins: bool) -> Vec<Section> {
    let mut sections = if only_keys {
        vec![Section::Keys, Section::Punctuation]
    } else {
        EXPORT_SECTIONS.to_vec()
    };
    if plugins {
        sections.push(Section::Plugins);
    }
    sections
}

/// What settings windows ask before importing the file called `name`.
pub fn import_question(name: &str) -> String {
    format!("匯入「{name}」？")
}

impl Settings {
    /// The settings of `sections` as an export holds them: the magic line, the platform and the
    /// sections, then each setting with its value, defaults included so importing puts every one
    /// back; keys of actions only where these settings give them their own, as importing the
    /// keys puts the others back to the preset's.
    pub fn export(&self, sections: &[Section], platform: Platform) -> String {
        let names: Vec<&str> = Section::ALL
            .into_iter()
            .filter(|section| sections.contains(section))
            .map(Section::name)
            .collect();
        let mut lines = vec![
            EXPORT_MAGIC.to_owned(),
            format!("{PLATFORM_PREFIX} {}", platform.name()),
            format!("{SECTIONS_PREFIX} {}", names.join(", ")),
        ];
        lines.extend(
            all_fields_for(self, None)
                .into_iter()
                .filter(|field| sections.contains(&field.section()) && field.listed(self))
                .map(|field| field.line(self, None)),
        );
        let mut text = lines.join("\n");
        text.push('\n');
        text
    }
}

/// Why a file cannot be imported at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportError {
    /// Over [`MAX_FILE_BYTES`], more than any settings file.
    TooLarge,
    /// Neither an export's first line nor any setting te.ime knows.
    NotSettings,
}

impl ImportError {
    pub fn describe(self) -> &'static str {
        match self {
            ImportError::TooLarge => "檔案超過 64 KiB，不是 te.ime 設定檔",
            ImportError::NotSettings => "不是 te.ime 設定檔",
        }
    }
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.describe())
    }
}

impl std::error::Error for ImportError {}

/// What importing a file would do, for settings windows to show before it does.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportPreview {
    /// The settings after the import.
    pub settings: Settings,
    /// The names of the settings it changes, in the order of the settings file.
    pub changed: Vec<String>,
    /// Lines it skips.
    pub problems: Vec<Problem>,
    /// What the key checks find afterwards that they do not find now.
    pub findings: Vec<Finding>,
    /// Exported on this other platform, with keys that hold Super, which is another key here:
    /// the Windows key, ⌘ or Super.
    pub other_platform_keys: Option<Platform>,
    /// Written by a newer te.ime: settings it added are skipped as unknown.
    pub newer: bool,
}

impl ImportPreview {
    /// What settings windows on `platform` show under [`import_question`]: what the import
    /// changes and what it skips, paragraphs a blank line apart.
    pub fn summary(&self, platform: Platform) -> String {
        const MAX_LISTED: usize = 10;
        let list = |items: Vec<String>| {
            let more = items.len().saturating_sub(MAX_LISTED);
            let mut shown: Vec<String> = items.into_iter().take(MAX_LISTED).collect();
            if more > 0 {
                shown.push(format!("還有 {more} 項"));
            }
            shown.join("\n")
        };
        let mut paragraphs = vec![format!(
            "會改變 {} 項設定：\n{}",
            self.changed.len(),
            list(self.changed.clone())
        )];
        if !self.problems.is_empty() {
            paragraphs.push(format!(
                "略過 {} 行：\n{}",
                self.problems.len(),
                list(self.problems.iter().map(Problem::summary).collect())
            ));
        }
        if !self.findings.is_empty() {
            let findings = self.findings.iter().map(|f| f.summary(platform));
            paragraphs.push(format!("按鍵問題：\n{}", list(findings.collect())));
        }
        if let Some(from) = self.other_platform_keys {
            let name = match platform {
                Platform::Windows => "Windows 鍵",
                Platform::MacOs => "Command 鍵",
                Platform::Linux => "Windows 標誌鍵",
            };
            paragraphs.push(format!(
                "在 {} 匯出：Super 鍵在 {} 是 {name}。",
                from.label(),
                platform.label()
            ));
        }
        if self.newer {
            paragraphs.push("由較新版本匯出，不認得的設定會略過。".to_owned());
        }
        paragraphs.push("會先備份成 settings.ini.bak。".to_owned());
        paragraphs.join("\n\n")
    }
}

/// The file at `path` as text to import; files larger than any settings file are not read.
pub fn read_import(path: &Path) -> io::Result<String> {
    if fs::metadata(path)?.len() > MAX_FILE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            ImportError::TooLarge,
        ));
    }
    Ok(String::from_utf8_lossy(&fs::read(path)?).into_owned())
}

/// What importing `text` over `current` would do.
pub fn preview_import(
    current: &Settings,
    text: &str,
    platform: Platform,
) -> Result<ImportPreview, ImportError> {
    let applied = apply(current, text)?;
    let changed = all_fields_for(&applied.settings, Some(current))
        .into_iter()
        .filter(|field| field.differs(&applied.settings, current))
        .map(|field| field.key().into_owned())
        .collect();
    let before = current.key_findings(platform);
    let findings = applied
        .settings
        .key_findings(platform)
        .into_iter()
        .filter(|finding| !before.contains(finding))
        .collect();
    Ok(ImportPreview {
        changed,
        problems: applied.problems,
        findings,
        other_platform_keys: applied
            .from
            .filter(|from| *from != platform && applied.super_keys),
        newer: applied.newer,
        settings: applied.settings,
    })
}

/// Imports `text` into the settings file at `path`: within the lock every save takes, copies
/// the file to `settings.ini.bak`, then writes the settings the import changes over what the
/// file holds now, leaving its other lines as they are. Returns the settings the file then
/// holds; text that is no settings is `InvalidData`, and the file is not touched.
pub fn import(
    path: &Path,
    text: &str,
    platform: Platform,
    before_replace: impl FnOnce(&Path),
) -> io::Result<Settings> {
    let _lock = lock(path)?;
    let original = read_original(path)?;
    let base = Settings::parse(&original, platform).settings;
    let applied =
        apply(&base, text).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let changed: Vec<Field> = all_fields_for(&applied.settings, Some(&base))
        .into_iter()
        .filter(|field| field.differs(&applied.settings, &base))
        .collect();
    back_up(path)?;
    replace(
        path,
        &applied
            .settings
            .write_fields_into(&original, platform, &changed),
        before_replace,
    )?;
    Ok(applied.settings)
}

struct Applied {
    settings: Settings,
    problems: Vec<Problem>,
    from: Option<Platform>,
    newer: bool,
    /// A key of the import holds Super.
    super_keys: bool,
}

/// `base` with the settings of `text`; an export of the keys also puts the actions it gives no
/// keys back to the preset's.
fn apply(base: &Settings, text: &str) -> Result<Applied, ImportError> {
    if text.len() as u64 > MAX_FILE_BYTES {
        return Err(ImportError::TooLarge);
    }
    let text = strip_bom(text);
    let version = text
        .lines()
        .next()
        .and_then(|line| line.trim().strip_prefix(MAGIC_PREFIX))
        .and_then(|version| version.trim().parse::<u32>().ok());
    let mut settings = base.clone();
    let mut problems = Vec::new();
    let mut from = None;
    let mut sections: Vec<Section> = Vec::new();
    let mut known = 0;
    let mut given: Vec<Action> = Vec::new();
    let mut given_punct: Vec<char> = Vec::new();
    let mut given_mod_punct: Vec<crate::punctuation::ModPunctKey> = Vec::new();
    let mut deferred_half_width: Vec<(usize, &str, &str)> = Vec::new();
    let mut punct_lines: Vec<(usize, &str, char)> = Vec::new();
    let mut super_keys = false;
    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if let Some(name) = trimmed.strip_prefix(PLATFORM_PREFIX) {
            from = Platform::named(name);
            continue;
        }
        if let Some(names) = trimmed.strip_prefix(SECTIONS_PREFIX) {
            sections = names.split(',').filter_map(Section::named).collect();
            continue;
        }
        let Some(entry) = entry(line) else {
            continue;
        };
        let line_number = index + 1;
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
            known += 1;
            continue;
        }
        if !field.set(&mut settings, value) {
            let kind = match field {
                Field::Key(action) if action.required() => ProblemKind::RequiredKeys,
                _ => ProblemKind::InvalidValue,
            };
            problems.push(Problem::new(line_number, key, kind));
            continue;
        }
        known += 1;
        let holds_super = |modifiers: Modifiers| modifiers.contains(Modifiers::SUPER);
        match field {
            Field::Key(action) => {
                given.push(action);
                super_keys |= settings.keys.get(action).is_some_and(|keys| {
                    keys.iter().any(|key| {
                        matches!(key, KeyTrigger::Press { modifiers, .. } if holds_super(*modifiers))
                    })
                });
            }
            Field::PunctuationToggleKey => {
                super_keys |= settings
                    .punctuation_toggle_key
                    .is_some_and(|hotkey| holds_super(hotkey.modifiers));
            }
            Field::Punct(ch) => {
                given_punct.push(ch);
                punct_lines.push((line_number, key, ch));
            }
            Field::ModPunct(k) => {
                given_mod_punct.push(k);
                super_keys |= holds_super(k.modifiers);
            }
            _ => {}
        }
    }
    if version.is_none() && known == 0 {
        return Err(ImportError::NotSettings);
    }
    if sections.contains(&Section::Keys) {
        for action in Action::ALL.into_iter().filter(|a| !given.contains(a)) {
            settings.keys.clear(action);
        }
    }
    if sections.contains(&Section::Punctuation) {
        settings
            .punct_overrides
            .retain(|k, _| given_punct.contains(k));
        settings
            .mod_punct_overrides
            .retain(|k, _| given_mod_punct.contains(k));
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
    Ok(Applied {
        settings,
        problems,
        from,
        newer: version.is_some_and(|version| version > 1),
        super_keys,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keycheck::{Issue, Reserver};
    use crate::keymap::parse_list;

    const ALL: [Section; 5] = Section::ALL;

    fn custom() -> Settings {
        let mut settings = Settings::defaults(Platform::Windows);
        settings.font_scale = 150;
        settings.ctrl_punctuation = true;
        settings.learning = false;
        settings.disabled_plugins = vec!["places".to_owned()];
        settings
            .keys
            .set(Action::Commit, parse_list("enter, ctrl+m").unwrap());
        settings
    }

    #[test]
    fn an_export_lists_every_setting_of_its_sections() {
        let text = custom().export(&EXPORT_SECTIONS, Platform::Windows);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines[..3],
            [
                "# te.ime settings 1",
                "# platform: windows",
                "# sections: general, keys, punctuation, dictionary"
            ]
        );
        // Defaults are written too, so importing puts them back.
        assert!(lines.contains(&"shift_toggle = both"));
        assert!(lines.contains(&"font_scale = 150"));
        assert!(lines.contains(&"key.comp.commit = enter, ctrl+m"));
        assert!(!lines.iter().any(|line| line.starts_with("key.comp.cancel")));
        assert!(!text.contains("disabled_plugins"));
        assert!(
            custom()
                .export(&ALL, Platform::Windows)
                .contains("disabled_plugins = places\n")
        );
        let keys = custom().export(&[Section::Keys, Section::Punctuation], Platform::Windows);
        assert!(keys.contains("# sections: keys, punctuation\n"));
        assert!(keys.contains("ctrl_punctuation = on"));
        assert!(!keys.contains("font_scale") && !keys.contains("learning"));
    }

    #[test]
    fn the_sections_of_an_export_follow_what_was_asked() {
        assert_eq!(export_sections(false, false), EXPORT_SECTIONS);
        assert_eq!(export_sections(false, true), ALL);
        assert_eq!(
            export_sections(true, false),
            [Section::Keys, Section::Punctuation]
        );
        assert_eq!(
            export_sections(true, true),
            [Section::Keys, Section::Punctuation, Section::Plugins]
        );
        assert_eq!(import_question("備份.ini"), "匯入「備份.ini」？");
    }

    #[test]
    fn a_summary_lists_the_changes_and_what_is_skipped() {
        let mut preview = ImportPreview {
            settings: Settings::defaults(Platform::Windows),
            changed: vec!["learning".to_owned()],
            problems: Vec::new(),
            findings: Vec::new(),
            other_platform_keys: None,
            newer: false,
        };
        assert_eq!(
            preview.summary(Platform::Windows),
            "會改變 1 項設定：\nlearning\n\n會先備份成 settings.ini.bak。"
        );
        preview.changed = (1..=12).map(|n| format!("name{n}")).collect();
        preview.problems = vec![Problem::new(4, "foo", ProblemKind::UnknownKey)];
        preview.findings = vec![Finding {
            action: Action::Commit,
            key: None,
            issue: Issue::NoKey,
        }];
        preview.newer = true;
        assert_eq!(
            preview.summary(Platform::Windows),
            "會改變 12 項設定：\nname1\nname2\nname3\nname4\nname5\nname6\nname7\nname8\n\
             name9\nname10\n還有 2 項\n\n\
             略過 1 行：\n第 4 行 foo：不認得的設定\n\n\
             按鍵問題：\n不能用　至少要有一個按鍵，已用預設\n\n\
             由較新版本匯出，不認得的設定會略過。\n\n\
             會先備份成 settings.ini.bak。"
        );
        preview.other_platform_keys = Some(Platform::MacOs);
        assert!(
            preview
                .summary(Platform::Windows)
                .contains("\n\n在 macOS 匯出：Super 鍵在 Windows 是 Windows 鍵。\n\n")
        );
        assert!(
            preview
                .summary(Platform::Linux)
                .contains("\n\n在 macOS 匯出：Super 鍵在 Linux 是 Windows 標誌鍵。\n\n")
        );
        preview.other_platform_keys = Some(Platform::Windows);
        assert!(
            preview
                .summary(Platform::MacOs)
                .contains("\n\n在 Windows 匯出：Super 鍵在 macOS 是 Command 鍵。\n\n")
        );
    }

    #[test]
    fn importing_an_export_gives_the_same_settings() {
        let exported = custom();
        let text = exported.export(&ALL, Platform::Windows);
        let mut other = Settings::defaults(Platform::Windows);
        other
            .keys
            .set(Action::Cancel, parse_list("ctrl+g").unwrap());
        other.switch_notice = false;
        let preview = preview_import(&other, &text, Platform::Windows).unwrap();
        assert_eq!(preview.settings, exported);
        assert_eq!(
            preview.changed,
            [
                "ctrl_punctuation",
                "font_scale",
                "learning",
                "disabled_plugins",
                "switch_notice",
                "key.comp.commit",
                "key.comp.cancel"
            ]
        );
        assert!(preview.problems.is_empty() && preview.findings.is_empty());
        assert_eq!((preview.other_platform_keys, preview.newer), (None, false));
        // Nothing changes when importing again.
        let again = preview_import(&exported, &text, Platform::Windows).unwrap();
        assert!(again.changed.is_empty());
    }

    #[test]
    fn an_export_of_some_sections_leaves_the_others() {
        let text = custom().export(&[Section::Punctuation], Platform::Windows);
        let mut other = Settings::defaults(Platform::Windows);
        other.font_scale = 200;
        other
            .keys
            .set(Action::Cancel, parse_list("ctrl+g").unwrap());
        let preview = preview_import(&other, &text, Platform::Windows).unwrap();
        assert_eq!(preview.changed, ["ctrl_punctuation"]);
        assert_eq!(preview.settings.font_scale, 200);
        assert!(preview.settings.keys.get(Action::Cancel).is_some());
    }

    #[test]
    fn imports_report_skipped_lines_new_key_problems_and_other_platforms() {
        let text = "# te.ime settings 1\n# platform: macos\n# sections: keys\n\
                    font_scale = 999\nnew_option = on\nno equals sign\n\
                    key.global.toggle_punctuation = super+period\n\
                    key.comp.cancel = enter\n";
        let current = Settings::defaults(Platform::Windows);
        let preview = preview_import(&current, text, Platform::Windows).unwrap();
        let kinds: Vec<(usize, &str, ProblemKind)> = preview
            .problems
            .iter()
            .map(|p| (p.line, p.key.as_str(), p.kind))
            .collect();
        assert_eq!(
            kinds,
            [
                (4, "font_scale", ProblemKind::InvalidValue),
                (5, "new_option", ProblemKind::UnknownKey),
                (6, "", ProblemKind::Malformed)
            ]
        );
        assert_eq!(
            preview.changed,
            ["key.global.toggle_punctuation", "key.comp.cancel"]
        );
        assert_eq!(preview.other_platform_keys, Some(Platform::MacOs));
        // The Windows key and . opens the emoji panel, and Enter is Commit's too.
        let issues: Vec<(Action, Issue)> = preview
            .findings
            .iter()
            .map(|finding| (finding.action, finding.issue))
            .collect();
        assert!(issues.contains(&(
            Action::TogglePunctuation,
            Issue::Reserved(Reserver::WindowsEmoji)
        )));
        assert!(issues.contains(&(Action::Cancel, Issue::SameKey(Action::Commit))));
        // The same keys from Windows are no surprise.
        let windows = text.replace("macos", "windows");
        let preview = preview_import(&current, &windows, Platform::Windows).unwrap();
        assert_eq!(preview.other_platform_keys, None);
    }

    #[test]
    fn files_that_are_no_settings_are_refused() {
        let current = Settings::defaults(Platform::Linux);
        assert_eq!(
            preview_import(&current, "hello\nworld = 1\n", Platform::Linux),
            Err(ImportError::NotSettings)
        );
        assert_eq!(
            preview_import(&current, &"#".repeat(70_000), Platform::Linux),
            Err(ImportError::TooLarge)
        );
        // A settings file copied by hand has no magic line but settings te.ime knows.
        let plain =
            preview_import(&current, "\u{feff}font_scale = 125\n", Platform::Linux).unwrap();
        assert_eq!(plain.changed, ["font_scale"]);
        // A newer export still imports what this version knows.
        let newer = preview_import(&current, "# te.ime settings 2\n", Platform::Linux).unwrap();
        assert!(newer.newer && newer.changed.is_empty());
    }

    #[test]
    fn importing_backs_up_the_file_and_keeps_its_other_lines() {
        let dir = std::env::temp_dir().join(format!("te-import-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("settings.ini");
        fs::create_dir_all(&dir).unwrap();
        let before = "# my notes\nfont_scale = 200 # big\nkey.comp.cancel = ctrl+g\n";
        fs::write(&path, before).unwrap();
        let text = "# te.ime settings 1\n# platform: windows\n# sections: keys\n\
                    learning = off\nkey.comp.commit = enter, ctrl+m\n";
        let mut shared = Vec::new();
        let settings = import(&path, text, Platform::Windows, |new| {
            shared.push(new.to_path_buf())
        })
        .unwrap();
        assert_eq!(shared.len(), 1);
        assert_eq!(
            fs::read_to_string(dir.join("settings.ini.bak")).unwrap(),
            before
        );
        let after = fs::read_to_string(&path).unwrap();
        assert!(after.starts_with("# my notes\nfont_scale = 200 # big\n"));
        // The keys export gives Cancel no keys of its own: back to the preset's.
        assert!(after.contains("# key.comp.cancel = escape\n"), "{after}");
        assert!(after.contains("learning = off\n"));
        assert!(after.contains("key.comp.commit = enter, ctrl+m\n"));
        assert_eq!(
            Settings::parse(&after, Platform::Windows).settings,
            settings
        );
        assert!(settings.keys.get(Action::Cancel).is_none());
        // Text that is no settings leaves the file alone.
        let error = import(&path, "hello\n", Platform::Windows, |_| {}).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert_eq!(fs::read_to_string(&path).unwrap(), after);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn large_files_are_not_read_for_import() {
        let dir = std::env::temp_dir().join(format!("te-import-read-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let small = dir.join("small.ini");
        fs::write(&small, "font_scale = 125\n").unwrap();
        assert_eq!(read_import(&small).unwrap(), "font_scale = 125\n");
        let large = dir.join("large.ini");
        fs::write(&large, vec![b'#'; 70_000]).unwrap();
        assert_eq!(
            read_import(&large).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
