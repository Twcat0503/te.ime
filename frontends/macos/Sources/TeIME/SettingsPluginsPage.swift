import SettingsModel
import SwiftUI
import UniformTypeIdentifiers

struct SettingsPluginsPage: SettingsRows {
    @ObservedObject var store: SettingsStore
    let confirm: (SettingsView.Confirmation) -> Void
    let present: (SettingsView.PluginSheet) -> Void
    @State private var isPluginDropTargeted = false

    var body: some View {
        Form {
            ProblemsSection(store: store)
            Section {
                HStack(spacing: 8) {
                    if let imeDir = store.imeDirURL {
                        button("外掛目錄…") {
                            present(.catalog(imeDirURL: imeDir))
                        }
                    }
                    button("從資料夾安裝…") {
                        if let url = choosePluginFolderPanel(),
                            let inspected = store.inspectPluginFolder(url)
                        {
                            confirm(.installPlugin(inspected))
                        }
                    }
                    Menu {
                        button("重新整理") { store.reloadPlugins() }
                        button("開啟資料夾") { store.openPluginsFolder() }
                    } label: {
                        Text(verbatim: "其他…")
                    }
                    .fixedSize()
                    .accessibilityLabel(Text(verbatim: "外掛的其他操作"))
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
                                    homepageLine(homepage)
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
                                present(
                                    .sync(
                                        programURL: URL(fileURLWithPath: programPath),
                                        imeDirURL: imeDir))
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
                            confirm(.removePlugin(plugin))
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
                    confirm(.installPlugin(inspected))
                }
            }
        }
    }

    /// The address comes from the plugin, so only a web page is opened.
    @ViewBuilder
    private func homepageLine(_ homepage: String) -> some View {
        if let url = SettingsText.webURL(homepage) {
            Button {
                store.openPage(url)
            } label: {
                Text(verbatim: homepage)
                    .font(.caption2)
            }
            .buttonStyle(.link)
        } else {
            Text(verbatim: homepage)
                .font(.caption2)
                .foregroundStyle(.secondary)
                .textSelection(.enabled)
        }
    }
}
