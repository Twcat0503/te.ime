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
    public static let chinesePunctuation = "chinese_punctuation"
    public static let punctuationToggleKey = "punctuation_toggle_key"
    public static let ctrlPunctuation = "ctrl_punctuation"
    public static let learning = "learning"
    public static let fontScale = "font_scale"

    public static let all = [
        shiftToggle, shiftTapTimeout, capsLock, modeScope, defaultMode, chinesePunctuation,
        punctuationToggleKey, ctrlPunctuation, learning, fontScale,
    ]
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

    /// None first: there is no key by default (docs/adr/0034-punctuation-width.md). Control,
    /// as ⌘ combinations are the applications' shortcuts.
    static let punctuationToggleKeyPresets = ["", "ctrl+.", "ctrl+shift+.", "ctrl+shift+,", "shift+space"]

    /// `current` is the setting's value in the file, listed last when it is not a preset.
    public static func punctuationToggleKeys(current: String) -> [Choice] {
        var keys = punctuationToggleKeyPresets
        if !keys.contains(current) {
            keys.append(current)
        }
        return keys.map { Choice($0, $0.isEmpty ? "不使用（預設）" : shortcutLabel($0)) }
    }

    /// `ctrl+shift+.` as `Control＋Shift＋.`, with the names of the Mac's keys.
    public static func shortcutLabel(_ value: String) -> String {
        let names = [
            "ctrl": "Control", "alt": "Option", "shift": "Shift", "super": "Command", "space": "Space",
        ]
        return value.split(separator: "+", omittingEmptySubsequences: false)
            .map { names[String($0)] ?? $0.uppercased() }
            .joined(separator: "＋")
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
