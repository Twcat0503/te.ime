import SettingsModel
import XCTest

final class SettingsChoicesTests: XCTestCase {
    func testFixedListsOfferEveryValueOnce() {
        let lists = [
            SettingsChoices.shiftToggles, SettingsChoices.capsLock, SettingsChoices.modeScopes,
            SettingsChoices.defaultModes,
        ]
        for list in lists {
            XCTAssertEqual(Set(list.map(\.value)).count, list.count)
            XCTAssertEqual(Set(list.map(\.label)).count, list.count)
        }
        XCTAssertEqual(SettingsChoices.shiftToggles.map(\.value), ["both", "left", "right", "off"])
        XCTAssertEqual(SettingsChoices.capsLock.first?.value, "lower")
    }

    func testTimeoutsMarkTheDefaultAndPutNoLimitLast() {
        let choices = SettingsChoices.shiftTapTimeouts(current: "250")
        XCTAssertEqual(choices.map(\.value), ["150", "250", "400", "600", "0"])
        XCTAssertEqual(choices[1].label, "250 毫秒（預設）")
        XCTAssertEqual(choices.last?.label, "不限時間")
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
        let presets = SettingsChoices.punctuationToggleKeys(current: "")
        XCTAssertEqual(presets.map(\.value), ["", "ctrl+.", "ctrl+shift+.", "ctrl+shift+,", "shift+space"])
        XCTAssertEqual(presets.first?.label, "不使用（預設）")
        XCTAssertEqual(presets[2].label, "Control＋Shift＋.")
        XCTAssertEqual(presets.last?.label, "Shift＋Space")
        let typed = SettingsChoices.punctuationToggleKeys(current: "alt+super+p")
        XCTAssertEqual(typed.last, Choice("alt+super+p", "Option＋Command＋P"))
        XCTAssertEqual(SettingsChoices.punctuationToggleKeys(current: "ctrl+.").count, 5)
    }

    func testEveryKeyIsListedOnce() {
        XCTAssertEqual(Set(SettingKey.all).count, SettingKey.all.count)
        XCTAssertTrue(SettingKey.all.contains(SettingKey.learning))
    }
}
