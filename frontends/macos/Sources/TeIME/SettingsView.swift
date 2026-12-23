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
        case installPlugin(SettingsStore.InspectedPlugin)
        case removePlugin(SettingsStore.Plugin)
        case importSettings(SettingsStore.ImportQuestion)

        var id: String {
            switch self {
            case .forget: return "forget"
            case .resetKeys: return "resetKeys"
            case .resetAll: return "resetAll"
            case .installPlugin(let inspected): return "install:\(inspected.id)"
            case .removePlugin(let plugin): return "remove:\(plugin.id)"
            case .importSettings(let question): return "import:\(question.id)"
            }
        }

        var isDestructive: Bool {
            switch self {
            case .installPlugin, .importSettings: return false
            case .forget, .resetKeys, .resetAll, .removePlugin: return true
            }
        }

        var title: String {
            switch self {
            case .forget: return "清除所有記住的詞？"
            case .resetKeys: return "重設所有按鍵？"
            case .resetAll: return "重設所有設定？"
            case .installPlugin(let inspected):
                return inspected.alreadyInstalled
                    ? "覆蓋安裝「\(inspected.plugin.name)」？"
                    : "安裝「\(inspected.plugin.name)」？"
            case .removePlugin(let plugin):
                let display = plugin.name.isEmpty ? plugin.id : plugin.name
                return "移除「\(display)」？"
            case .importSettings(let question): return question.title
            }
        }

        var detail: String {
            switch self {
            case .forget: return "無法復原，同步的其他裝置也會清除。"
            case .resetKeys: return "其他設定不變。"
            case .resetAll: return "會先備份成 settings.ini.bak。"
            case .installPlugin(let inspected):
                return SettingsText.pluginInstallDetail(
                    isProgram: inspected.plugin.isProgram, license: inspected.plugin.license)
            case .removePlugin: return SettingsText.pluginRemoveDetail
            case .importSettings(let question): return question.detail
            }
        }

        var action: String {
            switch self {
            case .forget: return "清除"
            case .resetKeys: return "重設"
            case .resetAll: return "全部重設"
            case .installPlugin(let inspected): return inspected.alreadyInstalled ? "覆蓋安裝" : "安裝"
            case .removePlugin: return "移除"
            case .importSettings: return "匯入"
            }
        }
    }

    private struct KeyGroup: Identifiable {
        /// `TE_CONTEXT_*`.
        let id: UInt32
        let heading: String
    }

    private static let keyGroups = [
        KeyGroup(id: UInt32(TE_CONTEXT_GLOBAL), heading: "全域"),
        KeyGroup(id: UInt32(TE_CONTEXT_COMPOSING), heading: "組字時"),
        KeyGroup(id: UInt32(TE_CONTEXT_CANDIDATES), heading: "選字時"),
    ]

    /// The running applications, read when the popover opens. The popover is given the list
    /// itself: beside a separate flag, its first opening showed the empty one from before.
    private struct RunningApps: Identifiable {
        let id = UUID()
        let apps: [ResolvedAppInfo]
    }

    private enum PluginSheet: Identifiable {
        case sync(programURL: URL, imeDirURL: URL)
        case catalog(imeDirURL: URL)

        var id: String {
            switch self {
            case .sync(let programURL, let imeDirURL):
                return "sync:\(programURL.path):\(imeDirURL.path)"
            case .catalog(let imeDirURL):
                return "catalog:\(imeDirURL.path)"
            }
        }
    }

    @ObservedObject var store: SettingsStore
    @StateObject private var updates = UpdateChecker()
    @State private var page = SettingsPage.general
    @State private var confirming: Confirmation?
    @State private var showingProblems = false
    @State private var newCodeAppPattern = ""
    @State private var runningApps: RunningApps?
    @State private var showBuiltInApps = false
    @State private var isDropTargeted = false
    @State private var isPluginDropTargeted = false
    @State private var activePluginSheet: PluginSheet?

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
            .padding(12)
            .onChange(of: page) { _ in store.cancelRecording() }
        }
        .frame(minWidth: 560, idealWidth: 620, minHeight: 420, idealHeight: 700)
        .confirmationDialog(
            Text(verbatim: confirming?.title ?? ""), isPresented: confirmingShown,
            titleVisibility: .visible, presenting: confirming
        ) { confirmation in
            Button(role: confirmation.isDestructive ? .destructive : nil) {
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
            if let detail = message.detail {
                Text(verbatim: detail)
            }
        }
        .sheet(
            item: $activePluginSheet,
            onDismiss: {
                store.reload()
                updates.forgetInstalled(store.plugins)
            }
        ) { target in
            switch target {
            case .sync(let programURL, let imeDirURL):
                SyncSettingsView(programURL: programURL, imeDirURL: imeDirURL)
            case .catalog(let imeDirURL):
                PluginCatalogView(imeDirURL: imeDirURL)
            }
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
                codeAppManager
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
                                confirming = .importSettings(question)
                            }
                        }
                    }
                    button("開啟設定檔") { store.openSettingsFile() }
                    button("全部重設…") { confirming = .resetAll }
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

    /// Nothing is checked until the button is pressed (docs/adr/0051-automatic-updates.md).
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
        .onAppear {
            if let imeDir = store.imeDirURL {
                updates.loadChannel(imeDirURL: imeDir)
            }
        }
        if let status = updates.statusLine {
            HStack(spacing: 8) {
                Text(verbatim: status)
                    .fixedSize(horizontal: false, vertical: true)
                    .textSelection(.enabled)
                Spacer(minLength: 8)
                if updates.offersInstall, let imeDir = store.imeDirURL {
                    button("下載並安裝") { updates.install(imeDirURL: imeDir) }
                        .disabled(updates.isBusy)
                }
                if let page = updates.downloadPage {
                    button("開啟下載頁") { store.openPage(page) }
                        .disabled(updates.isBusy)
                }
            }
        }
        if let plugins = updates.pluginLine {
            HStack(spacing: 8) {
                Text(verbatim: plugins)
                    .fixedSize(horizontal: false, vertical: true)
                    .textSelection(.enabled)
                Spacer(minLength: 8)
                if updates.hasPluginUpdates, let imeDir = store.imeDirURL {
                    button("外掛目錄…") { activePluginSheet = .catalog(imeDirURL: imeDir) }
                }
            }
        }
    }

    private var keys: some View {
        Form {
            Section {
                picker("按鍵風格", SettingKey.preset, store.presets)
                picker(
                    "注音鍵盤", SettingKey.zhuyinLayout,
                    SettingsChoices.zhuyinLayouts(
                        builtIn: store.builtInZhuyinLayouts,
                        custom: store.customZhuyinLayouts,
                        current: value(SettingKey.zhuyinLayout)))
                button("開啟鍵位資料夾") { store.openKeymapsFolder() }
                picker(
                    "選字鍵", SettingKey.candidateSelectKeys,
                    SettingsChoices.selectKeys(current: value(SettingKey.candidateSelectKeys)))
                picker("按 ↓ 列出", SettingKey.candidateAnchor, SettingsChoices.candidateAnchors)
                picker("選字後的游標", SettingKey.cursorAfterChoose, SettingsChoices.cursorsAfterChoose)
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
                button("重設按鍵…") { confirming = .resetKeys }
            }
        }
        .formStyle(.grouped)
        .alert(
            Text(verbatim: store.keyQuestion?.title ?? ""), isPresented: keyQuestionShown,
            presenting: store.keyQuestion
        ) { question in
            Button {
                store.addKey(question.action, question.key)
            } label: {
                Text(verbatim: "加入")
            }
            Button(role: .cancel) {
            } label: {
                Text(verbatim: "取消")
            }
        } message: { question in
            if let detail = question.detail {
                Text(verbatim: detail)
            }
        }
    }

    private var punctuation: some View {
        Form {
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
                        }
                        .toggleStyle(.checkbox)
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

    private var dictionary: some View {
        Form {
            Section {
                toggle("記住選過的詞", SettingKey.learning)
                toggle("記住英文詞", SettingKey.englishLearning)
                button("清除記住的詞…") { confirming = .forget }
            } header: {
                Text(verbatim: "記住的詞")
            }
            Section {
                HStack(spacing: 8) {
                    button("開啟自訂詞檔") { store.openCustomWords(english: false) }
                    button("開啟自訂英文詞檔") { store.openCustomWords(english: true) }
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

    private var plugins: some View {
        Form {
            Section {
                HStack(spacing: 8) {
                    if let imeDir = store.imeDirURL {
                        button("外掛目錄…") {
                            activePluginSheet = .catalog(imeDirURL: imeDir)
                        }
                    }
                    button("從資料夾安裝…") {
                        if let url = choosePluginFolderPanel(),
                            let inspected = store.inspectPluginFolder(url)
                        {
                            confirming = .installPlugin(inspected)
                        }
                    }
                    button("重新整理") { store.reloadPlugins() }
                    button("開啟資料夾") { store.openPluginsFolder() }
                }
                if store.plugins.isEmpty {
                    Text(verbatim: "還沒有外掛")
                        .foregroundStyle(.secondary)
                }
                ForEach(store.plugins) { plugin in
                    HStack(alignment: .top, spacing: 12) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(verbatim: plugin.title)
                            if let problem = plugin.problem {
                                Text(verbatim: problem)
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            } else {
                                let meta = SettingsText.pluginMeta(
                                    license: plugin.license, author: plugin.author)
                                if !meta.isEmpty {
                                    Text(verbatim: meta)
                                        .font(.caption)
                                        .foregroundStyle(.secondary)
                                }
                                if let description = plugin.description {
                                    Text(verbatim: description)
                                        .font(.caption)
                                        .foregroundStyle(.secondary)
                                }
                                if let homepage = plugin.homepage {
                                    Text(verbatim: homepage)
                                        .font(.caption2)
                                        .foregroundStyle(.secondary)
                                        .textSelection(.enabled)
                                }
                            }
                        }
                        Spacer(minLength: 0)
                        if plugin.id == "sync",
                            plugin.problem == nil,
                            let programPath = plugin.programPath,
                            let imeDir = store.imeDirURL
                        {
                            Button {
                                activePluginSheet = .sync(
                                    programURL: URL(fileURLWithPath: programPath),
                                    imeDirURL: imeDir)
                            } label: {
                                Text(verbatim: "設定同步…")
                            }
                            .buttonStyle(.bordered)
                            .controlSize(.small)
                        }
                        // After the button that only some rows have, so the switches line up.
                        Toggle(isOn: store.plugin(plugin.id)) {
                            Text(verbatim: plugin.title)
                        }
                        .labelsHidden()
                        .disabled(plugin.problem != nil)
                        Button(role: .destructive) {
                            confirming = .removePlugin(plugin)
                        } label: {
                            Text(verbatim: "移除…")
                        }
                        .buttonStyle(.bordered)
                        .controlSize(.small)
                    }
                }
            }
        }
        .formStyle(.grouped)
        .overlay(
            RoundedRectangle(cornerRadius: 8)
                .stroke(Color.accentColor, lineWidth: isPluginDropTargeted ? 2 : 0)
                .padding(4)
                .allowsHitTesting(false)
        )
        .onDrop(of: [UTType.fileURL], isTargeted: $isPluginDropTargeted) { providers in
            folderURL(fromDropProviders: providers) { url in
                if let inspected = store.inspectPluginFolder(url) {
                    confirming = .installPlugin(inspected)
                }
            }
        }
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
            .accessibilityElement(children: .combine)
            Spacer()
            if store.recording == action.id {
                KeyRecorderField(store: store, action: action.id, actionLabel: action.label)
                    .fixedSize()
            } else {
                Text(verbatim: action.keys)
                    .multilineTextAlignment(.trailing)
                    .textSelection(.enabled)
                keyControls(action)
            }
        }
    }

    @ViewBuilder
    private func keyControls(_ action: SettingsStore.KeyAction) -> some View {
        button("錄製") { store.record(action.id) }
            .controlSize(.small)
            .accessibilityLabel(Text(verbatim: SettingsText.recordName(action.label)))
        Menu {
            ForEach(action.bound, id: \.self) { key in
                button(SettingsText.removeKey(key.label)) { store.removeKey(action.id, key.text) }
            }
            button("全部清除") { store.removeKey(action.id, nil) }
                .disabled(action.bound.isEmpty)
            if !action.taps.isEmpty {
                Divider()
                ForEach(action.taps, id: \.self) { tap in
                    button(SettingsText.addKey(tap.key.label)) {
                        store.proposeKey(action.id, tap.key.text)
                    }
                    .disabled(!tap.addable)
                }
            }
        } label: {
            Text(verbatim: "其他…")
        }
        .controlSize(.small)
        .fixedSize()
        .accessibilityLabel(Text(verbatim: SettingsText.moreName(action.label)))
        button("還原") { store.restoreKeys(action.id) }
            .controlSize(.small)
            .disabled(!action.isCustom)
            .opacity(action.isCustom ? 1 : 0)
            .accessibilityLabel(Text(verbatim: SettingsText.restoreName(action.label)))
            .accessibilityHidden(!action.isCustom)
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
                Text(verbatim: "開啟設定檔")
            }
            Button(role: .cancel) {
            } label: {
                Text(verbatim: "關閉")
            }
        } message: {
            Text(verbatim: SettingsText.problemsDetail(store.problems))
        }
    }

    private var confirmingShown: Binding<Bool> {
        Binding(get: { confirming != nil }, set: { if !$0 { confirming = nil } })
    }

    private var keyQuestionShown: Binding<Bool> {
        Binding(get: { store.keyQuestion != nil }, set: { if !$0 { store.keyQuestion = nil } })
    }

    private var messageShown: Binding<Bool> {
        Binding(get: { store.message != nil }, set: { if !$0 { store.message = nil } })
    }

    private func perform(_ confirmation: Confirmation) {
        switch confirmation {
        case .forget: store.forgetLearned()
        case .resetKeys: store.resetKeys()
        case .resetAll: store.resetAll()
        case .installPlugin(let inspected): store.installPlugin(inspected)
        case .removePlugin(let plugin): store.removePlugin(plugin)
        case .importSettings: store.importSettings()
        }
    }

    private func value(_ key: String) -> String {
        store.values[key] ?? ""
    }

    private var codeAppManager: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 8) {
                Button("選擇 App…") {
                    for bundleId in chooseApplicationsPanel() {
                        store.setCodeAppRule(bundleId, actionKey: "follow")
                    }
                }
                Button("執行中的 App…") {
                    runningApps = RunningApps(
                        apps: runningRegularApps { store.isBuiltInIde($0) })
                }
                .popover(item: $runningApps, arrowEdge: .bottom) { running in
                    runningAppsPopover(running.apps)
                }
            }
            HStack(spacing: 8) {
                TextField("Bundle ID，可用 *", text: $newCodeAppPattern)
                    .textFieldStyle(.roundedBorder)
                    .onSubmit { addManualCodeApp(actionKey: "follow") }
                Button("加入") { addManualCodeApp(actionKey: "follow") }
                    .disabled(newCodeAppPattern.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                Button("排除") { addManualCodeApp(actionKey: "exclude") }
                    .disabled(newCodeAppPattern.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }
            VStack(alignment: .leading, spacing: 6) {
                if store.codeAppRules.isEmpty {
                    Text(verbatim: "可拖放 App 到這裡")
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
                    Text(verbatim: "最近使用的 App")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 6) {
                            ForEach(store.recentApps, id: \.self) { app in
                                let info = resolveAppInfo(for: app, isBuiltIn: store.isBuiltInIde(app))
                                Menu {
                                    ForEach(SettingsChoices.codeAppRuleActions, id: \.value) { choice in
                                        Button {
                                            store.setCodeAppRule(app, actionKey: choice.value)
                                        } label: {
                                            Text(verbatim: choice.label)
                                        }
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
                "內建清單（\(store.builtInIdeApps.count)）",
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
        } else {
            store.message = SettingsStore.Message(title: "Bundle ID 不正確")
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
            .help("移除")
        }
        .padding(.vertical, 2)
    }

    private func runningAppsPopover(_ apps: [ResolvedAppInfo]) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(verbatim: "執行中的 App")
                .font(.headline)
            if apps.isEmpty {
                Text(verbatim: "沒有其他執行中的 App")
                    .foregroundStyle(.secondary)
            } else {
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 6) {
                        ForEach(apps) { app in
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
        .disabled(store.idle.contains(key))
    }

    private func toggle(_ title: String, _ key: String) -> some View {
        Toggle(isOn: store.flag(key)) {
            Text(verbatim: title)
        }
        .disabled(store.idle.contains(key))
    }
}
