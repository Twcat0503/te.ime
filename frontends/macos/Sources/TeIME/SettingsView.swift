import SettingsModel
import SwiftUI

/// The pages of docs/adr/0036-settings-tabs-and-shortcut-recording.md, each a grouped form like
/// System Settings, with the rows of the Windows window. Texts are verbatim, not Markdown, as
/// some hold `[` `]`. What the pages ask to confirm or open is presented here.
struct SettingsView: View {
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

    enum Sheet: Identifiable {
        case sync(programURL: URL, imeDirURL: URL)
        case catalog(imeDirURL: URL)
        case codeApps

        var id: String {
            switch self {
            case .sync(let programURL, let imeDirURL):
                return "sync:\(programURL.path):\(imeDirURL.path)"
            case .catalog(let imeDirURL):
                return "catalog:\(imeDirURL.path)"
            case .codeApps:
                return "codeApps"
            }
        }
    }

    private static let pageID = "page"

    @ObservedObject var store: SettingsStore
    @ObservedObject var navigation: SettingsNavigation
    @ObservedObject var updates: UpdateChecker
    let fit: @MainActor (CGFloat) -> Void
    @State private var confirming: Confirmation?
    @State private var activeSheet: Sheet?

    var body: some View {
        // The page at its full height in one scroll view, so that the window can fit it. A
        // grouped form scrolls by itself and would not tell its height.
        ScrollViewReader { proxy in
            ScrollView {
                content(navigation.page)
                    .fixedSize(horizontal: false, vertical: true)
                    .background(HeightReader())
                    .id(Self.pageID)
            }
            .onAppear { showUpdates(proxy) }
            .onChange(of: navigation.showsUpdates) { _ in showUpdates(proxy) }
        }
        .frame(width: SettingsWindowLayout.width)
        .onPreferenceChange(HeightKey.self) { height in
            MainActor.assumeIsolated { fit(height) }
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
        // An alert cannot appear over a sheet.
        .settingsMessage(store, enabled: activeSheet == nil)
        .sheet(
            item: $activeSheet,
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
            case .codeApps:
                SettingsCodeApps(store: store)
            }
        }
    }

    @ViewBuilder
    private func content(_ page: SettingsPage) -> some View {
        switch page {
        case .general:
            SettingsGeneralPage(
                store: store, updates: updates, confirm: { confirming = $0 },
                present: { activeSheet = $0 })
        case .keys: SettingsKeysPage(store: store, confirm: { confirming = $0 })
        case .punctuation: SettingsPunctuationPage(store: store)
        case .dictionary: SettingsDictionaryPage(store: store, confirm: { confirming = $0 })
        case .plugins:
            SettingsPluginsPage(
                store: store, confirm: { confirming = $0 }, present: { activeSheet = $0 })
        }
    }

    /// They are near the end of the 「一般」 page.
    private func showUpdates(_ proxy: ScrollViewProxy) {
        guard navigation.showsUpdates else { return }
        proxy.scrollTo(Self.pageID, anchor: .bottom)
        navigation.showsUpdates = false
    }

    private var confirmingShown: Binding<Bool> {
        Binding(get: { confirming != nil }, set: { if !$0 { confirming = nil } })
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

/// The height of the page at full length.
private struct HeightKey: PreferenceKey {
    static let defaultValue: CGFloat = 0

    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) {
        value = max(value, nextValue())
    }
}

private struct HeightReader: View {
    var body: some View {
        GeometryReader { proxy in
            Color.clear.preference(key: HeightKey.self, value: proxy.size.height)
        }
    }
}
