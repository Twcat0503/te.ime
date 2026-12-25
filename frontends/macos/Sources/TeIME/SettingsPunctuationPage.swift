import SettingsModel
import SwiftUI

struct SettingsPunctuationPage: SettingsRows {
    @ObservedObject var store: SettingsStore

    var body: some View {
        Form {
            ProblemsSection(store: store)
            Section {
                picker("標點風格", SettingKey.punctuationPreset, store.punctuationPresets)
                toggle("全形標點", SettingKey.chinesePunctuation)
                LazyVGrid(
                    columns: Array(repeating: GridItem(.flexible(), alignment: .leading), count: 7),
                    alignment: .leading, spacing: 6
                ) {
                    ForEach(store.marks) { mark in
                        Toggle(isOn: store.mark(mark.key)) {
                            Text(verbatim: mark.fullWidth)
                                .font(.system(size: 20))
                                .frame(minWidth: 24, minHeight: 24)
                                .contentShape(Rectangle())
                        }
                        .toggleStyle(.checkbox)
                        .accessibilityLabel(Text(verbatim: SettingsText.markName(mark.fullWidth)))
                        .help(mark.typed)
                    }
                }
                picker(
                    "全形／半形切換鍵", SettingKey.punctuationToggleKey,
                    SettingsChoices.punctuationToggleKeys(
                        current: value(SettingKey.punctuationToggleKey), label: store.keyLabel))
                toggle("Control＋符號鍵打全形標點", SettingKey.ctrlPunctuation)
            }
        }
        .formStyle(.grouped)
    }
}
