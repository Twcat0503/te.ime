/// What the settings window offers for each setting: the text of each entry and the value it
/// writes into the settings file (docs/settings.md). The core checks every value it is given.
public struct Choice: Equatable, Hashable, Sendable {
    public let value: String
    public let label: String

    public init(_ value: String, _ label: String) {
        self.value = value
        self.label = label
    }
}

/// Names in the settings file.
public enum SettingKey {
    public static let shiftToggle = "shift_toggle"
    public static let shiftTapTimeout = "shift_tap_timeout_ms"
    public static let capsLock = "caps_lock"
    public static let modeScope = "mode_scope"
    public static let defaultMode = "default_mode"
    public static let punctuationPreset = "punctuation_preset"
    public static let chinesePunctuation = "chinese_punctuation"
    public static let punctuationToggleKey = "punctuation_toggle_key"
    public static let ctrlPunctuation = "ctrl_punctuation"
    public static let learning = "learning"
    public static let englishLearning = "english_learning"
    public static let smartEnglish = "smart_english"
    public static let bareInitial = "bare_initial"
    public static let englishCandidates = "english_candidates"
    public static let englishAutocomplete = "english_autocomplete"
    public static let englishPopupAuto = "english_popup_auto"
    public static let englishMinChars = "english_min_chars"
    public static let englishCaseVariants = "english_case_variants"
    public static let englishSelectAppendSpace = "english_select_append_space"
    public static let englishInEnglishMode = "english_in_english_mode"
    public static let fontScale = "font_scale"
    public static let modeSwitchComposition = "mode_switch_composition"
    public static let switchNotice = "switch_notice"
    public static let codeModeAutoIde = "code_mode_auto_ide"
    public static let codeModeEntry = "code_mode_entry"
    public static let codeVimMode = "code_vim_mode"
    public static let codeModeApps = "code_mode_apps"
    public static let codeModeExcludeApps = "code_mode_exclude_apps"
    public static let preset = "preset"
    public static let zhuyinLayout = "zhuyin_layout"
    public static let candidateSelectKeys = "candidate_select_keys"
    public static let candidateAnchor = "candidate_anchor"
    public static let cursorAfterChoose = "cursor_after_choose"

    public static let all = [
        shiftToggle, shiftTapTimeout, capsLock, modeScope, defaultMode, punctuationPreset,
        chinesePunctuation, punctuationToggleKey, ctrlPunctuation, learning, englishLearning,
        smartEnglish, bareInitial, englishCandidates, englishAutocomplete, englishPopupAuto,
        englishMinChars, englishCaseVariants, englishSelectAppendSpace, englishInEnglishMode,
        fontScale, modeSwitchComposition, switchNotice, codeModeAutoIde, codeModeEntry,
        codeVimMode, codeModeApps, codeModeExcludeApps, preset, zhuyinLayout, candidateSelectKeys,
        candidateAnchor, cursorAfterChoose,
    ]
}

/// The tabs of the settings window (docs/adr/0036-settings-tabs-and-shortcut-recording.md
/// decision 1), named as the core names the sections of an export.
public enum SettingsPage: String, CaseIterable, Sendable {
    case general, keys, punctuation, dictionary, plugins

    public var label: String {
        switch self {
        case .general: return "一般"
        case .keys: return "按鍵與快捷鍵"
        case .punctuation: return "標點"
        case .dictionary: return "詞庫與英文"
        case .plugins: return "外掛"
        }
    }
}

