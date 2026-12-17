import SettingsModel
import XCTest

final class CatalogModelTests: XCTestCase {
    func testParsesCatalogInstallAndInspectJson() throws {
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
        XCTAssertEqual(catalog.target, "macos-arm64")
        XCTAssertEqual(catalog.updated, "2026-12-17")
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

    func testThrowsServerErrorOnFailureEnvelope() {
        let errorJson = #"{"ok":false,"error":"SHA-256 驗證失敗"}"#
        XCTAssertThrowsError(try CatalogModel.parseCatalog(errorJson)) { error in
            XCTAssertEqual(error.localizedDescription, "SHA-256 驗證失敗")
        }
    }

    func testFormatsLabelsAndConfirmationMessages() {
        XCTAssertEqual(CatalogModel.trustLabel("official"), "官方")
        XCTAssertEqual(CatalogModel.trustLabel("verified"), "已驗證社群")
        XCTAssertEqual(CatalogModel.trustLabel("unknown"), "第三方")
        XCTAssertEqual(CatalogModel.kindLabel("program"), "程式外掛")
        XCTAssertEqual(CatalogModel.kindLabel("data"), "資料包")
        XCTAssertEqual(CatalogModel.formatBytes(512), "512 B")
        XCTAssertEqual(CatalogModel.formatBytes(2048), "2.0 KB")
        XCTAssertEqual(CatalogModel.formatBytes(2 * 1024 * 1024), "2.00 MB")

        let verifiedProgram = CatalogPlugin(
            id: "community-tool",
            name: "Community Tool",
            version: "1.0.0",
            kind: "program",
            trust: "verified",
            license: "MIT",
            supported: true,
            installed: false,
            updateAvailable: false,
            sha256: "aaaa"
        )
        let msg = CatalogModel.confirmCatalogInstallMessage(verifiedProgram, officialCatalog: true)
        XCTAssertTrue(msg.contains("已驗證社群程式外掛"))

        let nonOfficialMsg = CatalogModel.confirmCatalogInstallMessage(
            verifiedProgram, officialCatalog: false)
        XCTAssertTrue(nonOfficialMsg.contains("非官方目錄"))

        let thirdParty = InspectedSource(
            id: "ext",
            name: "Ext",
            version: "1.0.0",
            kind: "program",
            trust: "third-party",
            license: "MIT",
            archiveUrl: "https://example.test/ext.zip",
            sha256: "deadbeef",
            installed: true,
            installedVersion: "0.9.0"
        )
        let thirdPartyMsg = CatalogModel.confirmThirdPartyMessage(thirdParty)
        XCTAssertTrue(thirdPartyMsg.contains("覆蓋安裝"))
        XCTAssertTrue(thirdPartyMsg.contains("高風險提醒"))
        XCTAssertTrue(thirdPartyMsg.contains("不代表發布者可信"))
        XCTAssertFalse(thirdPartyMsg.contains("已驗證 SHA-256"))
    }
}
