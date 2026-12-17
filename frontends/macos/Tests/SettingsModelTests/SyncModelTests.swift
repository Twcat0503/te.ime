import SettingsModel
import XCTest

final class SyncModelTests: XCTestCase {
    func testParsesConfiguredAndUnconfiguredStatus() throws {
        let configured = """
        {"ok":true,"configured":true,"disabled":false,"device":"a1b2","backend":"folder",\
        "target":"/tmp/sync","ime_dir":"/tmp/te.ime","last_sync":1700000000,\
        "secret_storage":"macos-keychain",\
        "options":{"settings":true,"keymaps":false,"custom_words":true,"learned":false,\
        "local_settings":["font_scale","caps_lock"]},\
        "autostart":{"enabled":true,"every":900,"mechanism":"launchd","detail":"loaded"}}
        """
        let status = try SyncModel.parseStatus(configured)
        XCTAssertTrue(status.configured)
        XCTAssertFalse(status.disabled)
        XCTAssertEqual(status.device, "a1b2")
        XCTAssertEqual(status.options.keymaps, false)
        XCTAssertEqual(status.options.localSettings, ["font_scale", "caps_lock"])
        XCTAssertEqual(status.autostart.every, 900)

        let unconfigured = """
        {"ok":true,"configured":false,"disabled":true,"ime_dir":"/tmp/te.ime",\
        "autostart":{"enabled":false,"every":null,"mechanism":"launchd","detail":"off"}}
        """
        let st2 = try SyncModel.parseStatus(unconfigured)
        XCTAssertFalse(st2.configured)
        XCTAssertTrue(st2.disabled)
        XCTAssertEqual(st2.options, .default)
    }

    func testParsesReportsErrorsAndLocalSettingsHelpers() throws {
        let setupJson = """
        {"ok":true,"made":true,"secret_storage":"macos-keychain",\
        "report":{"devices":2,"skipped":0,"words":4,"files":["settings.ini"],"forgot":false,"uploaded":true}}
        """
        let setup = try SyncModel.parseSetup(setupJson)
        XCTAssertTrue(setup.made)
        XCTAssertEqual(setup.secretStorage, "macos-keychain")
        XCTAssertTrue(SyncModel.describeReport(setup.report).contains("settings.ini"))
        XCTAssertEqual(SyncModel.secretStorageLabel("macos-keychain"), "macOS Keychain")

        XCTAssertTrue(try SyncModel.parseGroupExists(#"{"ok":true,"exists":true}"#))

        XCTAssertThrowsError(try SyncModel.parseStatus(#"{"ok":false,"error":"權限不足"}"#)) { err in
            XCTAssertEqual(err as? SyncModelError, SyncModelError("權限不足"))
        }

        let (quick, extra) = SyncModel.splitLocalSettings([
            "font_scale", "code_mode_apps", "disabled_plugins", "ui.theme",
        ])
        XCTAssertEqual(quick, [true, false, false, false, false, true])
        XCTAssertEqual(extra, "ui.theme")

        let merged = try SyncModel.mergeLocalSettings(
            quick: quick, extra: "disabled_plugins, ui.theme, switch_notice")
        XCTAssertEqual(
            merged,
            "font_scale,code_mode_apps,code_mode_exclude_apps,ui.theme,switch_notice")

        XCTAssertEqual(
            try SyncModel.mergeLocalSettings(quick: Array(repeating: false, count: 6), extra: ""),
            "none")
        XCTAssertThrowsError(
            try SyncModel.mergeLocalSettings(
                quick: Array(repeating: false, count: 6), extra: "bad key"))
    }
}
