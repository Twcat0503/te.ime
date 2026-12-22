import Foundation
import SettingsModel
import SwiftUI

@MainActor
final class PluginCatalogViewModel: ObservableObject {
    enum PendingInstall: Identifiable {
        case catalog(CatalogPlugin)
        case thirdParty(InspectedSource, spec: String, sha256: String)

        var id: String {
            switch self {
            case .catalog(let plugin):
                return "catalog:\(plugin.id)"
            case .thirdParty(let info, _, _):
                return "thirdParty:\(info.id)"
            }
        }

        var title: String {
            switch self {
            case .catalog(let plugin):
                return "\(CatalogModel.installAction(plugin))「\(plugin.name)」？"
            case .thirdParty(let info, _, _):
                return "\(CatalogModel.sourceInstallAction(info))第三方外掛「\(info.name)」？"
            }
        }

        var actionLabel: String {
            switch self {
            case .catalog(let plugin):
                return CatalogModel.installAction(plugin)
            case .thirdParty(let info, _, _):
                return CatalogModel.sourceInstallAction(info)
            }
        }

        var detailMessage: String {
            switch self {
            case .catalog(let plugin):
                return CatalogModel.confirmCatalogInstallMessage(plugin)
            case .thirdParty(let info, _, _):
                return CatalogModel.confirmThirdPartyMessage(info)
            }
        }
    }

    let imeDirURL: URL

    @Published var catalogURLInput = CatalogModel.officialCatalogURL
    @Published var catalog: CatalogResponse?
    @Published var isBusy = false
    /// A running step or its result. While it is nil the line shows the state of the catalog.
    @Published private var notice: String?
    @Published private var catalogStatus = "載入中…"
    @Published var errorMessage: String?
    @Published var showThirdPartySection = false
    @Published var thirdPartySpec = ""
    @Published var thirdPartySha256 = ""
    @Published var inspectedSource: InspectedSource?
    @Published var pendingInstall: PendingInstall?

    var statusText: String {
        notice ?? catalogStatus
    }

    init(imeDirURL: URL) {
        self.imeDirURL = imeDirURL
    }

    /// The address in the field; the official catalog's when the field is empty.
    private var targetURL: String {
        let trimmed = catalogURLInput.trimmingCharacters(in: .whitespacesAndNewlines)
        return trimmed.isEmpty ? CatalogModel.officialCatalogURL : trimmed
    }

    /// The address the rows came from. The field may have been edited since, or its address may
    /// have failed to load, and the rows and their trust labels belong only to this one.
    private var shownURL: String {
        catalog?.catalogUrl ?? targetURL
    }

    func loadCatalog() {
        let url = targetURL
        catalogURLInput = url
        isBusy = true
        errorMessage = nil
        notice = "載入中…"

        Task {
            defer { isBusy = false }
            await fetchCatalog(from: url)
            notice = nil
        }
    }

    /// Shows the catalog, or why it cannot be read.
    private func fetchCatalog(from url: String) async {
        do {
            let response = try await PluginCatalogClient.fetchCatalog(
                imeDirURL: imeDirURL,
                catalogURL: url
            )
            catalog = response
            catalogStatus = CatalogModel.statusLine(
                official: response.official, count: response.plugins.count)
        } catch {
            errorMessage = error.localizedDescription
            catalogStatus = "無法載入目錄"
        }
    }

    func resetToOfficial() {
        catalogURLInput = CatalogModel.officialCatalogURL
        loadCatalog()
    }

    func requestInstall(_ plugin: CatalogPlugin) {
        pendingInstall = .catalog(plugin)
    }

    func inspectThirdParty() {
        let spec = thirdPartySpec.trimmingCharacters(in: .whitespacesAndNewlines)
        let sha = thirdPartySha256.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !spec.isEmpty else {
            errorMessage = "請輸入網址"
            return
        }
        guard sha.count == 64 else {
            errorMessage = "SHA-256 必須是 64 個十六進位字元"
            return
        }
        isBusy = true
        errorMessage = nil
        inspectedSource = nil
        notice = "檢查中…"

        Task {
            defer { isBusy = false }
            do {
                inspectedSource = try await PluginCatalogClient.inspectSource(
                    imeDirURL: imeDirURL,
                    spec: spec,
                    sha256: sha
                )
                notice = nil
            } catch {
                errorMessage = error.localizedDescription
                notice = "無法檢查來源"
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
        notice = "安裝中…"

        Task {
            defer { isBusy = false }
            let result: CatalogInstallResult
            do {
                switch pending {
                case .catalog(let plugin):
                    result = try await PluginCatalogClient.installFromCatalog(
                        imeDirURL: imeDirURL,
                        id: plugin.id,
                        catalogURL: shownURL,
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
            } catch {
                errorMessage = error.localizedDescription
                notice = "無法安裝外掛"
                return
            }
            notice = "已安裝「\(result.name)」"
            // The rows show what is installed now; the line keeps the result.
            await fetchCatalog(from: shownURL)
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
                Text(verbatim: "外掛目錄")
                    .font(.headline)
                Spacer()
                if model.isBusy {
                    ProgressView()
                        .controlSize(.small)
                }
                Button("關閉") {
                    dismiss()
                }
                .keyboardShortcut(.cancelAction)
            }

            HStack(spacing: 8) {
                TextField("目錄網址", text: $model.catalogURLInput)
                    .textFieldStyle(.roundedBorder)
                Button("載入") {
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
                    Text(verbatim: "非官方目錄，未經 te.ime 審核。")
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
                        Text(verbatim: "沒有外掛")
                            .foregroundStyle(.secondary)
                    }
                    ForEach(plugins) { plugin in
                        pluginRow(plugin)
                    }
                }
            }
            .listStyle(.inset)
            .frame(minHeight: 240)

            DisclosureGroup("從網址安裝", isExpanded: $model.showThirdPartySection) {
                VStack(alignment: .leading, spacing: 8) {
                    HStack(spacing: 8) {
                        TextField("github:owner/repo 或 https://…/plugin.zip", text: $model.thirdPartySpec)
                            .textFieldStyle(.roundedBorder)
                        TextField("SHA-256", text: $model.thirdPartySha256)
                            .textFieldStyle(.roundedBorder)
                        Button("檢查") {
                            model.inspectThirdParty()
                        }
                        .disabled(model.isBusy)
                    }
                    if let info = model.inspectedSource {
                        HStack(alignment: .center, spacing: 10) {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(
                                    verbatim:
                                        "\(info.name)（\(CatalogModel.kindLabel(info.kind))，\(info.version)）"
                                )
                                .font(.subheadline.weight(.medium))
                                if !info.license.isEmpty {
                                    Text(verbatim: info.license)
                                        .font(.caption)
                                        .foregroundStyle(.secondary)
                                }
                            }
                            Spacer()
                            Button(CatalogModel.sourceInstallAction(info) + "…") {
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
                        badge("可更新", highlighted: true)
                    } else if plugin.installed {
                        badge("已安裝", highlighted: false)
                    }
                }
                let meta = CatalogModel.rowMeta(plugin)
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
                    Text(verbatim: "不支援")
                        .font(.caption)
                        .foregroundStyle(.orange)
                }
            }
            Spacer()
            Button {
                model.requestInstall(plugin)
            } label: {
                Text(verbatim: CatalogModel.installAction(plugin))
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
