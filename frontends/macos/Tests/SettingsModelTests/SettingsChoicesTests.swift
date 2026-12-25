import SettingsModel
import XCTest

final class SettingsChoicesTests: XCTestCase {
    func testFixedListsOfferEveryValueOnce() {
        let lists = [
            SettingsChoices.shiftToggles, SettingsChoices.capsLock, SettingsChoices.modeScopes,
            SettingsChoices.defaultModes, SettingsChoices.modeSwitchCompositions,
            SettingsChoices.candidateAnchors, SettingsChoices.cursorsAfterChoose,
            SettingsChoices.codeModeEntries, SettingsChoices.codeAppRuleActions,
            SettingsChoices.bareInitials, SettingsChoices.englishMinChars,
            SettingsChoices.englishCaseVariants, SettingsChoices.englishSelectAppendSpaces,
        ]
        for list in lists {
            XCTAssertEqual(Set(list.map(\.value)).count, list.count)
            XCTAssertEqual(Set(list.map(\.label)).count, list.count)
        }
        XCTAssertEqual(SettingsChoices.shiftToggles.map(\.value), ["both", "left", "right", "off"])
        XCTAssertEqual(SettingsChoices.capsLock.first?.value, "lower")
        XCTAssertEqual(SettingsChoices.modeSwitchCompositions.first?.value, "keep")
        XCTAssertEqual(SettingsChoices.candidateAnchors.first?.value, "auto")
        XCTAssertEqual(SettingsChoices.cursorsAfterChoose.first?.value, "stay")
    }

    func testTheLastPageIsRestored() {
        for page in SettingsPage.allCases {
            XCTAssertEqual(SettingsPage(restoring: page.rawValue), page)
        }
        XCTAssertEqual(SettingsPage(restoring: nil), .general)
        XCTAssertEqual(SettingsPage(restoring: "gone"), .general)
    }

    func testEveryPageHasItsOwnSymbol() {
        let symbols = SettingsPage.allCases.map(\.symbol)
        XCTAssertFalse(symbols.contains(""))
        XCTAssertEqual(Set(symbols).count, symbols.count)
    }

    func testTheWindowIsAsHighAsThePageWithinLimits() {
        let height = { (page: CGFloat, preferred: CGFloat, available: CGFloat) in
            SettingsWindowLayout.contentHeight(page: page, preferred: preferred, available: available)
        }
        let tall: CGFloat = 2000
        XCTAssertEqual(height(300, 0, 1000), 300)
        XCTAssertEqual(height(300, 800, 1000), 300)
        XCTAssertEqual(height(tall, 0, 1000), SettingsWindowLayout.defaultHeight)
        XCTAssertEqual(height(tall, 800, 1000), 800)
        XCTAssertEqual(height(tall, 800, 500), 500)
        XCTAssertEqual(height(tall, 0, 500), 500)
        XCTAssertEqual(height(tall, 100, 1000), SettingsWindowLayout.minimumHeight)
    }

    func testResizingOnALowPageKeepsTheHeightOfTheOthers() {
        func remembered(_ height: CGFloat, page: CGFloat, preferred: CGFloat = 0) -> CGFloat {
            SettingsWindowLayout.preferredHeight(resizedTo: height, page: page, preferred: preferred)
        }
        XCTAssertEqual(remembered(500, page: 900), 500)
        XCTAssertEqual(remembered(500, page: 900, preferred: 800), 500)
        XCTAssertEqual(remembered(900, page: 900, preferred: 800), 900)
        XCTAssertEqual(remembered(700, page: 700, preferred: 800), 800)
        XCTAssertEqual(remembered(250, page: 250), SettingsWindowLayout.defaultHeight)
        XCTAssertEqual(remembered(240, page: 250, preferred: 800), 800)
    }

    func testGuideURL() {
        XCTAssertEqual(
            SettingsText.guideURL.absoluteString,
            "https://github.com/Twcat0503/te.ime/blob/main/docs/settings.md")
    }

    func testKeyRowTexts() {
        XCTAssertEqual(SettingsText.removeKey("⌃G"), "移除「⌃G」")
        XCTAssertEqual(SettingsText.addKey("單按左 Shift"), "加入「單按左 Shift」")
        XCTAssertEqual(SettingsText.recordName("送出"), "錄製「送出」")
        XCTAssertEqual(SettingsText.cancelRecordingName("送出"), "取消錄製「送出」")
        XCTAssertEqual(SettingsText.moreName("送出"), "「送出」的其他操作")
        XCTAssertEqual(SettingsText.restoreName("送出"), "還原「送出」")
    }

