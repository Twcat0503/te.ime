import AppKit
import InputMethodKit

/// One controller per client session. All input behaviour lives in te-core; this class only
/// translates events and renders preedit / commit text.
@objc(TeIMEInputController)
final class InputController: IMKInputController {
    private let engine = CoreEngine()
    private var hasMarkedText = false
    private static let noReplacement = NSRange(location: NSNotFound, length: NSNotFound)

    override func recognizedEvents(_ sender: Any!) -> Int {
        Int(NSEvent.EventTypeMask([.keyDown, .flagsChanged]).rawValue)
    }

    override func activateServer(_ sender: Any!) {
        super.activateServer(sender)
        (sender as? IMKTextInput)?.overrideKeyboard(withKeyboardNamed: "com.apple.keylayout.US")
    }

    override func deactivateServer(_ sender: Any!) {
        commitComposition(sender)
        super.deactivateServer(sender)
    }

    override func commitComposition(_ sender: Any!) {
        guard let client = sender as? IMKTextInput else { return }
        engine.flush()
        render(client)
    }

    override func handle(_ event: NSEvent!, client sender: Any!) -> Bool {
        guard let event, let client = sender as? IMKTextInput, let key = KeyMapper.map(event) else {
            return false
        }
        let handled = engine.process(key)
        if !key.released {
            render(client)
        }
        return handled
    }

    /// Touches marked text only while composing or when clearing it: setting empty marked
    /// text with none present replaces the client's selection (e.g. on Cmd+C).
    private func render(_ client: IMKTextInput) {
        if let text = engine.commitText {
            client.insertText(text, replacementRange: Self.noReplacement)
            hasMarkedText = false
        }
        let preedit = engine.preedit
        guard !preedit.isEmpty || hasMarkedText else { return }
        hasMarkedText = !preedit.isEmpty
        let marked = NSAttributedString(
            string: preedit,
            attributes: [.underlineStyle: NSUnderlineStyle.single.rawValue]
        )
        client.setMarkedText(
            marked,
            selectionRange: NSRange(location: preedit.utf16.count, length: 0),
            replacementRange: Self.noReplacement
        )
    }
}
