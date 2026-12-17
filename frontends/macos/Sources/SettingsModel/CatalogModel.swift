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
    public let target: String
    public let updated: String?
    public let plugins: [CatalogPlugin]

    enum CodingKeys: String, CodingKey {
        case official
        case catalogUrl = "catalog_url"
        case target
        case updated
        case plugins
    }

    public init(
        official: Bool,
        catalogUrl: String,
        target: String,
        updated: String?,
        plugins: [CatalogPlugin]
    ) {
        self.official = official
        self.catalogUrl = catalogUrl
        self.target = target
        self.updated = updated
        self.plugins = plugins
    }
}

public struct CatalogInstallResult: Codable, Equatable, Sendable {
    public let id: String
    public let name: String
    public let version: String
    public let kind: String
    public let trust: String
    public let license: String

    public init(
        id: String,
        name: String,
        version: String,
        kind: String,
        trust: String,
        license: String
    ) {
        self.id = id
        self.name = name
        self.version = version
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

    private static func decodeChecked<T: Decodable>(_ type: T.Type, from text: String) throws -> T {
        guard let data = text.data(using: .utf8) else {
            throw CatalogModelError("外掛工具輸出不是有效的 UTF-8")
        }
        let env: ResponseEnvelope
        do {
            env = try JSONDecoder().decode(ResponseEnvelope.self, from: data)
        } catch {
            throw CatalogModelError("無法解析外掛工具輸出：\(error.localizedDescription)")
        }
        guard env.ok else {
            throw CatalogModelError(env.error?.isEmpty == false ? env.error! : "外掛工具執行失敗")
        }
        do {
            return try JSONDecoder().decode(type, from: data)
        } catch {
            throw CatalogModelError("外掛目錄回應格式不符：\(error.localizedDescription)")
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
        case "verified": return "已驗證社群"
        default: return "第三方"
        }
    }

    public static func kindLabel(_ kind: String) -> String {
        kind == "program" ? "程式外掛" : "資料包"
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

    public static func confirmCatalogInstallMessage(
        _ plugin: CatalogPlugin,
        officialCatalog: Bool
    ) -> String {
        let action: String
        if plugin.updateAvailable {
            action = "更新"
        } else if plugin.installed {
            action = "重新安裝"
        } else {
            action = "安裝"
        }
        var lines = [
            "確定要\(action)「\(plugin.name)」（\(plugin.id)，\(plugin.version)）嗎？",
            "來源：\(trustLabel(plugin.trust))　｜　種類：\(kindLabel(plugin.kind))　｜　授權：\(plugin.license)",
        ]
        if let desc = plugin.description, !desc.isEmpty {
            lines.append(desc)
        }
        if let homepage = plugin.homepage, !homepage.isEmpty {
            lines.append("首頁：\(homepage)")
        }
        if !officialCatalog {
            lines.append("注意：目前使用非官方目錄，所有項目皆視為第三方來源，請自行確認安全性。")
        } else if plugin.trust == "verified" && plugin.kind == "program" {
            lines.append("提醒：已驗證社群程式外掛會在本機執行獨立程式；若不確定用途請先檢視首頁。")
        }
        return lines.joined(separator: "\n\n")
    }

    public static func confirmThirdPartyMessage(_ info: InspectedSource) -> String {
        let action = info.installed ? "覆蓋安裝" : "安裝"
        return [
            "確定要從第三方來源\(action)「\(info.name)」（\(info.id)，\(info.version)）嗎？",
            "種類：\(kindLabel(info.kind))　｜　授權：\(info.license)\n下載網址：\(info.archiveUrl)\n下載內容符合 SHA-256：\(info.sha256)\n（雜湊和檔案來自同一個來源時，只能確認下載完整，不代表發布者可信）",
            "高風險提醒：第三方來源未經 te.ime 官方目錄審核；若為獨立程式外掛，請先確認程式碼與發布者可信。",
        ].joined(separator: "\n\n")
    }
}