    func testEntriesAreNamedAsOnTheOtherPlatforms() {
        XCTAssertEqual(SettingsChoices.shiftToggles.map(\.label), ["左右皆可", "左 Shift", "右 Shift", "關閉"])
        XCTAssertEqual(SettingsChoices.capsLock.map(\.label), ["打英文", "鎖定大寫"])
        XCTAssertEqual(SettingsChoices.modeScopes.map(\.label), ["所有 App 共用", "每個 App 分開"])
        XCTAssertEqual(SettingsChoices.modeSwitchCompositions.map(\.label), ["保留（預設）", "送出", "清除"])
        XCTAssertEqual(SettingsChoices.candidateAnchors.map(\.label), ["自動（預設）", "游標之後", "游標之前"])
        XCTAssertEqual(SettingsChoices.cursorsAfterChoose.map(\.label), ["不動（預設）", "移到詞後"])
        XCTAssertEqual(SettingsChoices.codeModeEntries.map(\.label), ["智慧注音", "英文（離開後還原）"])
        XCTAssertEqual(SettingsChoices.codeAppRuleActions.map(\.label), ["預設", "智慧注音", "英文", "排除"])
        XCTAssertEqual(SettingsChoices.bareInitials.map(\.label), ["英文（預設）", "注音符號"])
        XCTAssertEqual(SettingsChoices.englishMinChars.map(\.label), ["1", "2（預設）", "3", "4", "5"])
        XCTAssertEqual(
            SettingsChoices.englishCaseVariants.map(\.label), ["詞表寫法（預設）", "全部列出", "照輸入"])
        XCTAssertEqual(
            SettingsChoices.englishSelectAppendSpaces.map(\.label), ["不加（預設）", "接英文時才加", "一律加"])
    }

    func testTimeoutsMarkTheDefaultAndPutNoLimitLast() {
        let choices = SettingsChoices.shiftTapTimeouts(current: "250")
        XCTAssertEqual(choices.map(\.value), ["150", "250", "400", "600", "0"])
        XCTAssertEqual(choices[0].label, "150 毫秒")
        XCTAssertEqual(choices[1].label, "250 毫秒（預設）")
        XCTAssertEqual(choices.last?.label, "不限")
    }

    func testAValueTypedIntoTheFileIsListedInOrder() {
        let timeouts = SettingsChoices.shiftTapTimeouts(current: "333")
        XCTAssertEqual(timeouts.map(\.value), ["150", "250", "333", "400", "600", "0"])
        XCTAssertEqual(timeouts[2].label, "333 毫秒")
        let scales = SettingsChoices.fontScales(current: "300")
        XCTAssertEqual(scales.last, Choice("300", "300%"))
        XCTAssertEqual(scales.first { $0.value == "100" }?.label, "100%（預設）")
        XCTAssertEqual(SettingsChoices.fontScales(current: "").count, 7)
        XCTAssertEqual(SettingsChoices.fontScales(current: "big").count, 7)
    }

    func testToggleKeysStartWithNoneAndKeepATypedKey() {
        let label = { (keys: String) in "<\(keys)>" }
        let presets = SettingsChoices.punctuationToggleKeys(current: "", label: label)
        XCTAssertEqual(presets.map(\.value), ["", "ctrl+.", "ctrl+shift+.", "ctrl+shift+,", "alt+shift+h", "shift+space"])
        XCTAssertEqual(presets.first?.label, "無（預設）")
        XCTAssertEqual(presets[2].label, "<ctrl+shift+.>")
        let typed = SettingsChoices.punctuationToggleKeys(current: "alt+super+p", label: label)
        XCTAssertEqual(typed.last, Choice("alt+super+p", "<alt+super+p>"))
        XCTAssertEqual(SettingsChoices.punctuationToggleKeys(current: "ctrl+.", label: label).count, 6)
    }

