import Foundation
import SettingsModel
import SwiftUI

@MainActor
final class PluginCatalogViewModel: ObservableObject {
    enum PendingInstall: Identifiable {
        case catalog(CatalogPlugin, officialCatalog: Bool)
        case thirdParty(InspectedSource, spec: String, sha256: String)

        var id: String {
            switch self {
            case .catalog(let plugin, _):
                return "catalog:\(plugin.id)"
            case .thirdParty(let info, _, _):
                return "thirdParty:\(info.id)"
            }
        }

        var title: String {
            switch self {
            case .catalog(let plugin, _):
                if plugin.updateAvailable { return "確認更新外掛" }
                if plugin.installed { return "確認重新安裝外掛" }
                return "確認安裝外掛"
            case .thirdParty:
                return "確認從第三方來源安裝外掛"
            }
        }

        var actionLabel: String {
            switch self {
            case .catalog(let plugin, _):
                if plugin.updateAvailable { return "更新" }
                if plugin.installed { return "重新安裝" }
                return "安裝"
            case .thirdParty(let info, _, _):
                return info.installed ? "覆蓋安裝" : "確認安裝"
            }
        }

        var detailMessage: String {
            switch self {
            case .catalog(let plugin, let officialCatalog):
                return CatalogModel.confirmCatalogInstallMessage(
                    plugin, officialCatalog: officialCatalog)
            case .thirdParty(let info, _, _):
                return CatalogModel.confirmThirdPartyMessage(info)
            }
        }
    }

    let imeDirURL: URL

    @Published var catalogURLInput = CatalogModel.officialCatalogURL
    @Published var catalog: CatalogResponse?
    @Published var isBusy = false
    @Published var statusText = "正在載入外掛目錄…"
    @Published var errorMessage: String?
    @Published var showThirdPartySection = false
    @Published var thirdPartySpec = ""
    @Published var thirdPartySha256 = ""
    @Published var inspectedSource: InspectedSource?
    @Published var pendingInstall: PendingInstall?

    init(imeDirURL: URL) {
        self.imeDirURL = imeDirURL
    }

    func loadCatalog() {
        let trimmed = catalogURLInput.trimmingCharacters(in: .whitespacesAndNewlines)
        let targetURL = trimmed.isEmpty ? CatalogModel.officialCatalogURL : trimmed
        catalogURLInput = targetURL
        isBusy = true
        errorMessage = nil
        statusText = "正在下載並驗證外掛目錄…"

        Task {
            defer { isBusy = false }
            do {
                let response = try await PluginCatalogClient.fetchCatalog(
                    imeDirURL: imeDirURL,
                    catalogURL: targetURL
                )
                catalog = response
                let updatedText = response.updated.map { "・更新日期 \($0)" } ?? ""
                statusText =
                    "目標平台：\(response.target)・共 \(response.plugins.count) 個項目\(updatedText)"
            } catch {
                errorMessage = error.localizedDescription
                statusText = "無法載入目錄"
            }
        }
    }

    func resetToOfficial() {
        catalogURLInput = CatalogModel.officialCatalogURL
        loadCatalog()
    }

    func requestInstall(_ plugin: CatalogPlugin) {
        let officialCatalog = catalog?.official ?? false
        pendingInstall = .catalog(plugin, officialCatalog: officialCatalog)
    }

    func inspectThirdParty() {
        let spec = thirdPartySpec.trimmingCharacters(in: .whitespacesAndNewlines)
        let sha = thirdPartySha256.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !spec.isEmpty else {
            errorMessage = "請先輸入 GitHub 來源（github:owner/repo）或 HTTPS zip 網址。"
            return
        }
        guard sha.count == 64 else {
            errorMessage = "請輸入完整的 64 字元十六進位 SHA-256 雜湊值以驗證下載檔案。"
            return
        }
        isBusy = true
        errorMessage = nil
        inspectedSource = nil
        statusText = "正在下載並檢查第三方外掛…"

        Task {
            defer { isBusy = false }
            do {
                let inspected = try await PluginCatalogClient.inspectSource(
                    imeDirURL: imeDirURL,
                    spec: spec,
                    sha256: sha
                )
                inspectedSource = inspected
                statusText = "檢查完成：\(inspected.name)（\(inspected.version)）"
            } catch {
                errorMessage = error.localizedDescription
                statusText = "第三方外掛檢查失敗"
            }
        }
    }

