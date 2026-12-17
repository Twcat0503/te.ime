import CTeIME
import SettingsModel
import SwiftUI

/// The tabs of docs/adr/0036-settings-tabs-and-shortcut-recording.md, each a grouped form like
/// System Settings, with the rows of the Windows window. Texts are verbatim, not Markdown, as
/// some hold `[` `]`.
struct SettingsView: View {
    /// Asked first, as the window cannot undo it.
    private enum Confirmation: Identifiable {
        case forget, resetKeys, resetAll

        var id: Self { self }

        var title: String {
            switch self {
            case .forget: return "要清除 te.ime 記住的所有詞嗎？"
            case .resetKeys: return "要把所有按鍵與選字鍵還原成風格的預設嗎？"
            case .resetAll: return "要把所有設定還原成預設值嗎？"
            }
        }

        var detail: String {
            switch self {
            case .forget:
                return "自訂詞（user-phrases.txt）與設定都不會變。清除後無法復原；有使用同步外掛時，其他裝置下次同步也會清除。"
            case .resetKeys: return "設定檔裡 key. 開頭的設定會改成註解，其他設定不變。"
            case .resetAll: return "目前的設定檔會先複製一份備份，放在同一個資料夾。自訂詞、記住的詞與外掛都不會變。"
            }
        }

        var action: String {
            switch self {
            case .forget: return "清除"
            case .resetKeys: return "重設"
            case .resetAll: return "全部重設"
            }
        }
    }

    private struct KeyGroup: Identifiable {
        /// `TE_CONTEXT_*`.
        let id: UInt32
        let heading: String
    }

    private static let keyGroups = [
        KeyGroup(id: UInt32(TE_CONTEXT_GLOBAL), heading: "全域（智慧注音模式，不論有沒有在打字）"),
        KeyGroup(id: UInt32(TE_CONTEXT_COMPOSING), heading: "組字時"),
        KeyGroup(id: UInt32(TE_CONTEXT_CANDIDATES), heading: "候選窗開著時"),
    ]

    private enum CodeAppField: Hashable {
        case apps
        case excludeApps
    }

    @ObservedObject var store: SettingsStore
    @State private var page = SettingsPage.general
    @State private var confirming: Confirmation?
    @State private var showingProblems = false
    @State private var codeModeAppsDraft = ""
    @State private var codeModeExcludeAppsDraft = ""
    @FocusState private var focusedCodeField: CodeAppField?

