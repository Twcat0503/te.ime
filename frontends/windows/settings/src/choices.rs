//! What the window shows, row by row, and what each entry of a drop-down list stands for.

use te_core::plugins::{Kind, Listed};
use te_core::punctuation::MARKS;
use te_core::{
    CapsLockCase, DEFAULT_SHIFT_TAP_TIMEOUT_MS, Hotkey, Mode, ModeScope, Settings, ShiftToggle,
};

pub const TITLE: &str = "te.ime 設定";
pub const NOTE: &str = "按「確定」或「套用」之後，切換到其他視窗再切回來就會生效。";
pub const OPEN_FILE: &str = "開啟設定檔(&O)";
pub const OK: &str = "確定";
pub const CANCEL: &str = "取消";
pub const APPLY: &str = "套用(&A)";
pub const PLUGINS: &str = "外掛";
pub const OPEN_PLUGINS: &str = "開啟外掛資料夾(&G)";
pub const NO_PLUGINS: &str = "還沒有安裝外掛。把外掛資料夾放進外掛資料夾後，重新開啟這個視窗。";
pub const FORGET_QUESTION: &str = "要清除 te.ime 記住的所有詞嗎？\n\n\
使用者詞庫（user-phrases.txt）與設定都不會變。清除後無法復原；\
有使用同步外掛時，其他裝置下次同步也會清除。";

pub fn more_plugins(count: usize) -> String {
    format!("另外 {count} 個外掛請在設定檔的 disabled_plugins 開關。")
}