    func requestThirdPartyInstall() {
        guard let info = inspectedSource else { return }
        let spec = thirdPartySpec.trimmingCharacters(in: .whitespacesAndNewlines)
        let sha = thirdPartySha256.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        pendingInstall = .thirdParty(info, spec: spec, sha256: sha)
    }

    func performPendingInstall(_ pending: PendingInstall) {
        pendingInstall = nil
        isBusy = true
        errorMessage = nil
        statusText = "正在下載、驗證 SHA-256 並安裝外掛…"

        Task {
            defer { isBusy = false }
            do {
                let result: CatalogInstallResult
                switch pending {
                case .catalog(let plugin, _):
                    let url = catalogURLInput.trimmingCharacters(in: .whitespacesAndNewlines)
                    result = try await PluginCatalogClient.installFromCatalog(
                        imeDirURL: imeDirURL,
                        id: plugin.id,
                        catalogURL: url,
                        overwrite: plugin.installed || plugin.updateAvailable
                    )
                case .thirdParty(let info, let spec, let sha):
                    result = try await PluginCatalogClient.installSource(
                        imeDirURL: imeDirURL,
                        spec: spec,
                        sha256: sha,
                        overwrite: info.installed
                    )
                    inspectedSource = nil
                }
                statusText = "已安裝：\(result.name)（\(result.version)）"
                loadCatalog()
            } catch {
                errorMessage = error.localizedDescription
                statusText = "安裝失敗"
            }
        }
    }
}

struct PluginCatalogView: View {
    @Environment(\.dismiss) private var dismiss
    @StateObject private var model: PluginCatalogViewModel

    init(imeDirURL: URL) {
        _model = StateObject(wrappedValue: PluginCatalogViewModel(imeDirURL: imeDirURL))
    }

    private var confirmationShown: Binding<Bool> {
        Binding(
            get: { model.pendingInstall != nil },
            set: { if !$0 { model.pendingInstall = nil } }
        )
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                Text(verbatim: "官方與已驗證外掛目錄")
                    .font(.headline)
                Spacer()
                if model.isBusy {
                    ProgressView()
                        .controlSize(.small)
                }
                Button("重新整理") {
                    model.loadCatalog()
                }
                .disabled(model.isBusy)
                Button("關閉") {
                    dismiss()
                }
                .keyboardShortcut(.cancelAction)
            }

            HStack(spacing: 8) {
                TextField("目錄網址", text: $model.catalogURLInput)
                    .textFieldStyle(.roundedBorder)
                Button("載入目錄") {
                    model.loadCatalog()
                }
                .disabled(model.isBusy)
                Button("官方目錄") {
                    model.resetToOfficial()
                }
                .disabled(model.isBusy)
            }

            if let catalog = model.catalog, !catalog.official {
                HStack(spacing: 6) {
                    Image(systemName: "exclamationmark.triangle.fill")
                        .foregroundStyle(.orange)
                        .accessibilityHidden(true)
                    Text(verbatim: "非官方目錄：所有條目皆已降級為「第三方」，安裝前請確認來源與雜湊。")
                        .font(.caption)
                }
                .padding(8)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(Color.orange.opacity(0.12))
                .cornerRadius(6)
            }

            if let errorMessage = model.errorMessage {
                Text(verbatim: errorMessage)
                    .font(.caption)
                    .foregroundStyle(.red)
                    .textSelection(.enabled)
            }

            Text(verbatim: model.statusText)
                .font(.caption)
                .foregroundStyle(.secondary)

            List {
                if let plugins = model.catalog?.plugins {
                    if plugins.isEmpty {
                        Text(verbatim: "目錄內目前沒有可用的外掛。")
                            .foregroundStyle(.secondary)
                    }
                    ForEach(plugins) { plugin in
                        pluginRow(plugin)
                    }
                }
            }
            .listStyle(.inset)
            .frame(minHeight: 240)

