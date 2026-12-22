import AppKit
import SettingsModel
import SwiftUI

@MainActor
final class SyncSettingsViewModel: ObservableObject {
    struct Alert: Equatable {
        let title: String
        let message: String
    }

    @Published var status: SyncStatus?
    /// The last read of the status failed; the status line says so while there is no status.
    @Published var statusFailed = false
    @Published var busy = false
    @Published var feedback = ""
    @Published var alert: Alert?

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
        statusFailed = false
        feedback = "讀取中…"
        defer { busy = false }
        do {
            apply(status: try await client.status())
            feedback = ""
        } catch {
            statusFailed = true
            fail("無法讀取同步狀態", error)
        }
    }

    func setupSync() async {
        let trimmedTarget = target.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmedTarget.isEmpty else {
            warn(isHub ? "請輸入 hub 網址" : "請選擇資料夾")
            return
        }
        if isHub && serverSecret.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            warn("請輸入 hub 密鑰")
            return
        }
        guard !passphrase.isEmpty else {
            warn("請輸入同步密碼")
            return
        }

        busy = true
        feedback = "檢查中…"
        defer { busy = false }

        let exists: Bool
        do {
            exists = try await client.groupExists(
                isHub: isHub, target: trimmedTarget, serverSecret: serverSecret)
        } catch {
            fail("無法檢查同步群組", error)
            return
        }
        if !exists && confirmPassphrase.isEmpty {
            warn("第一台裝置請再輸入一次密碼")
            return
        }
        if !confirmPassphrase.isEmpty && passphrase != confirmPassphrase {
            warn("兩次輸入的密碼不同")
            return
        }

        feedback = "設定中…"
        let result: SyncSetupResult
        do {
            result = try await client.setup(
                isHub: isHub, target: trimmedTarget, serverSecret: serverSecret,
                passphrase: passphrase)
        } catch {
            // The device has joined when only its first sync failed.
            if let joined = try? await client.status(), joined.configured {
                apply(status: joined)
                serverSecret = ""
                passphrase = ""
                confirmPassphrase = ""
            }
            fail("無法設定同步", error)
            return
        }
        serverSecret = ""
        passphrase = ""
        confirmPassphrase = ""

        let title = result.made ? "已建立同步群組" : "已加入同步群組"
        feedback = "\(title)\n\(SyncModel.describeReport(result.report))"
        await reloadStatus()
    }

    func syncNow() async {
        busy = true
        feedback = "同步中…"
        defer { busy = false }
        do {
            feedback = SyncModel.describeReport(try await client.syncNow())
        } catch {
            fail("無法同步", error)
            return
        }
        await reloadStatus(keepingChoices: true)
    }

    func saveConfig() async {
        let localSpec: String
        do {
            localSpec = try SyncModel.mergeLocalSettings(
                quick: quickLocalChecks, extra: extraLocalText)
        } catch {
            fail("無法儲存", error)
            return
        }

        busy = true
        feedback = "儲存中…"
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
            feedback = "已儲存"
        } catch {
            fail("無法儲存", error)
        }
    }

    func applyAutostart() async {
        busy = true
        feedback = "套用中…"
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
            fail("無法設定自動同步", error)
        }
    }

    func forget() async {
        busy = true
        feedback = "停止中…"
        defer { busy = false }
        do {
            let res = try await client.forget()
            target = ""
            serverSecret = ""
            passphrase = ""
            confirmPassphrase = ""
            feedback = res.message
        } catch {
            fail("無法停止同步", error)
            return
        }
        await reloadStatus()
    }

    /// An action changes the last sync or the setup: the status is read again, and the line
    /// keeps what the action reported.
    /// `keepingChoices`: choices not applied yet stay as they are.
    private func reloadStatus(keepingChoices: Bool = false) async {
        do {
            let latest = try await client.status()
            if keepingChoices {
                status = latest
            } else {
                apply(status: latest)
            }
        } catch {
            fail("無法讀取同步狀態", error)
        }
    }

    func openHubGuide() {
        if !NSWorkspace.shared.open(SyncModel.hubGuideURL) {
            alert = Alert(
                title: "無法開啟瀏覽器", message: SyncModel.hubGuideURL.absoluteString)
        }
    }

    /// Input that is missing or does not match; nothing was sent to te-sync.
    private func warn(_ message: String) {
        feedback = message
        alert = Alert(title: "跨裝置同步", message: message)
    }

    private func fail(_ title: String, _ error: Error) {
        feedback = error.localizedDescription
        alert = Alert(title: title, message: error.localizedDescription)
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

/// The system's round question mark. SwiftUI's own `HelpLink` needs macOS 14.
private struct HelpButton: NSViewRepresentable {
    let label: String
    let action: () -> Void

    func makeCoordinator() -> Coordinator {
        Coordinator(action: action)
    }

    func makeNSView(context: Context) -> NSButton {
        let button = NSButton(
            title: "", target: context.coordinator, action: #selector(Coordinator.pressed))
        button.bezelStyle = .helpButton
        button.toolTip = label
        button.setAccessibilityLabel(label)
        return button
    }

    func updateNSView(_ button: NSButton, context: Context) {
        context.coordinator.action = action
    }

    @MainActor
    final class Coordinator: NSObject {
        var action: () -> Void

        init(action: @escaping () -> Void) {
            self.action = action
        }

        @objc func pressed() {
            action()
        }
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
            } else if vm.statusFailed {
                failedView
            } else {
                VStack {
                    if vm.busy {
                        ProgressView()
                    }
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
            Text(verbatim: "停止同步這台裝置？"),
            isPresented: $confirmingForget,
            titleVisibility: .visible
        ) {
            Button(role: .destructive) {
                Task { await vm.forget() }
            } label: {
                Text(verbatim: "停止同步")
            }
            Button(role: .cancel) {
            } label: {
                Text(verbatim: "取消")
            }
        } message: {
            Text(verbatim: "已同步的資料與本機的詞都會保留。")
        }
        .alert(
            Text(verbatim: vm.alert?.title ?? ""),
            isPresented: Binding(
                get: { vm.alert != nil },
                set: { if !$0 { vm.alert = nil } }
            ),
            presenting: vm.alert
        ) { _ in
            Button {
            } label: {
                Text(verbatim: "好")
            }
        } message: { alert in
            Text(verbatim: alert.message)
        }
    }

    private var header: some View {
        HStack {
            VStack(alignment: .leading, spacing: 2) {
                Text(verbatim: "跨裝置同步")
                    .font(.headline)
                Text(verbatim: statusLine)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .truncationMode(.middle)
                    .textSelection(.enabled)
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

    private var statusLine: String {
        guard let status = vm.status else { return vm.statusFailed ? "無法讀取同步狀態" : "讀取中…" }
        if status.disabled { return "已停用" }
        if !status.configured { return "尚未設定" }
        return "\(status.backend == "hub" ? "自架 hub" : "共用資料夾")：\(status.target)"
    }

    private var reloadButton: some View {
        Button {
            Task { await vm.loadStatus() }
        } label: {
            Text(verbatim: "重新整理")
        }
        .disabled(vm.busy)
    }

    private var failedView: some View {
        Form {
            Section {
                reloadButton
            }
        }
        .formStyle(.grouped)
    }

    private var disabledView: some View {
        Form {
            Section {
                Text(verbatim: "請先在「外掛」啟用")
                    .foregroundStyle(.secondary)
                reloadButton
            }
        }
        .formStyle(.grouped)
    }

    private var setupView: some View {
        let targetLabel = vm.isHub ? "hub 網址" : "資料夾"
        let targetPrompt: Text? = vm.isHub ? Text(verbatim: "https://hub.example.com") : nil
        return Form {
            Section {
                Picker("同步方式", selection: $vm.isHub) {
                    Text(verbatim: "共用資料夾").tag(false)
                    Text(verbatim: "自架 hub").tag(true)
                }
                .pickerStyle(.radioGroup)
                HStack {
                    TextField(targetLabel, text: $vm.target, prompt: targetPrompt)
                    if !vm.isHub {
                        Button {
                            if let url = chooseFolder() {
                                vm.target = url.path
                            }
                        } label: {
                            Text(verbatim: "瀏覽…")
                        }
                    } else {
                        HelpButton(label: "hub 架設說明") { vm.openHubGuide() }
                            .fixedSize()
                    }
                }
                if vm.isHub {
                    SecureField("hub 密鑰", text: $vm.serverSecret)
                }
                SecureField("同步密碼", text: $vm.passphrase)
                SecureField(
                    "確認密碼", text: $vm.confirmPassphrase,
                    prompt: Text(verbatim: "第一台裝置才要填"))
            }

            Section {
                Button {
                    Task { await vm.setupSync() }
                } label: {
                    Text(verbatim: "開始同步")
                }
                .keyboardShortcut(.defaultAction)
                .disabled(vm.busy)
            }
        }
        .formStyle(.grouped)
    }

    private func dashboardView(_ status: SyncStatus) -> some View {
        Form {
            Section {
                LabeledContent("上次同步") {
                    Text(
                        verbatim: SyncModel.describeLastSync(
                            status.lastSync, now: UInt64(Date().timeIntervalSince1970)))
                }
                HStack(spacing: 8) {
                    Button {
                        Task { await vm.syncNow() }
                    } label: {
                        Text(verbatim: "立即同步")
                    }
                    .buttonStyle(.borderedProminent)
                    .disabled(vm.busy)
                    reloadButton
                    Spacer()
                    Button(role: .destructive) {
                        confirmingForget = true
                    } label: {
                        Text(verbatim: "停止同步…")
                    }
                    .disabled(vm.busy)
                }
            }

            Section("同步內容") {
                Toggle("設定", isOn: $vm.optSettings)
                Toggle("自訂鍵位", isOn: $vm.optKeymaps)
                Toggle("自訂詞", isOn: $vm.optCustomWords)
                Toggle("記住的詞", isOn: $vm.optLearned)
            }

            Section {
                ForEach(Array(SyncModel.quickLocalKeys.enumerated()), id: \.element.id) { index, item in
                    Toggle(item.label, isOn: $vm.quickLocalChecks[index])
                }
                TextField("其他", text: $vm.extraLocalText)
                    .onSubmit {
                        if !vm.busy {
                            Task { await vm.saveConfig() }
                        }
                    }
                Button {
                    Task { await vm.saveConfig() }
                } label: {
                    Text(verbatim: "套用")
                }
                .disabled(vm.busy)
            } header: {
                Text(verbatim: "不同步")
            }

            Section("自動同步") {
                Toggle("啟用", isOn: $vm.autostartEnabled)
                Picker("頻率", selection: $vm.autostartEvery) {
                    ForEach(SyncModel.intervalChoices) { choice in
                        Text(verbatim: choice.label).tag(choice.seconds)
                    }
                }
                Button {
                    Task { await vm.applyAutostart() }
                } label: {
                    Text(verbatim: "套用")
                }
                .disabled(vm.busy)
            }
        }
        .formStyle(.grouped)
    }

    private func chooseFolder() -> URL? {
        let panel = NSOpenPanel()
        panel.title = "選擇資料夾"
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.allowsMultipleSelection = false
        panel.canCreateDirectories = true
        return panel.runModal() == .OK ? panel.url : nil
    }
}
