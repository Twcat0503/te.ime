import SettingsModel
import XCTest

final class UpdateModelTests: XCTestCase {
    private func check(_ page: String?) -> UpdateCheck {
        UpdateCheck(updateAvailable: true, version: "0.1.0-beta.13", pageURL: page)
    }

    func testParsesANewVersionAndIgnoresUnknownFields() throws {
        let found = try UpdateModel.parse(
            """
            {"ok":true,"current_version":"0.1.0-beta.12","update_available":true,\
            "version":"0.1.0-beta.13","prerelease":true,"date":"2026-12-24",\
            "page_url":"https://github.com/Twcat0503/te.ime/releases/tag/v0.1.0-beta.13",\
            "update_error":null,"plugins":[{"id":"sync","name":"設定同步",\
            "installed_version":"0.1.0-beta.10","version":"0.1.0-beta.12"},\
            {"id":"dev-terms","name":"開發者縮寫","installed_version":"1.0.0","version":"1.1.0"}],\
            "plugins_error":null,"later":{"field":1}}
            """)
        XCTAssertEqual(UpdateModel.statusLine(found, running: "0.1.0-beta.12"), "有新版 0.1.0-beta.13")
        XCTAssertEqual(
            UpdateModel.downloadPage(found)?.absoluteString,
            "https://github.com/Twcat0503/te.ime/releases/tag/v0.1.0-beta.13")
        XCTAssertEqual(UpdateModel.pluginLine(found), "外掛有新版：設定同步、開發者縮寫")
    }

    func testNothingNew() throws {
        let found = try UpdateModel.parse(
            """
            {"ok":true,"current_version":"0.1.0-beta.12","update_available":false,"version":null,\
            "prerelease":null,"date":null,"page_url":null,"update_error":null,"plugins":[],\
            "plugins_error":null}
            """)
        XCTAssertEqual(UpdateModel.statusLine(found, running: "0.1.0-beta.12"), "已是最新版本")
        XCTAssertNil(UpdateModel.pluginLine(found))
        XCTAssertNil(UpdateModel.downloadPage(found))
    }

    func testOneSideCanFail() throws {
        let noUpdate = try UpdateModel.parse(
            """
            {"ok":true,"update_available":false,"version":null,"page_url":null,\
            "update_error":"這個版本還不能檢查更新","plugins":[{"id":"sync","name":"設定同步",\
            "version":"0.1.0-beta.12"}],"plugins_error":null}
            """)
        XCTAssertEqual(UpdateModel.statusLine(noUpdate, running: "0.1.0-beta.12"), "無法檢查更新：這個版本還不能檢查更新")
        XCTAssertEqual(UpdateModel.pluginLine(noUpdate), "外掛有新版：設定同步")

        let noPlugins = UpdateCheck(updateAvailable: false, pluginsError: "無法連線")
        XCTAssertEqual(UpdateModel.statusLine(noPlugins, running: "0.1.0-beta.12"), "已是最新版本")
        XCTAssertEqual(UpdateModel.pluginLine(noPlugins), "無法檢查外掛：無法連線")
    }

