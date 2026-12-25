import XCTest

/// Runs install-update.sh without root: its fixed paths are replaced by ones in a folder of
/// the test, and te-plugin and installer by small scripts that note how they were called.
final class InstallUpdateTests: XCTestCase {
    private var root = URL(fileURLWithPath: "/")
    private var download: URL { root.appendingPathComponent("a download") }
    private var home: URL { root.appendingPathComponent("root-home") }
    private var kept: URL { root.appendingPathComponent("support/te.ime/update-serials.ini") }
    private var calls: URL { root.appendingPathComponent("calls") }

    override func setUpWithError() throws {
        root = FileManager.default.temporaryDirectory
            .appendingPathComponent("te-ime-install-update-\(UUID().uuidString)")
        for folder in [download, home, root.appendingPathComponent("support")] {
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        }
        try write("index", to: download.appendingPathComponent("update.ini"))
        try write("package", to: download.appendingPathComponent("te.ime.pkg"))
        // Like te-plugin: what is to be kept is left beside the verified files.
        try writeTool(
            "te-plugin",
            """
            echo "verify $3 $4 $5 $6" >> "$CALLS"
            [ ! -f "$ROOT/refuse" ] || { echo "更新資訊比上次讀到的舊，請稍後再試" >&2; exit 1; }
            echo "serial.dev = 7" > "$2/update-serials.ini"
            """)
        try writeTool(
            "installer",
            """
            [ ! -e "$ROOT/support/te.ime/update-serials.ini" ] || cat "$ROOT/support/te.ime/update-serials.ini" >> "$CALLS"
            echo "install $(cat "$2")" >> "$CALLS"
            [ ! -f "$ROOT/break" ]
            """)
    }

    override func tearDownWithError() throws {
        try FileManager.default.removeItem(at: root)
    }

    private func write(_ text: String, to file: URL) throws {
        try text.write(to: file, atomically: true, encoding: .utf8)
    }

    private func writeTool(_ name: String, _ body: String) throws {
        let file = root.appendingPathComponent(name)
        try write("#!/bin/sh\nROOT='\(root.path)'\nCALLS='\(calls.path)'\n\(body)\n", to: file)
        try FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: file.path)
    }

    private func runScript() throws -> (status: Int32, errors: String) {
        let source = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
            .appendingPathComponent("../../install-update.sh")
        var script = try String(contentsOf: source, encoding: .utf8)
        for (path, replacement) in [
            ("/Library/Input Methods/TeIME.app/Contents/Helpers/te-plugin", "te-plugin"),
            ("/private/var/root", "root-home"),
            ("/usr/sbin/installer", "installer"),
            ("/Library/Application Support/te.ime", "support/te.ime"),
        ] {
            // Without this the test could run the installed te-plugin or the real installer.
            XCTAssertTrue(script.contains(path), "\(path) is not in the script")
            script = script.replacingOccurrences(
                of: path, with: root.appendingPathComponent(replacement).path)
        }
        let file = root.appendingPathComponent("install-update.sh")
        try write(script, to: file)

        let process = Process()
        let errors = Pipe()
        process.executableURL = URL(fileURLWithPath: "/bin/sh")
        process.arguments = [file.path, download.path, "dev"]
        process.standardError = errors
        try process.run()
        let said = errors.fileHandleForReading.readDataToEndOfFile()
        process.waitUntilExit()
        return (process.terminationStatus, String(decoding: said, as: UTF8.self))
    }

    private func called() -> String {
        (try? String(contentsOf: calls, encoding: .utf8)) ?? ""
    }

    private func assertNothingLeft(line: UInt = #line) throws {
        let left = try FileManager.default.contentsOfDirectory(atPath: home.path)
        XCTAssertEqual(left, [], line: line)
    }

    func testKeepsTheSerialsOnlyAfterTheInstall() throws {
        let result = try runScript()
        XCTAssertEqual(result.status, 0, result.errors)
        // The first update finds no file, and nothing is there while installer runs.
        XCTAssertEqual(called(), "verify --channel dev --serials \(kept.path)\ninstall package\n")
        XCTAssertEqual(try String(contentsOf: kept, encoding: .utf8), "serial.dev = 7\n")
        for (path, mode) in [(kept.path, 0o600), (kept.deletingLastPathComponent().path, 0o700)] {
            let attributes = try FileManager.default.attributesOfItem(atPath: path)
            XCTAssertEqual((attributes[.posixPermissions] as? NSNumber)?.intValue, mode, path)
        }
        try assertNothingLeft()
    }

    func testReplacesTheSerialsOfTheLastUpdate() throws {
        try FileManager.default.createDirectory(
            at: kept.deletingLastPathComponent(), withIntermediateDirectories: true)
        try write("serial.dev = 6\n", to: kept)
        XCTAssertEqual(try runScript().status, 0)
        XCTAssertTrue(called().contains("serial.dev = 6\ninstall package"), called())
        XCTAssertEqual(try String(contentsOf: kept, encoding: .utf8), "serial.dev = 7\n")
    }

    func testAnOlderIndexInstallsNothing() throws {
        try write("", to: root.appendingPathComponent("refuse"))
        let result = try runScript()
        XCTAssertNotEqual(result.status, 0)
        XCTAssertTrue(result.errors.contains("比上次讀到的舊"), result.errors)
        XCTAssertFalse(called().contains("install package"), called())
        XCTAssertFalse(FileManager.default.fileExists(atPath: kept.path))
        try assertNothingLeft()
    }

    func testAFailedInstallKeepsTheOldSerials() throws {
        try write("", to: root.appendingPathComponent("break"))
        XCTAssertNotEqual(try runScript().status, 0)
        XCTAssertTrue(called().contains("install package"), called())
        XCTAssertFalse(FileManager.default.fileExists(atPath: kept.path))
        try assertNothingLeft()
    }

    /// The new version is in place by then, so the window must not say that the update failed.
    func testNotBeingAbleToKeepTheSerialsIsNoFailure() throws {
        try write("", to: kept.deletingLastPathComponent())
        let result = try runScript()
        XCTAssertEqual(result.status, 0, result.errors)
        XCTAssertTrue(called().contains("install package"), called())
        try assertNothingLeft()
    }

    func testRefusesLinks() throws {
        for name in ["update.ini", "te.ime.pkg"] {
            let file = download.appendingPathComponent(name)
            let target = root.appendingPathComponent("target of \(name)")
            try FileManager.default.moveItem(at: file, to: target)
            try FileManager.default.createSymbolicLink(at: file, withDestinationURL: target)
            let result = try runScript()
            XCTAssertNotEqual(result.status, 0)
            XCTAssertTrue(result.errors.contains("找不到下載的 \(name)"), result.errors)
            XCTAssertEqual(called(), "")
            try FileManager.default.removeItem(at: file)
            try FileManager.default.moveItem(at: target, to: file)
        }
    }
}
