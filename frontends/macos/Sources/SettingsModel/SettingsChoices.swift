import Foundation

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
    public static let autoSpace = "auto_space"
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
        candidateAnchor, cursorAfterChoose, autoSpace,
    ]
}

/// The tabs of the settings window (docs/adr/0036-settings-tabs-and-shortcut-recording.md
/// decision 1), named as the core names the sections of an export.
public enum SettingsPage: String, CaseIterable, Sendable {
    case general, keys, punctuation, dictionary, plugins

    public var label: String {
        switch self {
        case .general: return "一般"
        case .keys: return "按鍵"
        case .punctuation: return "標點"
        case .dictionary: return "詞庫與英文"
        case .plugins: return "外掛"
        }
    }
}

extension SettingsPage {
    /// The page left open last time; the first one when there is none or it is gone.
    public init(restoring name: String?) {
        self = name.flatMap(SettingsPage.init(rawValue:)) ?? .general
    }

    /// The SF Symbol of its toolbar button; all of them exist on macOS 13.
    public var symbol: String {
        switch self {
        case .general: return "gearshape"
        case .keys: return "keyboard"
        case .punctuation: return "quote.closing"
        case .dictionary: return "character.book.closed"
        case .plugins: return "puzzlepiece.extension"
        }
    }
}

public enum SettingsWindowLayout {
    public static let width: CGFloat = 600
    public static let defaultHeight: CGFloat = 640
    public static let minimumHeight: CGFloat = 240

    /// The page at its full height, unless that is more than the user has made the window
    /// (0 when they have not) or than the screen has room for.
    public static func contentHeight(page: CGFloat, preferred: CGFloat, available: CGFloat) -> CGFloat {
        min(page, max(chosen(preferred), minimumHeight), available)
    }

    /// The height to remember after the user has resized the window to `height`. It can only be
    /// as high as the page, so a page shown in full, or one that is low anyway, does not ask for
    /// lower windows on the higher pages.
    public static func preferredHeight(resizedTo height: CGFloat, page: CGFloat, preferred: CGFloat) -> CGFloat {
        height < page && page > defaultHeight ? height : max(height, chosen(preferred))
    }

    private static func chosen(_ preferred: CGFloat) -> CGFloat {
        preferred > 0 ? preferred : defaultHeight
    }
}

public enum SettingsChoices {
    public static let shiftToggles = [
        Choice("both", "左右皆可"),
        Choice("left", "左 Shift"),
        Choice("right", "右 Shift"),
        Choice("off", "關閉"),
    ]
    /// Mac Zhuyin input methods type English with Caps Lock on, so that comes first.
    public static let capsLock = [
        Choice("lower", "打英文"),
        Choice("upper", "鎖定大寫"),
    ]
    public static let modeScopes = [
        Choice("global", "所有 App 共用"),
        Choice("app", "每個 App 分開"),
    ]
    public static let defaultModes = [
        Choice("smart", "智慧注音"),
        Choice("english", "英文"),
    ]
    public static let modeSwitchCompositions = [
        Choice("keep", "保留（預設）"),
        Choice("commit", "送出"),
        Choice("clear", "清除"),
    ]
    public static let candidateAnchors = [
        Choice("auto", "自動（預設）"),
        Choice("after", "游標之後"),
        Choice("before", "游標之前"),
    ]
    public static let cursorsAfterChoose = [
        Choice("stay", "不動（預設）"),
        Choice("after_word", "移到詞後"),
    ]
    public static let codeModeEntries = [
        Choice("smart", "智慧注音"),
        Choice("english", "英文（離開後還原）"),
    ]
    /// The window lists them for each application, and the recent applications menu offers the
    /// same entries.
    public static let codeAppRuleActions = [
        Choice("follow", "預設"),
        Choice("smart", "智慧注音"),
        Choice("english", "英文"),
        Choice("exclude", "排除"),
    ]
    public static let bareInitials = [
        Choice("english", "英文（預設）"),
        Choice("zhuyin", "注音符號"),
    ]
    public static let englishMinChars = [
        Choice("1", "1"),
        Choice("2", "2（預設）"),
        Choice("3", "3"),
        Choice("4", "4"),
        Choice("5", "5"),
    ]
    public static let englishCaseVariants = [
        Choice("canonical", "詞表寫法（預設）"),
        Choice("all", "全部列出"),
        Choice("off", "照輸入"),
    ]
    public static let englishSelectAppendSpaces = [
        Choice("off", "不加（預設）"),
        Choice("smart", "接英文時才加"),
        Choice("on", "一律加"),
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
        return keys.map { Choice($0, $0.isEmpty ? "無（預設）" : label($0)) }
    }

    static let shiftTapTimeoutPresets = [150, 250, 400, 600, 0]
    static let defaultShiftTapTimeout = 250
    static let fontScalePresets = [75, 90, 100, 125, 150, 175, 200]
    static let defaultFontScale = 100