    var body: some View {
        VStack(spacing: 0) {
            if !store.problems.isEmpty {
                problemBar
                Divider()
            }
            TabView(selection: $page) {
                ForEach(SettingsPage.allCases, id: \.self) { page in
                    content(page)
                        .tabItem {
                            Text(verbatim: page.label)
                        }
                        .tag(page)
                }
            }
            .padding([.horizontal, .top], 12)
            Divider()
            footer
        }
        .frame(minWidth: 560, idealWidth: 620, minHeight: 420, idealHeight: 700)
        .confirmationDialog(
            Text(verbatim: confirming?.title ?? ""), isPresented: confirmingShown,
            titleVisibility: .visible, presenting: confirming
        ) { confirmation in
            Button(role: .destructive) {
                perform(confirmation)
            } label: {
                Text(verbatim: confirmation.action)
            }
            Button(role: .cancel) {
            } label: {
                Text(verbatim: "取消")
            }
        } message: { confirmation in
            Text(verbatim: confirmation.detail)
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
        .onAppear {
            syncCodeAppDrafts()
        }
        .onChange(of: store.values[SettingKey.codeModeApps]) { _ in
            if focusedCodeField != .apps {
                codeModeAppsDraft = value(SettingKey.codeModeApps)
            }
        }
        .onChange(of: store.values[SettingKey.codeModeExcludeApps]) { _ in
            if focusedCodeField != .excludeApps {
                codeModeExcludeAppsDraft = value(SettingKey.codeModeExcludeApps)
            }
        }
        .onChange(of: focusedCodeField) { next in
            if next != .apps {
                commitCodeAppField(.apps)
            }
            if next != .excludeApps {
                commitCodeAppField(.excludeApps)
            }
        }
        .onDisappear {
            commitCodeAppField(.apps)
            commitCodeAppField(.excludeApps)
        }
    }

    @ViewBuilder
    private func content(_ page: SettingsPage) -> some View {
        switch page {
        case .general: general
        case .keys: keys
        case .punctuation: punctuation
        case .dictionary: dictionary
        case .plugins: plugins
        }
    }

    private var general: some View {
        Form {
            Section {
                picker("單按 Shift 切換中英", SettingKey.shiftToggle, SettingsChoices.shiftToggles)
                picker(
                    "單按要在多久內放開", SettingKey.shiftTapTimeout,
                    SettingsChoices.shiftTapTimeouts(current: value(SettingKey.shiftTapTimeout)))
                picker("Caps Lock", SettingKey.capsLock, SettingsChoices.capsLock)
                picker("用按鍵切換時的組字", SettingKey.modeSwitchComposition, SettingsChoices.modeSwitchCompositions)
                toggle("切換時在游標旁顯示「中」「英」「全」「半」", SettingKey.switchNotice)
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
                toggle("自動在常見 IDE 與終端機開啟 Code 模式", SettingKey.codeModeAutoIde)
                picker("進入 Code App 時的起始模式", SettingKey.codeModeEntry, SettingsChoices.codeModeEntries)
                toggle("Vim 友善：Code 智慧模式無組字按 Esc（或 Ctrl+[）切回純英文", SettingKey.codeVimMode)
                TextField("額外加入 Code 模式的 App（逗號分隔）", text: $codeModeAppsDraft)
                    .focused($focusedCodeField, equals: .apps)
                    .onSubmit { commitCodeAppField(.apps) }
                TextField("排除的 App 例外清單（逗號分隔）", text: $codeModeExcludeAppsDraft)
                    .focused($focusedCodeField, equals: .excludeApps)
                    .onSubmit { commitCodeAppField(.excludeApps) }
                if !store.recentApps.isEmpty {
                    VStack(alignment: .leading, spacing: 6) {
                        Text(verbatim: "最近使用過的 App（點按加入）：")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                        ScrollView(.horizontal, showsIndicators: false) {
                            HStack(spacing: 6) {
                                ForEach(store.recentApps, id: \.self) { app in
                                    Button {
                                        let next = SettingsChoices.appendingApp(app, to: codeModeAppsDraft)
                                        store.text(SettingKey.codeModeApps).wrappedValue = next
                                        codeModeAppsDraft = value(SettingKey.codeModeApps)
                                    } label: {
                                        Text(verbatim: "+ \(app)")
                                            .font(.caption)
                                    }
                                    .buttonStyle(.bordered)
                                }
                            }
                        }
                    }
                }
            } header: {
                Text(verbatim: "Code 模式（開發者）")
            }
            Section {
                picker(
                    "提示框與候選窗的字級", SettingKey.fontScale,
                    SettingsChoices.fontScales(current: value(SettingKey.fontScale)))
            } header: {
                Text(verbatim: "外觀")
            }
            Section {
                button("全部重設…") { confirming = .resetAll }
            } header: {
                Text(verbatim: "設定檔")
            }
        }
        .formStyle(.grouped)
    }

    private var keys: some View {
        Form {
            Section {
                picker("按鍵的風格", SettingKey.preset, store.presets)
                picker(
                    "注音鍵盤配置", SettingKey.zhuyinLayout,
                    SettingsChoices.zhuyinLayouts(
                        builtIn: store.builtInZhuyinLayouts,
                        custom: store.customZhuyinLayouts,
                        current: value(SettingKey.zhuyinLayout)))
                button("打開鍵位資料夾") { store.openKeymapsFolder() }
                picker(
                    "候選窗的選字鍵", SettingKey.candidateSelectKeys,
                    SettingsChoices.selectKeys(current: value(SettingKey.candidateSelectKeys)))
                picker("↓ 列出的詞", SettingKey.candidateAnchor, SettingsChoices.candidateAnchors)
                picker("選字後的游標", SettingKey.cursorAfterChoose, SettingsChoices.cursorsAfterChoose)
            } footer: {
                Text(verbatim: "要改下面這些按鍵，請用「文字編輯」打開設定檔，加上 key. 開頭的設定（寫法見說明文件的「按鍵」）。之後的版本可以在這裡直接錄製。")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            ForEach(Self.keyGroups) { group in
                Section {
                    ForEach(store.actions.filter { $0.context == group.id }) { action in
                        keyRow(action)
                    }
                } header: {
                    Text(verbatim: group.heading)
                }
            }
            Section {
                button("只重設按鍵…") { confirming = .resetKeys }
            }
        }
        .formStyle(.grouped)
    }

    private var punctuation: some View {
        Form {
            Section {
                picker("標點風格", SettingKey.punctuationPreset, store.punctuationPresets)
                toggle("智慧注音模式用符號鍵打全形中文標點", SettingKey.chinesePunctuation)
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
                    SettingsChoices.punctuationToggleKeys(
                        current: value(SettingKey.punctuationToggleKey), label: store.keyLabel))
                toggle("用 Control＋, . ' ; / 與 Control＋Shift＋1 打「，。、；？！」", SettingKey.ctrlPunctuation)
            }
        }
        .formStyle(.grouped)
    }

    private var dictionary: some View {
        Form {
            Section {
                toggle("記住在候選窗選過的詞，下次優先使用", SettingKey.learning)
                button("清除記住的詞…") { confirming = .forget }
            } header: {
                Text(verbatim: "記住的詞")
            }
        }
        .formStyle(.grouped)
    }

    private var plugins: some View {
        Form {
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
                button("打開外掛資料夾") { store.openPluginsFolder() }
            }
        }
        .formStyle(.grouped)
    }

