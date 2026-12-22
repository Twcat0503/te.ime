import AppKit
import SwiftUI

/// The settings window of the input method process, opened from the input menu
/// (docs/adr/0029-macos-settings-window.md). One window serves every application.
@MainActor
final class SettingsWindowController: NSObject, NSWindowDelegate {
    static let shared = SettingsWindowController()

    private let store = SettingsStore()
    private var window: NSWindow?

    /// Reads the settings file again each time, as it may have been edited by hand.
    func show() {
        store.reload()
        let window = self.window ?? makeWindow()
        self.window = window
        if NSApp.mainMenu == nil {
            NSApp.mainMenu = Self.makeEditMenu()
        }
        if !window.isVisible {
            window.center()
        }
        // The process has no Dock icon; the window must come forward over the application
        // whose input menu opened it.
        NSApp.activate(ignoringOtherApps: true)
        window.makeKeyAndOrderFront(nil)
        window.orderFrontRegardless()
    }

    /// The toggle key or the input menu saved the width of punctuation as the setting
    /// (docs/adr/0034-punctuation-width.md): an open window shows it at once.
    func reloadIfShown() {
        if window?.isVisible == true {
            store.reload()
        }
    }

    /// Every change is saved at once, so reading the file again loses nothing; it may have been
    /// edited by hand while another window had the focus.
    func windowDidBecomeKey(_ notification: Notification) {
        store.reload()
    }

    /// AppKit turns Cmd+V and the other editing shortcuts into actions by looking them up in the
    /// main menu, and an input method starts without one. The menu bar never shows it, as the
    /// process has no Dock icon.
    private static func makeEditMenu() -> NSMenu {
        let edit = NSMenu(title: "編輯")
        edit.addItem(withTitle: "復原", action: Selector(("undo:")), keyEquivalent: "z")
        edit.addItem(withTitle: "重做", action: Selector(("redo:")), keyEquivalent: "Z")
        edit.addItem(.separator())
        edit.addItem(withTitle: "剪下", action: #selector(NSText.cut(_:)), keyEquivalent: "x")
        edit.addItem(withTitle: "拷貝", action: #selector(NSText.copy(_:)), keyEquivalent: "c")
        edit.addItem(withTitle: "貼上", action: #selector(NSText.paste(_:)), keyEquivalent: "v")
        edit.addItem(withTitle: "全選", action: #selector(NSText.selectAll(_:)), keyEquivalent: "a")
        let item = NSMenuItem()
        item.submenu = edit
        let menu = NSMenu()
        menu.addItem(item)
        return menu
    }

    private func makeWindow() -> NSWindow {
        let window = NSWindow(contentViewController: NSHostingController(rootView: SettingsView(store: store)))
        window.title = "te.ime 設定"
        window.styleMask = [.titled, .closable, .miniaturizable, .resizable]
        window.isReleasedWhenClosed = false
        window.setContentSize(NSSize(width: 620, height: 700))
        window.delegate = self
        return window
    }
}
