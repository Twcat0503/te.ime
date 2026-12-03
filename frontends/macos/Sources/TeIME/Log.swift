import CTeIME
import Foundation
import OSLog

/// Unified Logging bridge. Core categories ("te::engine", "te::input", …) map 1:1 to os_log
/// categories. View with: log stream --predicate 'subsystem == "io.github.twcat0503.inputmethod.TeIME"'
enum Log {
    static let subsystem = Bundle.main.bundleIdentifier ?? "io.github.twcat0503.inputmethod.TeIME"
    static let app = Logger(subsystem: subsystem, category: "app")

    static func installCoreSink() {
        #if DEBUG
            let level = UInt32(TE_LOG_DEBUG)
        #else
            let level = UInt32(TE_LOG_INFO)
        #endif
        te_log_set_callback({ level, target, message, _ in
            let category = target.map { String(cString: $0) } ?? "te"
            let text = message.map { String(cString: $0) } ?? ""
            let logger = Logger(subsystem: Log.subsystem, category: category)
            // Core messages never contain typed text (see docs/architecture/logging.md).
            switch level {
            case UInt32(TE_LOG_ERROR): logger.error("\(text, privacy: .public)")
            case UInt32(TE_LOG_WARN): logger.warning("\(text, privacy: .public)")
            case UInt32(TE_LOG_INFO): logger.info("\(text, privacy: .public)")
            default: logger.debug("\(text, privacy: .public)")
            }
        }, nil, level)
    }
}