public enum SettingsChoices {
    public static let shiftToggles = [
        Choice("both", "左右兩側的 Shift"),
        Choice("left", "只有左邊的 Shift"),
        Choice("right", "只有右邊的 Shift"),
        Choice("off", "不用 Shift 切換"),
    ]
    /// Mac Zhuyin input methods type English with Caps Lock on, so that comes first.
    public static let capsLock = [
        Choice("lower", "打英文，按住 Shift 打大寫"),
        Choice("upper", "鎖定大寫，照樣打注音"),
    ]
    public static let modeScopes = [
        Choice("global", "所有 app 共用"),
        Choice("app", "每個 app 各自記住"),
    ]
    public static let defaultModes = [
        Choice("smart", "智慧注音"),
        Choice("english", "英文"),
    ]
    public static let modeSwitchCompositions = [
        Choice("keep", "保留，中英並排（預設）"),
        Choice("commit", "先送出"),
        Choice("clear", "清除"),
    ]
    public static let candidateAnchors = [
        Choice("auto", "游標後是注音就往後，否則到游標為止（預設）"),
        Choice("after", "從游標往後"),
        Choice("before", "到游標為止"),
    ]
    public static let cursorsAfterChoose = [
        Choice("stay", "留在原處（預設）"),
        Choice("after_word", "移到選中的詞後面"),
    ]
    public static let codeModeEntries = [
        Choice("smart", "Code 智慧模式（可中英混打，半形標點）"),
        Choice("english", "進 IDE 自動切純英文（離開後還原）"),
    ]
    public static let codeAppRuleActions = [
        Choice("follow", "跟隨預設"),
        Choice("smart", "Code 智慧"),
        Choice("english", "進場純英文"),
        Choice("exclude", "排除"),
    ]
    public static let bareInitials = [
        Choice("english", "當成英文（預設）"),
        Choice("zhuyin", "打出注音符號"),
    ]
    public static let englishMinChars = [
        Choice("1", "1 個字母"),
        Choice("2", "2 個字母（預設）"),
        Choice("3", "3 個字母"),
        Choice("4", "4 個字母"),
        Choice("5", "5 個字母"),
    ]
    public static let englishCaseVariants = [
        Choice("canonical", "詞表的寫法，如 iPhone（預設）"),
        Choice("all", "加上開頭大寫與全大寫"),
        Choice("off", "照輸入的大小寫"),
    ]
    public static let englishSelectAppendSpaces = [
        Choice("off", "不加（預設）"),
        Choice("smart", "接著打英文時自動補"),
        Choice("on", "一律加空白"),
    ]

    private static func trim(_ text: Substring) -> String {
        var slice = text
        while let first = slice.first, first.isWhitespace || first.isNewline {
            slice = slice.dropFirst()
        }
        while let last = slice.last, last.isWhitespace || last.isNewline {
            slice = slice.dropLast()
        }
        return String(slice)
    }

    /// Appends `app` to a comma-separated app list when it is not already present (case-insensitive).
    public static func appendingApp(_ app: String, to list: String) -> String {
        let trimmed = trim(app[...])
        guard !trimmed.isEmpty else { return list }
        let target = trimmed.lowercased()
        var items = list
            .split(separator: ",")
            .map { trim($0) }
            .filter { !$0.isEmpty }
        if items.contains(where: { $0.lowercased() == target }) {
            return items.joined(separator: ", ")
        }
        items.append(trimmed)
        return items.joined(separator: ", ")
    }

    /// The digits, then the home row as other Zhuyin input methods offer it; the first is the
    /// default.
    static let selectKeyPresets = ["123456789", "asdfghjkl"]

    /// The select keys spaced out; `current` is the setting's value in the file, listed last
    /// when it is not a preset.
    public static func selectKeys(current: String) -> [Choice] {
        var keys = selectKeyPresets
        if !current.isEmpty, !keys.contains(current) {
            keys.append(current)
        }
        return keys.map { keys in
            let spaced = keys.map(String.init).joined(separator: " ")
            return Choice(keys, keys == selectKeyPresets[0] ? "\(spaced)（預設）" : spaced)
        }
    }

    public static func zhuyinLayouts(builtIn: [Choice], custom: [String], current: String) -> [Choice] {
        var choices = builtIn
        for name in custom {
            choices.append(Choice("custom:\(name)", "自訂：\(name)"))
        }
        if !current.isEmpty, !choices.contains(where: { $0.value == current }) {
            let label = current.hasPrefix("custom:")
                ? "自訂：\(current.dropFirst("custom:".count))"
                : current
            choices.append(Choice(current, label))
        }
        return choices
    }

    /// None first: there is no key by default (docs/adr/0034-punctuation-width.md). Control,
    /// as ⌘ combinations are the applications' shortcuts.
    static let punctuationToggleKeyPresets = [
        "", "ctrl+.", "ctrl+shift+.", "ctrl+shift+,", "alt+shift+h", "shift+space",
    ]

    /// `current` is the setting's value in the file, listed last when it is not a preset;
    /// `label` names a key as the core shows it on the Mac, e.g. "⌃⇧."
    /// (docs/adr/0035-keymap-actions-and-presets.md decision 10).
    public static func punctuationToggleKeys(current: String, label: (String) -> String) -> [Choice] {
        var keys = punctuationToggleKeyPresets
        if !keys.contains(current) {
            keys.append(current)
        }
        return keys.map { Choice($0, $0.isEmpty ? "不使用（預設）" : label($0)) }
    }

