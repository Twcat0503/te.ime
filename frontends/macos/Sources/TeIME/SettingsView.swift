import SettingsModel
import SwiftUI

/// The rows of the Windows settings window (docs/adr/0023-user-settings.md), in a grouped form
/// like System Settings. Texts are verbatim, not Markdown, as some hold `[` `]`.
struct SettingsView: View {
    @ObservedObject var store: SettingsStore
    @State private var confirmingForget = false

    var body: some View {
        Form {
            Section {
                picker("單按 Shift 切換中英", SettingKey.shiftToggle, SettingsChoices.shiftToggles)
                picker(
                    "單按要在多久內放開", SettingKey.shiftTapTimeout,
                    SettingsChoices.shiftTapTimeouts(current: value(SettingKey.shiftTapTimeout)))
                picker("Caps Lock", SettingKey.capsLock, SettingsChoices.capsLock)
            } header: {
                Text(verbatim: "中英切換")
            }
            Section {
                picker("中英模式", SettingKey.modeScope, SettingsChoices.modeScopes)
                picker("開始時的模式", SettingKey.defaultMode, SettingsChoices.defaultModes)
            } header: {
                Text(verbatim: "模式")
            }
            Section {
                toggle("智慧注音模式用 Shift＋符號鍵與 ' [ ] 打全形中文標點", SettingKey.chinesePunctuation)
                VStack(alignment: .leading, spacing: 8) {
                    Text(verbatim: "打全形標點時，勾選的符號打全形，沒勾的打半形。半形是按鍵本身的字元，只有 Shift＋, . ' 是 , . ;")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                    LazyVGrid(
                        columns: Array(repeating: GridItem(.flexible(), alignment: .leading), count: 7),
                        alignment: .leading, spacing: 6
                    ) {
                        ForEach(store.marks) { mark in
                            Toggle(isOn: store.mark(mark.key)) {
                                Text(verbatim: mark.fullWidth)
                            }
                            .toggleStyle(.checkbox)
                            .help(mark.typed)
                        }
                    }
                }
                picker(
                    "切換全形／半形標點的快捷鍵", SettingKey.punctuationToggleKey,
                    SettingsChoices.punctuationToggleKeys(current: value(SettingKey.punctuationToggleKey)))
                toggle("用 Control＋, . ' ; / 與 Control＋Shift＋1 打「，。、；？！」", SettingKey.ctrlPunctuation)
            } header: {
                Text(verbatim: "標點")
            }
            Section {
                toggle("記住在候選窗選過的詞，下次優先使用", SettingKey.learning)
                Button {
                    confirmingForget = true
                } label: {
                    Text(verbatim: "清除記住的詞…")
                }
            } header: {
                Text(verbatim: "詞庫")
            }
            Section {
                picker(
                    "提示框與候選窗的字級", SettingKey.fontScale,
                    SettingsChoices.fontScales(current: value(SettingKey.fontScale)))
            } header: {
                Text(verbatim: "外觀")
            }
            Section {
                if store.plugins.isEmpty {
                    Text(verbatim: "還沒有安裝外掛。把外掛資料夾放進外掛資料夾後，重新打開這個視窗。")
                        .foregroundStyle(.secondary)
                }
                ForEach(store.plugins) { plugin in
                    Toggle(isOn: store.plugin(plugin.id)) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(verbatim: plugin.title)
                            if let problem = plugin.problem {
                                Text(verbatim: problem).font(.caption).foregroundStyle(.secondary)
                            }
                        }
                    }
                    .disabled(plugin.problem != nil)
                }
                Button {
                    store.openPluginsFolder()
                } label: {
                    Text(verbatim: "打開外掛資料夾")
                }
            } header: {
                Text(verbatim: "外掛")
            }
            Section {
                Text(verbatim: "改了之後，切換到其他視窗再切回來就會生效。")
                    .foregroundStyle(.secondary)
                Button {
                    store.openSettingsFile()
                } label: {
                    Text(verbatim: "用「文字編輯」打開設定檔")
                }
            }
        }
        .formStyle(.grouped)
        .frame(minWidth: 480, idealWidth: 560, minHeight: 360, idealHeight: 680)
        .confirmationDialog(
            Text(verbatim: "要清除 te.ime 記住的所有詞嗎？"), isPresented: $confirmingForget,
            titleVisibility: .visible
        ) {
            Button(role: .destructive) {
                store.forgetLearned()
            } label: {
                Text(verbatim: "清除")
            }
            Button(role: .cancel) {
            } label: {
                Text(verbatim: "取消")
            }
        } message: {
            Text(verbatim: "自訂詞（user-phrases.txt）與設定都不會變。清除後無法復原；有使用同步外掛時，其他裝置下次同步也會清除。")
        }
        .alert(
            Text(verbatim: store.message?.title ?? ""), isPresented: messageShown,
            presenting: store.message
        ) { _ in
            Button {
            } label: {
                Text(verbatim: "好")
            }
        } message: { message in
            Text(verbatim: message.detail)
        }
    }

    private var messageShown: Binding<Bool> {
        Binding(get: { store.message != nil }, set: { if !$0 { store.message = nil } })
    }

    private func value(_ key: String) -> String {
        store.values[key] ?? ""
    }

    private func picker(_ title: String, _ key: String, _ choices: [Choice]) -> some View {
        Picker(selection: store.text(key)) {
            ForEach(choices, id: \.value) { choice in
                Text(verbatim: choice.label).tag(choice.value)
            }
        } label: {
            Text(verbatim: title)
        }
    }

    private func toggle(_ title: String, _ key: String) -> some View {
        Toggle(isOn: store.flag(key)) {
            Text(verbatim: title)
        }
    }
}
