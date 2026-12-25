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
    /// The key read and the physical key still down. Asking before its release would let its
    /// auto-repeat press the default button of the question.
    private var held: (key: String, code: UInt16)?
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
        box.heightAnchor.constraint(equalTo: cancelButton.heightAnchor).isActive = true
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
                MainActor.assumeIsolated {
                    // The release may go elsewhere from now on.
                    if name == NSWindow.didResignKeyNotification, let held = self?.held {
                        self?.finish(held.key)
                    } else {
                        self?.cancel()
                    }
                }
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
        case _ where held != nil:
            if let held, event.type == .keyUp, event.keyCode == held.code {
                finish(held.key)
            }
            return nil
        case .keyDown where event.isARepeat:
            return nil
        // Fn alone would flash 不能用這個鍵 before Fn+↑ arrives as Page Up.
        case .flagsChanged where Int(event.keyCode) == kVK_Function:
            return nil
        default:
            if let key = KeyMapper.map(event) {
                record(key, from: event)
            }
            return nil
        }
    }

    private func record(_ key: TeKeyEvent, from event: NSEvent) {
        switch store.recordKey(key) {
        case .waiting:
            break
        case .unnamed:
            box.text = SettingsText.unnamedKey
            box.announce(box.text)
        case .key(let key):
            if event.type == .keyDown {
                held = (key, event.keyCode)
            } else {
                // A lone tap is read at its release.
                finish(key)
            }
        }
    }

    private func finish(_ key: String) {
        stop()
        // The answer may open an alert, which must not happen inside the event monitor.
        DispatchQueue.main.async { [store, action] in
            store.finishRecording(action, key: key)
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
        held = nil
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
        focusRingType = .exterior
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

    /// The height comes from the button beside it.
    override var intrinsicContentSize: NSSize {
        NSSize(width: 160, height: NSView.noIntrinsicMetric)
    }

    override var focusRingMaskBounds: NSRect { bounds }

    override func drawFocusRingMask() {
        outline.fill()
    }

    private var outline: NSBezierPath {
        // Half a point in, so a 1 pt stroke stays inside the bounds.
        NSBezierPath(roundedRect: bounds.insetBy(dx: 0.5, dy: 0.5), xRadius: 5, yRadius: 5)
    }

    override func draw(_ dirtyRect: NSRect) {
        let border = outline
        NSColor.textBackgroundColor.setFill()
        border.fill()
        NSColor.separatorColor.setStroke()
        border.lineWidth = 1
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
