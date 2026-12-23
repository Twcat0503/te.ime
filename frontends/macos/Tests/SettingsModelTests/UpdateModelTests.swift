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
        XCTAssertEqual(UpdateModel.statusLine(found), "有新版 0.1.0-beta.13")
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
        XCTAssertEqual(UpdateModel.statusLine(found), "已是最新版本")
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
        XCTAssertEqual(UpdateModel.statusLine(noUpdate), "無法檢查更新：這個版本還不能檢查更新")
        XCTAssertEqual(UpdateModel.pluginLine(noUpdate), "外掛有新版：設定同步")

        let noPlugins = UpdateCheck(updateAvailable: false, pluginsError: "無法連線")
        XCTAssertEqual(UpdateModel.statusLine(noPlugins), "已是最新版本")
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
}
