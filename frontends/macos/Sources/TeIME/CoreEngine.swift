import CTeIME

/// Thin owner of a te-core engine handle; one per IMKInputController.
final class CoreEngine {
    private let handle: OpaquePointer

    init() {
        handle = te_engine_new()
        // Mac Zhuyin input methods type lowercase with Caps Lock on (docs/adr/0003).
        _ = te_engine_set_caps_lock_case(handle, UInt32(TE_CAPS_LOCK_LOWERCASE))
    }

    deinit {
        te_engine_free(handle)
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

    var preedit: String {
        String(cString: te_engine_preedit(handle))
    }

    var commitText: String? {
        te_engine_commit_text(handle).map { String(cString: $0) }
    }
}
