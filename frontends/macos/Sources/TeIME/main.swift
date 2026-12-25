import AppKit
import InputMethodKit

let connectionName = Bundle.main.infoDictionary?["InputMethodConnectionName"] as? String
    ?? "io.github.twcat0503.inputmethod.TeIME_Connection"

Log.installCoreSink()

guard let server = IMKServer(name: connectionName, bundleIdentifier: Bundle.main.bundleIdentifier) else {
    Log.app.fault("IMKServer init failed; check InputMethodConnectionName in Info.plist")
    exit(1)
}

// IMKServer registers with the system from a 10 ms timer, which asks whether launching has finished
// and otherwise waits for the notification of it. Inside `run` that timer fires just after the
// notification; when Launch Services still answers "no" then, te.ime never registers and gets no
// keys (docs/issues/0035). Fired before `run`, it always waits in time. A later timer ends the
// wait, as timers fire in order.
_ = NSApplication.shared
Timer.scheduledTimer(withTimeInterval: 0.02, repeats: false) { _ in
    CFRunLoopStop(CFRunLoopGetMain())
}
CFRunLoopRun()

// Before `run`, as a click on a notification may be what started the process.
MainActor.assumeIsolated { UpdateNotifier.shared.start() }

Log.app.info("te.ime started")
withExtendedLifetime(server) {
    NSApplication.shared.run()
}