pub fn forgotten(words: usize) -> String {
    format!("已清除 {words} 個記住的詞。正在使用的程式切換視窗之後生效。")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    Heading(&'static str),
    List(&'static str, List),
    Check(&'static str, Check),
    Button(&'static str, Action),
    /// A note, then a check box per punctuation mark: checked is full-width.
    Marks(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Forgets every learned word (docs/adr/0026-forgetting-and-the-shared-folder.md).
    ForgetLearned,
}

/// Labels keep their `&` mnemonic: Alt+the letter moves to the control after the label.
pub const ROWS: [Row; 17] = [
    Row::Heading("中英切換"),
    Row::List("單按 Shift 切換中英(&S)：", List::ShiftToggle),
    Row::List("單按要在多久內放開(&T)：", List::ShiftTapTimeout),
    Row::List("Caps Lock(&L)：", List::CapsLock),
    Row::Heading("模式"),
    Row::List("中英模式(&M)：", List::ModeScope),
    Row::List("開始時的模式(&D)：", List::DefaultMode),
    Row::Heading("標點"),
    Row::Check(
        "智慧注音模式用 Shift＋符號鍵與 ' [ ] 打全形中文標點(&P)",
        Check::ChinesePunctuation,
    ),
    Row::Marks(
        "打全形標點時，勾選的符號打全形，沒勾的打半形。半形是按鍵本身的字元，\
         只有 Shift＋, . ' 是 , . ;",
    ),
    Row::List(
        "切換全形／半形標點的快捷鍵(&H)：",
        List::PunctuationToggleKey,
    ),
    Row::Check(
        "用 Ctrl＋, . ' ; / 與 Ctrl＋Shift＋1 打「，。、；？！」(&K)",
        Check::CtrlPunctuation,
    ),
    Row::Heading("詞庫"),
    Row::Check("記住在候選窗選過的詞，下次優先使用(&R)", Check::Learning),
    Row::Button("清除記住的詞(&C)…", Action::ForgetLearned),
    Row::Heading("外觀"),
    Row::List("提示框與候選窗的字級(&F)：", List::FontScale),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
    ShiftToggle,
    ShiftTapTimeout,
    CapsLock,
    ModeScope,
    DefaultMode,
    PunctuationToggleKey,
    FontScale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    ChinesePunctuation,
    CtrlPunctuation,
    Learning,
}

/// What one entry of a list sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Value {
    ShiftToggle(ShiftToggle),
    ShiftTapTimeout(u32),
    CapsLock(CapsLockCase),
    ModeScope(ModeScope),
    DefaultMode(Mode),
    PunctuationToggleKey(Option<Hotkey>),
    FontScale(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entries {
    pub labels: Vec<String>,
    pub values: Vec<Value>,
    /// The entry that shows the current setting.
    pub selected: usize,
}

const SHIFT_TOGGLES: [(ShiftToggle, &str); 4] = [
    (ShiftToggle::Both, "左右兩側的 Shift"),
    (ShiftToggle::Left, "只有左邊的 Shift"),
    (ShiftToggle::Right, "只有右邊的 Shift"),
    (ShiftToggle::Off, "不切換（只用工作列按鈕）"),
];
/// 0 is no limit, listed last.
const SHIFT_TAP_TIMEOUTS: [u32; 5] = [150, 250, 400, 600, 0];
const CAPS_LOCK: [(CapsLockCase, &str); 2] = [
    (CapsLockCase::Upper, "鎖定大寫，照樣打注音"),
    (CapsLockCase::Lower, "打英文，按住 Shift 打大寫"),
];
const MODE_SCOPES: [(ModeScope, &str); 2] = [
    (ModeScope::Global, "所有程式共用"),
    (ModeScope::App, "每個程式各自記住"),
];
const DEFAULT_MODES: [(Mode, &str); 2] = [(Mode::Smart, "智慧注音"), (Mode::English, "英文")];
const FONT_SCALES: [u32; 7] = [75, 90, 100, 125, 150, 175, 200];
const DEFAULT_FONT_SCALE: u32 = 100;
/// After "none"; keys that are no common Windows shortcut in text fields.
const PUNCTUATION_TOGGLE_KEYS: [&str; 4] =
    ["ctrl+.", "ctrl+shift+.", "ctrl+shift+,", "shift+space"];

/// `ctrl+shift+.` as `Ctrl＋Shift＋.`.
pub fn hotkey_label(hotkey: Hotkey) -> String {
    let parts: Vec<String> = hotkey
        .to_text()
        .split('+')
        .map(|part| match part {
            "ctrl" => "Ctrl".to_owned(),
            "alt" => "Alt".to_owned(),
            "shift" => "Shift".to_owned(),
            "super" => "Win".to_owned(),
            "space" => "Space".to_owned(),
            key => key.to_ascii_uppercase(),
        })
        .collect();
    parts.join("＋")
}

/// The label of a punctuation mark's check box.
pub fn mark_label(index: usize) -> String {
    MARKS
        .get(index)
        .map(|mark| mark.full_width.to_string())
        .unwrap_or_default()
}

/// Whether mark `key` is full-width while punctuation is.
pub fn mark_full_width(settings: &Settings, key: char) -> bool {
    !settings.half_width_punctuation.contains(key)
}

pub fn set_mark_full_width(settings: &mut Settings, key: char, full_width: bool) {
    settings.half_width_punctuation = settings.half_width_punctuation.with(key, !full_width);
}

impl List {
    pub fn entries(self, settings: &Settings) -> Entries {
        match self {
            List::ShiftToggle => fixed(&SHIFT_TOGGLES, settings.shift_toggle, Value::ShiftToggle),
            List::ShiftTapTimeout => numbers(
                &SHIFT_TAP_TIMEOUTS,
                settings.shift_tap_timeout_ms,
                Value::ShiftTapTimeout,
                |ms| match ms {
                    0 => "不限時間".to_owned(),
                    DEFAULT_SHIFT_TAP_TIMEOUT_MS => format!("{ms} 毫秒（預設）"),
                    _ => format!("{ms} 毫秒"),
                },
            ),
            List::CapsLock => fixed(&CAPS_LOCK, settings.caps_lock_case, Value::CapsLock),
            List::ModeScope => fixed(&MODE_SCOPES, settings.mode_scope, Value::ModeScope),
            List::DefaultMode => fixed(&DEFAULT_MODES, settings.default_mode, Value::DefaultMode),
            List::PunctuationToggleKey => toggle_keys(settings.punctuation_toggle_key),
            List::FontScale => numbers(
                &FONT_SCALES,
                settings.font_scale,
                Value::FontScale,
                |scale| match scale {
                    DEFAULT_FONT_SCALE => format!("{scale}%（預設）"),
                    _ => format!("{scale}%"),
                },
            ),
        }
    }
}

impl Value {
    pub fn apply(self, settings: &mut Settings) {
        match self {
            Value::ShiftToggle(value) => settings.shift_toggle = value,
            Value::ShiftTapTimeout(value) => settings.shift_tap_timeout_ms = value,
            Value::CapsLock(value) => settings.caps_lock_case = value,
            Value::ModeScope(value) => settings.mode_scope = value,
            Value::DefaultMode(value) => settings.default_mode = value,
            Value::PunctuationToggleKey(value) => settings.punctuation_toggle_key = value,
            Value::FontScale(value) => settings.font_scale = value,
        }
    }
}

impl Check {
    pub fn get(self, settings: &Settings) -> bool {
        match self {
            Check::ChinesePunctuation => settings.chinese_punctuation,
            Check::CtrlPunctuation => settings.ctrl_punctuation,
            Check::Learning => settings.learning,
        }
    }

    pub fn set(self, settings: &mut Settings, on: bool) {
        match self {
            Check::ChinesePunctuation => settings.chinese_punctuation = on,
            Check::CtrlPunctuation => settings.ctrl_punctuation = on,
            Check::Learning => settings.learning = on,
        }
    }
}

/// A plugin's check box: its label, whether it can be checked, and its ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginCheck {
    pub label: String,
    pub id: String,
    pub usable: bool,
}

impl PluginCheck {
    /// `&` in a plugin's name is shown, not taken as a mnemonic.
    pub fn new(listed: &Listed) -> Self {
        let label = match &listed.plugin {
            Ok(plugin) => {
                let kind = match plugin.kind {
                    Kind::Data => "詞庫",
                    Kind::Program => "程式",
                };
                format!("{}（{kind}，{}）", plugin.name, plugin.version)
            }
            Err(problem) => format!("{}：{problem}", listed.folder),
        };
        Self {
            label: label.replace('&', "&&"),
            id: listed.folder.clone(),
            usable: listed.plugin.is_ok(),
        }
    }

    pub fn get(&self, settings: &Settings) -> bool {
        self.usable && !settings.disabled_plugins.contains(&self.id)
    }

    pub fn set(&self, settings: &mut Settings, on: bool) {
        if self.usable {
            settings.set_plugin_enabled(&self.id, on);
        }
    }
}

fn fixed<T: Copy + PartialEq>(
    options: &[(T, &str)],
    current: T,
    value: impl Fn(T) -> Value,
) -> Entries {
    Entries {
        labels: options
            .iter()
            .map(|(_, label)| (*label).to_owned())
            .collect(),
        values: options.iter().map(|(option, _)| value(*option)).collect(),
        selected: options
            .iter()
            .position(|(option, _)| *option == current)
            .unwrap_or_default(),
    }
}

/// None first; a key typed into the file that the list does not offer is added last, so the
/// window shows it and saving keeps it.
fn toggle_keys(current: Option<Hotkey>) -> Entries {
    let mut keys: Vec<Option<Hotkey>> = vec![None];
    keys.extend(
        PUNCTUATION_TOGGLE_KEYS
            .iter()
            .map(|text| Hotkey::parse(text)),
    );
    if !keys.contains(&current) {
        keys.push(current);
    }
    Entries {
        labels: keys
            .iter()
            .map(|key| key.map_or_else(|| "不使用（預設）".to_owned(), hotkey_label))
            .collect(),
        values: keys
            .iter()
            .copied()
            .map(Value::PunctuationToggleKey)
            .collect(),
        selected: keys
            .iter()
            .position(|key| *key == current)
            .unwrap_or_default(),
    }
}

/// A value typed into the file that the list does not offer is added in its place, so the
/// window shows it and saving keeps it.
fn numbers(
    presets: &[u32],
    current: u32,
    value: impl Fn(u32) -> Value,
    label: impl Fn(u32) -> String,
) -> Entries {
    let mut numbers = presets.to_vec();
    if !numbers.contains(&current) {
        numbers.push(current);
        // 0 means no limit and stays last.
        numbers.sort_by_key(|&n| if n == 0 { u32::MAX } else { n });
    }
    Entries {
        labels: numbers.iter().copied().map(label).collect(),
        values: numbers.iter().copied().map(value).collect(),
        selected: numbers
            .iter()
            .position(|&n| n == current)
            .unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use te_core::Platform;

    fn lists() -> impl Iterator<Item = List> {
        ROWS.iter().filter_map(|row| match row {
            Row::List(_, list) => Some(*list),
            _ => None,
        })
    }

    #[test]
    fn every_list_shows_the_defaults() {
        let defaults = Settings::defaults(Platform::Windows);
        for list in lists() {
            let entries = list.entries(&defaults);
            assert_eq!(entries.labels.len(), entries.values.len(), "{list:?}");
            let mut settings = defaults.clone();
            entries.values[entries.selected].apply(&mut settings);
            assert_eq!(settings, defaults, "{list:?}");
        }
        assert_eq!(
            List::ShiftTapTimeout.entries(&defaults).labels[1],
            "250 毫秒（預設）"
        );
    }

    #[test]
    fn choosing_each_entry_reads_back_as_selected() {
        let defaults = Settings::defaults(Platform::Windows);
        for list in lists() {
            let entries = list.entries(&defaults);
            for (index, value) in entries.values.iter().enumerate() {
                let mut settings = defaults.clone();
                value.apply(&mut settings);
                assert_eq!(list.entries(&settings).selected, index, "{list:?} {index}");
            }
        }
    }

    #[test]
    fn values_typed_into_the_file_are_listed_in_order() {
        let mut settings = Settings::defaults(Platform::Windows);
        settings.shift_tap_timeout_ms = 333;
        settings.font_scale = 300;
        let timeouts = List::ShiftTapTimeout.entries(&settings);
        assert_eq!(
            timeouts.labels,
            [
                "150 毫秒",
                "250 毫秒（預設）",
                "333 毫秒",
                "400 毫秒",
                "600 毫秒",
                "不限時間"
            ]
        );
        assert_eq!(timeouts.selected, 2);
        let scales = List::FontScale.entries(&settings);
        assert_eq!(scales.labels.last().map(String::as_str), Some("300%"));
        assert_eq!(scales.selected, scales.labels.len() - 1);
    }

    #[test]
    fn checks_read_and_write_their_setting() {
        let mut settings = Settings::defaults(Platform::Windows);
        for check in [
            Check::ChinesePunctuation,
            Check::CtrlPunctuation,
            Check::Learning,
        ] {
            let before = check.get(&settings);
            check.set(&mut settings, !before);
            assert_eq!(check.get(&settings), !before);
        }
        assert!(!settings.chinese_punctuation && settings.ctrl_punctuation && !settings.learning);
    }

    #[test]
    fn mnemonics_are_unique() {
        let labels = ROWS
            .iter()
            .filter_map(|row| match row {
                Row::List(label, _) | Row::Check(label, _) | Row::Button(label, _) => Some(*label),
                Row::Heading(_) | Row::Marks(_) => None,
            })
            .chain([OPEN_FILE, APPLY, OPEN_PLUGINS]);
        let mut seen = Vec::new();
        for label in labels {
            let key = label
                .split_once('&')
                .and_then(|(_, rest)| rest.chars().next())
                .unwrap_or_else(|| panic!("no mnemonic in {label}"));
            assert!(!seen.contains(&key), "{key} used twice");
            seen.push(key);
        }
    }

    #[test]
    fn toggle_keys_start_with_none_and_keep_a_typed_key() {
        let mut settings = Settings::defaults(Platform::Windows);
        let entries = List::PunctuationToggleKey.entries(&settings);
        assert_eq!(
            entries.labels,
            [
                "不使用（預設）",
                "Ctrl＋.",
                "Ctrl＋Shift＋.",
                "Ctrl＋Shift＋,",
                "Shift＋Space"
            ]
        );
        assert_eq!(entries.selected, 0);
        settings.punctuation_toggle_key = Hotkey::parse("cmd+alt+p");
        let entries = List::PunctuationToggleKey.entries(&settings);
        assert_eq!(
            entries.labels.last().map(String::as_str),
            Some("Alt＋Win＋P")
        );
        assert_eq!(entries.selected, entries.labels.len() - 1);
        for key in PUNCTUATION_TOGGLE_KEYS {
            assert!(Hotkey::parse(key).is_some(), "{key}");
        }
    }

    #[test]
    fn marks_are_full_width_unless_kept_half_width() {
        let mut settings = Settings::defaults(Platform::Windows);
        assert!(
            MARKS
                .iter()
                .all(|mark| mark_full_width(&settings, mark.key))
        );
        set_mark_full_width(&mut settings, '(', false);
        assert!(!mark_full_width(&settings, '('));
        assert_eq!(settings.half_width_punctuation.to_text(), "（");
        set_mark_full_width(&mut settings, '(', true);
        assert!(settings.half_width_punctuation.is_empty());
        assert_eq!(mark_label(0), "，");
        assert_eq!(mark_label(MARKS.len()), "");
    }

    #[test]
    fn plugin_checks_turn_plugins_on_and_off() {
        let folder = std::path::Path::new("plugins").join("places");
        let text = "id = places\nname = A&B\nversion = 1.0\nkind = data\nlicense = CC0-1.0\n\
                    phrases = p.txt\n";
        let listed = Listed {
            folder: "places".to_owned(),
            plugin: te_core::plugins::parse(text, &folder, "places"),
        };
        let check = PluginCheck::new(&listed);
        assert_eq!(check.label, "A&&B（詞庫，1.0）");
        let mut settings = Settings::defaults(Platform::Windows);
        settings.disabled_plugins = vec!["gone".to_owned()];
        assert!(check.get(&settings));
        check.set(&mut settings, false);
        assert_eq!(settings.disabled_plugins, ["gone", "places"]);
        assert!(!check.get(&settings));
        check.set(&mut settings, true);
        assert_eq!(settings.disabled_plugins, ["gone"]);
        let broken = PluginCheck::new(&Listed {
            folder: "broken".to_owned(),
            plugin: Err(te_core::plugins::Problem::NoDescriptor),
        });
        assert!(!broken.usable && !broken.get(&settings));
        assert!(broken.label.starts_with("broken："));
        broken.set(&mut settings, false);
        assert_eq!(settings.disabled_plugins, ["gone"]);
    }
}
