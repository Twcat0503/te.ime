import AppKit
import SettingsModel
import SwiftUI

@MainActor
final class SyncSettingsViewModel: ObservableObject {
    @Published var status: SyncStatus?
    @Published var busy = false
    @Published var feedback = ""
    @Published var alertMessage: String?

    // Setup fields
    @Published var isHub = false
    @Published var target = ""
    @Published var serverSecret = ""
    @Published var passphrase = ""
    @Published var confirmPassphrase = ""

    // Dashboard editable options
    @Published var optSettings = true
    @Published var optKeymaps = true
    @Published var optCustomWords = true
    @Published var optLearned = true
    @Published var quickLocalChecks = Array(repeating: false, count: SyncModel.quickLocalKeys.count)
    @Published var extraLocalText = ""
    @Published var autostartEnabled = false
    @Published var autostartEvery: UInt64 = 300

    private let client: SyncClient

    init(programURL: URL, imeDirURL: URL) {
        self.client = SyncClient(programURL: programURL, imeDirURL: imeDirURL)
    }

    func loadStatus() async {
        busy = true
        feedback = "正在讀取同步狀態…"
        defer { busy = false }
        do {
            let loaded = try await client.status()
            apply(status: loaded)
            feedback = "已更新同步狀態。"
        } catch {
            feedback = error.localizedDescription
            alertMessage = error.localizedDescription
        }
    }

    func setupSync() async {
        let trimmedTarget = target.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmedTarget.isEmpty else {
            alertMessage = isHub ? "請輸入 te-hub 伺服器網址。" : "請選擇或輸入共用資料夾路徑。"
            return
        }
        if isHub && serverSecret.isEmpty {
            alertMessage = "請輸入 te-hub 的 Server Secret。"
            return
        }
        guard !passphrase.isEmpty else {
            alertMessage = "請輸入端對端加密密碼。"
            return
        }

        busy = true
        feedback = "正在檢查同步群組…"
        defer { busy = false }

        do {
            let exists = try await client.groupExists(
                isHub: isHub, target: trimmedTarget, serverSecret: serverSecret)
            if !exists {
                if confirmPassphrase.isEmpty {
                    let msg = "目標位置尚無同步群組。首次建立新群組時，請在「確認密碼」再次輸入相同的端對端加密密碼。"
                    feedback = msg
                    alertMessage = msg
                    return
                }
                if passphrase != confirmPassphrase {
                    let msg = "兩次輸入的端對端加密密碼不一致。"
                    feedback = msg
                    alertMessage = msg
                    return
                }
            } else if !confirmPassphrase.isEmpty && passphrase != confirmPassphrase {
                let msg = "兩次輸入的端對端加密密碼不一致。"
                feedback = msg
                alertMessage = msg
                return
            }

            feedback = "正在建立或加入同步群組…"
            let result = try await client.setup(
                isHub: isHub, target: trimmedTarget, serverSecret: serverSecret,
                passphrase: passphrase)
            serverSecret = ""
            passphrase = ""
            confirmPassphrase = ""

            let title = result.made ? "已建立新的同步群組。" : "已加入現有同步群組。"
            feedback =
                "\(title)\n金鑰保存：\(SyncModel.secretStorageLabel(result.secretStorage))\n\(SyncModel.describeReport(result.report))"
            let loaded = try await client.status()
            apply(status: loaded)
        } catch {
            feedback = error.localizedDescription
            alertMessage = error.localizedDescription
        }
    }

    func syncNow() async {
        busy = true
        feedback = "正在與遠端同步中…"
        defer { busy = false }
        do {
            let report = try await client.syncNow()
            feedback = SyncModel.describeReport(report)
            let loaded = try await client.status()
            apply(status: loaded)
        } catch {
            feedback = error.localizedDescription
            alertMessage = error.localizedDescription
        }
    }

    func saveConfig() async {
        let localSpec: String
        do {
            localSpec = try SyncModel.mergeLocalSettings(
                quick: quickLocalChecks, extra: extraLocalText)
        } catch {
            alertMessage = error.localizedDescription
            return
        }

        busy = true
        feedback = "正在儲存同步設定…"
        defer { busy = false }
        do {
            let updated = try await client.saveConfig(
                settings: optSettings,
                keymaps: optKeymaps,
                customWords: optCustomWords,
                learned: optLearned,
                localSpec: localSpec)
            status?.options = updated
            applyOptions(updated)
            feedback = "已儲存同步項目與本機專屬欄位設定。"
        } catch {
            feedback = error.localizedDescription
            alertMessage = error.localizedDescription
        }
    }

    func applyAutostart() async {
        busy = true
        feedback = autostartEnabled ? "正在更新背景自動同步排程…" : "正在停用背景自動同步排程…"
        defer { busy = false }
        do {
            let res = try await client.setAutostart(enabled: autostartEnabled, every: autostartEvery)
            if let auto = res.autostart {
                status?.autostart = auto
                autostartEnabled = auto.enabled
                autostartEvery = auto.every ?? 300
            }
            feedback = res.message
        } catch {
            feedback = error.localizedDescription
            alertMessage = error.localizedDescription
        }
    }

