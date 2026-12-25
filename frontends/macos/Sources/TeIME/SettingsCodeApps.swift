import SettingsModel
import SwiftUI
import UniformTypeIdentifiers

/// The app rules of Code mode, in a sheet of the 一般 page.
struct SettingsCodeApps: View {
    private enum Popover: Identifiable {
        /// The running applications, read when the popover opens. The popover is given the list
        /// itself: beside a separate flag, its first opening showed the empty one from before.
        case running([ResolvedAppInfo])
        case bundleID

        var id: String {
            switch self {
            case .running: return "running"
            case .bundleID: return "bundleID"
            }
        }
    }

    /// Its own type, so that a built-in row never takes the selection of the rule that has the
    /// same pattern.
    private struct BuiltInApp: Hashable {
        let pattern: String
    }

    @ObservedObject var store: SettingsStore
    /// The id of the selected rule.
    @State private var selection: String?
    @State private var popover: Popover?
    @State private var showBuiltInApps = false
    @State private var isDropTargeted = false

    var body: some View {
        SettingsSheetFrame(
            title: "Code 模式 App", isBusy: false,
            minSize: CGSize(width: 480, height: 360), idealSize: CGSize(width: 520, height: 440),
            closePopover: {
                defer { popover = nil }
                return popover != nil
            }
        ) {
            addMenu
            Button {
                removeSelected()
            } label: {
                Image(systemName: "minus")
                    .frame(width: 14, height: 14)
            }
            .disabled(selection == nil)
            .accessibilityLabel(Text(verbatim: "移除"))
            // Not in the row: with a control in the selected row, Tab never leaves the list.
            if let rule = store.codeAppRules.first(where: { $0.id == selection }) {
                actionPicker(rule)
            }
        } content: {
            ruleList
                .padding(.horizontal, 16)
                .padding(.bottom, 12)
        }
        .settingsMessage(store, enabled: true)
    }

    private var ruleList: some View {
        ScrollViewReader { proxy in
            List(selection: $selection) {
                if store.codeAppRules.isEmpty {
                    Text(verbatim: "可拖放 App 到這裡")
                        .foregroundStyle(.secondary)
                }
                ForEach(store.codeAppRules) { rule in
                    codeAppRuleRow(rule)
                }
                DisclosureGroup(isExpanded: $showBuiltInApps) {
                    ForEach(store.builtInIdeApps.map(BuiltInApp.init), id: \.self) { app in
                        builtInRow(app.pattern)
                    }
                } label: {
                    Text(verbatim: "內建清單（\(store.builtInIdeApps.count)）")
                }
            }
            .listStyle(.inset)
            .onDeleteCommand { removeSelected() }
            .onChange(of: selection) { selected in
                if let selected {
                    proxy.scrollTo(selected)
                }
            }
        }
        .overlay(
            RoundedRectangle(cornerRadius: 8)
                .stroke(Color.accentColor, lineWidth: isDropTargeted ? 2 : 0)
                .allowsHitTesting(false)
        )
        .onDrop(of: [UTType.fileURL], isTargeted: $isDropTargeted) { providers in
            bundleIdentifier(fromDropProviders: providers) { bundleId in
                add(bundleId)
            }
        }
    }

    private var addMenu: some View {
        Menu {
            Button {
                for bundleId in chooseApplicationsPanel() {
                    add(bundleId)
                }
            } label: {
                Text(verbatim: "選擇 App…")
            }
            Button {
                popover = .running(runningRegularApps { store.isBuiltInIde($0) })
            } label: {
                Text(verbatim: "執行中的 App…")
            }
            if !store.recentApps.isEmpty {
                Menu {
                    ForEach(store.recentApps, id: \.self) { app in
                        Button {
                            add(app)
                        } label: {
                            Text(
                                verbatim: resolveAppInfo(
                                    for: app, isBuiltIn: store.isBuiltInIde(app)
                                ).name)
                        }
                    }
                } label: {
                    Text(verbatim: "最近使用的 App")
                }
            }
            Button {
                popover = .bundleID
            } label: {
                Text(verbatim: "輸入 Bundle ID…")
            }
        } label: {
            Image(systemName: "plus")
                .accessibilityLabel(Text(verbatim: "加入 App"))
        }
        .menuIndicator(.hidden)
        .fixedSize()
        .accessibilityLabel(Text(verbatim: "加入 App"))
        // One popover for both: two on one anchor conflict.
        .popover(item: $popover, arrowEdge: .bottom) { shown in
            switch shown {
            case .running(let apps):
                runningAppsPopover(apps)
            case .bundleID:
                BundleIDPopover { pattern, actionKey in
                    let added = add(pattern, actionKey: actionKey)
                    if added {
                        popover = nil
                    }
                    return added
                }
            }
        }
    }

