import SettingsModel
import SwiftUI

/// The pages of docs/adr/0036-settings-tabs-and-shortcut-recording.md, each a grouped form like
/// System Settings, with the rows of the Windows window. Texts are verbatim, not Markdown, as
/// some hold `[` `]`. What the pages ask to confirm or open is presented here.
struct SettingsView: SettingsRows {
    /// Asked first, as the window cannot undo it.
    enum Confirmation: Identifiable {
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

    enum PluginSheet: Identifiable {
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
    @ObservedObject var navigation: SettingsNavigation
    let fit: @MainActor (CGFloat) -> Void
    @StateObject private var updates = UpdateChecker()
    @State private var confirming: Confirmation?
    @State private var showingProblems = false
    @State private var activePluginSheet: PluginSheet?

    var body: some View {
        VStack(spacing: 0) {
            if !store.problems.isEmpty {
                VStack(spacing: 0) {
                    problemBar
                    Divider()
                }
                .background(HeightReader(id: "problems"))
            }
            // The page at its full height in one scroll view, so that the window can fit it. A
            // grouped form scrolls by itself and would not tell its height.
            ScrollView {
                content(navigation.page)
                    .fixedSize(horizontal: false, vertical: true)
                    .background(HeightReader(id: "page"))
            }
        }
        .frame(width: SettingsWindowLayout.width)
        .onPreferenceChange(HeightKey.self) { heights in
            MainActor.assumeIsolated { fit(heights.values.reduce(0, +)) }
        }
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
        case .general:
            SettingsGeneralPage(
                store: store, updates: updates, confirm: { confirming = $0 },
                present: { activePluginSheet = $0 })
        case .keys: SettingsKeysPage(store: store, confirm: { confirming = $0 })
        case .punctuation: SettingsPunctuationPage(store: store)
        case .dictionary: SettingsDictionaryPage(store: store, confirm: { confirming = $0 })
        case .plugins:
            SettingsPluginsPage(
                store: store, confirm: { confirming = $0 }, present: { activePluginSheet = $0 })
        }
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
}

/// The heights of the parts of the settings window, by name.
private struct HeightKey: PreferenceKey {
    static let defaultValue: [String: CGFloat] = [:]

    static func reduce(value: inout [String: CGFloat], nextValue: () -> [String: CGFloat]) {
        value.merge(nextValue()) { $1 }
    }
}

private struct HeightReader: View {
    let id: String

    var body: some View {
        GeometryReader { proxy in
            Color.clear.preference(key: HeightKey.self, value: [id: proxy.size.height])
        }
    }
}
