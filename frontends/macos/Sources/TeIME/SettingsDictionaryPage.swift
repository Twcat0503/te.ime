import SettingsModel
import SwiftUI

struct SettingsDictionaryPage: SettingsRows {
    @ObservedObject var store: SettingsStore
    let confirm: (SettingsView.Confirmation) -> Void

    var body: some View {
        Form {
            ProblemsSection(store: store)
            Section {
                toggle("記住選過的詞", SettingKey.learning)
                toggle("記住英文詞", SettingKey.englishLearning)
                button("清除記住的詞…") { confirm(.forget) }
            } header: {
                Text(verbatim: "記住的詞")
            }
            Section {
                LabeledContent {
                    button("開啟自訂詞檔") { store.openCustomWords(english: false) }
                } label: {
                    Text(verbatim: "自訂詞")
                }
                LabeledContent {
                    button("開啟自訂英文詞檔") { store.openCustomWords(english: true) }
                } label: {
                    Text(verbatim: "自訂英文詞")
                }
                if !store.wordsProblems.isEmpty {
                    Text(verbatim: store.wordsProblems)
                        .fixedSize(horizontal: false, vertical: true)
                        .textSelection(.enabled)
                }
            } header: {
                Text(verbatim: "自訂詞")
            }
            Section {
                toggle("自動判斷英文", SettingKey.smartEnglish)
                picker("單一聲母加 Space", SettingKey.bareInitial, SettingsChoices.bareInitials)
                toggle("中英之間加空白", SettingKey.autoSpace)
            } header: {
                Text(verbatim: "智慧判斷")
            }
            Section {
                toggle("按 ↓ 列候選", SettingKey.englishCandidates)
                toggle("顯示補全", SettingKey.englishAutocomplete)
                toggle("自動跳出候選", SettingKey.englishPopupAuto)
                picker("最少字母數", SettingKey.englishMinChars, SettingsChoices.englishMinChars)
                picker("候選大小寫", SettingKey.englishCaseVariants, SettingsChoices.englishCaseVariants)
                picker(
                    "選字後加空白", SettingKey.englishSelectAppendSpace,
                    SettingsChoices.englishSelectAppendSpaces)
                toggle("英文模式也組字", SettingKey.englishInEnglishMode)
            } header: {
                Text(verbatim: "英文候選")
            }
        }
        .formStyle(.grouped)
    }
}