    /// The core's findings under the action, as on Windows: those it cannot use or that conflict
    /// at full strength, the rest dimmed.
    private func keyRow(_ action: SettingsStore.KeyAction) -> some View {
        HStack(alignment: .firstTextBaseline) {
            VStack(alignment: .leading, spacing: 2) {
                Text(verbatim: action.label)
                ForEach(action.findings, id: \.self) { finding in
                    Text(verbatim: finding.text)
                        .font(.caption)
                        .foregroundStyle(finding.serious ? Color.primary : Color.secondary)
                }
            }
            Spacer()
            Text(verbatim: action.keys)
                .multilineTextAlignment(.trailing)
                .textSelection(.enabled)
        }
        .accessibilityElement(children: .combine)
    }

    private var problemBar: some View {
        HStack(spacing: 8) {
            Image(systemName: "exclamationmark.triangle.fill")
                .foregroundStyle(.yellow)
                .accessibilityHidden(true)
            Text(verbatim: SettingsText.problemsSummary(count: store.problems.count))
            Spacer()
            button("查看…") { showingProblems = true }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 8)
        .alert(
            Text(verbatim: SettingsText.problemsSummary(count: store.problems.count)),
            isPresented: $showingProblems
        ) {
            Button {
                store.openSettingsFile()
            } label: {
                Text(verbatim: "打開設定檔")
            }
            Button(role: .cancel) {
            } label: {
                Text(verbatim: "關閉")
            }
        } message: {
            Text(verbatim: SettingsText.problemsDetail(store.problems))
        }
    }

    private var footer: some View {
        HStack(spacing: 12) {
            Text(verbatim: "改了之後，切換到其他視窗再切回來就會生效。")
                .foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)
            Spacer()
            button("用「文字編輯」打開設定檔") { store.openSettingsFile() }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 10)
    }

    private var confirmingShown: Binding<Bool> {
        Binding(get: { confirming != nil }, set: { if !$0 { confirming = nil } })
    }

    private var messageShown: Binding<Bool> {
        Binding(get: { store.message != nil }, set: { if !$0 { store.message = nil } })
    }

    private func perform(_ confirmation: Confirmation) {
        switch confirmation {
        case .forget: store.forgetLearned()
        case .resetKeys: store.resetKeys()
        case .resetAll: store.resetAll()
        }
    }

    private func value(_ key: String) -> String {
        store.values[key] ?? ""
    }

    private func syncCodeAppDrafts() {
        codeModeAppsDraft = value(SettingKey.codeModeApps)
        codeModeExcludeAppsDraft = value(SettingKey.codeModeExcludeApps)
    }

    private func commitCodeAppField(_ field: CodeAppField) {
        switch field {
        case .apps:
            store.text(SettingKey.codeModeApps).wrappedValue = codeModeAppsDraft
            codeModeAppsDraft = value(SettingKey.codeModeApps)
        case .excludeApps:
            store.text(SettingKey.codeModeExcludeApps).wrappedValue = codeModeExcludeAppsDraft
            codeModeExcludeAppsDraft = value(SettingKey.codeModeExcludeApps)
        }
    }

    private func button(_ title: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(verbatim: title)
        }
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
