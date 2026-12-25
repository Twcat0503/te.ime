import SettingsModel
import SwiftUI

struct SettingsGeneralPage: SettingsRows {
    @ObservedObject var store: SettingsStore
    @ObservedObject var updates: UpdateChecker
    let confirm: (SettingsView.Confirmation) -> Void
    let present: (SettingsView.Sheet) -> Void
    @State private var asksToInstall = false

    var body: some View {
        Form {
            ProblemsSection(store: store)
            Section {
                picker("單按 Shift", SettingKey.shiftToggle, SettingsChoices.shiftToggles)
                picker(
                    "單按時限", SettingKey.shiftTapTimeout,
                    SettingsChoices.shiftTapTimeouts(current: value(SettingKey.shiftTapTimeout)))
                picker("Caps Lock", SettingKey.capsLock, SettingsChoices.capsLock)
                picker("切換時的組字", SettingKey.modeSwitchComposition, SettingsChoices.modeSwitchCompositions)
                toggle("切換提示", SettingKey.switchNotice)
            } header: {
                Text(verbatim: "中英切換")
            }
            Section {
                picker("模式範圍", SettingKey.modeScope, SettingsChoices.modeScopes)
                picker("預設模式", SettingKey.defaultMode, SettingsChoices.defaultModes)
            } header: {
                Text(verbatim: "模式")
            }
            Section {
                toggle("自動開啟", SettingKey.codeModeAutoIde)
                picker("起始模式", SettingKey.codeModeEntry, SettingsChoices.codeModeEntries)
                toggle("Esc 切回英文", SettingKey.codeVimMode)
                LabeledContent {
                    HStack(spacing: 8) {
                        Text(verbatim: SettingsText.codeAppCount(store.codeAppRules.count))
                            .foregroundStyle(.secondary)
                        button("App 清單…") { present(.codeApps) }
                    }
                } label: {
                    Text(verbatim: "App 規則")
                }
            } header: {
                Text(verbatim: "Code 模式")
            }
            Section {
                picker(
                    "字級", SettingKey.fontScale,
                    SettingsChoices.fontScales(current: value(SettingKey.fontScale)))
            } header: {
                Text(verbatim: "外觀")
            }
            Section {
                updateRows
            } header: {
                Text(verbatim: "更新")
            }
            Section {
                HStack(spacing: 8) {
                    button("匯出…") {
                        chooseExportPanel { url, scope, withPlugins in
                            store.exportSettings(to: url, scope: scope, withPlugins: withPlugins)
                        }
                    }
                    button("匯入…") {
                        chooseImportPanel { url in
                            if let question = store.previewImport(url) {
                                confirm(.importSettings(question))
                            }
                        }
                    }
                    button("開啟設定檔") { store.openSettingsFile() }
                    button("全部重設…") { confirm(.resetAll) }
                    Spacer(minLength: 0)
                    HelpButton(label: "設定說明") { store.openPage(SettingsText.guideURL) }
                        .fixedSize()
                }
            } header: {
                Text(verbatim: "設定檔")
            }
        }
        .formStyle(.grouped)
    }

    /// Nothing is checked unasked unless the user chose it (docs/adr/0051-automatic-updates.md).
    @ViewBuilder
    private var updateRows: some View {
        LabeledContent {
            HStack(spacing: 8) {
                Text(verbatim: UpdateChecker.currentVersion)
                    .textSelection(.enabled)
                button("檢查更新") {
                    if let imeDir = store.imeDirURL {
                        updates.check(imeDirURL: imeDir)
                    }
                }
                .disabled(updates.isBusy || store.imeDirURL == nil)
            }
        } label: {
            Text(verbatim: "版本")
        }
        Picker(
            selection: Binding(
                get: { updates.channel },
                set: { channel in
                    if let imeDir = store.imeDirURL {
                        updates.setChannel(channel, imeDirURL: imeDir)
                    }
                })
        ) {
            ForEach(UpdateChannel.allCases, id: \.self) { channel in
                Text(verbatim: channel.label).tag(channel)
            }
        } label: {
            Text(verbatim: "更新來源")
        }
        .disabled(updates.isBusy || store.imeDirURL == nil)
        Picker(
            selection: Binding(
                get: { updates.auto ?? .off },
                set: { auto in
                    if let imeDir = store.imeDirURL {
                        updates.setAuto(auto, imeDirURL: imeDir)
                    }
                })
        ) {
            ForEach(AutoUpdate.allCases, id: \.self) { auto in
                Text(verbatim: auto.label).tag(auto)
            }
        } label: {
            Text(verbatim: "自動更新")
        }
        .disabled(updates.isBusy || store.imeDirURL == nil)
        if updates.notificationsDenied {
            HStack(spacing: 8) {
                Text(verbatim: UpdateModel.notificationsDenied)
                    .fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: 8)
                button("開啟系統設定") { openNotificationSettings() }
            }
        }
        if let status = updates.statusLine {
            HStack(spacing: 8) {
                if updates.isBusy {
                    ProgressView()
                        .controlSize(.small)
                }
                Text(verbatim: status)
                    .fixedSize(horizontal: false, vertical: true)
                    .textSelection(.enabled)
                Spacer(minLength: 8)
                if updates.offersInstall, store.imeDirURL != nil {
                    button("下載並安裝…") { asksToInstall = true }
                        .buttonStyle(.borderedProminent)
                        .disabled(updates.isBusy)
                }
                if let page = updates.downloadPage {
                    button("開啟下載頁") { store.openPage(page) }
                        .disabled(updates.isBusy)
                }
            }
            .alert(Text(verbatim: UpdateModel.installQuestion), isPresented: $asksToInstall) {
                Button {
                    if let imeDir = store.imeDirURL {
                        updates.install(imeDirURL: imeDir)
                    }
                } label: {
                    Text(verbatim: "下載並安裝")
                }
                Button(role: .cancel) {
                } label: {
                    Text(verbatim: "取消")
                }
            } message: {
                Text(verbatim: UpdateModel.installConsequence(updates.newVersion))
            }
            .dialogSeverity(.critical)
        }
        if let plugins = updates.pluginLine {
            HStack(spacing: 8) {
                Text(verbatim: plugins)
                    .fixedSize(horizontal: false, vertical: true)
                    .textSelection(.enabled)
                Spacer(minLength: 8)
                if updates.hasPluginUpdates, let imeDir = store.imeDirURL {
                    button("外掛目錄…") { present(.catalog(imeDirURL: imeDir)) }
                }
            }
        }
    }

    private func openNotificationSettings() {
        let id = Bundle.main.bundleIdentifier ?? ""
        let address = "x-apple.systempreferences:com.apple.Notifications-Settings.extension?id=\(id)"
        if let url = URL(string: address) {
            NSWorkspace.shared.open(url)
        }
    }
}
