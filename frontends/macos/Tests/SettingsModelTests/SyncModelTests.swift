import SettingsModel
import XCTest

final class SyncModelTests: XCTestCase {
    func testParsesConfiguredAndUnconfiguredStatus() throws {
        // te-sync also reports the device name, the te.ime folder, where the key is kept and
        // how the schedule is made; the window shows none of them.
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
        XCTAssertEqual(status.backend, "folder")
        XCTAssertEqual(status.target, "/tmp/sync")
        XCTAssertEqual(status.lastSync, 1_700_000_000)
        XCTAssertEqual(status.options.keymaps, false)
        XCTAssertEqual(status.options.localSettings, ["font_scale", "caps_lock"])
        XCTAssertEqual(status.autostart, AutostartStatus(enabled: true, every: 900))

        let unconfigured = """
        {"ok":true,"configured":false,"disabled":true,"ime_dir":"/tmp/te.ime",\
        "autostart":{"enabled":false,"every":null,"mechanism":"launchd","detail":"off"}}
        """
        let st2 = try SyncModel.parseStatus(unconfigured)
        XCTAssertFalse(st2.configured)
        XCTAssertTrue(st2.disabled)
        XCTAssertEqual(st2.options, .default)
        XCTAssertEqual(st2.autostart, AutostartStatus(enabled: false, every: nil))
    }

    func testParsesReportsErrorsAndLocalSettingsHelpers() throws {
        let setupJson = """
        {"ok":true,"made":true,"secret_storage":"macos-keychain",\
        "report":{"devices":2,"skipped":0,"words":4,"files":["settings.ini"],"forgot":false,"uploaded":true}}
        """
        let setup = try SyncModel.parseSetup(setupJson)
        XCTAssertTrue(setup.made)
        XCTAssertEqual(
            SyncModel.describeReport(setup.report), "已同步（其他 2 台裝置）・新增 4 個詞・更新 settings.ini・已上傳")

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
                quick: Array(repeating: false, count: 6), extra: "bad key")
        ) { err in
            XCTAssertEqual(err as? SyncModelError, SyncModelError("不認得的設定：bad key"))
        }
    }

    func testHubGuideIsAPageOfTheRepository() {
        XCTAssertEqual(
            SyncModel.hubGuideURL.absoluteString,
            "https://github.com/Twcat0503/te.ime/blob/main/docs/sync-hub.md")
    }

    func testNamesOneMessageForEveryOutputItCannotRead() {
        func message(_ text: String) -> String? {
            do {
                _ = try SyncModel.parseStatus(text)
                return nil
            } catch {
                return error.localizedDescription
            }
        }
        XCTAssertEqual(message(#"{"ok":false}"#), "te-sync 執行失敗")
        XCTAssertEqual(message(#"{"ok":false,"error":""}"#), "te-sync 執行失敗")
        XCTAssertEqual(message("not json"), "te-sync 的回應無法解析")
        XCTAssertEqual(message(#"{"ok":true,"configured":"yes"}"#), "te-sync 的回應無法解析")
    }

    func testReportsUseOneFormat() {
        func report(
            devices: UInt64 = 0, skipped: UInt64 = 0, words: UInt64 = 0, files: [String] = [],
            forgot: Bool = false, uploaded: Bool = false
        ) -> SyncReport {
            SyncReport(
                devices: devices, skipped: skipped, words: words, files: files, forgot: forgot,
                uploaded: uploaded)
        }
        XCTAssertEqual(SyncModel.describeReport(report()), "已同步")
        XCTAssertEqual(SyncModel.describeReport(report(devices: 1)), "已同步（其他 1 台裝置）")
        XCTAssertEqual(
            SyncModel.describeReport(
                report(devices: 3, skipped: 2, words: 1, files: ["settings.ini", "keymaps/a.ini"], forgot: true, uploaded: true)),
            "已同步（其他 3 台裝置）・新增 1 個詞・更新 settings.ini、keymaps/a.ini・已清除記住的詞・已上傳・2 份無法讀取")
    }

    func testLastSyncIsHowLongAgo() {
        let now: UInt64 = 1_700_000_000
        XCTAssertEqual(SyncModel.describeLastSync(0, now: now), "尚未同步")
        XCTAssertEqual(SyncModel.describeLastSync(now - 59, now: now), "剛剛")
        XCTAssertEqual(SyncModel.describeLastSync(now - 180, now: now), "3 分鐘前")
        XCTAssertEqual(SyncModel.describeLastSync(now - 3 * 3600, now: now), "3 小時前")
        XCTAssertEqual(SyncModel.describeLastSync(now - 2 * 86_400, now: now), "2 天前")
        XCTAssertEqual(SyncModel.describeLastSync(now + 30, now: now), "剛剛")
    }

    func testThePluginListTellsADeviceThatDoesNotSync() throws {
        let now: UInt64 = 1_700_000_000
        func line(_ json: String) throws -> String? {
            SyncModel.statusLine(try SyncModel.parseStatus(json), now: now)
        }
        // The schedule is on and reports success, but nothing is synced.
        XCTAssertEqual(
            try line(
                #"{"ok":true,"configured":false,"disabled":false,"autostart":{"enabled":true,"every":300}}"#),
            "尚未設定")
        XCTAssertEqual(
            try line(
                #"{"ok":true,"configured":true,"disabled":false,"backend":"hub","target":"https://hub.example","last_sync":1699654400}"#),
            "上次同步：4 天前")
        XCTAssertNil(
            try line(#"{"ok":true,"configured":true,"disabled":true,"last_sync":1}"#))
        XCTAssertEqual(SyncModel.statusLine(nil, now: now), "無法讀取同步狀態")
    }

    func testListsAreNamedWithoutTheSettingNames() {
        XCTAssertEqual(
            SyncModel.quickLocalKeys.map(\.label),
            ["字級", "按鍵風格", "標點風格", "Caps Lock", "模式範圍", "Code 模式 App"])
        XCTAssertEqual(
            SyncModel.intervalChoices.map(\.label),
            ["每 1 分鐘", "每 5 分鐘（預設）", "每 15 分鐘", "每 30 分鐘", "每 60 分鐘"])
    }
}