    func testZhuyinLayoutsListBuiltInAndCustomAndKeepUnknownCurrent() {
        let builtIn = [Choice("standard", "標準"), Choice("eten41", "倚天 41 鍵")]
        let choices = SettingsChoices.zhuyinLayouts(builtIn: builtIn, custom: ["my-layout"], current: "custom:my-layout")
        XCTAssertEqual(
            choices,
            [
                Choice("standard", "標準"),
                Choice("eten41", "倚天 41 鍵"),
                Choice("custom:my-layout", "自訂：my-layout"),
            ]
        )
        let missing = SettingsChoices.zhuyinLayouts(builtIn: builtIn, custom: [], current: "custom:gone")
        XCTAssertEqual(missing.last, Choice("custom:gone", "自訂：gone"))
    }

    func testSelectKeysAreSpacedAndKeepTypedKeys() {
        let presets = SettingsChoices.selectKeys(current: "123456789")
        XCTAssertEqual(presets.map(\.value), ["123456789", "asdfghjkl"])
        XCTAssertEqual(presets.first?.label, "1 2 3 4 5 6 7 8 9（預設）")
        XCTAssertEqual(presets.last?.label, "a s d f g h j k l")
        let typed = SettingsChoices.selectKeys(current: "qwer")
        XCTAssertEqual(typed.last, Choice("qwer", "q w e r"))
        XCTAssertEqual(SettingsChoices.selectKeys(current: "").count, 2)
    }

    func testEveryKeyIsListedOnce() {
        XCTAssertEqual(Set(SettingKey.all).count, SettingKey.all.count)
        XCTAssertTrue(SettingKey.all.contains(SettingKey.learning))
        XCTAssertTrue(SettingKey.all.contains(SettingKey.englishLearning))
        XCTAssertTrue(SettingKey.all.contains(SettingKey.smartEnglish))
        XCTAssertTrue(SettingKey.all.contains(SettingKey.bareInitial))
        XCTAssertTrue(SettingKey.all.contains(SettingKey.englishCandidates))
        XCTAssertTrue(SettingKey.all.contains(SettingKey.englishAutocomplete))
        XCTAssertTrue(SettingKey.all.contains(SettingKey.englishPopupAuto))
        XCTAssertTrue(SettingKey.all.contains(SettingKey.englishMinChars))
        XCTAssertTrue(SettingKey.all.contains(SettingKey.englishCaseVariants))
        XCTAssertTrue(SettingKey.all.contains(SettingKey.englishSelectAppendSpace))
        XCTAssertTrue(SettingKey.all.contains(SettingKey.englishInEnglishMode))
        XCTAssertTrue(SettingKey.all.contains(SettingKey.cursorAfterChoose))
        XCTAssertTrue(SettingKey.all.contains(SettingKey.zhuyinLayout))
        XCTAssertTrue(SettingKey.all.contains(SettingKey.punctuationPreset))
        XCTAssertTrue(SettingKey.all.contains(SettingKey.codeModeAutoIde))
        XCTAssertTrue(SettingKey.all.contains(SettingKey.codeModeEntry))
        XCTAssertTrue(SettingKey.all.contains(SettingKey.codeVimMode))
        XCTAssertTrue(SettingKey.all.contains(SettingKey.codeModeApps))
        XCTAssertTrue(SettingKey.all.contains(SettingKey.codeModeExcludeApps))
        XCTAssertEqual(
            SettingsChoices.appendingApp("com.example.App", to: "org.foo, COM.EXAMPLE.APP"),
            "org.foo, COM.EXAMPLE.APP")
        XCTAssertEqual(
            SettingsChoices.appendingApp("dev.zed.Zed", to: "com.microsoft.VSCode"),
            "com.microsoft.VSCode, dev.zed.Zed")
    }

    func testPagesFollowTheSectionsOfAnExport() {
        XCTAssertEqual(
            SettingsPage.allCases.map(\.rawValue), ["general", "keys", "punctuation", "dictionary", "plugins"])
        XCTAssertEqual(SettingsPage.keys.label, "按鍵")
        XCTAssertEqual(SettingsPage.allCases.map(\.label), ["一般", "按鍵", "標點", "詞庫與英文", "外掛"])
    }

