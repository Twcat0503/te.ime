import Foundation

public struct CatalogPlugin: Identifiable, Codable, Equatable, Sendable {
    public let id: String
    public let name: String
    public let version: String
    public let kind: String
    public let trust: String
    public let license: String
    public let author: String?
    public let homepage: String?
    public let description: String?
    public let supported: Bool
    public let installed: Bool
    public let updateAvailable: Bool
    public let installedVersion: String?
    public let sha256: String
    public let size: UInt64?

    enum CodingKeys: String, CodingKey {
        case id
        case name
        case version
        case kind
        case trust
        case license
        case author
        case homepage
        case description
        case supported
        case installed
        case updateAvailable = "update_available"
        case installedVersion = "installed_version"
        case sha256
        case size
    }

    public init(
        id: String,
        name: String,
        version: String,
        kind: String,
        trust: String,
        license: String,
        author: String? = nil,
        homepage: String? = nil,
        description: String? = nil,
        supported: Bool,
        installed: Bool,
        updateAvailable: Bool,
        installedVersion: String? = nil,
        sha256: String,
        size: UInt64? = nil
    ) {
        self.id = id
        self.name = name
        self.version = version
        self.kind = kind
        self.trust = trust
        self.license = license
        self.author = author
        self.homepage = homepage
        self.description = description
        self.supported = supported
        self.installed = installed
        self.updateAvailable = updateAvailable
        self.installedVersion = installedVersion
        self.sha256 = sha256
        self.size = size
    }
}

public struct CatalogResponse: Codable, Equatable, Sendable {
    public let official: Bool
    public let catalogUrl: String
    public let plugins: [CatalogPlugin]

    enum CodingKeys: String, CodingKey {
        case official
        case catalogUrl = "catalog_url"
        case plugins
    }

    public init(
        official: Bool,
        catalogUrl: String,
        plugins: [CatalogPlugin]
    ) {
        self.official = official
        self.catalogUrl = catalogUrl
        self.plugins = plugins
    }
}

public struct CatalogInstallResult: Codable, Equatable, Sendable {
    public let id: String
    public let name: String
    public let kind: String
    public let trust: String
    public let license: String

    public init(
        id: String,
        name: String,
        kind: String,
        trust: String,
        license: String
    ) {
        self.id = id
        self.name = name
        self.kind = kind
        self.trust = trust
        self.license = license
    }
}

public struct InspectedSource: Codable, Equatable, Sendable {
    public let id: String
    public let name: String
    public let version: String
    public let kind: String
    public let trust: String
    public let license: String
    public let author: String?
    public let homepage: String?
    public let description: String?
    public let archiveUrl: String
    public let sha256: String
    public let installed: Bool
    public let installedVersion: String?

    enum CodingKeys: String, CodingKey {
        case id
        case name
        case version
        case kind
        case trust
        case license
        case author
        case homepage
        case description
        case archiveUrl = "archive_url"
        case sha256
        case installed
        case installedVersion = "installed_version"
    }

    public init(
        id: String,
        name: String,
        version: String,
        kind: String,
        trust: String,
        license: String,
        author: String? = nil,
        homepage: String? = nil,
        description: String? = nil,
        archiveUrl: String,
        sha256: String,
        installed: Bool,
        installedVersion: String? = nil
    ) {
        self.id = id
        self.name = name
        self.version = version
        self.kind = kind
        self.trust = trust
        self.license = license
        self.author = author
        self.homepage = homepage
        self.description = description
        self.archiveUrl = archiveUrl
        self.sha256 = sha256
        self.installed = installed
        self.installedVersion = installedVersion
    }
}

public struct CatalogModelError: LocalizedError, Equatable, Sendable {
    public let message: String

    public init(_ message: String) {
        self.message = message
    }

    public var errorDescription: String? { message }
}

public enum CatalogModel {
    public static let officialCatalogURL =
        "https://raw.githubusercontent.com/Twcat0503/te.ime-plugins/main/catalog.ini"

    private struct ResponseEnvelope: Decodable {
        let ok: Bool
        let error: String?
    }

    /// Whatever is wrong with the output, the user can do nothing about the details.
    private static let unreadable = "te-plugin 的回應無法解析"