    func forget() async {
        busy = true
        feedback = "正在清除本機同步設定…"
        defer { busy = false }
        do {
            let res = try await client.forget()
            target = ""
            serverSecret = ""
            passphrase = ""
            confirmPassphrase = ""
            feedback = res.message
            let loaded = try await client.status()
            apply(status: loaded)
        } catch {
            feedback = error.localizedDescription
            alertMessage = error.localizedDescription
        }
    }

    private func apply(status: SyncStatus) {
        self.status = status
        applyOptions(status.options)
        autostartEnabled = status.autostart.enabled
        autostartEvery = status.autostart.every ?? 300
    }

    private func applyOptions(_ options: SyncOptions) {
        optSettings = options.settings
        optKeymaps = options.keymaps
        optCustomWords = options.customWords
        optLearned = options.learned
        let split = SyncModel.splitLocalSettings(options.localSettings)
        quickLocalChecks = split.quick
        extraLocalText = split.extra
    }
}

struct SyncSettingsView: View {
    @StateObject private var vm: SyncSettingsViewModel
    @Environment(\.dismiss) private var dismiss
    @State private var confirmingForget = false

    init(programURL: URL, imeDirURL: URL) {
        _vm = StateObject(
            wrappedValue: SyncSettingsViewModel(programURL: programURL, imeDirURL: imeDirURL))
    }

