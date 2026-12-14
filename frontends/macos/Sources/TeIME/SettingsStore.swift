import AppKit
import CTeIME
import SettingsModel
import SwiftUI

/// The settings window's copy of the user's settings, edited through the core so the file is
/// written as on every platform (docs/adr/0029-macos-settings-window.md). Each change is saved
/// at once, as Mac settings windows do.
final class SettingsStore: ObservableObject {
    struct Plugin: Identifiable, Equatable {
        let id: String
        let title: String
        /// Why it cannot be used; it cannot be turned on then.
        let problem: String?
        let enabled: Bool
    }

    /// A punctuation mark of te-core (docs/adr/0034-punctuation-width.md).
    struct Mark: Identifiable {
        /// Names the mark to the core.
        let key: UInt32
        let fullWidth: String
        /// The keys pressed, e.g. "Shift＋,".
        let typed: String
        var id: UInt32 { key }
    }

    struct Message: Identifiable {
        let id = UUID()
        let title: String
        let detail: String
    }

    @Published private(set) var values: [String: String] = [:]
    @Published private(set) var plugins: [Plugin] = []
    /// Keys of the marks typed half-width while punctuation is full-width.
    @Published private(set) var halfWidthMarks: Set<UInt32> = []
    let marks: [Mark] = (0..<te_punctuation_mark_count()).compactMap { index in
        var mark = TePunctuationMark()
        guard te_punctuation_mark(index, &mark) else { return nil }
        return Mark(
            key: mark.key, fullWidth: String(cString: mark.full_width),
            typed: String(cString: mark.typed))
    }
    /// Shown in an alert, then cleared.
    @Published var message: Message?
    private var editor = SettingsEditor()

    var settingsURL: URL? {
        te_settings_path().map { URL(fileURLWithPath: String(cString: $0)) }
    }

    /// `PLUGINS_DIR` of te-core, beside the settings file.
    var pluginsURL: URL? {
        settingsURL?.deletingLastPathComponent().appendingPathComponent("plugins", isDirectory: true)
    }

    /// Reads the file again, which may have been edited by hand since.
    func reload() {
        editor = SettingsEditor()
        values = Dictionary(uniqueKeysWithValues: SettingKey.all.map { ($0, editor.value($0) ?? "") })
        plugins = editor.plugins()
        halfWidthMarks = Set(marks.map(\.key).filter { editor.halfWidth($0) })
    }

    /// On while the mark is full-width.
    func mark(_ key: UInt32) -> Binding<Bool> {
        Binding(
            get: { !self.halfWidthMarks.contains(key) },
            set: { fullWidth in
                guard self.editor.setHalfWidth(key, !fullWidth) else { return }
                self.save()
                self.halfWidthMarks = Set(self.marks.map(\.key).filter { self.editor.halfWidth($0) })
            })
    }

    func text(_ key: String) -> Binding<String> {
        Binding(get: { self.values[key] ?? "" }, set: { self.set(key, to: $0) })
    }

    func flag(_ key: String) -> Binding<Bool> {
        Binding(get: { self.values[key] == "on" }, set: { self.set(key, to: $0 ? "on" : "off") })
    }

    func plugin(_ id: String) -> Binding<Bool> {
        Binding(
            get: { self.plugins.first { $0.id == id }?.enabled ?? false },
            set: { enabled in
                guard self.editor.setPlugin(id, enabled: enabled) else { return }
                self.save()
                self.plugins = self.editor.plugins()
            })
    }

    private func set(_ key: String, to value: String) {
        guard values[key] != value, editor.set(key, value) else { return }
        values[key] = editor.value(key) ?? value
        save()
    }

    @discardableResult
    private func save() -> Bool {
        if editor.save() {
            return true
        }
        message = Message(title: "無法儲存設定檔", detail: settingsURL?.path ?? "找不到存放設定的資料夾。")
        return false
    }

    func forgetLearned() {
        let words = te_user_words_forget()
        if words < 0 {
            message = Message(
                title: "無法清除記住的詞",
                detail: settingsURL?.deletingLastPathComponent().appendingPathComponent("learned").path ?? "")
        } else {
            message = Message(title: "已清除 \(words) 個記住的詞", detail: "正在使用的 app 切換視窗之後生效。")
        }
    }

    /// In TextEdit, as the file is plain text; a missing file is written first with every option
    /// listed in comments.
    func openSettingsFile() {
        guard let url = settingsURL else {
            message = Message(title: "無法開啟設定檔", detail: "找不到存放設定的資料夾。")
            return
        }
        if !FileManager.default.fileExists(atPath: url.path), !save() {
            return
        }
        let workspace = NSWorkspace.shared
        guard let textEdit = workspace.urlForApplication(withBundleIdentifier: "com.apple.TextEdit") else {
            workspace.open(url)
            return
        }
        // An explicit completion handler picks this method over its async overload.
        workspace.open(
            [url], withApplicationAt: textEdit, configuration: NSWorkspace.OpenConfiguration(),
            completionHandler: nil)
    }

    func openPluginsFolder() {
        guard let url = pluginsURL else {
            message = Message(title: "無法開啟外掛資料夾", detail: "找不到存放設定的資料夾。")
            return
        }
        do {
            try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        } catch {
            message = Message(title: "無法建立外掛資料夾", detail: url.path)
            return
        }
        NSWorkspace.shared.open(url)
    }
}

/// Owns one `te_settings_editor`; its strings are copied out at once.
private final class SettingsEditor {
    private let handle: OpaquePointer

    init() {
        handle = te_settings_editor_new()
    }

    deinit {
        te_settings_editor_free(handle)
    }

    func value(_ key: String) -> String? {
        te_settings_editor_get(handle, key).map { String(cString: $0) }
    }

    func set(_ key: String, _ value: String) -> Bool {
        te_settings_editor_set(handle, key, value)
    }

    func save() -> Bool {
        te_settings_editor_save(handle)
    }

    func setPlugin(_ id: String, enabled: Bool) -> Bool {
        te_settings_editor_set_plugin_enabled(handle, id, enabled)
    }

    func halfWidth(_ key: UInt32) -> Bool {
        te_settings_editor_punctuation_half_width(handle, key)
    }

    func setHalfWidth(_ key: UInt32, _ halfWidth: Bool) -> Bool {
        te_settings_editor_set_punctuation_half_width(handle, key, halfWidth)
    }

    func plugins() -> [SettingsStore.Plugin] {
        (0..<te_settings_editor_plugin_count(handle)).compactMap { index in
            var info = TePluginInfo()
            guard te_settings_editor_plugin(handle, index, &info) else { return nil }
            let id = String(cString: info.id)
            let name = String(cString: info.name)
            let kind = info.kind == UInt32(TE_PLUGIN_PROGRAM) ? "程式" : "詞庫"
            let title = name.isEmpty ? id : "\(name)（\(kind)，\(String(cString: info.version))）"
            return SettingsStore.Plugin(
                id: id, title: title, problem: info.problem.map { String(cString: $0) },
                enabled: info.enabled)
        }
    }
}
