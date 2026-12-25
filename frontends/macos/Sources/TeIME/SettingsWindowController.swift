import AppKit
import SettingsModel
import SwiftUI

/// The page the settings window shows, chosen in its toolbar.
@MainActor
final class SettingsNavigation: ObservableObject {
    @Published var page: SettingsPage
    /// Set to scroll to the updates.
    @Published var showsUpdates = false

    init(page: SettingsPage) {
        self.page = page
    }
}

/// The settings window of the input method process, opened from the input menu
/// (docs/adr/0029-macos-settings-window.md). One window serves every application.
@MainActor
final class SettingsWindowController: NSObject, NSWindowDelegate, NSToolbarDelegate {
    static let shared = SettingsWindowController()

    private static let pageKey = "SettingsPage"
    private static let heightKey = "SettingsHeight"

    private let store = SettingsStore()
    private let updates = UpdateChecker()
    private let navigation = SettingsNavigation(
        page: SettingsPage(restoring: UserDefaults.standard.string(forKey: pageKey)))
    private var window: NSWindow?
    private var focusScroller: FocusScroller?
    /// What the page needs to show without scrolling.
    private var contentHeight: CGFloat = 0
    /// An animated `setFrame` reports a live resize of its own, which is not the user's.
    private var isFitting = false

    /// Reads the settings file again each time, as it may have been edited by hand.
    func show() {
        store.reload()
        let window = self.window ?? makeWindow()
        if NSApp.mainMenu == nil {
            NSApp.mainMenu = Self.makeMainMenu()
        }
        let wasVisible = window.isVisible
        // The process has no Dock icon; the window must come forward over the application
        // whose input menu opened it.
        NSApp.activate(ignoringOtherApps: true)
        window.makeKeyAndOrderFront(nil)
        window.orderFrontRegardless()
        if !wasVisible {
            // AppKit would put the insertion point in the first text field of the page.
            window.makeFirstResponder(nil)
            if let imeDir = store.imeDirURL {
                updates.opened(imeDirURL: imeDir) { [weak self] in
                    await self?.askAboutAutoUpdate()
                }
            }
        }
    }

    /// The notification about a new version was clicked.
    func showUpdates() {
        let wasVisible = window?.isVisible == true
        select(.general)
        show()
        navigation.showsUpdates = true
        if wasVisible, let imeDir = store.imeDirURL {
            updates.check(imeDirURL: imeDir)
        }
    }

    /// nil when the window is gone or shows something else, perhaps this question. An alert of SwiftUI would make 「通知」 the default button,
    /// and Return must not be what allows connecting.
    private func askAboutAutoUpdate() async -> AutoUpdate? {
        guard let window, window.isVisible, window.attachedSheet == nil else { return nil }
        let alert = NSAlert()
        alert.messageText = UpdateModel.autoQuestion
        alert.informativeText = UpdateModel.autoConsequence
        alert.addButton(withTitle: "通知").keyEquivalent = ""
        alert.addButton(withTitle: "關閉").keyEquivalent = "\u{1b}"
        let answer = await alert.beginSheetModal(for: window)
        return answer == .alertFirstButtonReturn ? .notify : .off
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
        updates.refreshPermission()
    }

    /// Only as high as the page needs. The limits of the window itself would be simpler, but the
    /// hosting controller resets them.
    func windowWillResize(_ sender: NSWindow, to frameSize: NSSize) -> NSSize {
        guard !isFitting, contentHeight > 0 else { return frameSize }
        let chrome = sender.frame.height - sender.contentLayoutRect.height
        let lowest = min(contentHeight, SettingsWindowLayout.minimumHeight)
        return NSSize(
            width: sender.frame.width,
            height: min(max(frameSize.height - chrome, lowest), contentHeight) + chrome)
    }

    func windowDidEndLiveResize(_ notification: Notification) {
        guard let window, !isFitting else { return }
        let preferred = SettingsWindowLayout.preferredHeight(
            resizedTo: window.contentLayoutRect.height, page: contentHeight,
            preferred: UserDefaults.standard.double(forKey: Self.heightKey))
        UserDefaults.standard.set(Double(preferred), forKey: Self.heightKey)
    }

    // MARK: - Pages

