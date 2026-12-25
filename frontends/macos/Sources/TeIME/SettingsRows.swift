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

/// A plugin's homepage.
struct HomepageLink: View {
    let address: String
    let open: (URL) -> Void

    init(_ address: String, open: @escaping (URL) -> Void) {
        self.address = address
        self.open = open
    }

    /// The address comes from the plugin, so only a web page is opened.
    var body: some View {
        if let url = SettingsText.webURL(address) {
            Button {
                open(url)
            } label: {
                Text(verbatim: address)
                    .font(.caption2)
            }
            .buttonStyle(.link)
        } else {
            Text(verbatim: address)
                .font(.caption2)
                .foregroundStyle(.secondary)
                .textSelection(.enabled)
        }
    }
}

/// Shows `store.message` in an alert, then clears it.
private struct SettingsMessage: ViewModifier {
    @ObservedObject var store: SettingsStore
    let enabled: Bool

    func body(content: Content) -> some View {
        content.alert(
            Text(verbatim: store.message?.title ?? ""), isPresented: shown,
            presenting: store.message
        ) { _ in
            Button {
            } label: {
                Text(verbatim: "好")
            }
        } message: { message in
            if let detail = message.detail {
                Text(verbatim: detail)
            }
        }
    }

    private var shown: Binding<Bool> {
        Binding(
            get: { enabled && store.message != nil }, set: { if !$0 { store.message = nil } })
    }
}

extension View {
    /// `enabled` is false where another view shows the message.
    func settingsMessage(_ store: SettingsStore, enabled: Bool) -> some View {
        modifier(SettingsMessage(store: store, enabled: enabled))
    }
}
