import AppKit
import CTeIME
import SwiftUI
import UniformTypeIdentifiers

/// What an export takes, chosen in the save panel.
private final class ExportOptions: ObservableObject {
    @Published var scope = UInt32(TE_EXPORT_ALL)
    @Published var withPlugins = false
}

private struct ExportOptionsView: View {
    @ObservedObject var options: ExportOptions

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Picker(selection: $options.scope) {
                Text(verbatim: "全部設定").tag(UInt32(TE_EXPORT_ALL))
                Text(verbatim: "按鍵與標點").tag(UInt32(TE_EXPORT_KEYS))
            } label: {
                Text(verbatim: "內容：")
            }
            .pickerStyle(.radioGroup)
            Toggle(isOn: $options.withPlugins) {
                Text(verbatim: "含外掛開關")
            }
        }
        .padding(12)
        .fixedSize()
    }
}

/// Where to save an export and what it takes; `onChosen` is not called when cancelled.
@MainActor
func chooseExportPanel(onChosen: @escaping @MainActor (URL, _ scope: UInt32, _ withPlugins: Bool) -> Void) {
    let options = ExportOptions()
    let panel = NSSavePanel()
    panel.title = "匯出設定"
    panel.nameFieldStringValue = "te.ime 設定.ini"
    panel.allowedContentTypes = [UTType(filenameExtension: "ini")].compactMap { $0 }
    panel.isExtensionHidden = false
    panel.canCreateDirectories = true
    let accessory = NSHostingView(rootView: ExportOptionsView(options: options))
    accessory.frame.size = accessory.fittingSize
    panel.accessoryView = accessory
    present(panel) { url in
        onChosen(url, options.scope, options.withPlugins)
    }
}

/// Which file to import; `onChosen` is not called when cancelled.
@MainActor
func chooseImportPanel(onChosen: @escaping @MainActor (URL) -> Void) {
    let panel = NSOpenPanel()
    panel.title = "匯入設定"
    panel.canChooseFiles = true
    panel.canChooseDirectories = false
    panel.allowsMultipleSelection = false
    panel.allowedContentTypes = ["ini", "txt"].compactMap { UTType(filenameExtension: $0) }
    present(panel, onChosen: onChosen)
}

/// A sheet rather than `runModal()`: the settings window is in the input method's own process,
/// which must not sit in a nested modal loop while the user types a file name with it.
@MainActor
private func present(_ panel: NSSavePanel, onChosen: @escaping @MainActor (URL) -> Void) {
    let completion: (NSApplication.ModalResponse) -> Void = { response in
        guard response == .OK, let url = panel.url else { return }
        // The sheet is still closing here, and an alert or dialog asked for now can be lost.
        DispatchQueue.main.async {
            onChosen(url)
        }
    }
    if let window = NSApp.keyWindow {
        panel.beginSheetModal(for: window, completionHandler: completion)
    } else {
        panel.begin(completionHandler: completion)
    }
}
