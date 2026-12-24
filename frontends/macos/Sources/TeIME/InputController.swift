import AppKit
import CTeIME
import HintLayout
import InputMethodKit

/// One controller per client session. All input behaviour lives in te-core; this class only
/// translates events and renders preedit, popups and commit text.
@objc(TeIMEInputController)
final class InputController: IMKInputController {
    private static let noReplacement = NSRange(location: NSNotFound, length: NSNotFound)
    // The text size of the candidate window of the macOS Zhuyin input method.
    private static let readingFontSize: CGFloat = 16
    private static let candidateFontSize: CGFloat = 16
    private static let noticeSeconds: TimeInterval = 1.2

    private let engine = CoreEngine()
    /// `font_scale` of the settings, read when the session is activated.
    private var fontScale: CGFloat = 1
    private var hasMarkedText = false
    /// A symbol taken from its key event, not inserted yet (see `insertAfterKeyEvent`).
    private var pendingSymbol: String?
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
        let client = sender as? IMKTextInput
        client?.overrideKeyboard(withKeyboardNamed: "com.apple.keylayout.US")
        applySettings(client)
    }

    /// The settings file is read again only if it changed. Popups made at another text size
    /// are made again on next use.
    private func applySettings(_ client: IMKTextInput?) {
        let scale = CGFloat(engine.applySettings(app: client?.bundleIdentifier()))
        guard scale != fontScale else { return }
        fontScale = scale
        [compositionPanel, noticePanel].compactMap { $0 }.forEach { $0.hide() }
        compositionPanel = nil
        noticePanel = nil
    }

    /// Shown in the input menu of the menu bar while te.ime is the input source. IMK sends the
    /// item's action to the controller.
    override func menu() -> NSMenu! {
        let menu = NSMenu(title: "te.ime")
        let punctuation = menu.addItem(
            withTitle: "全形標點", action: #selector(togglePunctuation(_:)), keyEquivalent: "")
        punctuation.state = engine.fullWidthPunctuation ? .on : .off
        let codeMode = menu.addItem(
            withTitle: "Code 模式", action: #selector(toggleCodeMode(_:)), keyEquivalent: "")
        codeMode.state = engine.isCodeMode ? .on : .off
        if let appId = engine.currentAppId {
            menu.addItem(makeCodeAppPinMenuItem(appId: appId))
        }
        menu.addItem(.separator())
        menu.addItem(withTitle: "設定…", action: #selector(showSettings(_:)), keyEquivalent: "")
        return menu
    }

    @objc func togglePunctuation(_ sender: Any?) {
        engine.fullWidthPunctuation.toggle()
        renderIfComposing()
        showPunctuationInSettings()
    }

    @objc func toggleCodeMode(_ sender: Any?) {
        engine.isCodeMode.toggle()
        renderIfComposing()
    }

    private func makeCodeAppPinMenuItem(appId: String) -> NSMenuItem {
        let name = friendlyAppName(for: appId)
        let rule = engine.codeAppRule
        let entry = engine.codeAppEntry
        let title = "「\(name)」的 Code 模式"
        let root = NSMenuItem(title: title, action: nil, keyEquivalent: "")
        let submenu = NSMenu(title: title)
        submenu.autoenablesItems = false

        let follow = submenu.addItem(
            withTitle: "一律開啟",
            action: #selector(pinCodeAppInclude(_:)),
            keyEquivalent: "")
        follow.state = (rule == UInt32(TE_CODE_APP_RULE_INCLUDED) && entry.isEmpty) ? .on : .off

        let smart = submenu.addItem(
            withTitle: "一律開啟：智慧注音",
            action: #selector(pinCodeAppSmart(_:)),
            keyEquivalent: "")
        smart.state =
            (rule == UInt32(TE_CODE_APP_RULE_INCLUDED) && entry == "smart") ? .on : .off

        let english = submenu.addItem(
            withTitle: "一律開啟：英文",
            action: #selector(pinCodeAppEnglish(_:)),
            keyEquivalent: "")
        english.state =
            (rule == UInt32(TE_CODE_APP_RULE_INCLUDED) && entry == "english") ? .on : .off

        let exclude = submenu.addItem(
            withTitle: "不開啟",
            action: #selector(pinCodeAppExclude(_:)),
            keyEquivalent: "")
        exclude.state = rule == UInt32(TE_CODE_APP_RULE_EXCLUDED) ? .on : .off

        submenu.addItem(.separator())
        let hasCustomRule =
            rule == UInt32(TE_CODE_APP_RULE_INCLUDED) || rule == UInt32(TE_CODE_APP_RULE_EXCLUDED)
        let clear = submenu.addItem(
            withTitle: "清除規則",
            action: hasCustomRule ? #selector(pinCodeAppClear(_:)) : nil,
            keyEquivalent: "")
        clear.isEnabled = hasCustomRule

        root.submenu = submenu
        return root
    }

    @objc func pinCodeAppInclude(_ sender: Any?) {
        pinCodeApp(TE_CODE_APP_PIN_INCLUDE)
    }

    @objc func pinCodeAppSmart(_ sender: Any?) {
        pinCodeApp(TE_CODE_APP_PIN_INCLUDE_SMART)
    }

    @objc func pinCodeAppEnglish(_ sender: Any?) {
        pinCodeApp(TE_CODE_APP_PIN_INCLUDE_ENGLISH)
    }

    @objc func pinCodeAppExclude(_ sender: Any?) {
        pinCodeApp(TE_CODE_APP_PIN_EXCLUDE)
    }

    @objc func pinCodeAppClear(_ sender: Any?) {
        pinCodeApp(TE_CODE_APP_PIN_CLEAR)
    }

    private func pinCodeApp(_ action: Int32) {
        let pinned = engine.pinCodeApp(UInt32(action))
        renderIfComposing()
        if pinned {
            showPunctuationInSettings()
        }
    }

    /// The core saved the new width as the setting; an open settings window shows it.
    private func showPunctuationInSettings() {
        Task { @MainActor in
            SettingsWindowController.shared.reloadIfShown()
        }
    }

    @objc func showSettings(_ sender: Any?) {
        Task { @MainActor in
            SettingsWindowController.shared.show()
        }
    }

    override func showPreferences(_ sender: Any!) {
        showSettings(sender)
    }

    override func deactivateServer(_ sender: Any!) {
        commitComposition(sender)
        compositionPanel?.hide()
        noticePanel?.hide()
        super.deactivateServer(sender)
    }

    override func commitComposition(_ sender: Any!) {
        guard let client = sender as? IMKTextInput else { return }
        insertPendingSymbol(client)
        engine.flush()
        render(client)
    }

    override func handle(_ event: NSEvent!, client sender: Any!) -> Bool {
        // The settings window is recording a key, which must not act as typing
        // (docs/adr/0036-settings-tabs-and-shortcut-recording.md decision 4). IMK calls on the
        // main thread.
        if Thread.isMainThread, MainActor.assumeIsolated({ KeyRecorderView.isCapturing }) {
            return false
        }
        guard let event, let client = sender as? IMKTextInput, let key = KeyMapper.map(event) else {
            return false
        }
        insertPendingSymbol(client)
        let wasEnglish = engine.isEnglish
        let wasFullWidth = engine.fullWidthPunctuation
        let wasCodeMode = engine.isCodeMode
        let handled = engine.process(key)
        // A lone Shift or Ctrl tap acts on its release, and the switch may commit or clear the
        // composition (`mode_switch_composition`).
        let switched = engine.isEnglish != wasEnglish
        let codeSwitched = engine.isCodeMode != wasCodeMode
        if !key.released || switched || compositionLost {
            render(client)
        }
        if switched {
            if engine.switchNotice {
                showNotice(engine.isEnglish ? "英" : "中", client)
            }
        } else if codeSwitched {
            if engine.switchNotice {
                showNotice(engine.isCodeMode ? "碼" : "常", client)
            }
        } else if engine.fullWidthPunctuation != wasFullWidth {
            // The badge holds one character (HintLayout.badgeSize), like 中／英.
            if engine.switchNotice {
                showNotice(engine.fullWidthPunctuation ? "全" : "半", client)
            }
            showPunctuationInSettings()
        }
        return handled || (!key.released && insertAfterKeyEvent(event, client))
    }

    /// Chromium joins the text a key commits with the character of that key. An editor then gets
    /// `abc"` as one insertion and does not skip the closing quote it added, so the symbol is
    /// inserted once the key event is over (docs/issues/0026-code-mode-closing-pair.md).
    /// Only Code mode hands symbols to the application this way; shortcuts stay key events.
    private func insertAfterKeyEvent(_ event: NSEvent, _ client: IMKTextInput) -> Bool {
        guard engine.isCodeMode, engine.commitText != nil,
            event.modifierFlags.isDisjoint(with: [.command, .control, .option]),
            let symbol = event.characters, symbol.count == 1,
            let code = symbol.unicodeScalars.first?.value, (0x21...0x7E).contains(code)
        else { return false }
        pendingSymbol = symbol
        DispatchQueue.main.async { [weak self] in self?.insertPendingSymbol(client) }
        return true
    }

    /// Also called before the next key and on leaving, so the symbol never lands after them.
    private func insertPendingSymbol(_ client: IMKTextInput) {
        guard let symbol = pendingSymbol else { return }
        pendingSymbol = nil
        client.insertText(symbol, replacementRange: Self.noReplacement)
    }

    /// Commit text, then the composition, then the reading (or the completion) or the candidate
    /// list (AGENTS.md).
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
            let marked = NSMutableAttributedString(
                string: composition.text,
                attributes: [.underlineStyle: NSUnderlineStyle.single.rawValue]
            )
            // macOS draws the thick part as the active clause and fades the rest.
            if let phrase = composition.phrase {
                marked.addAttribute(.underlineStyle, value: NSUnderlineStyle.thick.rawValue, range: phrase)
            }
            client.setMarkedText(
                marked,
                selectionRange: NSRange(location: composition.caret, length: 0),
                replacementRange: Self.noReplacement
            )
        }
        if let page = engine.candidates {
            let lineSize = Self.readingFontSize * fontScale
            Self.panel(&compositionPanel, fontSize: lineSize).showCandidates(
                page, fontSize: Self.candidateFontSize * fontScale,
                near: caretRect(client, composition),
                placement: .below
            ) { [weak self] index in
                self?.candidateClicked(index)
            }
            return
        }
        let reading = engine.reading
        let hint = reading.isEmpty ? engine.completion : reading
        if hint.isEmpty {
            compositionPanel?.hide()
        } else {
            let lineSize = Self.readingFontSize * fontScale
            Self.panel(&compositionPanel, fontSize: lineSize).showLine(
                hint, near: caretRect(client, composition), placement: .below)
        }
    }

    /// Below the caret, or above it while the reading or the candidates are below, so it does
    /// not cover them.
    private func showNotice(_ text: String, _ client: IMKTextInput) {
        let composing = compositionPanel?.isPresented ?? false
        let lineSize = Self.readingFontSize * fontScale
        Self.panel(&noticePanel, fontSize: lineSize).flash(
            text, near: caretRect(client, engine.composition),
            placement: composing ? .above : .below, seconds: Self.noticeSeconds)
    }

    private func candidateClicked(_ index: Int) {
        guard let client = self.client() else { return }
        if engine.chooseCandidate(index) || compositionLost {
            render(client)
        }
    }

    /// The core drops the composition after an internal error, also on a key release or a click
    /// that would not redraw (docs/adr/0053-crash-policy.md).
    private var compositionLost: Bool {
        hasMarkedText && engine.composition.text.isEmpty
    }

    /// After an action of the input menu: a changed setting or an error may have changed the
    /// composition.
    private func renderIfComposing() {
        guard hasMarkedText, let client = client() else { return }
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
