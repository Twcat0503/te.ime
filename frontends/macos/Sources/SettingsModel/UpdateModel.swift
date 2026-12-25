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

/// Which index of updates te-plugin reads.
public enum UpdateChannel: String, CaseIterable, Decodable, Sendable {
    case release
    case dev

    public var label: String {
        switch self {
        case .release: return "發行版"
        case .dev: return "開發版"
        }
    }
}

/// How osascript is started to install an update.
public struct InstallCommand: Equatable, Sendable {
    public let executableURL = URL(fileURLWithPath: "/usr/bin/osascript")
    public let arguments: [String]
    /// Empty, as nothing the user set may reach a step that runs as root. Clearing it in the
    /// command would be too late: `do shell script` starts a shell of its own first.
    public let environment: [String: String] = [:]
}

/// What `te-plugin download-update --json` left to install.
public struct UpdateDownload: Decodable, Equatable, Sendable {
    public let version: String
    public let folder: String
}

/// What `te-plugin check-update --json` found (docs/adr/0051-automatic-updates.md). te.ime and
/// the plugins are checked apart, so one can fail while the other has an answer.
public struct UpdateCheck: Decodable, Equatable, Sendable {
    /// The version of te-plugin on disk, which an install replaces before TeIME restarts.
    public let currentVersion: String?
    public let updateAvailable: Bool
    public let version: String?
    public let pageURL: String?
    public let updateError: String?
    public let plugins: [PluginUpdate]
    public let pluginsError: String?

    enum CodingKeys: String, CodingKey {
        case currentVersion = "current_version"
        case updateAvailable = "update_available"
        case version
        case pageURL = "page_url"
        case updateError = "update_error"
        case plugins
        case pluginsError = "plugins_error"
    }

    public init(
        currentVersion: String? = nil,
        updateAvailable: Bool,
        version: String? = nil,
        pageURL: String? = nil,
        updateError: String? = nil,
        plugins: [PluginUpdate] = [],
        pluginsError: String? = nil
    ) {
        self.currentVersion = currentVersion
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
            currentVersion: currentVersion, updateAvailable: updateAvailable, version: version,
            pageURL: pageURL,
            updateError: updateError,
            plugins: plugins.filter { installed[$0.id] != $0.version },
            pluginsError: pluginsError)
    }
}

public enum UpdateModel {
    static let releasesURL = "https://github.com/Twcat0503/te.ime/releases/"

    public static let installedBundlePath = "/Library/Input Methods/TeIME.app"

    public static let checking = "檢查中…"
    public static let downloading = "下載中…"
    public static let installing = "安裝中…"

    public static func parse(_ text: String) throws -> UpdateCheck {
        try CatalogModel.decodeChecked(UpdateCheck.self, from: text)
    }

    public static func parseChannel(_ text: String) throws -> UpdateChannel {
        struct Response: Decodable {
            let channel: UpdateChannel
        }
        return try CatalogModel.decodeChecked(Response.self, from: text).channel
    }

    public static func parseDownload(_ text: String) throws -> UpdateDownload {
        try CatalogModel.decodeChecked(UpdateDownload.self, from: text)
    }

    /// The answer about te.ime itself. `running` is the version of this process.
    public static func statusLine(_ check: UpdateCheck, running: String) -> String {
        if let error = check.updateError {
            return failure(error)
        }
        guard check.updateAvailable else {
            if let onDisk = check.currentVersion, onDisk != running {
                return installed(onDisk)
            }
            return "已是最新版本"
        }
        return check.version.map { "有新版 \($0)" } ?? "有新版"
    }

    public static func failure(_ reason: String) -> String {
        "無法檢查更新：\(reason)"
    }

    public static func installed(_ version: String) -> String {
        "已安裝 \(version)，登出再登入後生效"
    }

    public static func updateFailure(_ reason: String) -> String {
        "無法更新：\(reason)"
    }

    /// Runs install-update.sh as root, behind the administrator prompt.
    public static func installCommand(
        script: String, folder: String, channel: UpdateChannel
    ) -> InstallCommand {
        // The arguments are never part of this text, and AppleScript quotes them for the shell.
        let appleScript = """
            on run argv
                do shell script "/bin/sh " & quoted form of item 1 of argv & " " & ¬
                    quoted form of item 2 of argv & " " & quoted form of item 3 of argv ¬
                    with prompt "te.ime 要安裝新版" with administrator privileges
            end run
            """
        return InstallCommand(arguments: ["-e", appleScript, script, folder, channel.rawValue])
    }

    /// The status for what a failed `do shell script` left on the standard error of osascript,
    /// `0:120: execution error: <what the script wrote> (<its exit code>)`. -128 is the user
    /// cancelling the administrator prompt.
    public static func installFailure(_ stderr: String) -> String {
        var reason = stderr.trimmingCharacters(in: .whitespacesAndNewlines)
        if reason.hasSuffix("(-128)") {
            return "已取消"
        }
        if let prefix = reason.range(of: "execution error: ") {
            reason = String(reason[prefix.upperBound...])
        }
        if let code = reason.range(of: #" \(-?[0-9]+\)$"#, options: .regularExpression) {
            reason.removeSubrange(code)
        }
        // How te-plugin starts its errors, which the status already says.
        if reason.hasPrefix("錯誤：") {
            reason.removeFirst("錯誤：".count)
        }
        // AppleScript ends the lines of the script's output with CR.
        return updateFailure(reason.replacingOccurrences(of: "\r", with: "\n"))
    }

    /// The install runs a script and te-plugin of this bundle as root, so only the installed
    /// copy, with both owned by root, may offer it.
    public static func canInstall(bundlePath: String, scriptOwner: Int?, helperOwner: Int?) -> Bool {
        bundlePath == installedBundlePath && scriptOwner == 0 && helperOwner == 0
    }

    public static func offersInstall(_ check: UpdateCheck, canInstall: Bool) -> Bool {
        canInstall && check.updateError == nil && check.updateAvailable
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