    func testFindingsNameTheirLevel() {
        XCTAssertEqual(
            SettingsText.finding(level: 1, keyLabel: "↩", description: "「送出」也用這個鍵"),
            "衝突　↩：「送出」也用這個鍵")
        XCTAssertEqual(
            SettingsText.finding(level: 0, keyLabel: nil, description: "至少要有一個按鍵，已用預設"),
            "不能用　至少要有一個按鍵，已用預設")
        XCTAssertEqual(SettingsText.finding(level: 9, keyLabel: nil, description: "x"), "注意　x")
    }

    func testProblemsAreListedByLine() {
        XCTAssertEqual(SettingsText.problem(line: 2, key: "foo", description: "不認得的設定"), "第 2 行 foo：不認得的設定")
        XCTAssertEqual(SettingsText.problem(line: 3, key: "", description: "沒有「=」"), "第 3 行：沒有「=」")
        XCTAssertEqual(SettingsText.problem(line: 0, key: "", description: "讀不到設定檔，全部用預設值"), "讀不到設定檔，全部用預設值")
        let many = (1...17).map { "第 \($0) 行" }
        let detail = SettingsText.problemsDetail(many).split(separator: "\n")
        XCTAssertEqual(detail.count, 16)
        XCTAssertEqual(detail.last, "還有 2 處")
        XCTAssertEqual(SettingsText.problemsDetail(["a", "b"]), "a\nb")
        XCTAssertEqual(SettingsText.problemsSummary(count: 2), "設定檔有 2 處無效")
    }

    func testMarkNames() {
        let marks = ["，", "。", "、", "；", "：", "？", "！", "「", "」", "『", "』", "（", "）", "～"]
        let names = [
            "逗號", "句號", "頓號", "分號", "冒號", "問號", "驚嘆號",
            "左引號", "右引號", "左雙引號", "右雙引號", "左括號", "右括號", "波浪號",
        ]
        XCTAssertEqual(marks.map(SettingsText.markName), names)
        XCTAssertEqual(Set(names).count, marks.count)
        XCTAssertEqual(SettingsText.markName("……"), "……")
    }

    func testOnlyWebAddressesAreOpened() {
        for address in ["https://example.com/plugin", "http://example.com"] {
            XCTAssertEqual(SettingsText.webURL(address)?.absoluteString, address)
        }
        for address in ["https:///path", "example.com", "javascript:alert(1)", "file:///etc/hosts", ""] {
            XCTAssertNil(SettingsText.webURL(address), address)
        }
    }

    func testCodeAppCount() {
        XCTAssertEqual(SettingsText.codeAppCount(0), "無")
        XCTAssertEqual(SettingsText.codeAppCount(1), "1 個")
        XCTAssertEqual(SettingsText.codeAppCount(12), "12 個")
    }

    func testSpokenNames() {
        XCTAssertEqual(SettingsText.pluginAction("移除", "範例"), "移除「範例」")
        XCTAssertEqual(SettingsText.spokenKeys("無"), "無")
        XCTAssertEqual(SettingsText.spokenKeys("單按 Shift"), "單按 Shift")
        XCTAssertEqual(SettingsText.spokenKeys("⌃⇧↩、F2"), "Control Shift Return、F2")
        XCTAssertEqual(SettingsText.spokenKeys("⌃A、⇧Space、↓"), "Control A、Shift Space、向下鍵")
    }

    func testPluginMetadataAndConfirmations() {
        XCTAssertEqual(
            SettingsText.pluginMeta(license: "Apache-2.0", author: "維護者"),
            "Apache-2.0・維護者")
        XCTAssertEqual(SettingsText.pluginMeta(license: "CC0-1.0", author: nil), "CC0-1.0")
        XCTAssertEqual(SettingsText.pluginMeta(license: "", author: "維護者"), "維護者")
        XCTAssertEqual(SettingsText.pluginMeta(license: "", author: ""), "")
        XCTAssertEqual(SettingsText.pluginKindLabel(isProgram: true), "程式")
        XCTAssertEqual(SettingsText.pluginKindLabel(isProgram: false), "資料包")

        XCTAssertEqual(
            SettingsText.pluginInstallDetail(isProgram: true, license: "Apache-2.0"),
            "程式・Apache-2.0\n這是程式外掛，會以你的權限執行。")
        XCTAssertEqual(
            SettingsText.pluginInstallDetail(isProgram: false, license: "CC0-1.0"),
            "資料包・CC0-1.0")
        XCTAssertEqual(SettingsText.pluginRemoveDetail, "會刪除外掛檔案。")
    }
}