    /// Adds or changes a rule and selects it. false when the name is not accepted.
    @discardableResult
    private func add(_ app: String, actionKey: String = "follow") -> Bool {
        guard store.setCodeAppRule(app, actionKey: actionKey) else { return false }
        selection =
            store.codeAppRules.first {
                $0.pattern.caseInsensitiveCompare(app) == .orderedSame
            }?.id
        return true
    }

    private func removeSelected() {
        guard let selected = selection else { return }
        store.removeCodeAppRule(selected)
        selection = nil
    }

    private func builtInRow(_ pattern: String) -> some View {
        let info = resolveAppInfo(for: pattern, isBuiltIn: true)
        return HStack(spacing: 8) {
            Text(verbatim: info.name == pattern ? pattern : "\(info.name) (\(pattern))")
                .font(.caption)
                .textSelection(.enabled)
            Spacer()
            Button {
                add(pattern, actionKey: "exclude")
            } label: {
                Text(verbatim: "排除")
            }
            .font(.caption)
            .buttonStyle(.borderless)
        }
    }

    private func codeAppRuleRow(_ rule: SettingsStore.CodeAppRuleItem) -> some View {
        let info = resolveAppInfo(for: rule.pattern, isBuiltIn: rule.isBuiltIn)
        return HStack(spacing: 8) {
            Group {
                if let icon = info.icon {
                    Image(nsImage: icon)
                        .resizable()
                        .frame(width: 18, height: 18)
                } else {
                    Image(systemName: "app.dashed")
                        .frame(width: 18, height: 18)
                        .foregroundStyle(.secondary)
                }
            }
            .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 1) {
                HStack(spacing: 4) {
                    Text(verbatim: info.name)
                        .lineLimit(1)
                    if rule.isBuiltIn {
                        Badge("內建")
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
            Text(
                verbatim: SettingsChoices.codeAppRuleActions
                    .first { $0.value == rule.actionKey }?.label ?? rule.actionKey
            )
            .foregroundStyle(.secondary)
        }
        .padding(.vertical, 2)
        .accessibilityElement(children: .combine)
    }

    private func actionPicker(_ rule: SettingsStore.CodeAppRuleItem) -> some View {
        Picker(
            selection: Binding(
                get: { rule.actionKey },
                set: { store.setCodeAppRule(rule.pattern, actionKey: $0) })
        ) {
            ForEach(SettingsChoices.codeAppRuleActions, id: \.value) { choice in
                Text(verbatim: choice.label).tag(choice.value)
            }
        } label: {
            Text(verbatim: "規則")
        }
        .fixedSize()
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
                                            Badge("內建")
                                        }
                                    }
                                    Text(verbatim: app.id)
                                        .font(.caption2)
                                        .foregroundStyle(.secondary)
                                        .lineLimit(1)
                                }
                                Spacer(minLength: 8)
                                Button("加入") {
                                    add(app.id)
                                }
                                .buttonStyle(.bordered)
                                Button("排除") {
                                    add(app.id, actionKey: "exclude")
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

/// Takes a Bundle ID typed by hand.
private struct BundleIDPopover: View {
    /// false when the name is not accepted.
    let add: (_ pattern: String, _ actionKey: String) -> Bool
    @State private var pattern = ""
    @State private var rejected = false

    private var trimmed: String {
        pattern.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            TextField("Bundle ID，可用 *", text: $pattern)
                .textFieldStyle(.roundedBorder)
                .onSubmit { submit("follow") }
                .onChange(of: pattern) { _ in rejected = false }
            if rejected {
                Text(verbatim: "Bundle ID 不正確")
                    .font(.caption)
                    .foregroundStyle(.red)
            }
            HStack(spacing: 8) {
                Spacer()
                Button {
                    submit("follow")
                } label: {
                    Text(verbatim: "加入")
                }
                Button {
                    submit("exclude")
                } label: {
                    Text(verbatim: "排除")
                }
            }
            .disabled(trimmed.isEmpty)
        }
        .padding(12)
        .frame(width: 300)
    }

    private func submit(_ actionKey: String) {
        guard !trimmed.isEmpty, !add(trimmed, actionKey) else { return }
        rejected = true
        announce("Bundle ID 不正確", in: nil)
    }
}
