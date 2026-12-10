import AppKit
import HintLayout
import InputMethodKit

/// One controller per client session. All input behaviour lives in te-core; this class only
/// translates events and renders preedit, popups and commit text.
@objc(TeIMEInputController)
final class InputController: IMKInputController {
    private static let noReplacement = NSRange(location: NSNotFound, length: NSNotFound)
    // The pixel sizes of the Windows popups at 100 % scaling (12, 14 and 16 pt at 96 dpi).
    private static let readingFontSize: CGFloat = 16
    private static let candidateFontSize: CGFloat = 19
    private static let noticeFontSize: CGFloat = 21
    private static let noticeSeconds: TimeInterval = 1.2

    private let engine = CoreEngine()
    private var hasMarkedText = false
    // Each session has its own popups: a session that ends after the next one has started must
    // not hide the new one's. They are made on first use, as most sessions never show one.
    private var compositionPanel: HintPanel?
    private var noticePanel: HintPanel?

    deinit {
        let panels = [compositionPanel, noticePanel].compactMap { $0 }
        guard !panels.isEmpty else { return }
        DispatchQueue.main.async {
            panels.forEach { $0.hide() }
        }
    }

    override func recognizedEvents(_ sender: Any!) -> Int {
        Int(NSEvent.EventTypeMask([.keyDown, .flagsChanged]).rawValue)
    }

    override func activateServer(_ sender: Any!) {
        super.activateServer(sender)
        (sender as? IMKTextInput)?.overrideKeyboard(withKeyboardNamed: "com.apple.keylayout.US")
    }

    override func deactivateServer(_ sender: Any!) {
        commitComposition(sender)
        compositionPanel?.hide()
        noticePanel?.hide()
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
        let wasEnglish = engine.isEnglish
        let handled = engine.process(key)
        if !key.released {
            render(client)
        }
        // A lone Shift tap switches on its release.
        if engine.isEnglish != wasEnglish {
            showMode(client)
        }
        return handled
    }

    /// Commit text, then the composition, then the reading or the candidate list (AGENTS.md).
    /// Marked text is touched only while composing or when clearing it: setting empty marked
    /// text with none present replaces the client's selection (e.g. on Cmd+C).
    private func render(_ client: IMKTextInput) {
        if let text = engine.commitText {
            client.insertText(text, replacementRange: Self.noReplacement)
            hasMarkedText = false
        }
        let composition = engine.composition
        if !composition.text.isEmpty || hasMarkedText {
            hasMarkedText = !composition.text.isEmpty
            let marked = NSAttributedString(
                string: composition.text,
                attributes: [.underlineStyle: NSUnderlineStyle.single.rawValue]
            )
            client.setMarkedText(
                marked,
                selectionRange: NSRange(location: composition.caret, length: 0),
                replacementRange: Self.noReplacement
            )
        }
        if let page = engine.candidates {
            Self.panel(&compositionPanel, fontSize: Self.readingFontSize).showCandidates(
                page, fontSize: Self.candidateFontSize, near: caretRect(client, composition),
                placement: .below
            ) { [weak self] index in
                self?.candidateClicked(index)
            }
            return
        }
        let reading = engine.reading
        if reading.isEmpty {
            compositionPanel?.hide()
        } else {
            Self.panel(&compositionPanel, fontSize: Self.readingFontSize).showLine(
                reading, near: caretRect(client, composition), placement: .below)
        }
    }

    /// Above the text, so it does not cover the reading.
    private func showMode(_ client: IMKTextInput) {
        Self.panel(&noticePanel, fontSize: Self.noticeFontSize).flash(
            engine.isEnglish ? "英" : "中", near: caretRect(client, engine.composition),
            placement: .above, seconds: Self.noticeSeconds)
    }

    private func candidateClicked(_ index: Int) {
        guard let client = self.client(), engine.chooseCandidate(index) else { return }
        render(client)
    }

    private static func panel(_ slot: inout HintPanel?, fontSize: CGFloat) -> HintPanel {
        if let panel = slot {
            return panel
        }
        let panel = HintPanel(fontSize: fontSize)
        slot = panel
        return panel
    }

    /// The line at the caret in screen coordinates, measured after the marked text is set.
    /// Some clients report nothing for some characters, so earlier ones are tried in turn.
    private func caretRect(_ client: IMKTextInput, _ composition: CoreEngine.Composition) -> NSRect? {
        var index = TextPosition.measuredIndex(
            caret: composition.caret, length: composition.text.utf16.count)
        while index >= 0 {
            var rect = NSRect.zero
            _ = client.attributes(forCharacterIndex: index, lineHeightRectangle: &rect)
            if rect != .zero {
                return rect
            }
            index -= 1
        }
        return nil
    }
}
