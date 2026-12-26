import Foundation

public struct SyncQuickLocalKey: Identifiable, Equatable, Sendable {
    public let key: String
    public let label: String
    public var id: String { key }

    public init(key: String, label: String) {
        self.key = key
        self.label = label
    }
}

public struct SyncIntervalChoice: Identifiable, Equatable, Sendable {
    public let seconds: UInt64
    public let label: String
    public var id: UInt64 { seconds }

    public init(seconds: UInt64, label: String) {
        self.seconds = seconds
        self.label = label
    }
}

public struct SyncOptions: Codable, Equatable, Sendable {
    public var settings: Bool
    public var keymaps: Bool
    public var customWords: Bool
    public var learned: Bool
    public var localSettings: [String]

    public static let `default` = SyncOptions(
        settings: true,
        keymaps: true,
        customWords: true,
        learned: true,
        localSettings: ["font_scale", "preset", "punctuation_preset"]
    )

    public init(
        settings: Bool,
        keymaps: Bool,
        customWords: Bool,
        learned: Bool,
        localSettings: [String]
    ) {
        self.settings = settings
        self.keymaps = keymaps
        self.customWords = customWords
        self.learned = learned
        self.localSettings = localSettings
    }

    private enum CodingKeys: String, CodingKey {
        case settings
        case keymaps
        case customWords = "custom_words"
        case learned
        case localSettings = "local_settings"
    }
}

/// te-sync also reports how the schedule is made; the window does not show it.
public struct AutostartStatus: Codable, Equatable, Sendable {
    public var enabled: Bool
    public var every: UInt64?

    public init(enabled: Bool, every: UInt64?) {
        self.enabled = enabled
        self.every = every
    }
}

/// te-sync also reports the device name, the te.ime folder and where the key is kept; the
/// window does not show them, and decoding leaves them out.
public struct SyncStatus: Decodable, Equatable, Sendable {
    public var configured: Bool
    public var disabled: Bool
    public var backend: String
    public var target: String
    public var lastSync: UInt64
    public var options: SyncOptions
    public var autostart: AutostartStatus

    private enum CodingKeys: String, CodingKey {
        case configured
        case disabled
        case backend
        case target
        case lastSync = "last_sync"
        case options
        case autostart
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        configured = try c.decodeIfPresent(Bool.self, forKey: .configured) ?? false
        disabled = try c.decodeIfPresent(Bool.self, forKey: .disabled) ?? false
        autostart =
            try c.decodeIfPresent(AutostartStatus.self, forKey: .autostart)
            ?? AutostartStatus(enabled: false, every: nil)
        if configured {
            backend = try c.decodeIfPresent(String.self, forKey: .backend) ?? ""
            target = try c.decodeIfPresent(String.self, forKey: .target) ?? ""
            lastSync = try c.decodeIfPresent(UInt64.self, forKey: .lastSync) ?? 0
            options = try c.decodeIfPresent(SyncOptions.self, forKey: .options) ?? .default
        } else {
            backend = ""
            target = ""
            lastSync = 0
            options = .default
        }
    }
}

public struct SyncReport: Codable, Equatable, Sendable {
    public var devices: UInt64
    public var skipped: UInt64
    public var words: UInt64
    public var files: [String]
    public var forgot: Bool
    public var uploaded: Bool

    public init(
        devices: UInt64,
        skipped: UInt64,
        words: UInt64,
        files: [String],
        forgot: Bool,
        uploaded: Bool
    ) {
        self.devices = devices
        self.skipped = skipped
        self.words = words
        self.files = files
        self.forgot = forgot
        self.uploaded = uploaded
    }
}

public struct SyncSetupResult: Decodable, Equatable, Sendable {
    public var made: Bool
    public var report: SyncReport
}

public struct SyncMessageResult: Decodable, Equatable, Sendable {
    public var message: String
    public var autostart: AutostartStatus?
}

public struct SyncModelError: Error, LocalizedError, Equatable, Sendable {
    public let message: String

    public init(_ message: String) {
        self.message = message
    }

    public var errorDescription: String? { message }
}

private struct ResponseEnvelope: Decodable {
    let ok: Bool
    let error: String?
}

private struct GroupExistsEnvelope: Decodable {
    let exists: Bool
}

private struct OptionsEnvelope: Decodable {
    let options: SyncOptions
}

public enum SyncModel {
    /// How to run a hub, in the repository: the window only hands the address to the browser.
    public static let hubGuideURL = URL(
        string: "https://github.com/Twcat0503/te.ime/blob/main/docs/sync-hub.md")!

    public static let quickLocalKeys: [SyncQuickLocalKey] = [
        SyncQuickLocalKey(key: "font_scale", label: "字級"),
        SyncQuickLocalKey(key: "preset", label: "按鍵風格"),
        SyncQuickLocalKey(key: "punctuation_preset", label: "標點風格"),
        SyncQuickLocalKey(key: "caps_lock", label: "Caps Lock"),
        SyncQuickLocalKey(key: "mode_scope", label: "模式範圍"),
        SyncQuickLocalKey(key: "code_mode_apps", label: "Code 模式 App"),
    ]

    public static let intervalChoices: [SyncIntervalChoice] = [
        SyncIntervalChoice(seconds: 60, label: "每 1 分鐘"),
        SyncIntervalChoice(seconds: 300, label: "每 5 分鐘（預設）"),
        SyncIntervalChoice(seconds: 900, label: "每 15 分鐘"),
        SyncIntervalChoice(seconds: 1800, label: "每 30 分鐘"),
        SyncIntervalChoice(seconds: 3600, label: "每 60 分鐘"),
    ]

    /// Whatever is wrong with the output, the user can do nothing about the details.
    private static let unreadable = "te-sync 的回應無法解析"