    var body: some View {
        VStack(spacing: 0) {
            header
            Divider()
            if let status = vm.status {
                if status.disabled {
                    disabledView
                } else if !status.configured {
                    setupView
                } else {
                    dashboardView(status)
                }
            } else {
                VStack(spacing: 12) {
                    Spacer()
                    ProgressView()
                    Text(verbatim: "正在讀取 te-sync 設定…")
                        .foregroundStyle(.secondary)
                    Spacer()
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
            if !vm.feedback.isEmpty {
                Divider()
                HStack {
                    Text(verbatim: vm.feedback)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                        .textSelection(.enabled)
                    Spacer()
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 8)
            }
            Divider()
            HStack {
                Spacer()
                Button {
                    dismiss()
                } label: {
                    Text(verbatim: "關閉")
                }
                .keyboardShortcut(.cancelAction)
            }
            .padding(12)
        }
        .frame(width: 580, height: 620)
        .task {
            await vm.loadStatus()
        }
        .confirmationDialog(
            Text(verbatim: "確定要清除本機同步設定並從 Keychain 移除密碼嗎？"),
            isPresented: $confirmingForget,
            titleVisibility: .visible
        ) {
            Button(role: .destructive) {
                Task { await vm.forget() }
            } label: {
                Text(verbatim: "清除設定")
            }
            Button(role: .cancel) {
            } label: {
                Text(verbatim: "取消")
            }
        } message: {
            Text(verbatim: "遠端共用資料夾或伺服器內的同步資料與您本機的輸入法詞庫不會被刪除，之後可再次加入。")
        }
        .alert(
            Text(verbatim: "跨裝置同步"),
            isPresented: Binding(
                get: { vm.alertMessage != nil },
                set: { if !$0 { vm.alertMessage = nil } }
            ),
            presenting: vm.alertMessage
        ) { _ in
            Button {
            } label: {
                Text(verbatim: "好")
            }
        } message: { message in
            Text(verbatim: message)
        }
    }

    private var header: some View {
        HStack {
            VStack(alignment: .leading, spacing: 2) {
                Text(verbatim: "跨裝置同步設定（te-sync）")
                    .font(.headline)
                Text(verbatim: bannerText)
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            Spacer()
            if vm.busy {
                ProgressView()
                    .controlSize(.small)
            }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 12)
    }

    private var bannerText: String {
        guard let status = vm.status else { return "讀取同步狀態中…" }
        if status.disabled { return "「跨裝置同步」外掛目前在設定檔中已停用。" }
        if !status.configured { return "尚未設定同步群組。" }
        let backendLabel = status.backend == "hub" ? "te-hub" : "共用資料夾"
        return "已啟用（\(backendLabel)：\(status.target)）"
    }

    private var disabledView: some View {
        Form {
            Section {
                Text(verbatim: "請回到「外掛」分頁開啟「跨裝置同步 (sync)」開關後，再按「重新檢查」。")
                    .foregroundStyle(.secondary)
                Button {
                    Task { await vm.loadStatus() }
                } label: {
                    Text(verbatim: "重新檢查")
                }
                .disabled(vm.busy)
            }
        }
        .formStyle(.grouped)
    }

    private var setupView: some View {
        Form {
            Section {
                Picker("同步方式", selection: $vm.isHub) {
                    Text(verbatim: "共用資料夾（iCloud Drive / Dropbox / Google Drive）").tag(false)
                    Text(verbatim: "Self-hosted te-hub（HTTP / HTTPS）").tag(true)
                }
                .pickerStyle(.radioGroup)
                HStack {
                    TextField("目標位置", text: $vm.target, prompt: Text(verbatim: vm.isHub ? "https://hub.example.com" : "資料夾路徑"))
                    if !vm.isHub {
                        Button {
                            if let url = chooseFolder() {
                                vm.target = url.path
                            }
                        } label: {
                            Text(verbatim: "瀏覽資料夾…")
                        }
                    }
                }
                if vm.isHub {
                    SecureField("Server Secret", text: $vm.serverSecret)
                }
                SecureField("端對端加密密碼", text: $vm.passphrase)
                SecureField("確認密碼（首次建立新群組時必填）", text: $vm.confirmPassphrase)
            } footer: {
                Text(verbatim: "金鑰優先安全儲存在 macOS Keychain；密碼透過標準輸入傳給 te-sync，不會出現在處理程序參數。")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }

            Section {
                Button {
                    Task { await vm.setupSync() }
                } label: {
                    Text(verbatim: "連線並設定同步")
                }
                .disabled(vm.busy)
            }
        }
        .formStyle(.grouped)
    }

    private func dashboardView(_ status: SyncStatus) -> some View {
        Form {
            Section {
                LabeledContent("裝置名稱") { Text(verbatim: status.device) }
                LabeledContent("目標位置") {
                    Text(verbatim: "[\(status.backend == "hub" ? "te-hub" : "共用資料夾")] \(status.target)")
                        .textSelection(.enabled)
                }
                LabeledContent("上次同步") { Text(verbatim: formatLastSync(status.lastSync)) }
                LabeledContent("金鑰保存") { Text(verbatim: SyncModel.secretStorageLabel(status.secretStorage)) }
                LabeledContent("同步設定目錄") {
                    Text(verbatim: status.imeDir)
                        .font(.caption)
                        .textSelection(.enabled)
                }
                HStack(spacing: 8) {
                    Button {
                        Task { await vm.syncNow() }
                    } label: {
                        Text(verbatim: "立即同步")
                    }
                    .buttonStyle(.borderedProminent)
                    .disabled(vm.busy)
                    Button {
                        Task { await vm.loadStatus() }
                    } label: {
                        Text(verbatim: "重新整理")
                    }
                    .disabled(vm.busy)
                    Spacer()
                    Button(role: .destructive) {
                        confirmingForget = true
                    } label: {
                        Text(verbatim: "清除設定並忘記金鑰…")
                    }
                    .disabled(vm.busy)
                }
            }

            Section("同步內容開關") {
                Toggle("使用者設定 (settings.ini)", isOn: $vm.optSettings)
                Toggle("自訂鍵位 (keymaps)", isOn: $vm.optKeymaps)
                Toggle("自訂詞庫 (custom_words)", isOn: $vm.optCustomWords)
                Toggle("記住的詞與個人詞頻 (learned)", isOn: $vm.optLearned)
            }

            Section {
                ForEach(Array(SyncModel.quickLocalKeys.enumerated()), id: \.element.id) { index, item in
                    Toggle(item.label, isOn: $vm.quickLocalChecks[index])
                }
                TextField(
                    "其他本機欄位",
                    text: $vm.extraLocalText,
                    prompt: Text(verbatim: "逗號分隔，例如 switch_notice, font_scale"))
                Button {
                    Task { await vm.saveConfig() }
                } label: {
                    Text(verbatim: "套用同步與本機設定")
                }
                .disabled(vm.busy)
            } header: {
                Text(verbatim: "保留本機、不同步的設定欄位")
            } footer: {
                Text(verbatim: "勾選或列出的設定欄位僅保留在這台電腦上，修改它們不會觸發上傳。disabled_plugins 永遠只保留本機。")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }

            Section("背景自動同步排程") {
                Toggle("啟用背景自動同步", isOn: $vm.autostartEnabled)
                Picker("同步頻率", selection: $vm.autostartEvery) {
                    ForEach(SyncModel.intervalChoices) { choice in
                        Text(verbatim: choice.label).tag(choice.seconds)
                    }
                }
                Text(verbatim: status.autostart.enabled
                    ? "目前排程：已啟用（\(status.autostart.mechanism)）— \(status.autostart.detail)"
                    : "目前排程：未啟用（\(status.autostart.detail)）")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                Button {
                    Task { await vm.applyAutostart() }
                } label: {
                    Text(verbatim: "套用排程")
                }
                .disabled(vm.busy)
            }
        }
        .formStyle(.grouped)
    }

    private func chooseFolder() -> URL? {
        let panel = NSOpenPanel()
        panel.title = "選擇跨裝置同步共用資料夾"
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.allowsMultipleSelection = false
        panel.canCreateDirectories = true
        return panel.runModal() == .OK ? panel.url : nil
    }

    private func formatLastSync(_ ts: UInt64) -> String {
        guard ts > 0 else { return "尚未同步" }
        let elapsed = max(0, Int64(Date().timeIntervalSince1970) - Int64(ts))
        if elapsed < 60 { return "\(elapsed) 秒前（epoch \(ts)）" }
        if elapsed < 3600 { return "\(elapsed / 60) 分鐘前（epoch \(ts)）" }
        if elapsed < 86_400 { return "\(elapsed / 3600) 小時前（epoch \(ts)）" }
        return "\(elapsed / 86_400) 天前（epoch \(ts)）"
    }
}
