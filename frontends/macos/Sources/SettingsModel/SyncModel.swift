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

public struct AutostartStatus: Codable, Equatable, Sendable {
    public var enabled: Bool
    public var every: UInt64?
    public var mechanism: String
    public var detail: String

    public init(enabled: Bool, every: UInt64?, mechanism: String, detail: String) {
        self.enabled = enabled
        self.every = every
        self.mechanism = mechanism
        self.detail = detail
    }
}

public struct SyncStatus: Decodable, Equatable, Sendable {
    public var configured: Bool
    public var disabled: Bool
    public var device: String
    public var backend: String
    public var target: String
    public var imeDir: String
    public var lastSync: UInt64
    public var secretStorage: String
    public var options: SyncOptions
    public var autostart: AutostartStatus

    private enum CodingKeys: String, CodingKey {
        case configured
        case disabled
        case device
        case backend
        case target
        case imeDir = "ime_dir"
        case lastSync = "last_sync"
        case secretStorage = "secret_storage"
        case options
        case autostart
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        configured = try c.decodeIfPresent(Bool.self, forKey: .configured) ?? false
        disabled = try c.decodeIfPresent(Bool.self, forKey: .disabled) ?? false
        imeDir = try c.decodeIfPresent(String.self, forKey: .imeDir) ?? ""
        autostart =
            try c.decodeIfPresent(AutostartStatus.self, forKey: .autostart)
            ?? AutostartStatus(enabled: false, every: nil, mechanism: "", detail: "")
        if configured {
            device = try c.decodeIfPresent(String.self, forKey: .device) ?? ""
            backend = try c.decodeIfPresent(String.self, forKey: .backend) ?? ""
            target = try c.decodeIfPresent(String.self, forKey: .target) ?? ""
            lastSync = try c.decodeIfPresent(UInt64.self, forKey: .lastSync) ?? 0
            secretStorage = try c.decodeIfPresent(String.self, forKey: .secretStorage) ?? ""
            options = try c.decodeIfPresent(SyncOptions.self, forKey: .options) ?? .default
        } else {
            device = ""
            backend = ""
            target = ""
            lastSync = 0
            secretStorage = ""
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
    public var secretStorage: String
    public var report: SyncReport

    private enum CodingKeys: String, CodingKey {
        case made
        case secretStorage = "secret_storage"
        case report
    }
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
    public static let quickLocalKeys: [SyncQuickLocalKey] = [
        SyncQuickLocalKey(key: "font_scale", label: "提示框與候選窗字級 (font_scale)"),
        SyncQuickLocalKey(key: "preset", label: "按鍵風格 PC／Mac (preset)"),
        SyncQuickLocalKey(key: "punctuation_preset", label: "標點風格 標準／Mac (punctuation_preset)"),
        SyncQuickLocalKey(key: "caps_lock", label: "Caps Lock 行為 (caps_lock)"),
        SyncQuickLocalKey(key: "mode_scope", label: "中英模式範圍 (mode_scope)"),
        SyncQuickLocalKey(key: "code_mode_apps", label: "Code 模式 App 清單 (code_mode_*apps)"),
    ]

    public static let intervalChoices: [SyncIntervalChoice] = [
        SyncIntervalChoice(seconds: 60, label: "每 1 分鐘"),
        SyncIntervalChoice(seconds: 300, label: "每 5 分鐘（預設）"),
        SyncIntervalChoice(seconds: 900, label: "每 15 分鐘"),
        SyncIntervalChoice(seconds: 1800, label: "每 30 分鐘"),
        SyncIntervalChoice(seconds: 3600, label: "每 60 分鐘"),
    ]

    private static func verifyEnvelope(_ data: Data) throws {
        let env: ResponseEnvelope
        do {
            env = try JSONDecoder().decode(ResponseEnvelope.self, from: data)
        } catch {
            throw SyncModelError("無法解析同步工具輸出：\(error.localizedDescription)")
        }
        guard env.ok else {
            throw SyncModelError(env.error?.isEmpty == false ? env.error! : "同步工具執行失敗")
        }
    }

    private static func decodeChecked<T: Decodable>(_ type: T.Type, from text: String) throws -> T {
        guard let data = text.data(using: .utf8) else {
            throw SyncModelError("同步工具輸出不是有效的 UTF-8")
        }
        try verifyEnvelope(data)
        do {
            return try JSONDecoder().decode(type, from: data)
        } catch {
            throw SyncModelError("同步回應格式不符：\(error.localizedDescription)")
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
                throw SyncModelError("不認得的設定欄位名稱：\(trimmed)")
            }
            appendUnique(key)
        }
        return out.isEmpty ? "none" : out.joined(separator: ",")
    }

    public static func describeReport(_ report: SyncReport) -> String {
        var parts = ["已同步：讀到 \(report.devices) 台其他裝置"]
        if report.words > 0 {
            parts.append("加入 \(report.words) 個記住的詞")
        }
        if !report.files.isEmpty {
            parts.append("更新 \(report.files.joined(separator: "、"))")
        }
        if report.forgot {
            parts.append("已清除他裝置忘記的詞")
        }
        if report.uploaded {
            parts.append("已上傳本機資料")
        }
        if report.skipped > 0 {
            parts.append("\(report.skipped) 份資料無法解開")
        }
        return parts.joined(separator: "・")
    }

    public static func secretStorageLabel(_ id: String) -> String {
        switch id {
        case "windows-dpapi": return "Windows DPAPI"
        case "macos-keychain": return "macOS Keychain"
        case "linux-secret-service": return "系統祕密服務（Secret Service / Keyring）"
        case "file": return "本機設定檔（僅限本人讀取）"
        default: return id
        }
    }
}