    func testBothSidesFailing() {
        XCTAssertThrowsError(try UpdateModel.parse(#"{"ok":false,"error":"無法連線"}"#)) { error in
            XCTAssertEqual(UpdateModel.failure(error.localizedDescription), "無法檢查更新：無法連線")
        }
    }

    func testOpensOnlyTheReleasesOfTeIme() {
        XCTAssertNotNil(
            UpdateModel.downloadPage(check("https://github.com/Twcat0503/te.ime/releases/tag/v1")))
        for page in [
            nil, "", "https://github.com/Twcat0503/te.ime/releases",
            "http://github.com/Twcat0503/te.ime/releases/tag/v1",
            "https://github.com.example.test/Twcat0503/te.ime/releases/tag/v1",
            "https://github.com/Twcat0503/te.ime/releases/../../../other/repo",
            "https://github.com/Twcat0503/te.ime/releases/%2e%2e/%2e%2e/other",
            "https://github.com/Twcat0503/te.ime/releases/tag/v1?next=https://example.test",
            "https://github.com/Twcat0503/te.ime/releases/\\..\\other", "file:///etc/hosts",
        ] {
            XCTAssertNil(UpdateModel.downloadPage(check(page)), page ?? "nil")
        }
        let failed = UpdateCheck(
            updateAvailable: true, version: "1",
            pageURL: "https://github.com/Twcat0503/te.ime/releases/tag/v1", updateError: "簽章不符")
        XCTAssertNil(UpdateModel.downloadPage(failed))
    }

    func testForgetsPluginsUpdatedSinceTheCheck() {
        let found = UpdateCheck(
            updateAvailable: false,
            plugins: [
                PluginUpdate(id: "sync", name: "設定同步", version: "2"),
                PluginUpdate(id: "dev-terms", name: "開發者縮寫", version: "1.1.0"),
            ])
        XCTAssertEqual(
            UpdateModel.pluginLine(found.removingInstalled(["sync": "2", "dev-terms": "1.0.0"])),
            "外掛有新版：開發者縮寫")
        XCTAssertNil(
            UpdateModel.pluginLine(found.removingInstalled(["sync": "2", "dev-terms": "1.1.0"])))
    }

    func testAnInstalledVersionWaitsForTheNextLogin() throws {
        let installed = try UpdateModel.parse(
            """
            {"ok":true,"channel":"dev","current_version":"0.1.0-beta.12.dev.45",\
            "update_available":false,"version":null,"page_url":null,"update_error":null,\
            "plugins":[],"plugins_error":null}
            """)
        XCTAssertEqual(
            UpdateModel.statusLine(installed, running: "0.1.0-beta.12"),
            "已安裝 0.1.0-beta.12.dev.45，登出再登入後生效")
        XCTAssertEqual(
            UpdateModel.statusLine(installed, running: "0.1.0-beta.12.dev.45"), "已是最新版本")
        // A newer one is still offered, and survives forgetting the installed plugins.
        let newer = UpdateCheck(currentVersion: "2", updateAvailable: true, version: "3")
        XCTAssertEqual(UpdateModel.statusLine(newer, running: "1"), "有新版 3")
        XCTAssertEqual(newer.removingInstalled([:]), newer)
    }

    func testTellsAboutTheNewLoginBeforeTheInstall() {
        XCTAssertEqual(UpdateModel.installQuestion, "安裝後要登出再登入，繼續？")
        XCTAssertEqual(
            UpdateModel.installConsequence("0.1.0-beta.14"),
            "0.1.0-beta.14 重新登入後才會生效，請先儲存其他 App 的工作。")
        XCTAssertEqual(
            UpdateModel.installConsequence(nil),
            "新版重新登入後才會生效，請先儲存其他 App 的工作。")
    }

    func testParsesTheChannelAndTheDownload() throws {
        XCTAssertEqual(try UpdateModel.parseChannel(#"{"ok":true,"channel":"dev"}"#), .dev)
        XCTAssertEqual(try UpdateModel.parseChannel(#"{"ok":true,"channel":"release"}"#), .release)
        XCTAssertThrowsError(try UpdateModel.parseChannel(#"{"ok":true,"channel":"nightly"}"#))
        let download = try UpdateModel.parseDownload(
            #"{"ok":true,"version":"2","folder":"/tmp/a b","package":"/tmp/a b/te.ime.pkg"}"#)
        XCTAssertEqual(download.version, "2")
        XCTAssertEqual(download.folder, "/tmp/a b")
        XCTAssertThrowsError(try UpdateModel.parseDownload(#"{"ok":false,"error":"無法連線"}"#)) {
            XCTAssertEqual(UpdateModel.updateFailure($0.localizedDescription), "無法更新：無法連線")
        }
    }

    func testReadsWhatOsascriptReports() {
        XCTAssertEqual(
            UpdateModel.installFailure("0:180: execution error: User canceled. (-128)"), "已取消")
        XCTAssertEqual(
            UpdateModel.installFailure("0:180: execution error: 使用者已取消。 (-128)\n"), "已取消")
        XCTAssertEqual(
            UpdateModel.installFailure("0:180: execution error: 錯誤：安裝檔的大小不符 (1)"),
            "無法更新：安裝檔的大小不符")
        XCTAssertEqual(
            UpdateModel.installFailure("0:180: execution error: first (x)\rsecond (142)"),
            "無法更新：first (x)\nsecond")
        XCTAssertEqual(UpdateModel.installFailure("osascript: no"), "無法更新：osascript: no")
    }

    /// Runs the command itself, only without asking for the password.
    func testTheInstallingScriptGetsNothingFromTheEnvironment() throws {
        let folder = FileManager.default.temporaryDirectory
            .appendingPathComponent("te-ime 更新's \(UUID().uuidString)")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let script = folder.appendingPathComponent("script.sh")
        try "/usr/bin/env\necho \"$1|$2\"\n"
            .write(to: script, atomically: true, encoding: .utf8)

        setenv("TE_IME_TEST", "inherited", 1)
        defer { unsetenv("TE_IME_TEST") }

        let command = UpdateModel.installCommand(
            script: script.path, folder: folder.path, channel: .dev)
        XCTAssertEqual(command.environment, [:])
        let administrator = " with administrator privileges"
        XCTAssertTrue(command.arguments[1].contains(administrator))
        let process = Process()
        let output = Pipe()
        process.executableURL = command.executableURL
        process.arguments = command.arguments.map {
            $0.replacingOccurrences(of: administrator, with: "")
        }
        process.environment = command.environment
        process.standardOutput = output
        try process.run()
        let said = String(
            decoding: output.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
        process.waitUntilExit()

        XCTAssertEqual(process.terminationStatus, 0)
        XCTAssertTrue(said.contains("\(folder.path)|dev"), said)
        XCTAssertFalse(said.contains("inherited"), said)
    }

    func testOffersTheInstallOnlyFromTheInstalledCopy() {
        let path = UpdateModel.installedBundlePath
        XCTAssertTrue(UpdateModel.canInstall(bundlePath: path, scriptOwner: 0, helperOwner: 0))
        XCTAssertFalse(UpdateModel.canInstall(bundlePath: path, scriptOwner: 501, helperOwner: 0))
        XCTAssertFalse(UpdateModel.canInstall(bundlePath: path, scriptOwner: 0, helperOwner: nil))
        XCTAssertFalse(
            UpdateModel.canInstall(
                bundlePath: "/Users/someone\(path)", scriptOwner: 0, helperOwner: 0))

        let found = check(nil)
        XCTAssertTrue(UpdateModel.offersInstall(found, canInstall: true))
        XCTAssertFalse(UpdateModel.offersInstall(found, canInstall: false))
        XCTAssertFalse(
            UpdateModel.offersInstall(UpdateCheck(updateAvailable: false), canInstall: true))
        XCTAssertFalse(
            UpdateModel.offersInstall(
                UpdateCheck(updateAvailable: true, updateError: "簽章不符"), canInstall: true))
    }

    func testReadsTheAutomaticChoice() throws {
        XCTAssertEqual(AutoUpdate.allCases.map(\.label), ["關閉（預設）", "通知", "自動下載"])
        XCTAssertNil(try UpdateModel.parseAuto(#"{"ok":true,"auto":null}"#))
        for choice in AutoUpdate.allCases {
            XCTAssertEqual(
                try UpdateModel.parseAuto(#"{"ok":true,"auto":"\#(choice.rawValue)"}"#), choice)
        }
        XCTAssertThrowsError(try UpdateModel.parseAuto(#"{"ok":true,"auto":"install"}"#))
        XCTAssertThrowsError(try UpdateModel.parseAuto(#"{"ok":true}"#))
        XCTAssertThrowsError(try UpdateModel.parseAuto(#"{"ok":false,"error":"無法讀取"}"#)) { error in
            XCTAssertEqual(error.localizedDescription, "無法讀取")
        }
    }

    func testReadsWhatABackgroundUpdateAnnounces() throws {
        let updates = """
            "updates":{"ok":true,"update_available":true,"version":"0.1.0-beta.13",\
            "update_error":null,"plugins":[],"plugins_error":null}
            """
        let found = try UpdateModel.parseBackground(
            #"{"ok":true,"checked":true,"announce":true,\#(updates)}"#)
        XCTAssertEqual(found?.version, "0.1.0-beta.13")
        XCTAssertNil(
            try UpdateModel.parseBackground(
                #"{"ok":true,"checked":true,"announce":false,\#(updates)}"#))
        XCTAssertNil(try UpdateModel.parseBackground(#"{"ok":true,"checked":false}"#))
        XCTAssertThrowsError(
            try UpdateModel.parseBackground(#"{"ok":true,"checked":true,"announce":true}"#))
    }

    func testTheNoticeNamesWhatIsNew() {
        let plugins = [
            PluginUpdate(id: "sync", name: "設定同步", version: "2"),
            PluginUpdate(id: "dev-terms", name: "開發者縮寫", version: "2"),
        ]
        let pluginLine = "外掛有新版：設定同步、開發者縮寫"
        let release = UpdateCheck(updateAvailable: true, version: "0.1.0-beta.13")
        XCTAssertEqual(
            UpdateModel.notice(release),
            UpdateNotice(title: "有新版 0.1.0-beta.13", body: "按這裡開啟設定"))
        XCTAssertEqual(
            UpdateModel.notice(UpdateCheck(updateAvailable: false, plugins: plugins)),
            UpdateNotice(title: pluginLine, body: "按這裡開啟設定"))
        XCTAssertEqual(
            UpdateModel.notice(
                UpdateCheck(updateAvailable: true, version: "0.1.0-beta.13", plugins: plugins)),
            UpdateNotice(title: "有新版 0.1.0-beta.13", body: pluginLine))
        XCTAssertEqual(
            UpdateModel.notice(
                UpdateCheck(updateAvailable: true, updateError: "無法連線", plugins: plugins)),
            UpdateNotice(title: pluginLine, body: "按這裡開啟設定"))
        XCTAssertEqual(
            UpdateModel.notice(
                UpdateCheck(
                    updateAvailable: true, version: "0.1.0-beta.13", plugins: plugins,
                    pluginsError: "無法連線")),
            UpdateNotice(title: "有新版 0.1.0-beta.13", body: "按這裡開啟設定"))
        XCTAssertNil(UpdateModel.notice(UpdateCheck(updateAvailable: false)))
        XCTAssertNil(
            UpdateModel.notice(UpdateCheck(updateAvailable: false, pluginsError: "無法連線")))
    }
}
