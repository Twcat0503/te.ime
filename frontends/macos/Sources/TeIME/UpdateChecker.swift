import AppKit
import CTeIME
import SettingsModel

/// The 「更新」 section of the settings window (docs/adr/0051-automatic-updates.md). Only
/// te-plugin connects, and only when the user asks.
@MainActor
final class UpdateChecker: ObservableObject {
    /// The bundle's own version has no pre-release part, so this is the core's.
    static let currentVersion = String(cString: te_version())

    @Published private(set) var isChecking = false
    @Published private var result: UpdateCheck?
    @Published private var failure: String?

    /// nil until the first check.
    var statusLine: String? {
        if isChecking {
            return UpdateModel.checking
        }
        return failure ?? result.map(UpdateModel.statusLine)
    }

    var pluginLine: String? {
        isChecking ? nil : result.flatMap(UpdateModel.pluginLine)
    }

    var hasPluginUpdates: Bool {
        result?.plugins.isEmpty == false && result?.pluginsError == nil
    }

    var downloadPage: URL? {
        isChecking ? nil : result.flatMap(UpdateModel.downloadPage)
    }

    func check(imeDirURL: URL) {
        guard !isChecking else { return }
        isChecking = true
        result = nil
        failure = nil
        Task {
            do {
                result = try await PluginCatalogClient.checkUpdate(imeDirURL: imeDirURL)
            } catch {
                failure = UpdateModel.failure(error.localizedDescription)
            }
            isChecking = false
            announce([statusLine, pluginLine].compactMap { $0 }.joined(separator: "，"))
        }
    }

    /// Plugins may have been updated in the catalog window since the check.
    func forgetInstalled(_ plugins: [SettingsStore.Plugin]) {
        let versions = Dictionary(plugins.map { ($0.id, $0.version) }, uniquingKeysWith: { $1 })
        result = result?.removingInstalled(versions)
    }

    /// The rows appear below the button that has the focus, so VoiceOver would not read them.
    private func announce(_ text: String) {
        guard let window = NSApp.keyWindow else { return }
        NSAccessibility.post(
            element: window, notification: .announcementRequested,
            userInfo: [
                .announcement: text,
                .priority: NSAccessibilityPriorityLevel.high.rawValue,
            ])
    }
}
