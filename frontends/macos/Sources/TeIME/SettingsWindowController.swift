import AppKit
import SwiftUI

/// The settings window of the input method process, opened from the input menu
/// (docs/adr/0029-macos-settings-window.md). One window serves every application.
@MainActor
final class SettingsWindowController {
    static let shared = SettingsWindowController()

    private let store = SettingsStore()
    private var window: NSWindow?

    /// Reads the settings file again each time, as it may have been edited by hand.
    func show() {
        store.reload()
        let window = self.window ?? makeWindow()
        self.window = window
        if !window.isVisible {
            window.center()
        }
        // The process has no Dock icon; the window must come forward over the application
        // whose input menu opened it.
        NSApp.activate(ignoringOtherApps: true)
        window.makeKeyAndOrderFront(nil)
        window.orderFrontRegardless()
    }

    private func makeWindow() -> NSWindow {
        let window = NSWindow(contentViewController: NSHostingController(rootView: SettingsView(store: store)))
        window.title = "te.ime 設定"
        window.styleMask = [.titled, .closable, .miniaturizable, .resizable]
        window.isReleasedWhenClosed = false
        window.setContentSize(NSSize(width: 560, height: 680))
        return window
    }
}
