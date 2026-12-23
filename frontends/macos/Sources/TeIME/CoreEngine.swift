import CTeIME
import Foundation
import HintLayout

/// Thin owner of a te-core engine handle; one per IMKInputController. Strings are copied out at
/// once: the engine keeps them only until its next mutating call.
final class CoreEngine {
    struct Composition {
        let text: String
        /// The caret in UTF-16 units, as marked text counts.
        let caret: Int
        /// The phrase being marked with Shift+←/→, in UTF-16 units; nil when none is.
        let phrase: NSRange?
    }

    /// nil when the core could not create an engine (docs/adr/0053-crash-policy.md): it then
    /// handles nothing, as every `te_engine_*` accepts NULL.
    private let handle: OpaquePointer?

    init() {
        handle = te_engine_new()
        // With marked text, applications hand shortcuts to the input method and do not run them
        // after it commits, so the composition is committed as soon as ⌘ goes down (docs/adr/0003).
        _ = te_engine_set_commit_on_shortcut(handle, true)
        _ = te_engine_set_commit_on_super_press(handle, true)
        _ = applySettings(app: nil)
    }

    /// Reads the user's settings file again if it changed and applies it. On macOS Caps Lock
    /// defaults to lowercase English there, as on Mac Zhuyin input methods (docs/adr/0003).
    /// `app` gives each application its own mode with `mode_scope = app`
    /// (docs/adr/0023-user-settings.md). Returns the popup text scale, 1 for 100%.
    func applySettings(app: String?) -> Double {
        _ = te_settings_refresh()
        if let app {
            _ = te_engine_set_app(handle, app)
        } else {
            _ = te_engine_set_app(handle, nil)
        }
        _ = te_engine_apply_settings(handle)
        return Double(te_settings_font_scale()) / 100
    }

    deinit {
        te_engine_free(handle)
    }

    private static func string(_ pointer: UnsafePointer<CChar>?) -> String {
        pointer.map { String(cString: $0) } ?? ""
    }

    func process(_ event: TeKeyEvent) -> Bool {
        te_engine_process_key(handle, event)
    }

    @discardableResult
    func flush() -> Bool {
        te_engine_flush(handle)
    }

    func reset() {
        te_engine_reset(handle)
    }

    var composition: Composition {
        let text = Self.string(te_engine_preedit(handle))
        let caret = TextPosition.utf16Count(ofUTF8: text.utf8.prefix(te_engine_cursor(handle)))
        var start = 0
        var end = 0
        var phrase: NSRange?
        if te_engine_selection(handle, &start, &end) {
            let from = TextPosition.utf16Count(ofUTF8: text.utf8.prefix(start))
            let to = TextPosition.utf16Count(ofUTF8: text.utf8.prefix(end))
            phrase = NSRange(location: from, length: to - from)
        }
        return Composition(text: text, caret: caret, phrase: phrase)
    }

    var reading: String {
        Self.string(te_engine_reading(handle))
    }

    /// The word Tab puts in place of the English being typed; "" when there is none.
    var completion: String {
        Self.string(te_engine_completion(handle))
    }

    var commitText: String? {
        te_engine_commit_text(handle).map { String(cString: $0) }
    }

    var isEnglish: Bool {
        te_engine_mode(handle) == UInt32(TE_MODE_ENGLISH)
    }

    var isCodeMode: Bool {
        get { te_engine_code_mode(handle) }
        set { _ = te_engine_set_code_mode(handle, newValue) }
    }

    var currentAppId: String? {
        te_engine_app_id(handle).map { String(cString: $0) }
    }

    var codeAppRule: UInt32 {
        te_engine_code_app_rule(handle)
    }

    var codeAppEntry: String {
        Self.string(te_engine_code_app_entry(handle))
    }

    func pinCodeApp(_ action: UInt32) -> Bool {
        te_engine_pin_code_app(handle, action)
    }

    /// Whether a key that switches the mode or the width shows it next to the cursor.
    var switchNotice: Bool {
        te_engine_switch_notice(handle)
    }

    /// Shared by every engine of the process; the user's toggle key and this setter switch it
    /// and save it as the `chinese_punctuation` setting (docs/adr/0034-punctuation-width.md).
    var fullWidthPunctuation: Bool {
        get { te_engine_punctuation(handle) == UInt32(TE_PUNCTUATION_FULL_WIDTH) }
        set {
            let width = newValue ? TE_PUNCTUATION_FULL_WIDTH : TE_PUNCTUATION_HALF_WIDTH
            _ = te_engine_set_punctuation(handle, UInt32(width))
        }
    }

    var candidates: CandidatePage? {
        guard te_engine_candidates_open(handle) else { return nil }
        let texts = (0..<te_engine_candidate_count(handle)).compactMap { index in
            te_engine_candidate(handle, index).map { String(cString: $0) }
        }
        let labels = texts.indices.map { index in
            Unicode.Scalar(te_engine_candidate_label(handle, index)).map { String(Character($0)) }
                ?? ""
        }
        return CandidatePage(
            texts: texts, labels: labels, highlighted: te_engine_candidate_highlighted(handle),
            page: te_engine_candidate_page(handle), pageCount: te_engine_candidate_page_count(handle))
    }

    /// Chooses row `index` of the open page as its digit key would.
    func chooseCandidate(_ index: Int) -> Bool {
        te_engine_choose_candidate(handle, index)
    }
}
