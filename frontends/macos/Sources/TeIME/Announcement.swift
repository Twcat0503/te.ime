import AppKit

/// VoiceOver does not read what appears away from the focus, so it is told. Without a `window`
/// the key window is used.
@MainActor
func announce(_ text: String, in window: NSWindow?) {
    guard let window = window ?? NSApp.keyWindow else { return }
    NSAccessibility.post(
        element: window, notification: .announcementRequested,
        userInfo: [
            .announcement: text,
            .priority: NSAccessibilityPriorityLevel.high.rawValue,
        ])
}
