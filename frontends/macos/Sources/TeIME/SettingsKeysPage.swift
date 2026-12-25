import CTeIME
import SettingsModel
import SwiftUI

struct SettingsKeysPage: SettingsRows {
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

    @ObservedObject var store: SettingsStore
    let confirm: (SettingsView.Confirmation) -> Void

    var body: some View {
        Form {
            ProblemsSection(store: store)
            Section {
                picker("按鍵風格", SettingKey.preset, store.presets)
                LabeledContent {
                    HStack(spacing: 8) {
                        button("開啟鍵位資料夾") { store.openKeymapsFolder() }
                        picker(
                            "注音鍵盤", SettingKey.zhuyinLayout,
                            SettingsChoices.zhuyinLayouts(
                                builtIn: store.builtInZhuyinLayouts,
                                custom: store.customZhuyinLayouts,
                                current: value(SettingKey.zhuyinLayout)))
                        .labelsHidden()
                        .fixedSize()
                    }
                } label: {
                    Text(verbatim: "注音鍵盤")
                }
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
                button("重設按鍵…") { confirm(.resetKeys) }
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
                    .accessibilityLabel(Text(verbatim: SettingsText.spokenKeys(action.keys)))
                    .multilineTextAlignment(.trailing)
                    .textSelection(.enabled)
                keyControls(action)
            }
        }
    }

    @ViewBuilder
    private func keyControls(_ action: SettingsStore.KeyAction) -> some View {
        button("還原") { store.restoreKeys(action.id) }
            .controlSize(.small)
            .disabled(!action.isCustom)
            .opacity(action.isCustom ? 1 : 0)
            .accessibilityLabel(Text(verbatim: SettingsText.restoreName(action.label)))
            .accessibilityHidden(!action.isCustom)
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
    }

    private var keyQuestionShown: Binding<Bool> {
        Binding(get: { store.keyQuestion != nil }, set: { if !$0 { store.keyQuestion = nil } })
    }
}
