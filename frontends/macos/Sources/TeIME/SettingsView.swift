import CTeIME
import SettingsModel
import SwiftUI
import UniformTypeIdentifiers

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
                return "自訂詞（user-phrases.txt、user-english.txt）與設定都不會變。清除後無法復原；有使用同步外掛時，其他裝置下次同步也會清除。"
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

    @ObservedObject var store: SettingsStore
    @State private var page = SettingsPage.general
    @State private var confirming: Confirmation?
    @State private var showingProblems = false
    @State private var newCodeAppPattern = ""
    @State private var showingRunningApps = false
    @State private var runningApps: [ResolvedAppInfo] = []
    @State private var showBuiltInApps = false
    @State private var isDropTargeted = false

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
                codeAppManager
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
                toggle("記住選過與補全的英文詞", SettingKey.englishLearning)
                button("清除記住的詞…") { confirming = .forget }
            } header: {
                Text(verbatim: "記住的詞")
            }
            Section {
                toggle("智慧模式自動判斷英文與英文後接注音", SettingKey.smartEnglish)
                picker("只有單一聲母按 Space 時", SettingKey.bareInitial, SettingsChoices.bareInitials)
            } header: {
                Text(verbatim: "智慧判斷")
            }
            Section {
                toggle("英文段按 ↓ 列出英文候選", SettingKey.englishCandidates)
                toggle("打英文時在提示框顯示補全，按 Tab 或 → 接受", SettingKey.englishAutocomplete)
                toggle("打英文時自動跳出英文候選窗", SettingKey.englishPopupAuto)
                picker("補全與自動跳出所需字母數", SettingKey.englishMinChars, SettingsChoices.englishMinChars)
                picker("英文候選的大小寫", SettingKey.englishCaseVariants, SettingsChoices.englishCaseVariants)
                picker(
                    "選完英文詞後自動加空白", SettingKey.englishSelectAppendSpace,
                    SettingsChoices.englishSelectAppendSpaces)
                toggle("英文模式也組字並提供英文候選與補全", SettingKey.englishInEnglishMode)
            } header: {
                Text(verbatim: "英文選詞與補全")
            } footer: {
                Text(verbatim: "開啟「英文模式也組字」後，終端機與密碼欄等英文輸入場合的行為會改變（Code 模式下不受影響）。")
                    .font(.caption)
                    .foregroundStyle(.secondary)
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

    private var codeAppManager: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 8) {
                Button("選擇應用程式…") {
                    for bundleId in chooseApplicationsPanel() {
                        store.setCodeAppRule(bundleId, actionKey: "follow")
                    }
                }
                Button("從執行中的 App 加入…") {
                    runningApps = runningRegularApps { store.isBuiltInIde($0) }
                    showingRunningApps = true
                }
                .popover(isPresented: $showingRunningApps, arrowEdge: .bottom) {
                    runningAppsPopover
                }
                Spacer()
                Text(verbatim: "可從 Finder 拖放 .app 到清單")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            HStack(spacing: 8) {
                TextField("輸入 Bundle ID 或 * 萬用字元（例如 com.jetbrains.*）", text: $newCodeAppPattern)
                    .textFieldStyle(.roundedBorder)
                    .onSubmit { addManualCodeApp(actionKey: "follow") }
                Button("加入") { addManualCodeApp(actionKey: "follow") }
                    .disabled(newCodeAppPattern.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                Button("排除") { addManualCodeApp(actionKey: "exclude") }
                    .disabled(newCodeAppPattern.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }
            VStack(alignment: .leading, spacing: 6) {
                if store.codeAppRules.isEmpty {
                    Text(verbatim: "尚未設定額外 App 規則（或直接拖放 .app 到此處）。")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                        .padding(.vertical, 6)
                } else {
                    ForEach(store.codeAppRules) { rule in
                        codeAppRuleRow(rule)
                    }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(8)
            .background(
                RoundedRectangle(cornerRadius: 6)
                    .stroke(isDropTargeted ? Color.accentColor : Color.secondary.opacity(0.25), lineWidth: isDropTargeted ? 2 : 1)
            )
            .onDrop(of: [UTType.fileURL], isTargeted: $isDropTargeted) { providers in
                bundleIdentifier(fromDropProviders: providers) { bundleId in
                    store.setCodeAppRule(bundleId, actionKey: "follow")
                }
            }
            if !store.recentApps.isEmpty {
                VStack(alignment: .leading, spacing: 6) {
                    Text(verbatim: "最近使用過的 App（僅暫存於記憶體，點按選擇操作）：")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 6) {
                            ForEach(store.recentApps, id: \.self) { app in
                                let info = resolveAppInfo(for: app, isBuiltIn: store.isBuiltInIde(app))
                                Menu {
                                    Button("加入 Code 模式（跟隨預設）") {
                                        store.setCodeAppRule(app, actionKey: "follow")
                                    }
                                    Button("加入 Code 模式（Code 智慧）") {
                                        store.setCodeAppRule(app, actionKey: "smart")
                                    }
                                    Button("加入 Code 模式（進場純英文）") {
                                        store.setCodeAppRule(app, actionKey: "english")
                                    }
                                    Button("排除此 App") {
                                        store.setCodeAppRule(app, actionKey: "exclude")
                                    }
                                } label: {
                                    HStack(spacing: 4) {
                                        if let icon = info.icon {
                                            Image(nsImage: icon)
                                                .resizable()
                                                .frame(width: 14, height: 14)
                                        }
                                        Text(verbatim: info.name)
                                            .font(.caption)
                                    }
                                }
                                .menuStyle(.borderedButton)
                                .fixedSize()
                            }
                        }
                    }
                }
            }
            DisclosureGroup(
                "檢視內建自動偵測的 IDE 與終端機（\(store.builtInIdeApps.count) 項）",
                isExpanded: $showBuiltInApps
            ) {
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 4) {
                        ForEach(store.builtInIdeApps, id: \.self) { pattern in
                            let info = resolveAppInfo(for: pattern, isBuiltIn: true)
                            HStack(spacing: 8) {
                                Text(verbatim: info.name == pattern ? pattern : "\(info.name) (\(pattern))")
                                    .font(.caption)
                                    .textSelection(.enabled)
                                Spacer()
                                Button("排除") {
                                    store.setCodeAppRule(pattern, actionKey: "exclude")
                                }
                                .font(.caption)
                                .buttonStyle(.borderless)
                            }
                        }
                    }
                }
                .frame(maxHeight: 150)
                .padding(.top, 4)
            }
        }
        .padding(.vertical, 4)
    }

    private func addManualCodeApp(actionKey: String) {
        let trimmed = newCodeAppPattern.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        if store.setCodeAppRule(trimmed, actionKey: actionKey) {
            newCodeAppPattern = ""
        }
    }

    private func codeAppRuleRow(_ rule: SettingsStore.CodeAppRuleItem) -> some View {
        let info = resolveAppInfo(for: rule.pattern, isBuiltIn: rule.isBuiltIn)
        let actionBinding = Binding(
            get: { rule.actionKey },
            set: { newAction in
                store.setCodeAppRule(rule.pattern, actionKey: newAction)
            }
        )
        return HStack(spacing: 8) {
            if let icon = info.icon {
                Image(nsImage: icon)
                    .resizable()
                    .frame(width: 18, height: 18)
            } else {
                Image(systemName: "app.dashed")
                    .frame(width: 18, height: 18)
                    .foregroundStyle(.secondary)
            }
            VStack(alignment: .leading, spacing: 1) {
                HStack(spacing: 4) {
                    Text(verbatim: info.name)
                        .lineLimit(1)
                    if rule.isBuiltIn {
                        Text(verbatim: "內建")
                            .font(.caption2)
                            .padding(.horizontal, 4)
                            .padding(.vertical, 1)
                            .background(Color.secondary.opacity(0.18))
                            .cornerRadius(3)
                    }
                }
                if info.name != rule.pattern {
                    Text(verbatim: rule.pattern)
                        .font(.caption2)
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                }
            }
            Spacer(minLength: 8)
            Picker("", selection: actionBinding) {
                ForEach(SettingsChoices.codeAppRuleActions, id: \.value) { choice in
                    Text(verbatim: choice.label).tag(choice.value)
                }
            }
            .labelsHidden()
            .frame(width: 120)
            Button {
                store.removeCodeAppRule(rule.pattern)
            } label: {
                Image(systemName: "xmark.circle.fill")
                    .foregroundStyle(.secondary)
            }
            .buttonStyle(.borderless)
            .help("移除此規則")
        }
        .padding(.vertical, 2)
    }

    private var runningAppsPopover: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(verbatim: "執行中的應用程式")
                .font(.headline)
            if runningApps.isEmpty {
                Text(verbatim: "找不到其他執行中的應用程式。")
                    .foregroundStyle(.secondary)
            } else {
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 6) {
                        ForEach(runningApps) { app in
                            HStack(spacing: 8) {
                                if let icon = app.icon {
                                    Image(nsImage: icon)
                                        .resizable()
                                        .frame(width: 18, height: 18)
                                }
                                VStack(alignment: .leading, spacing: 1) {
                                    HStack(spacing: 4) {
                                        Text(verbatim: app.name)
                                            .lineLimit(1)
                                        if app.isBuiltIn {
                                            Text(verbatim: "內建")
                                                .font(.caption2)
                                                .padding(.horizontal, 4)
                                                .padding(.vertical, 1)
                                                .background(Color.secondary.opacity(0.18))
                                                .cornerRadius(3)
                                        }
                                    }
                                    Text(verbatim: app.id)
                                        .font(.caption2)
                                        .foregroundStyle(.secondary)
                                        .lineLimit(1)
                                }
                                Spacer(minLength: 8)
                                Button("加入") {
                                    store.setCodeAppRule(app.id, actionKey: "follow")
                                }
                                .buttonStyle(.bordered)
                                Button("排除") {
                                    store.setCodeAppRule(app.id, actionKey: "exclude")
                                }
                                .buttonStyle(.bordered)
                            }
                        }
                    }
                }
                .frame(width: 380, height: 280)
            }
        }
        .padding(12)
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