    func toolbarDefaultItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] {
        SettingsPage.allCases.map { NSToolbarItem.Identifier($0.rawValue) }
    }

    func toolbarAllowedItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] {
        toolbarDefaultItemIdentifiers(toolbar)
    }

    func toolbarSelectableItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] {
        toolbarDefaultItemIdentifiers(toolbar)
    }

    func toolbar(
        _ toolbar: NSToolbar, itemForItemIdentifier identifier: NSToolbarItem.Identifier,
        willBeInsertedIntoToolbar flag: Bool
    ) -> NSToolbarItem? {
        guard let page = SettingsPage(rawValue: identifier.rawValue) else { return nil }
        let item = NSToolbarItem(itemIdentifier: identifier)
        item.label = page.label
        item.image = NSImage(systemSymbolName: page.symbol, accessibilityDescription: nil)
        item.target = self
        item.action = #selector(choosePage(_:))
        return item
    }

    @objc private func choosePage(_ item: NSToolbarItem) {
        guard let page = SettingsPage(rawValue: item.itemIdentifier.rawValue) else { return }
        select(page)
    }

    private func select(_ page: SettingsPage) {
        store.cancelRecording()
        navigation.page = page
        window?.title = page.label
        window?.toolbar?.selectedItemIdentifier = NSToolbarItem.Identifier(page.rawValue)
        UserDefaults.standard.set(page.rawValue, forKey: Self.pageKey)
    }

    /// Fits the window to the page, below the title bar it keeps in place.
    private func fit() {
        guard let window, contentHeight > 0 else { return }
        let chrome = window.frame.height - window.contentLayoutRect.height
        let available = (window.screen ?? NSScreen.main)?.visibleFrame
        let fitted = SettingsWindowLayout.contentHeight(
            page: contentHeight, preferred: UserDefaults.standard.double(forKey: Self.heightKey),
            available: (available?.height ?? .greatestFiniteMagnitude) - chrome)
        var frame = window.frame
        frame.origin.y += frame.height - (fitted + chrome)
        frame.size.height = fitted + chrome
        if let available, frame.minY < available.minY {
            frame.origin.y = available.minY
        }
        let animate = window.isVisible && !NSWorkspace.shared.accessibilityDisplayShouldReduceMotion
        isFitting = true
        window.setFrame(frame, display: true, animate: animate)
        isFitting = false
    }

    // MARK: - Window

    /// AppKit turns Cmd+V and the other shortcuts into actions by looking them up in the main
    /// menu, and an input method starts without one. The menu bar never shows it, as the
    /// process has no Dock icon.
    private static func makeMainMenu() -> NSMenu {
        let file = NSMenu(title: "檔案")
        file.addItem(withTitle: "關閉", action: #selector(NSWindow.performClose(_:)), keyEquivalent: "w")
        let edit = NSMenu(title: "編輯")
        edit.addItem(withTitle: "復原", action: Selector(("undo:")), keyEquivalent: "z")
        edit.addItem(withTitle: "重做", action: Selector(("redo:")), keyEquivalent: "Z")
        edit.addItem(.separator())
        edit.addItem(withTitle: "剪下", action: #selector(NSText.cut(_:)), keyEquivalent: "x")
        edit.addItem(withTitle: "拷貝", action: #selector(NSText.copy(_:)), keyEquivalent: "c")
        edit.addItem(withTitle: "貼上", action: #selector(NSText.paste(_:)), keyEquivalent: "v")
        edit.addItem(withTitle: "全選", action: #selector(NSText.selectAll(_:)), keyEquivalent: "a")
        let menu = NSMenu()
        for submenu in [file, edit] {
            let item = NSMenuItem()
            item.submenu = submenu
            menu.addItem(item)
        }
        return menu
    }

    private func makeWindow() -> NSWindow {
        let view = SettingsView(store: store, navigation: navigation, updates: updates) {
            [weak self] height in
            guard let self, height != self.contentHeight else { return }
            self.contentHeight = height
            self.fit()
        }
        let host = NSHostingController(rootView: view)
        // The window follows the page through `fit`, not the other way round.
        host.sizingOptions = []
        let window = NSWindow(contentViewController: host)
        // No minimize button and a dimmed zoom button, as in every settings window.
        window.styleMask = [.titled, .closable, .resizable]
        window.standardWindowButton(.zoomButton)?.isEnabled = false
        window.collectionBehavior.insert(.fullScreenNone)
        window.isReleasedWhenClosed = false
        window.delegate = self
        let toolbar = NSToolbar(identifier: "Settings")
        toolbar.delegate = self
        toolbar.allowsUserCustomization = false
        toolbar.displayMode = .iconAndLabel
        window.toolbar = toolbar
        window.toolbarStyle = .preference
        window.setContentSize(
            NSSize(width: SettingsWindowLayout.width, height: SettingsWindowLayout.defaultHeight))
        window.center()
        window.setFrameAutosaveName("Settings")
        self.window = window
        focusScroller = FocusScroller(window)
        select(navigation.page)
        fit()
        return window
    }
}