    private static func decodeChecked<T: Decodable>(_ type: T.Type, from text: String) throws -> T {
        guard let data = text.data(using: .utf8) else {
            throw CatalogModelError(unreadable)
        }
        let env: ResponseEnvelope
        do {
            env = try JSONDecoder().decode(ResponseEnvelope.self, from: data)
        } catch {
            throw CatalogModelError(unreadable)
        }
        guard env.ok else {
            throw CatalogModelError(env.error?.isEmpty == false ? env.error! : "te-plugin 執行失敗")
        }
        do {
            return try JSONDecoder().decode(type, from: data)
        } catch {
            throw CatalogModelError(unreadable)
        }
    }

    public static func parseCatalog(_ text: String) throws -> CatalogResponse {
        try decodeChecked(CatalogResponse.self, from: text)
    }

    public static func parseInstall(_ text: String) throws -> CatalogInstallResult {
        try decodeChecked(CatalogInstallResult.self, from: text)
    }

    public static func parseInspectedSource(_ text: String) throws -> InspectedSource {
        try decodeChecked(InspectedSource.self, from: text)
    }

    public static func trustLabel(_ trust: String) -> String {
        switch trust {
        case "official": return "官方"
        case "verified": return "已驗證"
        default: return "第三方"
        }
    }

    public static func kindLabel(_ kind: String) -> String {
        SettingsText.pluginKindLabel(isProgram: kind == "program")
    }

    /// The status line under the URL once the catalog is loaded; an unofficial catalog is
    /// marked by its own box, so the line only counts.
    public static func statusLine(official: Bool, count: Int) -> String {
        let plugins = "\(count) 個外掛"
        return official ? "官方目錄・\(plugins)" : plugins
    }

    /// The second line of a row: `{license}・{author}・{size}・已安裝 {version}`, whichever is present.
    public static func rowMeta(_ plugin: CatalogPlugin) -> String {
        SettingsText.joined([
            SettingsText.pluginMeta(license: plugin.license, author: plugin.author),
            formatBytes(plugin.size),
            plugin.installedVersion.map { "已安裝 \($0)" } ?? "",
        ])
    }

    public static func formatBytes(_ size: UInt64?) -> String {
        guard let bytes = size else {
            return ""
        }
        if bytes < 1024 {
            return "\(bytes) B"
        }
        if bytes < 1024 * 1024 {
            return String(format: "%.1f KB", Double(bytes) / 1024.0)
        }
        return String(format: "%.2f MB", Double(bytes) / (1024.0 * 1024.0))
    }

    /// The button of a row and of its confirmation, and the verb of the confirmation's title.
    public static func installAction(_ plugin: CatalogPlugin) -> String {
        if plugin.updateAvailable {
            return "更新"
        }
        return plugin.installed ? "重新安裝" : "安裝"
    }

    public static func sourceInstallAction(_ info: InspectedSource) -> String {
        info.installed ? "覆蓋安裝" : "安裝"
    }

    /// What it is, then the safety lines. The catalog marks everything of an unofficial catalog
    /// as third-party, so its trust alone decides whether te.ime has reviewed the plugin.
    public static func confirmCatalogInstallMessage(_ plugin: CatalogPlugin) -> String {
        var lines = [
            SettingsText.joined([kindLabel(plugin.kind), trustLabel(plugin.trust), plugin.license])
        ]
        if plugin.kind == "program" {
            lines.append(SettingsText.programPluginNotice)
        }
        if plugin.trust == "third-party" {
            lines.append(SettingsText.unreviewedPluginNotice)
        }
        return lines.joined(separator: "\n")
    }

    /// The address and the hash are what the user is about to trust, so they are shown whole.
    public static func confirmThirdPartyMessage(_ info: InspectedSource) -> String {
        var lines = [
            SettingsText.joined([kindLabel(info.kind), info.license]),
            info.archiveUrl,
            "SHA-256：\(info.sha256)",
        ]
        if info.kind == "program" {
            lines.append(SettingsText.programPluginNotice)
        }
        lines.append(SettingsText.unreviewedPluginNotice)
        return lines.joined(separator: "\n")
    }
}
