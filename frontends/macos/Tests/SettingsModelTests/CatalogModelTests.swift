import SettingsModel
import XCTest

final class CatalogModelTests: XCTestCase {
    func testParsesCatalogInstallAndInspectJson() throws {
        // te-plugin also reports the target platform, the date and the version it installed;
        // the window shows none of them.
        let catalogJson = """
        {"ok":true,"official":true,"catalog_url":"https://example.test/catalog.ini",\
        "target":"macos-arm64","updated":"2026-12-17","plugins":[\
        {"id":"te-sync","name":"Cross-Device Sync","version":"0.1.0-beta.6","kind":"program",\
        "trust":"official","license":"Apache-2.0","supported":true,"installed":false,\
        "update_available":false,"sha256":"abcd","size":2048},\
        {"id":"example-pack","name":"Example Pack","version":"1.2.0","kind":"data",\
        "trust":"verified","license":"CC0-1.0","supported":true,"installed":true,\
        "update_available":true,"installed_version":"1.0.0","sha256":"ef01","size":512,\
        "description":"Sample phrases","homepage":"https://example.test"}]}
        """

        let catalog = try CatalogModel.parseCatalog(catalogJson)
        XCTAssertTrue(catalog.official)
        XCTAssertEqual(catalog.catalogUrl, "https://example.test/catalog.ini")
        XCTAssertEqual(catalog.plugins.count, 2)
        XCTAssertEqual(catalog.plugins[0].id, "te-sync")
        XCTAssertEqual(catalog.plugins[0].size, 2048)
        XCTAssertTrue(catalog.plugins[1].updateAvailable)
        XCTAssertEqual(catalog.plugins[1].installedVersion, "1.0.0")

        let installJson = """
        {"ok":true,"id":"te-sync","name":"Cross-Device Sync","version":"0.1.0-beta.6",\
        "kind":"program","trust":"official","license":"Apache-2.0"}
        """
        let install = try CatalogModel.parseInstall(installJson)
        XCTAssertEqual(install.id, "te-sync")
        XCTAssertEqual(install.name, "Cross-Device Sync")
        XCTAssertEqual(install.trust, "official")

        let inspectJson = """
        {"ok":true,"id":"custom-pack","name":"Custom Pack","version":"0.2.0","kind":"data",\
        "trust":"third-party","license":"MIT","archive_url":"https://example.test/a.zip",\
        "sha256":"0123456789abcdef","installed":true,"installed_version":"0.1.0"}
        """
        let inspected = try CatalogModel.parseInspectedSource(inspectJson)
        XCTAssertEqual(inspected.archiveUrl, "https://example.test/a.zip")
        XCTAssertTrue(inspected.installed)
        XCTAssertEqual(inspected.installedVersion, "0.1.0")
    }

    func testShowsTheErrorOfTheHelperAsItIs() {
        let errorJson = #"{"ok":false,"error":"SHA-256 不符：預期 a，實際 b"}"#
        XCTAssertThrowsError(try CatalogModel.parseCatalog(errorJson)) { error in
            XCTAssertEqual(error.localizedDescription, "SHA-256 不符：預期 a，實際 b")
        }
    }

