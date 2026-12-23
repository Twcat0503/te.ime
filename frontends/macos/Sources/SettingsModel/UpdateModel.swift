import Foundation

/// A plugin with a newer version in the official catalog.
public struct PluginUpdate: Decodable, Equatable, Sendable {
    public let id: String
    public let name: String
    public let version: String

    public init(id: String, name: String, version: String) {
        self.id = id
        self.name = name
        self.version = version
    }
}

/// What `te-plugin check-update --json` found (docs/adr/0051-automatic-updates.md). te.ime and
/// the plugins are checked apart, so one can fail while the other has an answer.
public struct UpdateCheck: Decodable, Equatable, Sendable {
    public let updateAvailable: Bool
    public let version: String?
    public let pageURL: String?
    public let updateError: String?
    public let plugins: [PluginUpdate]
    public let pluginsError: String?

    enum CodingKeys: String, CodingKey {
        case updateAvailable = "update_available"
        case version
        case pageURL = "page_url"
        case updateError = "update_error"
        case plugins
        case pluginsError = "plugins_error"
    }

    public init(
        updateAvailable: Bool,
        version: String? = nil,
        pageURL: String? = nil,
        updateError: String? = nil,
        plugins: [PluginUpdate] = [],
        pluginsError: String? = nil
    ) {
        self.updateAvailable = updateAvailable
        self.version = version
        self.pageURL = pageURL
        self.updateError = updateError
        self.plugins = plugins
        self.pluginsError = pluginsError
    }

    /// Without the plugins that now have the version the check found.
    public func removingInstalled(_ installed: [String: String]) -> UpdateCheck {
        UpdateCheck(
            updateAvailable: updateAvailable, version: version, pageURL: pageURL,
            updateError: updateError,
            plugins: plugins.filter { installed[$0.id] != $0.version },
            pluginsError: pluginsError)
    }
}

public enum UpdateModel {
    static let releasesURL = "https://github.com/Twcat0503/te.ime/releases/"

    public static let checking = "檢查中…"

    public static func parse(_ text: String) throws -> UpdateCheck {
        try CatalogModel.decodeChecked(UpdateCheck.self, from: text)
    }

    /// The answer about te.ime itself.
    public static func statusLine(_ check: UpdateCheck) -> String {
        if let error = check.updateError {
            return failure(error)
        }
        guard check.updateAvailable else {
            return "已是最新版本"
        }
        return check.version.map { "有新版 \($0)" } ?? "有新版"
    }

    public static func failure(_ reason: String) -> String {
        "無法檢查更新：\(reason)"
    }

    /// nil when there is nothing to say about the plugins.
    public static func pluginLine(_ check: UpdateCheck) -> String? {
        if let error = check.pluginsError {
            return "無法檢查外掛：\(error)"
        }
        guard !check.plugins.isEmpty else {
            return nil
        }
        return "外掛有新版：" + check.plugins.map(\.name).joined(separator: "、")
    }

    /// The page to open for a new version. The address comes from the network, so only a page
    /// under the releases of te.ime is opened: nothing that a browser would resolve to another.
    public static func downloadPage(_ check: UpdateCheck) -> URL? {
        guard check.updateError == nil, check.updateAvailable, let page = check.pageURL,
            page.hasPrefix(releasesURL), !page.contains("..")
        else {
            return nil
        }
        let allowed = CharacterSet(
            charactersIn: "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789._-/")
        let rest = page.dropFirst(releasesURL.count)
        guard rest.unicodeScalars.allSatisfy(allowed.contains) else {
            return nil
        }
        return URL(string: page)
    }
}
