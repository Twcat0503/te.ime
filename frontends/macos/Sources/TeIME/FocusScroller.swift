import AppKit

/// Scrolls to the control that Tab moves to. SwiftUI leaves it outside the visible part of a
/// scroll view.
@MainActor
final class FocusScroller {
    /// Kept visible above and below the control.
    private static let margin: CGFloat = 24

    private var observation: NSKeyValueObservation?

    init(_ window: NSWindow) {
        observation = window.observe(\.firstResponder) { window, _ in
            MainActor.assumeIsolated {
                // A click is on something visible, and must not move it.
                if NSApp.currentEvent?.type == .keyDown,
                    let view = window.firstResponder as? NSView
                {
                    Self.reveal(view)
                }
            }
        }
    }

    /// In every scroll view around it: a grouped form has one of its own, at full height,
    /// inside the one that scrolls the page.
    private static func reveal(_ view: NSView) {
        var inner = view
        while let scroll = inner.enclosingScrollView {
            if let document = scroll.documentView, document !== view {
                document.scrollToVisible(
                    view.convert(view.bounds, to: document).insetBy(dx: 0, dy: -margin))
            }
            inner = scroll
        }
    }
}
