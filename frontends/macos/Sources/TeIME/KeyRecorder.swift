import AppKit
import CTeIME
import Carbon.HIToolbox
import SettingsModel
import SwiftUI

/// Takes the place of a key row's keys and buttons while it records
/// (docs/adr/0036-settings-tabs-and-shortcut-recording.md decisions 3 and 4).
struct KeyRecorderField: NSViewRepresentable {
    let store: SettingsStore
    /// The settings name of the action.
    let action: String
    let actionLabel: String

    func makeNSView(context: Context) -> KeyRecorderView {
        KeyRecorderView(store: store, action: action, actionLabel: actionLabel)
    }

    func updateNSView(_ view: KeyRecorderView, context: Context) {}

    static func dismantleNSView(_ view: KeyRecorderView, coordinator: ()) {
        view.cancel()
    }
}

/// The recording box and its 取消 button, in one view so that a click on either is not a click
/// elsewhere. It records for as long as its event monitor lives.
final class KeyRecorderView: NSStackView {
    private static weak var current: KeyRecorderView?

    /// Derived rather than stored: a flag left set would stop typing in every application.
    static var isCapturing: Bool {
        guard let view = current, view.monitor != nil, let window = view.window else { return false }
        return window.isKeyWindow && NSApp.isActive
    }

    private let store: SettingsStore
    private let action: String
    private let box: KeyRecorderBox
    private var monitor: Any?
    private var observers: [NSObjectProtocol] = []

    init(store: SettingsStore, action: String, actionLabel: String) {
        self.store = store
        self.action = action
        box = KeyRecorderBox(name: SettingsText.recordName(actionLabel))
        super.init(frame: .zero)
        let cancelButton = NSButton(title: "取消", target: self, action: #selector(cancelPressed))
        cancelButton.controlSize = .small
        cancelButton.font = .systemFont(ofSize: NSFont.systemFontSize(for: .small))
        cancelButton.setAccessibilityLabel(SettingsText.cancelRecordingName(actionLabel))
        orientation = .horizontal
        spacing = 8
        addArrangedSubview(box)
        addArrangedSubview(cancelButton)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) is not used")
    }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        if let window {
            start(in: window)
        } else {
            cancel()
        }
    }

    private func start(in window: NSWindow) {
        guard monitor == nil else { return }
        Self.current?.cancel()
        Self.current = self
        store.startRecording()
        monitor = NSEvent.addLocalMonitorForEvents(
            matching: [.keyDown, .keyUp, .flagsChanged, .leftMouseDown, .rightMouseDown]
        ) { [weak self] event in
            guard let self else { return event }
            return self.receive(event)
        }
        observers = [NSWindow.didResignKeyNotification, NSWindow.willCloseNotification].map { name in
            NotificationCenter.default.addObserver(forName: name, object: window, queue: nil) {
                [weak self] _ in
                MainActor.assumeIsolated { self?.cancel() }
            }
        }
        // After SwiftUI has placed the row, or it may take the focus back.
        DispatchQueue.main.async { [weak self] in
            guard let self, self.monitor != nil else { return }
            self.window?.makeFirstResponder(self.box)
            self.box.announce(self.box.text)
        }
    }

    /// Returns the event to pass on; nil swallows it, so Esc, Return, Tab and ⌘W can be recorded
    /// without acting on the window.
    private func receive(_ event: NSEvent) -> NSEvent? {
        if let other = event.window, other !== window {
            return event
        }
        switch event.type {
        case .leftMouseDown, .rightMouseDown:
            if !bounds.contains(convert(event.locationInWindow, from: nil)) {
                cancel()
            }
            return event
        case .keyDown where event.isARepeat:
            return nil
        // Fn alone would flash 不能用這個鍵 before Fn+↑ arrives as Page Up.
        case .flagsChanged where Int(event.keyCode) == kVK_Function:
            return nil
        default:
            if let key = KeyMapper.map(event) {
                record(key)
            }
            return nil
        }
    }

    private func record(_ event: TeKeyEvent) {
        switch store.recordKey(event) {
        case .waiting:
            break
        case .unnamed:
            box.text = SettingsText.unnamedKey
            box.announce(box.text)
        case .key(let key):
            stop()
            // The answer may open an alert, which must not happen inside the event monitor.
            DispatchQueue.main.async { [store, action] in
                store.finishRecording(action, key: key)
            }
        }
    }

    @objc private func cancelPressed() {
        cancel()
    }

    func cancel() {
        guard monitor != nil else { return }
        stop()
        // This may run during a SwiftUI update, which must not publish changes.
        DispatchQueue.main.async { [store, action] in
            store.finishRecording(action, key: nil)
        }
    }

    private func stop() {
        if let monitor {
            NSEvent.removeMonitor(monitor)
        }
        monitor = nil
        observers.forEach { NotificationCenter.default.removeObserver($0) }
        observers = []
        if Self.current === self {
            Self.current = nil
        }
    }
}

/// Holds the keyboard focus while recording. Not a text field nor an `NSTextInputClient`, so no
/// input method composes in it.
private final class KeyRecorderBox: NSView {
    var text = SettingsText.recording {
        didSet {
            setAccessibilityValue(text)
            needsDisplay = true
        }
    }

    init(name: String) {
        super.init(frame: .zero)
        setAccessibilityElement(true)
        setAccessibilityRole(.group)
        setAccessibilityLabel(name)
        setAccessibilityValue(text)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) is not used")
    }

    override var acceptsFirstResponder: Bool { true }

    override var intrinsicContentSize: NSSize { NSSize(width: 160, height: 22) }

    override func draw(_ dirtyRect: NSRect) {
        let border = NSBezierPath(roundedRect: bounds.insetBy(dx: 1, dy: 1), xRadius: 5, yRadius: 5)
        NSColor.textBackgroundColor.setFill()
        border.fill()
        NSColor.controlAccentColor.setStroke()
        border.lineWidth = 2
        border.stroke()
        let attributes: [NSAttributedString.Key: Any] = [
            .font: NSFont.systemFont(ofSize: NSFont.systemFontSize(for: .small)),
            .foregroundColor: NSColor.textColor,
        ]
        let size = text.size(withAttributes: attributes)
        text.draw(
            at: NSPoint(x: bounds.midX - size.width / 2, y: bounds.midY - size.height / 2),
            withAttributes: attributes)
    }

    func announce(_ message: String) {
        NSAccessibility.post(
            element: window ?? self, notification: .announcementRequested,
            userInfo: [
                .announcement: message,
                .priority: NSAccessibilityPriorityLevel.high.rawValue,
            ])
    }
}
