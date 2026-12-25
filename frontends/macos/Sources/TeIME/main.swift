import AppKit
import InputMethodKit

let connectionName = Bundle.main.infoDictionary?["InputMethodConnectionName"] as? String
    ?? "io.github.twcat0503.inputmethod.TeIME_Connection"

Log.installCoreSink()

guard let server = IMKServer(name: connectionName, bundleIdentifier: Bundle.main.bundleIdentifier) else {
    Log.app.fault("IMKServer init failed; check InputMethodConnectionName in Info.plist")
    exit(1)
}

// Before `run`, as a click on a notification may be what started the process.
MainActor.assumeIsolated { UpdateNotifier.shared.start() }

Log.app.info("te.ime started")
withExtendedLifetime(server) {
    NSApplication.shared.run()
}
