//! What the window shows, page by page and row by row, what each entry of a drop-down list
//! stands for, and what recording or removing a key does to the settings.

use std::path::PathBuf;

use te_core::code_mode::{
    BUILTIN_IDE_APPS, CodeAppRuleAction, apply_app_rule, matches_builtin_ide, parse_app_rule,
};
use te_core::keycheck::{Finding, Issue, Level};
use te_core::keymap::{Action as KeyAction, Context, KeyTrigger, Preset, SelectKeys, TapKey};
use te_core::plugins::{Kind, Listed, Plugin};
use te_core::punctuation::PunctMark;
use te_core::settings::{ImportPreview, Problem, Section};
use te_core::{
    BareInitial, BuiltInLayout, CandidateAnchor, CapsLockCase, CaseVariants, CodeModeEntry,
    CursorAfterChoose, DEFAULT_SHIFT_TAP_TIMEOUT_MS, EnglishAppendSpace, Hotkey, Mode, ModeScope,
    ModeSwitchComposition, Platform, PunctuationPreset, Settings, ShiftToggle, ZhuyinLayoutSpec,
};

pub const TITLE: &str = "te.ime 設定";
pub const NOTE: &str = "按「確定」或「套用」之後，切換到其他視窗再切回來就會生效。";
pub const OPEN_FILE: &str = "開啟設定檔(&O)";
pub const OK: &str = "確定";
pub const CANCEL: &str = "取消";
pub const APPLY: &str = "套用(&A)";
pub const PROBLEMS_BUTTON: &str = "查看(&V)…";
pub const NO_PLUGINS: &str =
    "還沒有安裝外掛。可點上方「從資料夾安裝外掛…」，或放入外掛資料夾後按「重新整理」。";
pub const CONFIGURE_SYNC: &str = "設定同步…";
pub const REMOVE_PLUGIN: &str = "移除…";
pub const FORGET_QUESTION: &str = "要清除 te.ime 記住的所有詞嗎？\n\n\
使用者詞庫（user-phrases.txt、user-english.txt）與設定都不會變。清除後無法復原；\
有使用同步外掛時，其他裝置下次同步也會清除。";
pub const RESET_ALL_QUESTION: &str = "要把所有設定還原成預設值嗎？\n\n\
目前的設定檔會先備份成同一個資料夾裡的 settings.ini.bak。自訂詞、記住的詞與外掛的檔案都不會變；\
視窗裡還沒套用的改動會一起捨棄。";
pub const DISCARD_QUESTION: &str = "視窗裡還有沒套用的改動，匯入會捨棄它們。要繼續嗎？";
pub const RECORD: &str = "錄製";
pub const STOP: &str = "取消";
pub const MORE: &str = "其他…";
pub const RESTORE: &str = "還原";
pub const RECORDING: &str = "請按下按鍵…";
pub const UNNAMED: &str = "這個鍵不能用，請按其他鍵";
pub const CLEAR_ALL: &str = "全部清除";
pub const EXPORT_TITLE: &str = "要匯出哪些設定？";
pub const EXPORT_CONTENT: &str = "匯出視窗裡目前的設定，不含自訂詞與記住的詞。";
pub const EXPORT_ALL: &str = "全部設定";
pub const EXPORT_KEYS: &str = "只有按鍵與標點";
pub const EXPORT_PLUGINS: &str = "包含外掛的開關（外掛要在每台裝置各自安裝）";
pub const EXPORT_FILE_NAME: &str = "te.ime 設定.ini";
pub const FILE_TYPE: &str = "te.ime 設定";
pub const EXE_FILE_TYPE: &str = "應用程式執行檔";
pub const ALL_FILES: &str = "所有檔案";
pub const SAME_SETTINGS: &str = "這個檔案的設定和目前的相同，沒有要匯入的。";
pub const CODE_APPS_TITLE: &str = "管理 Code 模式 App 清單";

/// One entry in the Windows Code mode App rules list dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeAppRow {
    pub pattern: String,
    pub entry: Option<CodeModeEntry>,
    pub excluded: bool,
    pub builtin: bool,
}

pub fn code_app_rows(settings: &Settings) -> Vec<CodeAppRow> {
    let mut rows: Vec<CodeAppRow> = settings
        .code_mode_apps
        .iter()
        .filter_map(|raw| parse_app_rule(raw))
        .map(|rule| CodeAppRow {
            builtin: matches_builtin_ide(&rule.pattern),
            pattern: rule.pattern,
            entry: rule.entry,
            excluded: false,
        })
        .collect();
    for pat in &settings.code_mode_exclude_apps {
        rows.push(CodeAppRow {
            builtin: matches_builtin_ide(pat),
            pattern: pat.clone(),
            entry: None,
            excluded: true,
        });
    }
    rows
}

pub fn format_code_app_row(row: &CodeAppRow) -> String {
    let kind = if row.excluded {
        "排除"
    } else {
        match row.entry {
            None => "跟隨預設",
            Some(CodeModeEntry::Smart) => "Code 智慧",
            Some(CodeModeEntry::English) => "進場純英文",
        }
    };
    if row.builtin {
        format!("{}　[{}・內建]", row.pattern, kind)
    } else {
        format!("{}　[{}]", row.pattern, kind)
    }
}

pub fn apply_code_app_rule(settings: &mut Settings, app: &str, action: CodeAppRuleAction) -> bool {
    apply_app_rule(
        &mut settings.code_mode_apps,
        &mut settings.code_mode_exclude_apps,
        app,
        action,
    )
}

pub fn windows_builtin_ide_apps() -> Vec<&'static str> {
    BUILTIN_IDE_APPS
        .iter()
        .copied()
        .filter(|pat| pat.ends_with(".exe"))
        .collect()
}

pub fn plugin_install_summary(plugin: &Plugin, already_installed: bool) -> String {
    let kind = match plugin.kind {
        Kind::Data => "資料包",
        Kind::Program => "獨立程式",
    };
    let title = if already_installed {
        format!("要覆蓋安裝外掛「{}」嗎？", plugin.name)
    } else {
        format!("要安裝外掛「{}」嗎？", plugin.name)
    };
    let mut lines = vec![
        title,
        String::new(),
        format!("{}（{kind}，{}）", plugin.name, plugin.version),
        format!("ID：{}", plugin.id),
    ];
    let mut meta = vec![format!("授權：{}", plugin.license)];
    if let Some(author) = &plugin.author {
        meta.push(format!("作者：{author}"));
    }
    lines.push(meta.join("・"));
    if let Some(description) = &plugin.description {
        lines.push(description.clone());
    }
    if already_installed {
        lines.push("已安裝相同 ID 的外掛，繼續將會覆蓋現有版本。".to_owned());
    }
    if plugin.kind == Kind::Program {
        lines.push("注意：這是獨立程式外掛，包含可執行檔案。請只安裝你信任的來源。".to_owned());
    }
    lines.join("\n")
}

