import SettingsModel
import SwiftUI
import UniformTypeIdentifiers

/// The app rules of Code mode, in the 一般 page.
struct SettingsCodeApps: View {
    /// The running applications, read when the popover opens. The popover is given the list
    /// itself: beside a separate flag, its first opening showed the empty one from before.
    private struct RunningApps: Identifiable {
        let id = UUID()
        let apps: [ResolvedAppInfo]
    }

    @ObservedObject var store: SettingsStore
    @State private var newCodeAppPattern = ""
    @State private var runningApps: RunningApps?
    @State private var showBuiltInApps = false
    @State private var isDropTargeted = false

    var body: some View {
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
                        BuiltInBadge()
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
                                            BuiltInBadge()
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
}