    private static func verifyEnvelope(_ data: Data) throws {
        let env: ResponseEnvelope
        do {
            env = try JSONDecoder().decode(ResponseEnvelope.self, from: data)
        } catch {
            throw SyncModelError(unreadable)
        }
        guard env.ok else {
            throw SyncModelError(env.error?.isEmpty == false ? env.error! : "te-sync 執行失敗")
        }
    }

    private static func decodeChecked<T: Decodable>(_ type: T.Type, from text: String) throws -> T {
        guard let data = text.data(using: .utf8) else {
            throw SyncModelError(unreadable)
        }
        try verifyEnvelope(data)
        do {
            return try JSONDecoder().decode(type, from: data)
        } catch {
            throw SyncModelError(unreadable)
        }
    }

    public static func parseStatus(_ text: String) throws -> SyncStatus {
        try decodeChecked(SyncStatus.self, from: text)
    }

    public static func parseReport(_ text: String) throws -> SyncReport {
        try decodeChecked(SyncReport.self, from: text)
    }

    public static func parseSetup(_ text: String) throws -> SyncSetupResult {
        try decodeChecked(SyncSetupResult.self, from: text)
    }

    public static func parseGroupExists(_ text: String) throws -> Bool {
        try decodeChecked(GroupExistsEnvelope.self, from: text).exists
    }

    public static func parseOptions(_ text: String) throws -> SyncOptions {
        try decodeChecked(OptionsEnvelope.self, from: text).options
    }

    public static func parseMessage(_ text: String) throws -> SyncMessageResult {
        try decodeChecked(SyncMessageResult.self, from: text)
    }

    public static func splitLocalSettings(_ keys: [String]) -> (quick: [Bool], extra: String) {
        var checks = Array(repeating: false, count: quickLocalKeys.count)
        var extra: [String] = []
        for raw in keys {
            let key = raw.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
            if key.isEmpty || key == "disabled_plugins" {
                continue
            }
            switch key {
            case "font_scale": checks[0] = true
            case "preset": checks[1] = true
            case "punctuation_preset": checks[2] = true
            case "caps_lock": checks[3] = true
            case "mode_scope": checks[4] = true
            case "code_mode_apps", "code_mode_exclude_apps": checks[5] = true
            default:
                if !extra.contains(key) {
                    extra.append(key)
                }
            }
        }
        return (checks, extra.joined(separator: ", "))
    }

    private static func isValidSettingKey(_ key: String) -> Bool {
        guard !key.isEmpty else { return false }
        return key.unicodeScalars.allSatisfy { scalar in
            let v = scalar.value
            return (v >= 97 && v <= 122) || (v >= 48 && v <= 57) || v == 95 || v == 46 || v == 45
        }
    }

    public static func mergeLocalSettings(quick: [Bool], extra: String) throws -> String {
        var out: [String] = []
        func appendUnique(_ key: String) {
            if !out.contains(key) {
                out.append(key)
            }
        }
        let enabled = { (index: Int) in index < quick.count && quick[index] }
        if enabled(0) { appendUnique("font_scale") }
        if enabled(1) { appendUnique("preset") }
        if enabled(2) { appendUnique("punctuation_preset") }
        if enabled(3) { appendUnique("caps_lock") }
        if enabled(4) { appendUnique("mode_scope") }
        if enabled(5) {
            appendUnique("code_mode_apps")
            appendUnique("code_mode_exclude_apps")
        }
        for part in extra.split(separator: ",", omittingEmptySubsequences: false) {
            let trimmed = part.trimmingCharacters(in: .whitespacesAndNewlines)
            let key = trimmed.lowercased()
            if key.isEmpty || key == "disabled_plugins" {
                continue
            }
            guard isValidSettingKey(key) else {
                throw SyncModelError("不認得的設定：\(trimmed)")
            }
            appendUnique(key)
        }
        return out.isEmpty ? "none" : out.joined(separator: ",")
    }

    /// The one format of every window and of te-sync itself.
    public static func describeReport(_ report: SyncReport) -> String {
        var parts = [report.devices == 0 ? "已同步" : "已同步（其他 \(report.devices) 台裝置）"]
        if report.words > 0 {
            parts.append("新增 \(report.words) 個詞")
        }
        if !report.files.isEmpty {
            parts.append("更新 \(report.files.joined(separator: "、"))")
        }
        if report.forgot {
            parts.append("已清除記住的詞")
        }
        if report.uploaded {
            parts.append("已上傳")
        }
        if report.skipped > 0 {
            parts.append("\(report.skipped) 份無法讀取")
        }
        return parts.joined(separator: "・")
    }

    /// How long ago, in the largest whole unit from a minute up. A time after `now` (the clocks
    /// of two devices differ) reads as just now.
    public static func describeLastSync(_ timestamp: UInt64, now: UInt64) -> String {
        guard timestamp > 0 else { return "尚未同步" }
        let elapsed = now > timestamp ? now - timestamp : 0
        if elapsed < 60 { return "剛剛" }
        if elapsed < 3600 { return "\(elapsed / 60) 分鐘前" }
        if elapsed < 86_400 { return "\(elapsed / 3600) 小時前" }
        return "\(elapsed / 86_400) 天前"
    }

    /// The line of the sync plugin in the list of plugins, in the words of the sync window.
    /// Without it, a schedule that keeps running on a device that is not set up passes for a
    /// sync. `status` is nil when it could not be read; there is no line while the plugin is
    /// off, which its switch already shows.
    public static func statusLine(_ status: SyncStatus?, now: UInt64) -> String? {
        guard let status else { return "無法讀取同步狀態" }
        if status.disabled { return nil }
        guard status.configured else { return "尚未設定" }
        return "上次同步：\(describeLastSync(status.lastSync, now: now))"
    }
}