    func testNamesOneMessageForEveryOutputItCannotRead() {
        func message(_ text: String) -> String? {
            do {
                _ = try CatalogModel.parseCatalog(text)
                return nil
            } catch {
                return error.localizedDescription
            }
        }
        XCTAssertEqual(message(#"{"ok":false}"#), "te-plugin 執行失敗")
        XCTAssertEqual(message(#"{"ok":false,"error":""}"#), "te-plugin 執行失敗")
        XCTAssertEqual(message("not json"), "te-plugin 的回應無法解析")
        XCTAssertEqual(message(#"{"ok":true,"official":"yes"}"#), "te-plugin 的回應無法解析")
        XCTAssertEqual(message(#"{"ok":true}"#), "te-plugin 的回應無法解析")
    }

    func testFormatsLabelsAndStatus() {
        XCTAssertEqual(CatalogModel.trustLabel("official"), "官方")
        XCTAssertEqual(CatalogModel.trustLabel("verified"), "已驗證")
        XCTAssertEqual(CatalogModel.trustLabel("unknown"), "第三方")
        XCTAssertEqual(CatalogModel.kindLabel("program"), "程式")
        XCTAssertEqual(CatalogModel.kindLabel("data"), "資料包")
        XCTAssertEqual(CatalogModel.formatBytes(512), "512 B")
        XCTAssertEqual(CatalogModel.formatBytes(2048), "2.0 KB")
        XCTAssertEqual(CatalogModel.formatBytes(2 * 1024 * 1024), "2.00 MB")
        XCTAssertEqual(CatalogModel.formatBytes(nil), "")

        XCTAssertEqual(CatalogModel.statusLine(official: true, count: 3), "官方目錄・3 個外掛")
        XCTAssertEqual(CatalogModel.statusLine(official: false, count: 3), "3 個外掛")
    }

    func testRowMetaListsWhatIsPresent() {
        func plugin(author: String?, size: UInt64?, installedVersion: String?) -> CatalogPlugin {
            CatalogPlugin(
                id: "p", name: "P", version: "1.0.0", kind: "data", trust: "official",
                license: "MIT", author: author, supported: true, installed: installedVersion != nil,
                updateAvailable: false, installedVersion: installedVersion, sha256: "aaaa", size: size)
        }
        XCTAssertEqual(
            CatalogModel.rowMeta(plugin(author: "維護者", size: 2048, installedVersion: "0.9.0")),
            "MIT・維護者・2.0 KB・已安裝 0.9.0")
        XCTAssertEqual(
            CatalogModel.rowMeta(plugin(author: nil, size: nil, installedVersion: nil)), "MIT")
        XCTAssertEqual(
            CatalogModel.rowMeta(plugin(author: "", size: 512, installedVersion: nil)), "MIT・512 B")
    }

    func testNamesTheInstallActionByState() {
        func plugin(installed: Bool, updateAvailable: Bool) -> CatalogPlugin {
            CatalogPlugin(
                id: "p", name: "P", version: "1.0.0", kind: "data", trust: "official",
                license: "MIT", supported: true, installed: installed,
                updateAvailable: updateAvailable, sha256: "aaaa")
        }
        XCTAssertEqual(CatalogModel.installAction(plugin(installed: false, updateAvailable: false)), "安裝")
        XCTAssertEqual(CatalogModel.installAction(plugin(installed: true, updateAvailable: false)), "重新安裝")
        XCTAssertEqual(CatalogModel.installAction(plugin(installed: true, updateAvailable: true)), "更新")

        func source(installed: Bool) -> InspectedSource {
            InspectedSource(
                id: "p", name: "P", version: "1.0.0", kind: "data", trust: "third-party",
                license: "MIT", archiveUrl: "https://example.test/p.zip", sha256: "aaaa",
                installed: installed)
        }
        XCTAssertEqual(CatalogModel.sourceInstallAction(source(installed: false)), "安裝")
        XCTAssertEqual(CatalogModel.sourceInstallAction(source(installed: true)), "覆蓋安裝")
    }

    func testCatalogConfirmationsKeepToTheSafetyLines() {
        func plugin(kind: String, trust: String) -> CatalogPlugin {
            CatalogPlugin(
                id: "p", name: "P", version: "1.0.0", kind: kind, trust: trust,
                license: "MIT", homepage: "https://example.test", description: "Sample",
                supported: true, installed: false, updateAvailable: false, sha256: "aaaa")
        }
        XCTAssertEqual(
            CatalogModel.confirmCatalogInstallMessage(plugin(kind: "data", trust: "official")),
            "資料包・官方・MIT")
        XCTAssertEqual(
            CatalogModel.confirmCatalogInstallMessage(plugin(kind: "program", trust: "verified")),
            "程式・已驗證・MIT\n這是程式外掛，會以你的權限執行。")
        XCTAssertEqual(
            CatalogModel.confirmCatalogInstallMessage(plugin(kind: "data", trust: "third-party")),
            "資料包・第三方・MIT\n未經 te.ime 審核，請確認你信任發布者。")
        XCTAssertEqual(
            CatalogModel.confirmCatalogInstallMessage(plugin(kind: "program", trust: "third-party")),
            "程式・第三方・MIT\n這是程式外掛，會以你的權限執行。\n未經 te.ime 審核，請確認你信任發布者。")
    }

    func testSourceConfirmationShowsTheAddressAndTheHashWithoutVouchingForThem() {
        func source(kind: String) -> InspectedSource {
            InspectedSource(
                id: "ext", name: "Ext", version: "1.0.0", kind: kind, trust: "third-party",
                license: "MIT", archiveUrl: "https://example.test/ext.zip", sha256: "deadbeef",
                installed: true, installedVersion: "0.9.0")
        }
        XCTAssertEqual(
            CatalogModel.confirmThirdPartyMessage(source(kind: "data")),
            "資料包・MIT\nhttps://example.test/ext.zip\nSHA-256：deadbeef\n未經 te.ime 審核，請確認你信任發布者。")
        let program = CatalogModel.confirmThirdPartyMessage(source(kind: "program"))
        XCTAssertEqual(
            program,
            "程式・MIT\nhttps://example.test/ext.zip\nSHA-256：deadbeef\n這是程式外掛，會以你的權限執行。\n未經 te.ime 審核，請確認你信任發布者。")
        XCTAssertFalse(program.contains("已驗證"))
    }
}
