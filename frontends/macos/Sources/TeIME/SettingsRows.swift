import SettingsModel
import SwiftUI

/// The rows the settings window and its pages share.
@MainActor
protocol SettingsRows: View {
    var store: SettingsStore { get }
}

extension SettingsRows {
    func value(_ key: String) -> String {
        store.values[key] ?? ""
    }

    func button(_ title: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(verbatim: title)
        }
    }

    func picker(_ title: String, _ key: String, _ choices: [Choice]) -> some View {
        Picker(selection: store.text(key)) {
            ForEach(choices, id: \.value) { choice in
                Text(verbatim: choice.label).tag(choice.value)
            }
        } label: {
            Text(verbatim: title)
        }
        .disabled(store.idle.contains(key))
    }

    func toggle(_ title: String, _ key: String) -> some View {
        Toggle(isOn: store.flag(key)) {
            Text(verbatim: title)
        }
        .disabled(store.idle.contains(key))
    }
}

/// A short label beside a name.
struct Badge: View {
    private let text: String
    private let highlighted: Bool

    init(_ text: String, highlighted: Bool = false) {
        self.text = text
        self.highlighted = highlighted
    }

    var body: some View {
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
