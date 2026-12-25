import AppKit
import CTeIME
import SettingsModel

/// The 「更新」 section of the settings window (docs/adr/0051-automatic-updates.md). Only
/// te-plugin connects, when the user asks or has chosen automatic checks. te.ime never restarts
/// itself after an install: the new version runs from the next login.
@MainActor
final class UpdateChecker: ObservableObject {
    /// The bundle's own version has no pre-release part, so this is the core's.
    static let currentVersion = String(cString: te_version())

    @Published private(set) var isBusy = false
    @Published private(set) var channel = UpdateChannel.release
    /// nil when not chosen or not read.
    @Published private(set) var auto: AutoUpdate?
    @Published private(set) var notificationsDenied = false
    @Published private var result: UpdateCheck?
    /// Shown in place of the check's answer: progress, or how the last action ended.
    @Published private var message: String?
    /// Why a setting could not be read or changed, until the next action.
    @Published private var settingsError: String?

    /// nil until the first check.
    var statusLine: String? {
        settingsError ?? message
            ?? result.map { UpdateModel.statusLine($0, running: Self.currentVersion) }
    }

    var pluginLine: String? {
        result.flatMap(UpdateModel.pluginLine)
    }

    var newVersion: String? {
        result?.version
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

    /// The settings window was opened. `ask` puts the question to a user who has not chosen yet;
    /// without an answer it is asked the next time.
    func opened(imeDirURL: URL, ask: @escaping () async -> AutoUpdate?) {
        guard !isBusy else { return }
        isBusy = true
        settingsError = nil
        Task {
            do {
                let stored = try await PluginCatalogClient.updateChannel(
                    imeDirURL: imeDirURL, set: nil)
                let chosen = try await PluginCatalogClient.autoUpdate(
                    imeDirURL: imeDirURL, set: nil)
                if stored != channel {
                    channel = stored
                    result = nil
                    message = nil
                }
                auto = chosen
                isBusy = false
                await follow(imeDirURL: imeDirURL, ask: ask)
            } catch {
                fail("無法讀取更新設定：\(error.localizedDescription)")
                isBusy = false
            }
        }
    }

    /// One who has chosen to be told may have missed the notification, so the window looks by
    /// itself.
    private func follow(imeDirURL: URL, ask: () async -> AutoUpdate?) async {
        switch auto {
        case nil:
            if let chosen = await ask() {
                setAuto(chosen, imeDirURL: imeDirURL)
            }
        case .off:
            notificationsDenied = false
        case .notify, .download:
            UpdateNotifier.shared.clear()
            refreshPermission()
            check(imeDirURL: imeDirURL, isAsked: false)
        }
    }

    private func fail(_ reason: String) {
        settingsError = reason
        announce(reason, in: nil)
    }

    func setAuto(_ chosen: AutoUpdate, imeDirURL: URL) {
        guard !isBusy, chosen != auto else { return }
        isBusy = true
        settingsError = nil
        Task {
            do {
                auto = try await PluginCatalogClient.autoUpdate(imeDirURL: imeDirURL, set: chosen)
                isBusy = false
            } catch {
                fail("無法變更自動更新：\(error.localizedDescription)")
                isBusy = false
                return
            }
            guard chosen != .off else {
                notificationsDenied = false
                return
            }
            // Not while busy, as the prompt can stay unanswered.
            let allowed = await UpdateNotifier.shared.requestPermission()
            refreshPermission()
            if !allowed, auto != .off {
                announce(UpdateModel.notificationsDenied, in: nil)
            }
        }
    }

    /// The permission may have been changed in System Settings.
    func refreshPermission() {
        guard auto == .notify || auto == .download else {
            notificationsDenied = false
            return
        }
        Task {
            let denied = await UpdateNotifier.shared.isDenied()
            // The choice may have been turned off meanwhile.
            notificationsDenied = denied && auto != .off
        }
    }

    func setChannel(_ chosen: UpdateChannel, imeDirURL: URL) {
        guard !isBusy, chosen != channel else { return }
        isBusy = true
        settingsError = nil
        Task {
            do {
                channel = try await PluginCatalogClient.updateChannel(
                    imeDirURL: imeDirURL, set: chosen)
                result = nil
                message = nil
            } catch {
                fail("無法變更更新來源：\(error.localizedDescription)")
            }
            isBusy = false
        }
    }

    /// `isAsked` is false when the window looks by itself.
    func check(imeDirURL: URL, isAsked: Bool = true) {
        guard !isBusy else { return }
        isBusy = true
        settingsError = nil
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
            // The rows appear below the button that has the focus, or on a page not shown.
            // Nobody waits for the answer of an unasked check, so only news interrupts VoiceOver.
            if isAsked || result.flatMap(UpdateModel.notice) != nil {
                announce(
                    [statusLine, pluginLine].compactMap { $0 }.joined(separator: "，"), in: nil)
            }
        }
    }

    /// Downloads the new version and installs it behind the administrator prompt. osascript
    /// runs as a child process: NSAppleScript would block the main thread, which serves every
    /// application's keys.
    func install(imeDirURL: URL) {
        guard !isBusy else { return }
        isBusy = true
        settingsError = nil
        message = UpdateModel.downloading
        Task {
            do {
                let download = try await PluginCatalogClient.downloadUpdate(imeDirURL: imeDirURL)
                message = UpdateModel.installing
                let command = UpdateModel.installCommand(
                    script: Self.installScriptURL.path, folder: download.folder, channel: channel)
                let output = try await PluginCatalogClient.runProcess(
                    executableURL: command.executableURL, arguments: command.arguments,
                    environment: command.environment)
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
            announce(message ?? "", in: nil)
        }
    }

    /// Plugins may have been updated in the catalog window since the check.
    func forgetInstalled(_ plugins: [SettingsStore.Plugin]) {
        let versions = Dictionary(plugins.map { ($0.id, $0.version) }, uniquingKeysWith: { $1 })
        result = result?.removingInstalled(versions)
    }
}
