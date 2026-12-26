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
        let name: String
        let version: String
        let isProgram: Bool
        let license: String
        let author: String?
        let homepage: String?
        let description: String?
        let title: String
        /// Why it cannot be used; it cannot be turned on then.
        let problem: String?
        let programPath: String?
        let enabled: Bool
    }

    struct InspectedPlugin: Identifiable, Equatable {
        var id: String { "\(sourcePath)::\(plugin.id)" }
        let sourcePath: String
        let plugin: Plugin
        let alreadyInstalled: Bool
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
        /// Left out when the title says it all.
        let detail: String?

        init(title: String, detail: String? = nil) {
            self.title = title
            self.detail = detail
        }
    }

    /// An action keys can be bound to (docs/adr/0035-keymap-actions-and-presets.md), its keys
    /// as the core shows them on the Mac and what the checks found about them.
    struct KeyAction: Identifiable, Equatable {
        let id: String
        let label: String
        /// `TE_CONTEXT_*`.
        let context: UInt32
        let keys: String
        let findings: [Finding]
        /// Each of `keys` on its own.
        let bound: [Key]
        /// The lone modifier taps the menu offers, for global actions only.
        let taps: [Tap]
        /// It has keys of its own rather than the preset's.
        let isCustom: Bool
    }

    struct Key: Hashable {
        /// As written in the settings file.
        let text: String
        /// As the core shows it on the Mac.
        let label: String
    }

    struct Tap: Hashable {
        let key: Key
        /// The action does not have it yet.
        let addable: Bool
    }

    /// Asked before adding a key; only strings, as the editor may be replaced meanwhile.
    struct KeyQuestion: Identifiable {
        let id = UUID()
        let action: String
        let key: String
        let title: String
        /// The core's warnings, if any.
        let detail: String?
    }

    /// Asked before importing; only strings, as `KeyQuestion`.
    struct ImportQuestion: Identifiable {
        let id = UUID()
        let title: String
        /// What the import changes and skips.
        let detail: String
    }

    enum Recorded {
        case waiting, unnamed
        case key(String)
    }

    struct Finding: Hashable {
        let text: String
        /// It cannot be used or conflicts with another action; the rest are notes.
        let serious: Bool
    }

    struct CodeAppRuleItem: Identifiable, Equatable {
        var id: String { pattern }
        let pattern: String
        /// `"follow"`, `"smart"`, `"english"`, or `"exclude"`.
        let actionKey: String
        let isBuiltIn: Bool
    }

    @Published private(set) var values: [String: String] = [:]
    /// The lines of the custom words files that are not read, one text per file; empty when all
    /// are.
    @Published private(set) var wordsProblems = ""
    /// Settings that change nothing with the others as they are; the window disables them.
    @Published private(set) var idle: Set<String> = []
    @Published private(set) var actions: [KeyAction] = []
    /// The lines of the settings file that were not used, as the core describes them.
    @Published private(set) var problems: [String] = []
    let presets: [Choice] = (0..<te_preset_count()).compactMap { index in
        var preset = TePreset()
        guard te_preset(index, &preset) else { return nil }
        return Choice(String(cString: preset.name), String(cString: preset.label))
    }
    let builtInZhuyinLayouts: [Choice] = (0..<te_zhuyin_layout_count()).compactMap { index in
        var layout = TeZhuyinLayout()
        guard te_zhuyin_layout(index, &layout) else { return nil }
        return Choice(String(cString: layout.name), String(cString: layout.label))
    }
    let punctuationPresets: [Choice] = (0..<te_punctuation_preset_count()).compactMap { index in
        var preset = TePunctuationPreset()
        guard te_punctuation_preset(index, &preset) else { return nil }
        return Choice(String(cString: preset.name), String(cString: preset.label))
    }
    @Published private(set) var customZhuyinLayouts: [String] = []
    @Published private(set) var recentApps: [String] = []
    @Published private(set) var codeAppRules: [CodeAppRuleItem] = []
    let builtInIdeApps: [String] = (0..<te_builtin_ide_app_count()).compactMap { index in
        te_builtin_ide_app(index).map { String(cString: $0) }
    }
    @Published private(set) var plugins: [Plugin] = []
    /// Counts the reads the user or the window asked for, after which the status of the sync
    /// plugin may differ though the list does not.
    @Published private(set) var pluginReads = 0
    /// Whether this device syncs, as the plugins page last read it. Kept here while it is read
    /// again, as the page itself is gone while another one is shown.
    @Published var syncLine: String?
    /// Keys of the marks typed half-width while punctuation is full-width.
    @Published private(set) var halfWidthMarks: Set<UInt32> = []
    @Published private(set) var marks: [Mark] = []
    /// Shown in an alert, then cleared.
    @Published var message: Message?
    /// The action whose row shows the recording box.
    @Published private(set) var recording: String?
    @Published var keyQuestion: KeyQuestion?
    private var editor = SettingsEditor()
    /// The editor that recording started on, so that a reload does not lose the keys pressed.
    private var recorder: SettingsEditor?
    /// The editor that previewed the file to import, which holds its text until the import.
    private var importer: SettingsEditor?

    var settingsURL: URL? {
        Self.settingsFileURL
    }

    var imeDirURL: URL? {
        Self.imeDirURL
    }

    /// Also for what needs the folder without a store.
    static var imeDirURL: URL? {
        settingsFileURL?.deletingLastPathComponent()
    }

    private static var settingsFileURL: URL? {
        te_settings_path().map { URL(fileURLWithPath: String(cString: $0)) }
    }

    /// `PLUGINS_DIR` of te-core, beside the settings file.
    var pluginsURL: URL? {
        settingsURL?.deletingLastPathComponent().appendingPathComponent("plugins", isDirectory: true)
    }

    /// `KEYMAPS_DIR` of te-core, beside the settings file.
    var keymapsURL: URL? {
        settingsURL?.deletingLastPathComponent().appendingPathComponent("keymaps", isDirectory: true)
    }

    /// Reads the file again, which may have been edited by hand since.
    func reload() {
        editor = SettingsEditor()
        readAll()
        pluginReads += 1
    }

    private func readAll() {
        values = Dictionary(uniqueKeysWithValues: SettingKey.all.map { ($0, editor.value($0) ?? "") })
        plugins = editor.plugins()
        readDerived()
    }

    /// What any change or save may alter besides the setting itself: which settings change
    /// nothing, the keys of each action, what the checks find about them, active marks/custom
    /// layouts, and unused lines.
    private func readDerived() {
        idle = Set(SettingKey.all.filter { !editor.applies($0) })
        wordsProblems = editor.customWordsProblems()
        marks = editor.readMarks()
        customZhuyinLayouts = editor.customLayouts()
        recentApps = editor.recentApps()
        codeAppRules = editor.codeAppRules()
        halfWidthMarks = Set(marks.map(\.key).filter { editor.halfWidth($0) })
        let findings = Dictionary(grouping: editor.checkAll(), by: { $0.action })
        actions = editor.actions().map { action in
            KeyAction(
                id: action.name, label: action.label, context: action.context,
                keys: editor.value(action.name).flatMap { editor.keyLabel($0) } ?? "",
                findings: findings[action.name]?.map { $0.finding } ?? [],
                bound: editor.actionKeys(action.name).map(key),
                taps: editor.actionTaps(action.name).map { tap in
                    let adding = editor.addingKey(action.name, tap)
                    return Tap(
                        key: key(tap),
                        addable: adding.map { $0.result != UInt32(TE_ADDING_NOTHING) } ?? false)
                },
                isCustom: editor.isCustom(action.name))
        }
        problems = editor.problems()
    }

    private func key(_ text: String) -> Key {
        Key(text: text, label: keyLabel(text))
    }

    func record(_ action: String) {
        recording = action
    }

    func cancelRecording() {
        recording = nil
    }

    func startRecording() {
        recorder = editor
        editor.recordStart()
    }

    func recordKey(_ event: TeKeyEvent) -> Recorded {
        (recorder ?? editor).recordKey(event)
    }

    /// The box of `action` stopped, with the key it got unless it was cancelled.
    func finishRecording(_ action: String, key: String?) {
        // Another row may be recording by now.
        if recording == action {
            recording = nil
        }
        if let key {
            proposeKey(action, key)
        }
    }

    /// Gives `action` the key after the core's checks and, where they ask, the user agree.
    func proposeKey(_ action: String, _ key: String) {
        guard let adding = editor.addingKey(action, key) else { return }
        switch Int(adding.result) {
        case Int(TE_ADDING_ADD):
            addKey(action, key)
        case Int(TE_ADDING_ASK):
            keyQuestion = KeyQuestion(
                action: action, key: key, title: adding.message ?? "", detail: adding.detail)
        case Int(TE_ADDING_REFUSED):
            message = Message(title: adding.message ?? "")
        default:
            break
        }
    }

    /// The user has been asked, if the core wanted it.
    func addKey(_ action: String, _ key: String) {
        finishKeyChange(editor.addKey(action, key))
    }

    /// `key` nil removes every key of the action.
    func removeKey(_ action: String, _ key: String?) {
        finishKeyChange(editor.removeKey(action, key))
    }

    private func finishKeyChange(_ changed: Bool) {
        if changed {
            save()
            readAll()
        } else {
            let reason = editor.keyError()
            if !reason.isEmpty {
                message = Message(title: reason)
            }
        }
    }

    /// The action's keys back to the preset's.
    func restoreKeys(_ action: String) {
        guard editor.reset(action) else { return }
        save()
        readAll()
    }

    /// `keys` as written in the settings file, as the core shows them on the Mac: "⌃⇧.".
    func keyLabel(_ keys: String) -> String {
        editor.keyLabel(keys) ?? keys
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

    @discardableResult
    func setCodeAppRule(_ app: String, actionKey: String) -> Bool {
        let action: UInt32
        switch actionKey {
        case "follow": action = UInt32(TE_CODE_APP_PIN_INCLUDE)
        case "smart": action = UInt32(TE_CODE_APP_PIN_INCLUDE_SMART)
        case "english": action = UInt32(TE_CODE_APP_PIN_INCLUDE_ENGLISH)
        case "exclude": action = UInt32(TE_CODE_APP_PIN_EXCLUDE)
        default: return false
        }
        guard editor.setCodeAppRule(app, action: action) else { return false }
        values[SettingKey.codeModeApps] = editor.value(SettingKey.codeModeApps) ?? ""
        values[SettingKey.codeModeExcludeApps] = editor.value(SettingKey.codeModeExcludeApps) ?? ""
        save()
        return true
    }

    @discardableResult
    func removeCodeAppRule(_ app: String) -> Bool {
        guard editor.setCodeAppRule(app, action: UInt32(TE_CODE_APP_PIN_CLEAR)) else { return false }
        values[SettingKey.codeModeApps] = editor.value(SettingKey.codeModeApps) ?? ""
        values[SettingKey.codeModeExcludeApps] = editor.value(SettingKey.codeModeExcludeApps) ?? ""
        save()
        return true
    }

    func isBuiltInIde(_ app: String) -> Bool {
        te_code_app_is_builtin(app)
    }

    private func set(_ key: String, to value: String) {
        guard values[key] != value, editor.set(key, value) else { return }
        values[key] = editor.value(key) ?? value
        save()
    }

    @discardableResult
    private func save() -> Bool {
        let saved = editor.save()
        if !saved {
            message = Message(title: "無法儲存設定檔", detail: settingsURL?.path ?? "找不到設定資料夾")
        }
        readDerived()
        return saved
    }

    /// Every action's keys and the select keys back to the preset's; the rest stays.
    func resetKeys() {
        guard editor.resetKeys() else { return }
        save()
        readAll()
    }

    /// The core copies the file to settings.ini.bak first and writes it at once.
    func resetAll() {
        guard editor.resetAll() else {
            message = Message(title: "無法重設設定檔", detail: settingsURL?.path ?? "找不到設定資料夾")
            return
        }
        readAll()
    }

    func exportSettings(to url: URL, scope: UInt32, withPlugins: Bool) {
        do {
            guard let text = editor.export(scope, withPlugins: withPlugins) else {
                throw CocoaError(.fileWriteUnknown)
            }
            try text.write(to: url, atomically: true, encoding: .utf8)
            message = Message(title: "已匯出", detail: url.path)
        } catch {
            message = Message(title: "無法匯出設定", detail: url.path)
        }
    }

    /// The question to ask before `importSettings`, or nil when there is nothing to ask and the
    /// reason has been shown.
    func previewImport(_ url: URL) -> ImportQuestion? {
        // A fresh editor, to compare the file with the settings file as it is now.
        let editor = SettingsEditor()
        guard let preview = editor.previewImport(url.path) else {
            message = Message(title: "無法匯入設定", detail: url.path)
            return nil
        }
        switch Int(preview.result) {
        case Int(TE_IMPORT_ASK):
            importer = editor
            return ImportQuestion(title: preview.message, detail: preview.detail ?? "")
        case Int(TE_IMPORT_NOTHING):
            message = Message(title: preview.message)
        default:
            message = Message(title: "無法匯入設定", detail: preview.message)
        }
        return nil
    }

    /// The core copies the file to settings.ini.bak first and writes it at once.
    func importSettings() {
        defer { importer = nil }
        guard importer?.importSettings() == true else {
            message = Message(title: "無法匯入設定", detail: settingsURL?.path ?? "找不到設定資料夾")
            return
        }
        reload()
    }

    func forgetLearned() {
        let words = te_user_words_forget()
        if words < 0 {
            message = Message(
                title: "無法清除記住的詞",
                detail: settingsURL?.deletingLastPathComponent().appendingPathComponent("learned").path)
        } else {
            message = Message(title: "已清除 \(words) 個記住的詞")
        }
    }

    /// In TextEdit, as the file is plain text; a missing file is written first with every option
    /// listed in comments.
    func openSettingsFile() {
        guard let url = settingsURL else {
            message = Message(title: "無法開啟設定檔", detail: "找不到設定資料夾")
            return
        }
        if !FileManager.default.fileExists(atPath: url.path), !save() {
            return
        }
        openInTextEdit(url)
    }

    /// The core makes the file with an example when there is none.
    func openCustomWords(english: Bool) {
        guard let path = editor.customWordsFile(english: english) else {
            message = Message(
                title: english ? "無法開啟自訂英文詞檔" : "無法開啟自訂詞檔",
                detail: imeDirURL?.path ?? "找不到設定資料夾")
            return
        }
        openInTextEdit(URL(fileURLWithPath: path))
    }

    private func openInTextEdit(_ url: URL) {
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
        openFolder(pluginsURL, title: "外掛資料夾")
    }

    func reloadPlugins() {
        editor.reloadPlugins()
        plugins = editor.plugins()
        pluginReads += 1
    }

    func inspectPluginFolder(_ url: URL) -> InspectedPlugin? {
        switch editor.inspectPluginFolder(url.path) {
        case .success(let (plugin, alreadyInstalled)):
            return InspectedPlugin(
                sourcePath: url.path, plugin: plugin, alreadyInstalled: alreadyInstalled)
        case .failure(let error):
            message = Message(title: "無法安裝外掛", detail: error.message)
            return nil
        }
    }

    func installPlugin(_ inspected: InspectedPlugin) {
        let result = editor.installPluginFolder(
            inspected.sourcePath, overwrite: inspected.alreadyInstalled)
        plugins = editor.plugins()
        if result == UInt32(TE_PLUGIN_INSTALL_OK) {
            message = Message(title: "已安裝「\(inspected.plugin.name)」")
        } else {
            let reason = editor.pluginError()
            message = Message(
                title: "無法安裝外掛",
                detail: reason.isEmpty ? inspected.sourcePath : reason)
        }
    }

    func removePlugin(_ plugin: Plugin) {
        if editor.removePlugin(plugin.id) {
            _ = save()
            plugins = editor.plugins()
        } else {
            plugins = editor.plugins()
            let reason = editor.pluginError()
            message = Message(
                title: "無法移除外掛",
                detail: reason.isEmpty ? plugin.id : reason)
        }
    }

    func openPage(_ url: URL) {
        if !NSWorkspace.shared.open(url) {
            message = Message(title: "無法開啟瀏覽器", detail: url.absoluteString)
        }
    }

    func openKeymapsFolder() {
        openFolder(keymapsURL, title: "鍵位資料夾")
    }

    private func openFolder(_ url: URL?, title: String) {
        guard let url else {
            message = Message(title: "無法開啟\(title)", detail: "找不到設定資料夾")
            return
        }
        do {
            try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        } catch {
            message = Message(title: "無法建立\(title)", detail: url.path)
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

    func customWordsFile(english: Bool) -> String? {
        te_settings_editor_custom_words_file(handle, english).map { String(cString: $0) }
    }

    func customWordsProblems() -> String {
        te_settings_editor_custom_words_problems(handle).map { String(cString: $0) } ?? ""
    }

    func applies(_ key: String) -> Bool {
        te_settings_editor_applies(handle, key)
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

    func keyLabel(_ keys: String) -> String? {
        te_settings_editor_key_label(handle, keys).map { String(cString: $0) }
    }

    func resetKeys() -> Bool {
        te_settings_editor_reset_keys(handle)
    }

    func resetAll() -> Bool {
        te_settings_editor_reset_all(handle)
    }

    func reset(_ key: String) -> Bool {
        te_settings_editor_reset(handle, key)
    }

    func export(_ scope: UInt32, withPlugins: Bool) -> String? {
        te_settings_editor_export(handle, scope, withPlugins).map { String(cString: $0) }
    }

    func previewImport(_ path: String) -> (result: UInt32, message: String, detail: String?)? {
        var preview = TeImportPreview()
        guard te_settings_editor_preview_import(handle, path, &preview) else { return nil }
        return (
            preview.result, String(cString: preview.message),
            preview.detail.map { String(cString: $0) }
        )
    }

    func importSettings() -> Bool {
        te_settings_editor_import(handle)
    }

    func recordStart() {
        te_settings_editor_record_start(handle)
    }

    func recordKey(_ event: TeKeyEvent) -> SettingsStore.Recorded {
        switch Int(te_settings_editor_record_key(handle, event)) {
        case Int(TE_RECORDED_KEY):
            return te_settings_editor_recorded(handle).map { .key(String(cString: $0)) } ?? .waiting
        case Int(TE_RECORDED_UNNAMED):
            return .unnamed
        default:
            return .waiting
        }
    }

    func addingKey(_ action: String, _ key: String) -> (result: UInt32, message: String?, detail: String?)? {
        var adding = TeKeyAdding()
        guard te_settings_editor_adding_key(handle, action, key, &adding) else { return nil }
        return (
            adding.result, adding.message.map { String(cString: $0) },
            adding.detail.map { String(cString: $0) }
        )
    }

    func addKey(_ action: String, _ key: String) -> Bool {
        te_settings_editor_add_key(handle, action, key)
    }

    func removeKey(_ action: String, _ key: String?) -> Bool {
        te_settings_editor_remove_key(handle, action, key)
    }

    func keyError() -> String {
        te_settings_editor_key_error(handle).map { String(cString: $0) } ?? ""
    }

    /// Entries from index 0 until the core has no more.
    private func strings(_ entry: (Int) -> UnsafePointer<CChar>?) -> [String] {
        var list: [String] = []
        while let pointer = entry(list.count) {
            list.append(String(cString: pointer))
        }
        return list
    }

    func actionKeys(_ action: String) -> [String] {
        strings { te_settings_editor_action_key(handle, action, $0) }
    }

    func actionTaps(_ action: String) -> [String] {
        strings { te_settings_editor_action_tap(handle, action, $0) }
    }

    func isCustom(_ action: String) -> Bool {
        te_settings_editor_action_is_custom(handle, action)
    }

    func actions() -> [(name: String, label: String, context: UInt32)] {
        (0..<te_action_count()).compactMap { index in
            var action = TeAction()
            guard te_action(index, &action) else { return nil }
            return (String(cString: action.name), String(cString: action.label), action.context)
        }
    }

    /// Worst first, each with the action it is about.
    func checkAll() -> [(action: String, finding: SettingsStore.Finding)] {
        (0..<te_settings_editor_check_all(handle)).compactMap { index in
            var finding = TeKeyFinding()
            guard te_settings_editor_finding(handle, index, &finding) else { return nil }
            let text = SettingsText.finding(
                level: Int(finding.level), keyLabel: finding.key_label.map { String(cString: $0) },
                description: String(cString: finding.description))
            return (
                String(cString: finding.action),
                SettingsStore.Finding(text: text, serious: finding.level <= UInt32(TE_FINDING_CONFLICT))
            )
        }
    }

    func problems() -> [String] {
        (0..<te_settings_editor_problem_count(handle)).compactMap { index in
            var problem = TeSettingsProblem()
            guard te_settings_editor_problem(handle, index, &problem) else { return nil }
            return SettingsText.problem(
                line: problem.line, key: problem.key.map { String(cString: $0) } ?? "",
                description: String(cString: problem.description))
        }
    }

    func readMarks() -> [SettingsStore.Mark] {
        (0..<te_settings_editor_punctuation_mark_count(handle)).compactMap { index in
            var mark = TePunctuationMark()
            guard te_settings_editor_punctuation_mark(handle, index, &mark) else { return nil }
            return SettingsStore.Mark(
                key: mark.key,
                fullWidth: String(cString: mark.full_width),
                typed: String(cString: mark.typed))
        }
    }

    func zhuyinLayouts() -> [Choice] {
        (0..<te_zhuyin_layout_count()).compactMap { index in
            var layout = TeZhuyinLayout()
            guard te_zhuyin_layout(index, &layout) else { return nil }
            return Choice(String(cString: layout.name), String(cString: layout.label))
        }
    }

    func customLayouts() -> [String] {
        (0..<te_settings_editor_custom_layout_count(handle)).compactMap { index in
            te_settings_editor_custom_layout(handle, index).map { String(cString: $0) }
        }
    }

    func recentApps() -> [String] {
        (0..<te_settings_editor_recent_app_count(handle)).compactMap { index in
            te_settings_editor_recent_app(handle, index).map { String(cString: $0) }
        }
    }

    func codeAppRules() -> [SettingsStore.CodeAppRuleItem] {
        (0..<te_settings_editor_code_app_count(handle)).compactMap { index in
            var entry = TeCodeAppEntry()
            guard te_settings_editor_code_app(handle, index, &entry),
                let patPtr = entry.pattern,
                let entryPtr = entry.entry
            else { return nil }
            let actionKey: String
            if entry.excluded {
                actionKey = "exclude"
            } else {
                let mode = String(cString: entryPtr)
                actionKey = mode.isEmpty ? "follow" : mode
            }
            return SettingsStore.CodeAppRuleItem(
                pattern: String(cString: patPtr), actionKey: actionKey, isBuiltIn: entry.builtin)
        }
    }

    func setCodeAppRule(_ app: String, action: UInt32) -> Bool {
        te_settings_editor_set_code_app_rule(handle, app, action)
    }

    func punctuationPresets() -> [Choice] {
        (0..<te_punctuation_preset_count()).compactMap { index in
            var preset = TePunctuationPreset()
            guard te_punctuation_preset(index, &preset) else { return nil }
            return Choice(String(cString: preset.name), String(cString: preset.label))
        }
    }

    struct PluginError: Error {
        let message: String
    }

    func reloadPlugins() {
        _ = te_settings_editor_reload_plugins(handle)
    }

    func pluginError() -> String {
        te_settings_editor_plugin_error(handle).map { String(cString: $0) } ?? ""
    }

    func inspectPluginFolder(_ path: String) -> Result<(SettingsStore.Plugin, Bool), PluginError> {
        var info = TePluginInfo()
        var alreadyInstalled = false
        guard te_settings_editor_inspect_plugin_folder(handle, path, &info, &alreadyInstalled)
        else {
            let reason = pluginError()
            return .failure(PluginError(message: reason.isEmpty ? "這不是外掛資料夾" : reason))
        }
        return .success((makePlugin(info), alreadyInstalled))
    }

    func installPluginFolder(_ path: String, overwrite: Bool) -> UInt32 {
        te_settings_editor_install_plugin_folder(handle, path, overwrite)
    }

    func removePlugin(_ id: String) -> Bool {
        te_settings_editor_remove_plugin(handle, id)
    }

    func plugins() -> [SettingsStore.Plugin] {
        (0..<te_settings_editor_plugin_count(handle)).compactMap { index in
            var info = TePluginInfo()
            guard te_settings_editor_plugin(handle, index, &info) else { return nil }
            return makePlugin(info)
        }
    }

    private func makePlugin(_ info: TePluginInfo) -> SettingsStore.Plugin {
        let id = String(cString: info.id)
        let name = String(cString: info.name)
        let version = String(cString: info.version)
        let license = String(cString: info.license)
        let isProgram = info.kind == UInt32(TE_PLUGIN_PROGRAM)
        let kind = SettingsText.pluginKindLabel(isProgram: isProgram)
        let title = name.isEmpty ? id : "\(name)（\(kind)，\(version)）"
        let programPath = te_settings_editor_plugin_program_path(handle, id).map { String(cString: $0) }
        return SettingsStore.Plugin(
            id: id,
            name: name,
            version: version,
            isProgram: isProgram,
            license: license,
            author: info.author.map { String(cString: $0) },
            homepage: info.homepage.map { String(cString: $0) },
            description: info.description.map { String(cString: $0) },
            title: title,
            problem: info.problem.map { String(cString: $0) },
            programPath: programPath,
            enabled: info.enabled)
    }
}