            DisclosureGroup("進階：從第三方來源安裝（GitHub Release / HTTPS zip）…", isExpanded: $model.showThirdPartySection) {
                VStack(alignment: .leading, spacing: 8) {
                    Text(verbatim: "僅建議進階使用者使用。必須填寫預期的 64 字元 SHA-256；te.ime 會驗證雜湊並檢查 ZIP 結構，不會自動執行外部程式。")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                    HStack(spacing: 8) {
                        TextField("github:owner/repo 或 https://.../plugin.zip", text: $model.thirdPartySpec)
                            .textFieldStyle(.roundedBorder)
                        TextField("SHA-256（必填 64 字元 hex）", text: $model.thirdPartySha256)
                            .textFieldStyle(.roundedBorder)
                        Button("檢查來源") {
                            model.inspectThirdParty()
                        }
                        .disabled(model.isBusy)
                    }
                    if let info = model.inspectedSource {
                        HStack(alignment: .center, spacing: 10) {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(verbatim: "\(info.name)（\(info.id)，\(info.version)）")
                                    .font(.subheadline.weight(.medium))
                                Text(
                                    verbatim:
                                        "\(CatalogModel.kindLabel(info.kind))・授權 \(info.license)・SHA-256 \(info.sha256)"
                                )
                                .font(.caption)
                                .foregroundStyle(.secondary)
                            }
                            Spacer()
                            Button(info.installed ? "覆蓋安裝…" : "安裝此外掛…") {
                                model.requestThirdPartyInstall()
                            }
                            .buttonStyle(.borderedProminent)
                            .disabled(model.isBusy)
                        }
                        .padding(8)
                        .background(Color.secondary.opacity(0.08))
                        .cornerRadius(6)
                    }
                }
                .padding(.top, 6)
            }
        }
        .padding(16)
        .frame(minWidth: 680, minHeight: 520)
        .onAppear {
            if model.catalog == nil {
                model.loadCatalog()
            }
        }
        .confirmationDialog(
            Text(verbatim: model.pendingInstall?.title ?? ""),
            isPresented: confirmationShown,
            titleVisibility: .visible,
            presenting: model.pendingInstall
        ) { pending in
            Button {
                model.performPendingInstall(pending)
            } label: {
                Text(verbatim: pending.actionLabel)
            }
            Button(role: .cancel) {
            } label: {
                Text(verbatim: "取消")
            }
        } message: { pending in
            Text(verbatim: pending.detailMessage)
        }
    }

    @ViewBuilder
    private func pluginRow(_ plugin: CatalogPlugin) -> some View {
        HStack(alignment: .top, spacing: 12) {
            VStack(alignment: .leading, spacing: 4) {
                HStack(spacing: 6) {
                    Text(verbatim: plugin.name)
                        .font(.headline)
                    Text(verbatim: plugin.version)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                    badge(CatalogModel.trustLabel(plugin.trust), highlighted: plugin.trust == "official")
                    badge(CatalogModel.kindLabel(plugin.kind), highlighted: false)
                    if plugin.updateAvailable {
                        badge("有更新", highlighted: true)
                    } else if plugin.installed {
                        badge("已安裝", highlighted: false)
                    }
                }
                let sizeLabel = CatalogModel.formatBytes(plugin.size)
                let meta = [
                    "授權 \(plugin.license)",
                    plugin.author.map { "作者 \($0)" },
                    sizeLabel.isEmpty ? nil : sizeLabel,
                    plugin.installedVersion.map { "本機版本 \($0)" },
                ]
                .compactMap { $0 }
                .joined(separator: "・")
                if !meta.isEmpty {
                    Text(verbatim: meta)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                if let desc = plugin.description, !desc.isEmpty {
                    Text(verbatim: desc)
                        .font(.caption)
                }
                if let homepage = plugin.homepage, !homepage.isEmpty {
                    Text(verbatim: homepage)
                        .font(.caption2)
                        .foregroundStyle(.secondary)
                        .textSelection(.enabled)
                }
                if !plugin.supported {
                    Text(verbatim: "此平台目前無預編譯下載包。")
                        .font(.caption)
                        .foregroundStyle(.orange)
                }
            }
            Spacer()
            Button {
                model.requestInstall(plugin)
            } label: {
                Text(
                    verbatim: plugin.updateAvailable
                        ? "更新"
                        : (plugin.installed ? "重新安裝" : "安裝")
                )
            }
            .buttonStyle(.borderedProminent)
            .controlSize(.small)
            .disabled(model.isBusy || !plugin.supported)
        }
        .padding(.vertical, 4)
    }

    private func badge(_ text: String, highlighted: Bool) -> some View {
        Text(verbatim: text)
            .font(.caption2)
            .padding(.horizontal, 6)
            .padding(.vertical, 2)
            .background(
                highlighted ? Color.accentColor.opacity(0.16) : Color.secondary.opacity(0.12)
            )
            .cornerRadius(4)
    }
}