pub fn plugin_installed_notice(name: &str) -> String {
    format!("已安裝外掛「{name}」。正在使用的程式切換視窗之後生效。")
}

pub fn plugin_remove_question(id: &str, name: &str, is_program: bool) -> String {
    let display = if name.is_empty() { id } else { name };
    if is_program {
        format!(
            "要移除外掛「{display}」嗎？\n\n\
             會刪除外掛資料夾裡的「{id}」。此程式在輸入法資料夾外儲存的獨立設定（例如同步設定）不會被刪除。"
        )
    } else {
        format!(
            "要移除外掛「{display}」嗎？\n\n\
             會刪除外掛資料夾裡的「{id}」，自訂詞與設定都不會變。"
        )
    }
}

pub fn forgotten(words: usize) -> String {
    format!("已清除 {words} 個記住的詞。正在使用的程式切換視窗之後生效。")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    Heading(&'static str),
    List(&'static str, List),
    Check(&'static str, Check),
    Button(&'static str, Command),
    /// A note, then a check box per punctuation mark: checked is full-width.
    Marks(&'static str),
    /// Secondary text.
    Note(&'static str),
    /// A check box per installed plugin, and a note when there are none or too many.
    Plugins,
    /// A row per action of the context: its keys, the buttons and what the checks find.
    Keys(Context),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// Forgets every learned word (docs/adr/0026-forgetting-and-the-shared-folder.md).
    ForgetLearned,
    BrowsePluginCatalog,
    InstallPluginFolder,
    ReloadPlugins,
    OpenPlugins,
    OpenKeymaps,
    ManageCodeApps,
    /// Back to the preset's keys and select keys, in the window until saved.
    ResetKeys,
    /// Every setting back to its default in the file, after a backup
    /// (docs/adr/0035-keymap-actions-and-presets.md decision 8).
    ResetAll,
    Export,
    Import,
}

pub struct Page {
    pub section: Section,
    pub rows: &'static [Row],
}

/// The tabs (docs/adr/0036-settings-tabs-and-shortcut-recording.md decision 1). Labels keep
/// their `&` mnemonic, unique within a page and with the footer and the problem bar: Alt+the
/// letter moves to the control after the label.
pub const PAGES: [Page; 5] = [
    Page {
        section: Section::General,
        rows: &[
            Row::Heading("中英切換"),
            Row::List("單按 Shift 切換中英(&S)：", List::ShiftToggle),
            Row::List("單按要在多久內放開(&T)：", List::ShiftTapTimeout),
            Row::List("Caps Lock(&L)：", List::CapsLock),
            Row::List("用按鍵切換時的組字(&C)：", List::ModeSwitchComposition),
            Row::Check(
                "切換時在游標旁顯示「中」「英」「全」「半」(&N)",
                Check::SwitchNotice,
            ),
            Row::Heading("模式"),
            Row::List("中英模式(&M)：", List::ModeScope),
            Row::List("開始時的模式(&D)：", List::DefaultMode),
            Row::Heading("Code 模式（開發者）"),
            Row::Check(
                "自動在常見 IDE 與終端機開啟 Code 模式(&K)",
                Check::CodeModeAutoIde,
            ),
            Row::List("進入 Code App 時的起始模式(&P)：", List::CodeModeEntry),
            Row::Check(
                "Vim 友善：Code 智慧模式無組字按 Esc（或 Ctrl+[）切回純英文(&B)",
                Check::CodeVimMode,
            ),
            Row::Button("管理 App 清單(&G)…", Command::ManageCodeApps),
            Row::Heading("外觀"),
            Row::List("提示框與候選窗的字級(&F)：", List::FontScale),
            Row::Heading("設定檔"),
            Row::Button("匯出設定(&E)…", Command::Export),
            Row::Button("匯入設定(&I)…", Command::Import),
            Row::Button("全部重設(&R)…", Command::ResetAll),
            Row::Note(NOTE),
        ],
    },
    Page {
        section: Section::Keys,
        rows: &[
            Row::List("按鍵的風格(&Y)：", List::Preset),
            Row::List("注音鍵盤配置(&Z)：", List::ZhuyinLayout),
            Row::Button("開啟鍵位資料夾(&J)", Command::OpenKeymaps),
            Row::List("候選窗的選字鍵(&K)：", List::SelectKeys),
            Row::List("↓ 列出的詞(&L)：", List::CandidateAnchor),
            Row::List("選字後的游標(&U)：", List::CursorAfterChoose),
            Row::Note(
                "按「錄製」再按下要用的鍵，只按一下左右 Shift 或 Ctrl 也可以。按了沒有反應的鍵，\
                 可能是作業系統或其他程式先用掉了；單按 Shift、Ctrl 也可以從「其他」選。",
            ),
            Row::Heading("全域（智慧注音模式，不論有沒有在打字）"),
            Row::Keys(Context::Global),
            Row::Heading("組字時"),
            Row::Keys(Context::Composing),
            Row::Heading("候選窗開著時"),
            Row::Keys(Context::Candidates),
            Row::Button("只重設按鍵(&R)", Command::ResetKeys),
        ],
    },
    Page {
        section: Section::Punctuation,
        rows: &[
            Row::List("標點風格(&S)：", List::PunctuationPreset),
            Row::Check(
                "智慧注音模式用符號鍵打全形中文標點(&P)",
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
        ],
    },
    Page {
        section: Section::Dictionary,
        rows: &[
            Row::Heading("記住的詞"),
            Row::Check("記住在候選窗選過的詞，下次優先使用(&R)", Check::Learning),
            Row::Check("記住選過與補全的英文詞(&L)", Check::EnglishLearning),
            Row::Button("清除記住的詞(&C)…", Command::ForgetLearned),
            Row::Heading("智慧判斷"),
            Row::Check(
                "智慧模式自動判斷英文與英文後接注音(&S)",
                Check::SmartEnglish,
            ),
            Row::List("只有單一聲母按 Space 時(&B)：", List::BareInitial),
            Row::Heading("英文選詞與補全"),
            Row::Check("英文段按 ↓ 列出英文候選(&D)", Check::EnglishCandidates),
            Row::Check(
                "打英文時在提示框顯示補全，按 Tab 或 → 接受(&T)",
                Check::EnglishAutocomplete,
            ),
            Row::Check("打英文時自動跳出英文候選窗(&P)", Check::EnglishPopupAuto),
            Row::List("補全與自動跳出所需字母數(&N)：", List::EnglishMinChars),
            Row::List("英文候選的大小寫(&K)：", List::EnglishCaseVariants),
            Row::List(
                "選完英文詞後自動加空白(&U)：",
                List::EnglishSelectAppendSpace,
            ),
            Row::Check(
                "英文模式也組字並提供英文候選與補全(&E)",
                Check::EnglishInEnglishMode,
            ),
            Row::Note(
                "開啟「英文模式也組字」後，終端機與密碼欄等英文輸入場合的行為會改變（Code 模式下不受影響）。",
            ),
        ],
    },
    Page {
        section: Section::Plugins,
        rows: &[
            Row::Button("瀏覽官方與已驗證外掛(&B)…", Command::BrowsePluginCatalog),
            Row::Button("從資料夾安裝外掛(&I)…", Command::InstallPluginFolder),
            Row::Button("重新整理(&R)", Command::ReloadPlugins),
            Row::Button("開啟外掛資料夾(&G)", Command::OpenPlugins),
            Row::Plugins,
            Row::Note(
                "外掛資料包由 te.ime 離線讀取；獨立程式外掛由你自行執行，te.ime 本體不連網也不會自動啟動。",
            ),
        ],
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
    ShiftToggle,
    ShiftTapTimeout,
    CapsLock,
    ModeSwitchComposition,
    ModeScope,
    DefaultMode,
    CodeModeEntry,
    PunctuationToggleKey,
    FontScale,
    Preset,
    ZhuyinLayout,
    PunctuationPreset,
    SelectKeys,
    CandidateAnchor,
    CursorAfterChoose,
    BareInitial,
    EnglishMinChars,
    EnglishCaseVariants,
    EnglishSelectAppendSpace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    SwitchNotice,
    ChinesePunctuation,
    CtrlPunctuation,
    Learning,
    EnglishLearning,
    SmartEnglish,
    EnglishCandidates,
    EnglishAutocomplete,
    EnglishPopupAuto,
    EnglishInEnglishMode,
    CodeModeAutoIde,
    CodeVimMode,
}

/// What one entry of a list sets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    ShiftToggle(ShiftToggle),
    ShiftTapTimeout(u32),
    CapsLock(CapsLockCase),
    ModeSwitchComposition(ModeSwitchComposition),
    ModeScope(ModeScope),
    DefaultMode(Mode),
    CodeModeEntry(CodeModeEntry),
    PunctuationToggleKey(Option<Hotkey>),
    PunctuationPreset(PunctuationPreset),
    FontScale(u32),
    Preset(Preset),
    ZhuyinLayout(ZhuyinLayoutSpec),
    SelectKeys(SelectKeys),
    CandidateAnchor(CandidateAnchor),
    CursorAfterChoose(CursorAfterChoose),
    BareInitial(BareInitial),
    EnglishMinChars(u32),
    EnglishCaseVariants(CaseVariants),
    EnglishSelectAppendSpace(EnglishAppendSpace),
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
const MODE_SWITCH_COMPOSITIONS: [(ModeSwitchComposition, &str); 3] = [
    (ModeSwitchComposition::Keep, "保留，中英並排（預設）"),
    (ModeSwitchComposition::Commit, "先送出"),
    (ModeSwitchComposition::Clear, "清除"),
];
const MODE_SCOPES: [(ModeScope, &str); 2] = [
    (ModeScope::Global, "所有程式共用"),
    (ModeScope::App, "每個程式各自記住"),
];
const DEFAULT_MODES: [(Mode, &str); 2] = [(Mode::Smart, "智慧注音"), (Mode::English, "英文")];
const CODE_MODE_ENTRIES: [(CodeModeEntry, &str); 2] = [
    (
        CodeModeEntry::Smart,
        "Code 智慧模式（可中英混打，半形標點）",
    ),
    (CodeModeEntry::English, "進 IDE 自動切純英文（離開後還原）"),
];
const FONT_SCALES: [u32; 7] = [75, 90, 100, 125, 150, 175, 200];
const DEFAULT_FONT_SCALE: u32 = 100;
/// After "none"; keys that are no common Windows shortcut in text fields.
const PUNCTUATION_TOGGLE_KEYS: [&str; 5] = [
    "ctrl+.",
    "ctrl+shift+.",
    "ctrl+shift+,",
    "alt+shift+h",
    "shift+space",
];
/// The digits, then the home row as other Zhuyin input methods offer it.
const SELECT_KEYS: [&str; 2] = ["123456789", "asdfghjkl"];
const CANDIDATE_ANCHORS: [(CandidateAnchor, &str); 3] = [
    (
        CandidateAnchor::Auto,
        "游標後是注音就往後，否則到游標為止（預設）",
    ),
    (CandidateAnchor::After, "從游標往後"),
    (CandidateAnchor::Before, "到游標為止"),
];
const CURSORS_AFTER_CHOOSE: [(CursorAfterChoose, &str); 2] = [
    (CursorAfterChoose::Stay, "留在原處（預設）"),
    (CursorAfterChoose::AfterWord, "移到選中的詞後面"),
];
const BARE_INITIALS: [(BareInitial, &str); 2] = [
    (BareInitial::English, "當成英文（預設）"),
    (BareInitial::Zhuyin, "打出注音符號"),
];
const ENGLISH_MIN_CHARS: [(u32, &str); 5] = [
    (1, "1 個字母"),
    (2, "2 個字母（預設）"),
    (3, "3 個字母"),
    (4, "4 個字母"),
    (5, "5 個字母"),
];
const ENGLISH_CASE_VARIANTS: [(CaseVariants, &str); 3] = [
    (CaseVariants::Canonical, "詞表的寫法，如 iPhone（預設）"),
    (CaseVariants::All, "加上開頭大寫與全大寫"),
    (CaseVariants::Off, "照輸入的大小寫"),
];
const ENGLISH_SELECT_APPEND_SPACES: [(EnglishAppendSpace, &str); 3] = [
    (EnglishAppendSpace::Off, "不加（預設）"),
    (EnglishAppendSpace::Smart, "接著打英文時自動補"),
    (EnglishAppendSpace::On, "一律加空白"),
];

/// `ctrl+shift+.` as `Ctrl＋Shift＋.`.
pub fn hotkey_label(hotkey: Hotkey) -> String {
    KeyTrigger::from(hotkey).label(Platform::Windows)
}

pub fn key_label(key: KeyTrigger) -> String {
    key.label(Platform::Windows)
}

/// The label of a punctuation mark's check box.
pub fn mark_label(mark: &PunctMark) -> String {
    mark.full_width.clone()
}

/// Whether mark `key` is full-width while punctuation is.
pub fn mark_full_width(settings: &Settings, key: char) -> bool {
    !settings.half_width_punctuation.contains(key)
}

pub fn set_mark_full_width(settings: &mut Settings, key: char, full_width: bool) {
    settings.half_width_punctuation = settings.half_width_punctuation.with(key, !full_width);
}

impl List {
    #[cfg(test)]
    fn entries(self, settings: &Settings) -> Entries {
        self.entries_with_custom(settings, &[])
    }

    pub fn entries_with_custom(self, settings: &Settings, custom_layouts: &[String]) -> Entries {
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
            List::ModeSwitchComposition => fixed(
                &MODE_SWITCH_COMPOSITIONS,
                settings.mode_switch_composition,
                Value::ModeSwitchComposition,
            ),
            List::ModeScope => fixed(&MODE_SCOPES, settings.mode_scope, Value::ModeScope),
            List::DefaultMode => fixed(&DEFAULT_MODES, settings.default_mode, Value::DefaultMode),
            List::CodeModeEntry => fixed(
                &CODE_MODE_ENTRIES,
                settings.code_mode_entry,
                Value::CodeModeEntry,
            ),
            List::PunctuationPreset => {
                let presets: Vec<(PunctuationPreset, &str)> = PunctuationPreset::ALL
                    .into_iter()
                    .map(|preset| (preset, preset.label()))
                    .collect();
                fixed(
                    &presets,
                    settings.punctuation_preset,
                    Value::PunctuationPreset,
                )
            }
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
            List::Preset => {
                let presets: Vec<(Preset, &str)> = Preset::ALL
                    .into_iter()
                    .map(|preset| (preset, preset.label()))
                    .collect();
                fixed(&presets, settings.preset, Value::Preset)
            }
            List::ZhuyinLayout => zhuyin_layouts(&settings.zhuyin_layout, custom_layouts),
            List::SelectKeys => select_keys(settings.candidate_select_keys),
            List::CandidateAnchor => fixed(
                &CANDIDATE_ANCHORS,
                settings.candidate_anchor,
                Value::CandidateAnchor,
            ),
            List::CursorAfterChoose => fixed(
                &CURSORS_AFTER_CHOOSE,
                settings.cursor_after_choose,
                Value::CursorAfterChoose,
            ),
            List::BareInitial => fixed(&BARE_INITIALS, settings.bare_initial, Value::BareInitial),
            List::EnglishMinChars => fixed(
                &ENGLISH_MIN_CHARS,
                settings.english_min_chars,
                Value::EnglishMinChars,
            ),
            List::EnglishCaseVariants => fixed(
                &ENGLISH_CASE_VARIANTS,
                settings.english_case_variants,
                Value::EnglishCaseVariants,
            ),
            List::EnglishSelectAppendSpace => fixed(
                &ENGLISH_SELECT_APPEND_SPACES,
                settings.english_select_append_space,
                Value::EnglishSelectAppendSpace,
            ),
        }
    }

    /// The list stands for a key the keys page can give its own instead, which then wins.
    pub fn overridden_by(self) -> Option<KeyAction> {
        match self {
            List::ShiftToggle => Some(KeyAction::ToggleMode),
            List::PunctuationToggleKey => Some(KeyAction::TogglePunctuation),
            _ => None,
        }
    }
}

impl Value {
    pub fn apply(&self, settings: &mut Settings) {
        match self {
            Value::ShiftToggle(value) => settings.shift_toggle = *value,
            Value::ShiftTapTimeout(value) => settings.shift_tap_timeout_ms = *value,
            Value::CapsLock(value) => settings.caps_lock_case = *value,
            Value::ModeSwitchComposition(value) => settings.mode_switch_composition = *value,
            Value::ModeScope(value) => settings.mode_scope = *value,
            Value::DefaultMode(value) => settings.default_mode = *value,
            Value::CodeModeEntry(value) => settings.code_mode_entry = *value,
            Value::PunctuationToggleKey(value) => settings.punctuation_toggle_key = *value,
            Value::PunctuationPreset(value) => settings.punctuation_preset = *value,
            Value::FontScale(value) => settings.font_scale = *value,
            Value::Preset(value) => settings.preset = *value,
            Value::ZhuyinLayout(value) => settings.zhuyin_layout = value.clone(),
            Value::SelectKeys(value) => settings.candidate_select_keys = *value,
            Value::CandidateAnchor(value) => settings.candidate_anchor = *value,
            Value::CursorAfterChoose(value) => settings.cursor_after_choose = *value,
            Value::BareInitial(value) => settings.bare_initial = *value,
            Value::EnglishMinChars(value) => settings.english_min_chars = *value,
            Value::EnglishCaseVariants(value) => settings.english_case_variants = *value,
            Value::EnglishSelectAppendSpace(value) => settings.english_select_append_space = *value,
        }
    }
}

impl Check {
    pub fn get(self, settings: &Settings) -> bool {
        match self {
            Check::SwitchNotice => settings.switch_notice,
            Check::ChinesePunctuation => settings.chinese_punctuation,
            Check::CtrlPunctuation => settings.ctrl_punctuation,
            Check::Learning => settings.learning,
            Check::EnglishLearning => settings.english_learning,
            Check::SmartEnglish => settings.smart_english,
            Check::EnglishCandidates => settings.english_candidates,
            Check::EnglishAutocomplete => settings.english_autocomplete,
            Check::EnglishPopupAuto => settings.english_popup_auto,
            Check::EnglishInEnglishMode => settings.english_in_english_mode,
            Check::CodeModeAutoIde => settings.code_mode_auto_ide,
            Check::CodeVimMode => settings.code_vim_mode,
        }
    }

    pub fn set(self, settings: &mut Settings, on: bool) {
        match self {
            Check::SwitchNotice => settings.switch_notice = on,
            Check::ChinesePunctuation => settings.chinese_punctuation = on,
            Check::CtrlPunctuation => settings.ctrl_punctuation = on,
            Check::Learning => settings.learning = on,
            Check::EnglishLearning => settings.english_learning = on,
            Check::SmartEnglish => settings.smart_english = on,
            Check::EnglishCandidates => settings.english_candidates = on,
            Check::EnglishAutocomplete => settings.english_autocomplete = on,
            Check::EnglishPopupAuto => settings.english_popup_auto = on,
            Check::EnglishInEnglishMode => settings.english_in_english_mode = on,
            Check::CodeModeAutoIde => settings.code_mode_auto_ide = on,
            Check::CodeVimMode => settings.code_vim_mode = on,
        }
    }
}

/// A plugin's check box: its label, metadata/problem detail, whether it can be checked, and its ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginCheck {
    pub label: String,
    pub detail: String,
    pub id: String,
    pub name: String,
    pub is_program: bool,
    pub program_path: Option<PathBuf>,
    pub usable: bool,
}

impl PluginCheck {
    /// `&` in a plugin's name is shown, not taken as a mnemonic.
    pub fn new(listed: &Listed) -> Self {
        match &listed.plugin {
            Ok(plugin) => {
                let kind = match plugin.kind {
                    Kind::Data => "詞庫",
                    Kind::Program => "程式",
                };
                let label = format!("{}（{kind}，{}）", plugin.name, plugin.version);
                let mut detail_lines = Vec::new();
                let mut meta = vec![format!("授權：{}", plugin.license)];
                if let Some(author) = &plugin.author {
                    meta.push(format!("作者：{author}"));
                }
                detail_lines.push(meta.join("・"));
                if let Some(description) = &plugin.description {
                    detail_lines.push(description.clone());
                }
                if let Some(homepage) = &plugin.homepage {
                    detail_lines.push(homepage.clone());
                }
                let program_path = (plugin.kind == Kind::Program)
                    .then(|| plugin.program_path())
                    .flatten()
                    .filter(|p| {
                        std::fs::symlink_metadata(p).is_ok_and(|meta| meta.file_type().is_file())
                    });
                Self {
                    label: label.replace('&', "&&"),
                    detail: detail_lines.join("\n"),
                    id: listed.folder.clone(),
                    name: plugin.name.clone(),
                    is_program: plugin.kind == Kind::Program,
                    program_path,
                    usable: true,
                }
            }
            Err(problem) => Self {
                label: listed.folder.replace('&', "&&"),
                detail: problem.to_string(),
                id: listed.folder.clone(),
                name: listed.folder.clone(),
                is_program: false,
                program_path: None,
                usable: false,
            },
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

fn zhuyin_layouts(current: &ZhuyinLayoutSpec, custom: &[String]) -> Entries {
    let mut labels: Vec<String> = BuiltInLayout::ALL
        .into_iter()
        .map(|l| l.label().to_owned())
        .collect();
    let mut values: Vec<Value> = BuiltInLayout::ALL
        .into_iter()
        .map(|l| {
            Value::ZhuyinLayout(match l {
                BuiltInLayout::Standard => ZhuyinLayoutSpec::Standard,
                BuiltInLayout::Eten41 => ZhuyinLayoutSpec::Eten41,
                BuiltInLayout::Ibm => ZhuyinLayoutSpec::Ibm,
            })
        })
        .collect();
    for name in custom {
        labels.push(format!("自訂：{name}"));
        values.push(Value::ZhuyinLayout(ZhuyinLayoutSpec::Custom(name.clone())));
    }
    let current_val = Value::ZhuyinLayout(current.clone());
    if !values.contains(&current_val) {
        let label = match current {
            ZhuyinLayoutSpec::Custom(name) => format!("自訂：{name}"),
            other => other.to_text(),
        };
        labels.push(label);
        values.push(current_val.clone());
    }
    let selected = values.iter().position(|v| *v == current_val).unwrap_or(0);
    Entries {
        labels,
        values,
        selected,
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

/// The keys spaced out; keys typed into the file that the list does not offer are added last.
fn select_keys(current: SelectKeys) -> Entries {
    let mut options: Vec<SelectKeys> = SELECT_KEYS
        .iter()
        .filter_map(|text| SelectKeys::parse(text))
        .collect();
    if !options.contains(&current) {
        options.push(current);
    }
    let label = |keys: &SelectKeys| {
        let spaced: Vec<String> = keys.to_text().chars().map(String::from).collect();
        let spaced = spaced.join(" ");
        if *keys == SelectKeys::default() {
            format!("{spaced}（預設）")
        } else {
            spaced
        }
    };
    Entries {
        labels: options.iter().map(label).collect(),
        values: options.iter().copied().map(Value::SelectKeys).collect(),
        selected: options
            .iter()
            .position(|keys| *keys == current)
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

/// The actions of a context in the order the settings file lists them.
pub fn actions(context: Context) -> impl Iterator<Item = KeyAction> {
    KeyAction::ALL
        .into_iter()
        .filter(move |action| action.context() == context)
}

/// What the keys page shows for one finding: how much it matters, the key and why.
pub fn finding_text(finding: &Finding) -> String {
    let level = match finding.level() {
        Level::Forbidden => "不能用",
        Level::Conflict => "衝突",
        Level::Reserved => "系統保留",
        Level::Shadowed => "注意",
    };
    match finding.key {
        Some(key) => format!("{level}　{}：{}", key_label(key), finding.describe()),
        None => format!("{level}　{}", finding.describe()),
    }
}

/// What the checks find about `action`, a line each, and whether any of it needs fixing.
pub fn findings_text(findings: &[Finding], action: KeyAction) -> (String, bool) {
    let mine: Vec<&Finding> = findings.iter().filter(|f| f.action == action).collect();
    let serious = mine
        .iter()
        .any(|finding| finding.level() <= Level::Conflict);
    let lines: Vec<String> = mine.iter().map(|finding| finding_text(finding)).collect();
    (lines.join("\n"), serious)
}

/// What adding a recorded key to an action needs first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Adding {
    /// The action has the key already.
    Nothing,
    Refused(String),
    /// Ask with this question; yes takes the key away from these actions.
    Ask {
        question: String,
        take_from: Vec<KeyAction>,
    },
    Add,
}

/// What adding `key` to `action` would do, from what the checks find
/// (docs/adr/0036-settings-tabs-and-shortcut-recording.md decision 3): forbidden keys are not
/// added, a key of another action is moved if the user agrees, and warnings are confirmed.
pub fn adding(settings: &Settings, action: KeyAction, key: KeyTrigger) -> Adding {
    let keymap = settings.keymap();
    let current = keymap.keys(action);
    if current.iter().any(|k| k.overlaps(key)) {
        return Adding::Nothing;
    }
    let mut keys = current.to_vec();
    keys.push(key);
    let findings: Vec<Finding> = settings
        .check_keys(action, &keys, Platform::Windows)
        .into_iter()
        .filter(|finding| finding.key == Some(key))
        .collect();
    let label = key_label(key);
    if let Some(forbidden) = findings.iter().find(|f| f.level() == Level::Forbidden) {
        return Adding::Refused(format!(
            "「{label}」不能給「{}」：{}。",
            action.label(),
            forbidden.describe()
        ));
    }
    let take_from: Vec<KeyAction> = findings
        .iter()
        .filter_map(|finding| match finding.issue {
            Issue::SameKey(other) => Some(other),
            _ => None,
        })
        .collect();
    for other in &take_from {
        let left = keymap
            .keys(*other)
            .iter()
            .filter(|k| !k.overlaps(key))
            .count();
        if other.required() && left == 0 {
            return Adding::Refused(format!(
                "「{label}」是「{}」唯一的按鍵，它至少要有一個按鍵。請先給「{}」其他的鍵。",
                other.label(),
                other.label()
            ));
        }
    }
    let mut paragraphs: Vec<String> = take_from
        .iter()
        .map(|other| {
            format!(
                "「{label}」已經是「{}」的按鍵；改給「{}」之後，「{}」就不再用這個鍵。",
                other.label(),
                action.label(),
                other.label()
            )
        })
        .collect();
    paragraphs.extend(
        findings
            .iter()
            .filter(|finding| !matches!(finding.issue, Issue::SameKey(_)))
            .map(|finding| format!("{}。", finding.describe())),
    );
    if paragraphs.is_empty() {
        return Adding::Add;
    }
    let ask = if take_from.is_empty() {
        format!("仍要把「{label}」給「{}」嗎？", action.label())
    } else {
        format!("要把「{label}」改給「{}」嗎？", action.label())
    };
    paragraphs.push(ask);
    Adding::Ask {
        question: paragraphs.join("\n\n"),
        take_from,
    }
}

/// Gives `action` the key, after its current keys, and takes it from `take_from`.
pub fn add_key(
    settings: &mut Settings,
    action: KeyAction,
    key: KeyTrigger,
    take_from: &[KeyAction],
) {
    let keymap = settings.keymap();
    for other in take_from {
        let left: Vec<KeyTrigger> = keymap
            .keys(*other)
            .iter()
            .copied()
            .filter(|k| !k.overlaps(key))
            .collect();
        settings.keys.set(*other, left);
    }
    let mut keys = keymap.keys(action).to_vec();
    keys.push(key);
    settings.keys.set(action, keys);
}

/// Takes `key` from `action`, or every key for `None`; an action that must keep one refuses.
pub fn remove_key(
    settings: &mut Settings,
    action: KeyAction,
    key: Option<KeyTrigger>,
) -> Result<(), String> {
    let left: Vec<KeyTrigger> = match key {
        Some(key) => settings
            .keymap()
            .keys(action)
            .iter()
            .copied()
            .filter(|k| *k != key)
            .collect(),
        None => Vec::new(),
    };
    if !action.takes(&left) {
        return Err(format!(
            "「{}」至少要有一個按鍵，沒有按鍵就無法結束組字或關閉候選窗。",
            action.label()
        ));
    }
    settings.keys.set(action, left);
    Ok(())
}

/// The taps the menu offers an action whose context takes them, as recording may not get
/// them when the framework or te.ime itself answers to them first.
pub fn taps(action: KeyAction) -> Vec<KeyTrigger> {
    if action.context() != Context::Global {
        return Vec::new();
    }
    TapKey::ALL.into_iter().map(KeyTrigger::Tap).collect()
}

pub fn problems_summary(count: usize) -> String {
    format!("設定檔有 {count} 處沒有使用，那些設定照預設值。")
}

pub fn problem_line(problem: &Problem) -> String {
    let what = problem.kind.describe();
    match (problem.line, problem.key.as_str()) {
        (0, _) => what.to_owned(),
        (line, "") => format!("第 {line} 行：{what}"),
        (line, key) => format!("第 {line} 行 {key}：{what}"),
    }
}

/// The problems, at most `MAX_LISTED` of them, then the question whether to open the file.
pub fn problems_details(problems: &[Problem]) -> String {
    const MAX_LISTED: usize = 15;
    let mut lines: Vec<String> = problems.iter().take(MAX_LISTED).map(problem_line).collect();
    if problems.len() > MAX_LISTED {
        lines.push(format!("另外還有 {} 處。", problems.len() - MAX_LISTED));
    }
    format!("{}\n\n要用文字編輯器打開設定檔修改嗎？", lines.join("\n"))
}

/// What the window asks before importing `name`.
pub fn import_summary(name: &str, preview: &ImportPreview) -> String {
    const MAX_LISTED: usize = 10;
    let list = |items: Vec<String>| {
        let more = items.len().saturating_sub(MAX_LISTED);
        let mut shown: Vec<String> = items.into_iter().take(MAX_LISTED).collect();
        if more > 0 {
            shown.push(format!("另外還有 {more} 項"));
        }
        shown.join("\n")
    };
    let mut paragraphs = vec![format!("要匯入「{name}」嗎？")];
    paragraphs.push(format!(
        "會改變 {} 項設定：\n{}",
        preview.changed.len(),
        list(
            preview
                .changed
                .iter()
                .map(|name| (*name).to_owned())
                .collect()
        )
    ));
    if !preview.problems.is_empty() {
        paragraphs.push(format!(
            "略過 {} 行：\n{}",
            preview.problems.len(),
            list(preview.problems.iter().map(problem_line).collect())
        ));
    }
    if !preview.findings.is_empty() {
        paragraphs.push(format!(
            "匯入後按鍵的檢查：\n{}",
            list(preview.findings.iter().map(finding_text).collect())
        ));
    }
    if let Some(platform) = preview.other_platform_keys {
        paragraphs.push(format!(
            "這份設定是在 {} 匯出的：裡面用到 Super 的按鍵，在 Windows 是 Windows 鍵。",
            platform.label()
        ));
    }
    if preview.newer {
        paragraphs
            .push("這份設定是較新版的 te.ime 匯出的，這個版本不認得的設定會略過。".to_owned());
    }
    paragraphs.push("匯入前，目前的設定檔會先備份成 settings.ini.bak。".to_owned());
    paragraphs.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use te_core::keymap::parse_list;
    use te_core::settings::preview_import;

    fn lists() -> impl Iterator<Item = List> {
        PAGES
            .iter()
            .flat_map(|page| page.rows)
            .filter_map(|row| match row {
                Row::List(_, list) => Some(*list),
                _ => None,
            })
    }

    fn key(text: &str) -> KeyTrigger {
        KeyTrigger::parse(text).unwrap()
    }

    #[test]
    fn the_pages_follow_the_sections() {
        let sections: Vec<Section> = PAGES.iter().map(|page| page.section).collect();
        assert_eq!(sections, Section::ALL);
        let contexts: Vec<Context> = PAGES
            .iter()
            .flat_map(|page| page.rows)
            .filter_map(|row| match row {
                Row::Keys(context) => Some(*context),
                _ => None,
            })
            .collect();
        assert_eq!(
            contexts,
            [Context::Global, Context::Composing, Context::Candidates]
        );
        let actions: usize = contexts.iter().map(|c| actions(*c).count()).sum();
        assert_eq!(actions, KeyAction::ALL.len());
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
        assert_eq!(
            List::SelectKeys.entries(&defaults).labels,
            ["1 2 3 4 5 6 7 8 9（預設）", "a s d f g h j k l"]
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
        settings.candidate_select_keys = SelectKeys::parse("qwer").unwrap();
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
        let select = List::SelectKeys.entries(&settings);
        assert_eq!(select.labels.last().map(String::as_str), Some("q w e r"));
        assert_eq!(select.selected, 2);
    }

    #[test]
    fn checks_read_and_write_their_setting() {
        let mut settings = Settings::defaults(Platform::Windows);
        for check in [
            Check::SwitchNotice,
            Check::ChinesePunctuation,
            Check::CtrlPunctuation,
            Check::Learning,
            Check::EnglishLearning,
            Check::SmartEnglish,
            Check::EnglishCandidates,
            Check::EnglishAutocomplete,
            Check::EnglishPopupAuto,
            Check::EnglishInEnglishMode,
            Check::CodeModeAutoIde,
            Check::CodeVimMode,
        ] {
            let before = check.get(&settings);
            check.set(&mut settings, !before);
            assert_eq!(check.get(&settings), !before);
        }
        assert!(!settings.chinese_punctuation && settings.ctrl_punctuation && !settings.learning);
        assert!(
            !settings.english_learning
                && !settings.smart_english
                && !settings.english_candidates
                && !settings.english_autocomplete
                && settings.english_popup_auto
                && settings.english_in_english_mode
        );
        assert!(!settings.switch_notice);
        assert!(!settings.code_mode_auto_ide && !settings.code_vim_mode);
    }

    #[test]
    fn mnemonics_are_unique_on_each_page() {
        let mnemonic = |label: &str| {
            label
                .split_once('&')
                .and_then(|(_, rest)| rest.chars().next())
                .unwrap_or_else(|| panic!("no mnemonic in {label}"))
        };
        for page in &PAGES {
            let labels = page
                .rows
                .iter()
                .filter_map(|row| match row {
                    Row::List(label, _) | Row::Check(label, _) | Row::Button(label, _) => {
                        Some(*label)
                    }
                    _ => None,
                })
                .chain([OPEN_FILE, APPLY, PROBLEMS_BUTTON]);
            let mut seen = Vec::new();
            for label in labels {
                let key = mnemonic(label);
                assert!(
                    !seen.contains(&key),
                    "{key} used twice on {:?}",
                    page.section
                );
                seen.push(key);
            }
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
                "Alt＋Shift＋H",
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
    fn zhuyin_layouts_and_punctuation_presets_list_every_option() {
        let mut settings = Settings::defaults(Platform::Windows);
        let punct = List::PunctuationPreset.entries(&settings);
        assert_eq!(
            punct.labels,
            ["標準（小麥／新酷音）", "Mac 鍵盤（Apple 內建）"]
        );
        assert_eq!(punct.selected, 0);

        settings.zhuyin_layout = ZhuyinLayoutSpec::Custom("gone".to_owned());
        let layouts = List::ZhuyinLayout.entries_with_custom(&settings, &["my".to_owned()]);
        assert_eq!(
            layouts.labels,
            [
                "大千（標準）",
                "倚天 41 鍵",
                "IBM",
                "自訂：my",
                "自訂：gone"
            ]
        );
        assert_eq!(layouts.selected, 4);
    }

    #[test]
    fn marks_are_full_width_unless_kept_half_width() {
        let mut settings = Settings::defaults(Platform::Windows);
        let map = settings.punctuation_map();
        assert!(
            map.marks()
                .iter()
                .all(|mark| mark_full_width(&settings, mark.key))
        );
        set_mark_full_width(&mut settings, '(', false);
        assert!(!mark_full_width(&settings, '('));
        assert_eq!(settings.half_width_punctuation.to_text(), "（");
        set_mark_full_width(&mut settings, '(', true);
        assert!(settings.half_width_punctuation.is_empty());
        assert_eq!(mark_label(&map.marks()[0]), "，");
    }

    #[test]
    fn plugin_checks_turn_plugins_on_and_off() {
        let folder = std::path::Path::new("plugins").join("places");
        let text = "id = places\nname = A&B\nversion = 1.0\nkind = data\nlicense = CC0-1.0\n\
                    author = 維護者\ndescription = 常用地名\nphrases = p.txt\n";
        let parsed = te_core::plugins::parse(text, &folder, "places").unwrap();
        let listed = Listed {
            folder: "places".to_owned(),
            plugin: Ok(parsed.clone()),
        };
        let check = PluginCheck::new(&listed);
        assert_eq!(check.label, "A&&B（詞庫，1.0）");
        assert_eq!(check.detail, "授權：CC0-1.0・作者：維護者\n常用地名");
        assert!(!check.is_program);
        let mut settings = Settings::defaults(Platform::Windows);
        settings.disabled_plugins = vec!["gone".to_owned()];
        assert!(check.get(&settings));
        check.set(&mut settings, false);
        assert_eq!(settings.disabled_plugins, ["gone", "places"]);
        assert!(!check.get(&settings));
        check.set(&mut settings, true);
        assert_eq!(settings.disabled_plugins, ["gone"]);

        let summary = plugin_install_summary(&parsed, true);
        assert!(summary.contains("覆蓋安裝"));
        assert!(summary.contains("授權：CC0-1.0"));
        assert!(plugin_remove_question("sync", "跨裝置同步", true).contains("獨立設定"));
        assert!(plugin_remove_question("places", "A&B", false).contains("自訂詞"));
        assert!(plugin_installed_notice("A&B").contains("A&B"));

        let broken = PluginCheck::new(&Listed {
            folder: "broken".to_owned(),
            plugin: Err(te_core::plugins::Problem::NoDescriptor),
        });
        assert!(!broken.usable && !broken.get(&settings));
        assert_eq!(broken.label, "broken");
        assert!(broken.detail.contains("plugin.ini"));
        broken.set(&mut settings, false);
        assert_eq!(settings.disabled_plugins, ["gone"]);
    }

    #[test]
    fn a_recorded_key_is_added_after_the_actions_keys() {
        let mut settings = Settings::defaults(Platform::Windows);
        assert_eq!(adding(&settings, KeyAction::Commit, key("f8")), Adding::Add);
        add_key(&mut settings, KeyAction::Commit, key("f8"), &[]);
        assert_eq!(
            settings.keys.get(KeyAction::Commit),
            Some(parse_list("enter, f8").unwrap().as_slice())
        );
        assert_eq!(
            adding(&settings, KeyAction::Commit, key("f8")),
            Adding::Nothing
        );
    }

    #[test]
    fn keys_an_action_cannot_take_are_refused() {
        let settings = Settings::defaults(Platform::Windows);
        let Adding::Refused(text) = adding(&settings, KeyAction::Commit, key("a")) else {
            panic!("a letter types while composing");
        };
        assert_eq!(text, "「A」不能給「送出組字」：組字時這個鍵要用來打字。");
        assert!(matches!(
            adding(&settings, KeyAction::ToggleMode, key("a")),
            Adding::Refused(_)
        ));
        assert!(matches!(
            adding(&settings, KeyAction::Commit, key("tap:shift_l")),
            Adding::Refused(_)
        ));
    }

    #[test]
    fn a_key_of_another_action_moves_when_the_user_agrees() {
        let mut settings = Settings::defaults(Platform::Windows);
        assert_eq!(
            adding(&settings, KeyAction::Commit, key("ctrl+g")),
            Adding::Add
        );
        settings
            .keys
            .set(KeyAction::Cancel, parse_list("escape, ctrl+g").unwrap());
        let Adding::Ask {
            question,
            take_from,
        } = adding(&settings, KeyAction::Commit, key("ctrl+g"))
        else {
            panic!("ctrl+g is Cancel's");
        };
        assert_eq!(take_from, [KeyAction::Cancel]);
        assert!(
            question.ends_with("要把「Ctrl＋G」改給「送出組字」嗎？"),
            "{question}"
        );
        add_key(&mut settings, KeyAction::Commit, key("ctrl+g"), &take_from);
        assert_eq!(
            settings.keys.get(KeyAction::Cancel),
            Some(parse_list("escape").unwrap().as_slice())
        );
        assert!(
            settings
                .keymap()
                .keys(KeyAction::Commit)
                .contains(&key("ctrl+g"))
        );
        // Escape is all Cancel has left: it cannot be taken.
        assert!(matches!(
            adding(&settings, KeyAction::Home, key("escape")),
            Adding::Refused(text) if text.contains("至少要有一個按鍵")
        ));
    }

    #[test]
    fn warnings_are_confirmed() {
        let settings = Settings::defaults(Platform::Windows);
        let Adding::Ask {
            question,
            take_from,
        } = adding(&settings, KeyAction::ToggleMode, key("ctrl+space"))
        else {
            panic!("Ctrl+Space opens and closes Chinese input methods");
        };
        assert!(take_from.is_empty());
        assert!(
            question.starts_with("Windows 用來開關中文輸入法"),
            "{question}"
        );
        assert!(question.ends_with("仍要把「Ctrl＋Space」給「切換智慧注音／英文」嗎？"));
    }

    #[test]
    fn removing_keys_keeps_one_for_required_actions() {
        let mut settings = Settings::defaults(Platform::Windows);
        assert!(remove_key(&mut settings, KeyAction::Commit, None).is_err());
        assert!(remove_key(&mut settings, KeyAction::Commit, Some(key("enter"))).is_err());
        assert!(settings.keys.get(KeyAction::Commit).is_none());
        remove_key(&mut settings, KeyAction::CandidateNext, Some(key("right"))).unwrap();
        assert_eq!(
            settings.keys.get(KeyAction::CandidateNext),
            Some(parse_list("down").unwrap().as_slice())
        );
        remove_key(&mut settings, KeyAction::OpenCandidates, None).unwrap();
        assert_eq!(settings.keys.get(KeyAction::OpenCandidates), Some(&[][..]));
        // Removing the mode key also covers the Shift taps that came from shift_toggle.
        remove_key(&mut settings, KeyAction::ToggleMode, None).unwrap();
        assert!(settings.keymap().keys(KeyAction::ToggleMode).is_empty());
        assert_eq!(taps(KeyAction::ToggleMode).len(), 5);
        assert!(taps(KeyAction::Commit).is_empty());
    }

    #[test]
    fn findings_are_shown_with_their_level() {
        let mut settings = Settings::defaults(Platform::Windows);
        settings
            .keys
            .set(KeyAction::Cancel, parse_list("escape, enter").unwrap());
        let findings = settings.key_findings(Platform::Windows);
        let (text, serious) = findings_text(&findings, KeyAction::Cancel);
        assert!(serious);
        assert!(
            text.contains("衝突　Enter：「送出組字」也用這個鍵"),
            "{text}"
        );
        let (text, serious) = findings_text(&findings, KeyAction::Home);
        assert_eq!((text.as_str(), serious), ("", false));
    }

    #[test]
    fn problems_and_imports_are_summed_up() {
        let parsed = Settings::parse("font_scale = 999\nwhat\n", Platform::Windows);
        let details = problems_details(&parsed.problems);
        assert!(details.starts_with(
            "第 1 行 font_scale：這個設定不接受這個值，沒有使用\n第 2 行：這一行沒有「=」，沒有使用"
        ));
        assert_eq!(
            problems_summary(2),
            "設定檔有 2 處沒有使用，那些設定照預設值。"
        );
        let current = Settings::defaults(Platform::Windows);
        let preview = preview_import(
            &current,
            "# te.ime settings 1\n# platform: macos\nlearning = off\nfoo = 1\n\
             key.global.toggle_punctuation = super+p\n",
            Platform::Windows,
        )
        .unwrap();
        let summary = import_summary("backup.ini", &preview);
        assert!(summary.starts_with(
            "要匯入「backup.ini」嗎？\n\n會改變 2 項設定：\nlearning\nkey.global.toggle_punctuation"
        ));
        assert!(summary.contains("略過 1 行：\n第 4 行 foo：不認得的設定名稱，沒有使用"));
        assert!(summary.contains("在 macOS 匯出的"));
        assert!(summary.ends_with("settings.ini.bak。"));
    }

    #[test]
    fn code_app_rows_and_mutations_work() {
        assert!(!CODE_APPS_TITLE.is_empty());
        assert!(!EXE_FILE_TYPE.is_empty());
        let builtins = windows_builtin_ide_apps();
        assert!(builtins.contains(&"code.exe"));
        let mut settings = Settings::defaults(Platform::Windows);
        assert!(apply_code_app_rule(
            &mut settings,
            "code.exe",
            CodeAppRuleAction::Include(Some(CodeModeEntry::English)),
        ));
        assert!(apply_code_app_rule(
            &mut settings,
            "obsidian.exe",
            CodeAppRuleAction::Exclude,
        ));
        let rows = code_app_rows(&settings);
        assert_eq!(rows.len(), 2);
        assert_eq!(
            format_code_app_row(&rows[0]),
            "code.exe　[進場純英文・內建]"
        );
        assert_eq!(format_code_app_row(&rows[1]), "obsidian.exe　[排除]");
        assert!(apply_code_app_rule(
            &mut settings,
            "obsidian.exe",
            CodeAppRuleAction::Clear,
        ));
        assert_eq!(code_app_rows(&settings).len(), 1);
    }
}
