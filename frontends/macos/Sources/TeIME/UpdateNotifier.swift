import Foundation
import Network
import SettingsModel
import UserNotifications

/// Runs the daily check of te-plugin and tells about new versions
/// (docs/adr/0051-automatic-updates.md). The input method runs for the whole login, so it keeps
/// the schedule itself; it never connects.
@MainActor
final class UpdateNotifier: NSObject, UNUserNotificationCenterDelegate {
    static let shared = UpdateNotifier()

    /// One identifier, so that a newer notice replaces the older one.
    private static let identifier = "update"

    private let monitor = NWPathMonitor()
    private var timer: DispatchSourceTimer?
    private var isChecking = false
    /// A check came due without a network, as right after waking.
    private var isWaiting = false

    func start() {
        UNUserNotificationCenter.current().delegate = self
        monitor.pathUpdateHandler = { [weak self] path in
            MainActor.assumeIsolated {
                if path.status == .satisfied, self?.isWaiting == true {
                    self?.check()
                }
            }
        }
        monitor.start(queue: .main)
        let timer = DispatchSource.makeTimerSource(queue: .main)
        // Wall time, so that sleep counts. te-plugin lets one check a day through, and none
        // that was not chosen.
        timer.schedule(
            wallDeadline: .now() + .seconds(5 * 60), repeating: .seconds(4 * 60 * 60),
            leeway: .seconds(10 * 60))
        timer.setEventHandler { [weak self] in
            MainActor.assumeIsolated { self?.check() }
        }
        timer.resume()
        self.timer = timer
    }

    func requestPermission() async -> Bool {
        do {
            return try await UNUserNotificationCenter.current().requestAuthorization(
                options: [.alert])
        } catch {
            Log.app.error("notification permission: \(error.localizedDescription)")
            return false
        }
    }

    func isDenied() async -> Bool {
        let settings = await UNUserNotificationCenter.current().notificationSettings()
        return settings.authorizationStatus == .denied
    }

    func clear() {
        UNUserNotificationCenter.current().removeDeliveredNotifications(
            withIdentifiers: [Self.identifier])
    }

    private func check() {
        guard !isChecking, let imeDir = SettingsStore.imeDirURL else { return }
        let path = monitor.currentPath
        isWaiting = path.status != .satisfied
        guard !isWaiting else { return }
        isChecking = true
        Task {
            do {
                let found = try await PluginCatalogClient.backgroundUpdate(
                    imeDirURL: imeDir, metered: path.isExpensive || path.isConstrained)
                // Before posting, as the permission prompt can stay unanswered.
                isChecking = false
                if let notice = found.flatMap(UpdateModel.notice) {
                    try await post(notice)
                }
            } catch {
                isChecking = false
                Log.app.error("background update: \(error.localizedDescription)")
            }
        }
    }

    private func post(_ notice: UpdateNotice) async throws {
        guard await requestPermission() else { return }
        let content = UNMutableNotificationContent()
        content.title = notice.title
        content.body = notice.body
        try await UNUserNotificationCenter.current().add(
            UNNotificationRequest(identifier: Self.identifier, content: content, trigger: nil))
    }

    /// Also while te.ime is the active application, as with its settings window open.
    nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter, willPresent notification: UNNotification,
        withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void
    ) {
        completionHandler([.banner, .list])
    }

    nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
        withCompletionHandler completionHandler: @escaping () -> Void
    ) {
        if response.actionIdentifier == UNNotificationDefaultActionIdentifier {
            Task { @MainActor in
                SettingsWindowController.shared.showUpdates()
            }
        }
        completionHandler()
    }
}
