import AppKit
import SwiftUI

/// What the sheets of the settings window share: the title, and the bar with 關閉. The sheet
/// can be resized from `minSize` up.
struct SettingsSheetFrame<Leading: View, Content: View>: View {
    let title: String
    /// The line under the title.
    var subtitle: String?
    let isBusy: Bool
    let minSize: CGSize
    let idealSize: CGSize
    /// Closes a popover of the sheet and returns true when one is open. Esc reaches 關閉 even
    /// then, as the sheet stays the key window.
    var closePopover: () -> Bool = { false }
    /// The left end of the bar.
    @ViewBuilder let leading: Leading
    @ViewBuilder let content: Content
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            VStack(alignment: .leading, spacing: 2) {
                Text(verbatim: title)
                    .font(.headline)
                if let subtitle {
                    Text(verbatim: subtitle)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                        .truncationMode(.middle)
                        .textSelection(.enabled)
                }
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 12)
            content
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
            Divider()
            HStack(spacing: 8) {
                leading
                Spacer()
                if isBusy {
                    ProgressView()
                        .controlSize(.small)
                }
                Button {
                    if !closePopover() {
                        dismiss()
                    }
                } label: {
                    Text(verbatim: "關閉")
                }
                .keyboardShortcut(.cancelAction)
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 12)
        }
        .frame(
            minWidth: minSize.width, idealWidth: idealSize.width, maxWidth: .infinity,
            minHeight: minSize.height, idealHeight: idealSize.height, maxHeight: .infinity)
        .background(ResizableSheet(minSize: minSize, idealSize: idealSize))
    }
}

/// SwiftUI gives a sheet its smallest width and a fixed size; `presentationSizing` needs
/// macOS 15 and does not change the latter.
private struct ResizableSheet: NSViewRepresentable {
    let minSize: CGSize
    let idealSize: CGSize

    func makeNSView(context: Context) -> SheetView {
        SheetView(minSize: minSize, idealSize: idealSize)
    }

    func updateNSView(_ view: SheetView, context: Context) {}

    final class SheetView: NSView {
        private let minSize: CGSize
        private let idealSize: CGSize
        private var focusScroller: FocusScroller?

        init(minSize: CGSize, idealSize: CGSize) {
            self.minSize = minSize
            self.idealSize = idealSize
            super.init(frame: .zero)
        }

        @available(*, unavailable)
        required init?(coder: NSCoder) {
            fatalError("init(coder:) is not used")
        }

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            focusScroller = window.map(FocusScroller.init)
            // After SwiftUI has set up the sheet, which would undo it.
            DispatchQueue.main.async { [weak self] in
                guard let self, let window = self.window, let content = window.contentView
                else { return }
                window.styleMask.insert(.resizable)
                // SwiftUI sets the window's own `contentMinSize` back to zero.
                NSLayoutConstraint.activate([
                    content.widthAnchor.constraint(greaterThanOrEqualToConstant: self.minSize.width),
                    content.heightAnchor.constraint(greaterThanOrEqualToConstant: self.minSize.height),
                ])
                window.setContentSize(self.idealSize)
            }
        }
    }
}
