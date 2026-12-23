import AppKit
import CTeIME
import SettingsModel

/// The 「更新」 section of the settings window (docs/adr/0051-automatic-updates.md). Only
/// te-plugin connects, and only when the user asks. te.ime never restarts itself after an
/// install: the new version runs from the next login.
@MainActor
final class UpdateChecker: ObservableObject {
    /// The bundle's own version has no pre-release part, so this is the core's.
    static let currentVersion = String(cString: te_version())

    /// The arguments are the script, the folder and the channel. They are never part of this
    /// text, and AppleScript quotes them for the shell.
    private static let installAppleScript = """
        on run argv
            do shell script "/bin/sh " & quoted form of item 1 of argv & " " & ¬
                quoted form of item 2 of argv & " " & quoted form of item 3 of argv ¬
                with prompt "te.ime 要安裝新版" with administrator privileges
        end run
        """

    @Published private(set) var isBusy = false
    @Published private(set) var channel = UpdateChannel.release
    @Published private var result: UpdateCheck?
    /// Shown in place of the check's answer: progress, or how the last action ended.
    @Published private var message: String?

    /// nil until the first check.
    var statusLine: String? {
        message ?? result.map { UpdateModel.statusLine($0, running: Self.currentVersion) }
    }

    var pluginLine: String? {
        result.flatMap(UpdateModel.pluginLine)
    }

    var hasPluginUpdates: Bool {
        result?.plugins.isEmpty == false && result?.pluginsError == nil
    }

    var downloadPage: URL? {
        result.flatMap(UpdateModel.downloadPage)
    }

    var offersInstall: Bool {
        let contents = Bundle.main.bundleURL.appendingPathComponent("Contents", isDirectory: true)
        let canInstall = UpdateModel.canInstall(
            bundlePath: Bundle.main.bundlePath,
            scriptOwner: Self.owner(of: Self.installScriptURL),
            helperOwner: Self.owner(of: contents.appendingPathComponent("Helpers/te-plugin")))
        return result.map { UpdateModel.offersInstall($0, canInstall: canInstall) } ?? false
    }

    private static var installScriptURL: URL {
        Bundle.main.bundleURL.appendingPathComponent("Contents/Resources/install-update.sh")
    }

    private static func owner(of url: URL) -> Int? {
        let attributes = try? FileManager.default.attributesOfItem(atPath: url.path)
        return (attributes?[.ownerAccountID] as? NSNumber)?.intValue
    }

    func loadChannel(imeDirURL: URL) {
        guard !isBusy else { return }
        isBusy = true
        Task {
            do {
                let stored = try await PluginCatalogClient.updateChannel(
                    imeDirURL: imeDirURL, set: nil)
                if stored != channel {
                    channel = stored
                    result = nil
                    message = nil
                }
            } catch {
                message = "無法讀取更新來源：\(error.localizedDescription)"
                announce(message ?? "")
            }
            isBusy = false
        }
    }

    func setChannel(_ chosen: UpdateChannel, imeDirURL: URL) {
        guard !isBusy, chosen != channel else { return }
        isBusy = true
        Task {
            do {
                channel = try await PluginCatalogClient.updateChannel(
                    imeDirURL: imeDirURL, set: chosen)
                result = nil
                message = nil
            } catch {
                message = "無法變更更新來源：\(error.localizedDescription)"
                announce(message ?? "")
            }
            isBusy = false
        }
    }

    func check(imeDirURL: URL) {
        guard !isBusy else { return }
        isBusy = true
        result = nil
        message = UpdateModel.checking
        Task {
            do {
                result = try await PluginCatalogClient.checkUpdate(imeDirURL: imeDirURL)
                message = nil
            } catch {
                message = UpdateModel.failure(error.localizedDescription)
            }
            isBusy = false
            announce([statusLine, pluginLine].compactMap { $0 }.joined(separator: "，"))
        }
    }

    /// Downloads the new version and installs it behind the administrator prompt. osascript
    /// runs as a child process: NSAppleScript would block the main thread, which serves every
    /// application's keys.
    func install(imeDirURL: URL) {
        guard !isBusy else { return }
        isBusy = true
        message = UpdateModel.downloading
        Task {
            do {
                let download = try await PluginCatalogClient.downloadUpdate(imeDirURL: imeDirURL)
                message = UpdateModel.installing
                let output = try await PluginCatalogClient.runProcess(
                    executableURL: URL(fileURLWithPath: "/usr/bin/osascript"),
                    arguments: [
                        "-e", Self.installAppleScript, Self.installScriptURL.path,
                        download.folder, channel.rawValue,
                    ])
                if output.status == 0 {
                    result = nil
                    message = UpdateModel.installed(download.version)
                } else {
                    message = UpdateModel.installFailure(output.stderr)
                }
            } catch {
                message = UpdateModel.updateFailure(error.localizedDescription)
            }
            isBusy = false
            announce(message ?? "")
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