    /// `current` is the setting's value in the file, listed even when it is not a preset.
    public static func shiftTapTimeouts(current: String) -> [Choice] {
        numbers(shiftTapTimeoutPresets, current: current) { ms in
            switch ms {
            case 0: return "不限"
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
    /// What the settings do, for the browser.
    public static let guideURL = URL(
        string: "https://github.com/Twcat0503/te.ime/blob/main/docs/settings.md")!

    private static let markNames = [
        "，": "逗號", "。": "句號", "、": "頓號", "；": "分號", "：": "冒號", "？": "問號",
        "！": "驚嘆號", "「": "左引號", "」": "右引號", "『": "左雙引號", "』": "右雙引號",
        "（": "左括號", "）": "右括號", "～": "波浪號",
    ]

    /// What VoiceOver calls a punctuation mark; a custom mark reads as itself.
    public static func markName(_ fullWidth: String) -> String {
        markNames[fullWidth] ?? fullWidth
    }

    /// `text` as an address a browser may be given, or nil.
    public static func webURL(_ text: String) -> URL? {
        guard let url = URL(string: text), let scheme = url.scheme?.lowercased(),
            scheme == "http" || scheme == "https", let host = url.host, !host.isEmpty
        else { return nil }
        return url
    }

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

    public static let recording = "按下按鍵…"
    public static let unnamedKey = "不能用這個鍵"

    public static func removeKey(_ label: String) -> String {
        "移除「\(label)」"
    }

    public static func addKey(_ label: String) -> String {
        "加入「\(label)」"
    }

    // Accessibility names of a key row's controls, which repeat on every row.
    public static func recordName(_ action: String) -> String {
        "錄製「\(action)」"
    }

    public static func cancelRecordingName(_ action: String) -> String {
        "取消錄製「\(action)」"
    }

    public static func moreName(_ action: String) -> String {
        "「\(action)」的其他操作"
    }

    public static func restoreName(_ action: String) -> String {
        "還原「\(action)」"
    }

    /// The button of a plugin's row, for VoiceOver: the same button repeats on every row.
    public static func pluginAction(_ action: String, _ plugin: String) -> String {
        "\(action)「\(plugin)」"
    }

    /// The key symbols of `keys` (core/te-core/src/keymap.rs) in words, for VoiceOver:
    /// "⌃⇧↩、F2" is "Control Shift Return、F2".
    public static func spokenKeys(_ keys: String) -> String {
        let words: [Character: String] = [
            "⌃": "Control", "⌥": "Option", "⇧": "Shift", "⌘": "Command", "↩": "Return",
            "⇥": "Tab", "⎋": "Esc", "⌫": "Delete", "⌦": "Forward Delete", "↖": "Home",
            "↘": "End", "⇞": "Page Up", "⇟": "Page Down", "←": "向左鍵", "→": "向右鍵",
            "↑": "向上鍵", "↓": "向下鍵",
        ]
        return keys.components(separatedBy: "、").map { key in
            var parts: [String] = []
            var rest = Substring(key)
            while let first = rest.first, let word = words[first] {
                parts.append(word)
                rest = rest.dropFirst()
            }
            if !rest.isEmpty {
                parts.append(String(rest))
            }
            return parts.joined(separator: " ")
        }.joined(separator: "、")
    }

    public static func problemsSummary(count: Int) -> String {
        "設定檔有 \(count) 處無效"
    }

    /// The first lines, so the alert fits on the screen.
    public static func problemsDetail(_ problems: [String]) -> String {
        var lines = Array(problems.prefix(problemsListed))
        if problems.count > problemsListed {
            lines.append("還有 \(problems.count - problemsListed) 處")
        }
        return lines.joined(separator: "\n")
    }

    /// The parts that are not empty, as the windows join them in one line.
    static func joined(_ parts: [String]) -> String {
        parts.filter { !$0.isEmpty }.joined(separator: "・")
    }

    public static func pluginMeta(license: String, author: String?) -> String {
        joined([license, author ?? ""])
    }

    public static func codeAppCount(_ count: Int) -> String {
        count == 0 ? "無" : "\(count) 個"
    }

    public static func pluginKindLabel(isProgram: Bool) -> String {
        isProgram ? "程式" : "資料包"
    }

    /// Any program plugin runs with the user's rights, so every confirmation says so.
    public static let programPluginNotice = "這是程式外掛，會以你的權限執行。"

    /// The catalogs and sources te.ime has not reviewed.
    public static let unreviewedPluginNotice = "未經 te.ime 審核，請確認你信任發布者。"

    /// The body of the folder install confirmation: what it is, and the safety line of a program.
    public static func pluginInstallDetail(isProgram: Bool, license: String) -> String {
        var lines = [joined([pluginKindLabel(isProgram: isProgram), license])]
        if isProgram {
            lines.append(programPluginNotice)
        }
        return lines.joined(separator: "\n")
    }

    public static let pluginRemoveDetail = "會刪除外掛檔案。"
}