    static let shiftTapTimeoutPresets = [150, 250, 400, 600, 0]
    static let defaultShiftTapTimeout = 250
    static let fontScalePresets = [75, 90, 100, 125, 150, 175, 200]
    static let defaultFontScale = 100

    /// `current` is the setting's value in the file, listed even when it is not a preset.
    public static func shiftTapTimeouts(current: String) -> [Choice] {
        numbers(shiftTapTimeoutPresets, current: current) { ms in
            switch ms {
            case 0: return "不限時間"
            case defaultShiftTapTimeout: return "\(ms) 毫秒（預設）"
            default: return "\(ms) 毫秒"
            }
        }
    }

    public static func fontScales(current: String) -> [Choice] {
        numbers(fontScalePresets, current: current) { scale in
            scale == defaultFontScale ? "\(scale)%（預設）" : "\(scale)%"
        }
    }

    /// A number typed into the file that the list does not offer is added in its place, so the
    /// window shows it and keeps it. 0 means no limit and stays last.
    static func numbers(_ presets: [Int], current: String, label: (Int) -> String) -> [Choice] {
        var numbers = presets
        if let typed = Int(current), typed >= 0, !numbers.contains(typed) {
            numbers.append(typed)
            numbers.sort { ($0 == 0 ? Int.max : $0) < ($1 == 0 ? Int.max : $1) }
        }
        return numbers.map { Choice(String($0), label($0)) }
    }
}

/// What the window says about the core's key checks and the unused lines of the settings file,
/// worded as on Windows and Linux.
public enum SettingsText {
    /// By `TeKeyFinding::level`, worst first.
    static let levels = ["不能用", "衝突", "系統保留", "注意"]
    static let problemsListed = 15

    public static func finding(level: Int, keyLabel: String?, description: String) -> String {
        let name = levels.indices.contains(level) ? levels[level] : levels[levels.count - 1]
        guard let keyLabel else {
            return "\(name)　\(description)"
        }
        return "\(name)　\(keyLabel)：\(description)"
    }

    /// `line` 0 is the whole file; `key` is empty when the line names no setting.
    public static func problem(line: Int, key: String, description: String) -> String {
        if line == 0 {
            return description
        }
        return key.isEmpty ? "第 \(line) 行：\(description)" : "第 \(line) 行 \(key)：\(description)"
    }

    public static func problemsSummary(count: Int) -> String {
        "設定檔有 \(count) 處沒有使用，那些設定照預設值。"
    }

    /// The first lines, so the alert fits on the screen.
    public static func problemsDetail(_ problems: [String]) -> String {
        var lines = Array(problems.prefix(problemsListed))
        if problems.count > problemsListed {
            lines.append("另外還有 \(problems.count - problemsListed) 處。")
        }
        return lines.joined(separator: "\n")
    }

    public static func pluginMeta(license: String, author: String?) -> String {
        var parts: [String] = []
        if !license.isEmpty {
            parts.append("授權：\(license)")
        }
        if let author, !author.isEmpty {
            parts.append("作者：\(author)")
        }
        return parts.joined(separator: "・")
    }

    public static func pluginInstallDetail(
        id: String,
        name: String,
        version: String,
        isProgram: Bool,
        license: String,
        author: String?,
        description: String?,
        alreadyInstalled: Bool
    ) -> String {
        let kind = isProgram ? "獨立程式" : "資料包"
        var lines = ["\(name)（\(kind)，\(version)）", "ID：\(id)"]
        let meta = pluginMeta(license: license, author: author)
        if !meta.isEmpty {
            lines.append(meta)
        }
        if let description, !description.isEmpty {
            lines.append(description)
        }
        if alreadyInstalled {
            lines.append("已安裝相同 ID 的外掛，繼續將會覆蓋現有版本。")
        }
        if isProgram {
            lines.append("注意：這是獨立程式外掛，包含可執行檔案。請只安裝你信任的來源。")
        }
        return lines.joined(separator: "\n")
    }

    public static func pluginRemoveDetail(id: String, isProgram: Bool) -> String {
        if isProgram {
            return "會刪除外掛資料夾裡的「\(id)」。此程式在輸入法資料夾外儲存的獨立設定（例如同步設定）不會被刪除。"
        }
        return "會刪除外掛資料夾裡的「\(id)」，自訂詞與設定都不會變。"
    }
}
