import AppKit
import HintLayout

/// A popup next to the text: the zhuyin reading while a syllable is typed (the blue box of
/// ADR-0003), the candidate list, or a short notice when the mode changes. It never becomes key,
/// so typing stays in the application; only a candidate list takes clicks.
final class HintPanel: NSPanel {
    private static let gap: CGFloat = 2

    private let hintView: HintView
    /// Bumped by every show and hide, so a flash hides only what it showed.
    private var generation = 0

    /// `fontSize` is for a single line; a candidate list gives its own.
    init(fontSize: CGFloat) {
        hintView = HintView(fontSize: fontSize)
        super.init(
            contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered,
            defer: true)
        isOpaque = false
        backgroundColor = .clear
        hasShadow = true
        // Above menus, so text fields in them and in Spotlight can show it too.
        level = NSWindow.Level(Int(CGWindowLevelForKey(.popUpMenuWindow)) + 1)
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .transient]
        isReleasedWhenClosed = false
        hidesOnDeactivate = false
        animationBehavior = .none
        contentView = hintView
    }

    override var canBecomeKey: Bool { false }
    override var canBecomeMain: Bool { false }

    func showLine(_ text: String, near anchor: NSRect?, placement: Placement) {
        hintView.show(.line(text), choose: nil)
        present(near: anchor, placement: placement, clickable: false)
    }

    /// A click on a row calls `choose` with its index on the page.
    func showCandidates(
        _ page: CandidatePage, fontSize: CGFloat, near anchor: NSRect?, placement: Placement,
        choose: @escaping (Int) -> Void
    ) {
        guard !page.texts.isEmpty else {
            hide()
            return
        }
        hintView.show(.list(page, fontSize: fontSize), choose: choose)
        present(near: anchor, placement: placement, clickable: true)
    }

    func flash(_ text: String, near anchor: NSRect?, placement: Placement, seconds: TimeInterval) {
        showLine(text, near: anchor, placement: placement)
        let shown = generation
        DispatchQueue.main.asyncAfter(deadline: .now() + seconds) { [weak self] in
            if let self, self.generation == shown {
                self.hide()
            }
        }
    }

    func hide() {
        generation &+= 1
        if isVisible {
            orderOut(nil)
        }
    }

    /// Without an anchor a visible popup keeps its top left, and a hidden one goes to the
    /// pointer.
    private func present(near anchor: NSRect?, placement: Placement, clickable: Bool) {
        generation &+= 1
        let size = hintView.fittingContentSize()
        let origin: NSPoint
        switch anchor {
        case let anchor?:
            origin = PopupLayout.origin(
                near: anchor, size: size, gap: Self.gap, placement: placement,
                visible: Self.visibleFrame(around: anchor))
        case nil where isVisible:
            let topLeft = NSPoint(x: frame.minX, y: frame.maxY - size.height)
            origin = PopupLayout.clamp(topLeft, size: size, into: Self.visibleFrame(around: frame))
        case nil:
            let pointer = NSRect(origin: NSEvent.mouseLocation, size: .zero)
            origin = PopupLayout.origin(
                near: pointer, size: size, gap: Self.gap, placement: placement,
                visible: Self.visibleFrame(around: pointer))
        }
        ignoresMouseEvents = !clickable
        setFrame(NSRect(origin: origin, size: size), display: true)
        orderFrontRegardless()
    }

    private static func visibleFrame(around rect: NSRect) -> NSRect {
        let point = NSPoint(x: rect.minX, y: rect.minY)
        let screen =
            NSScreen.screens.first { NSPointInRect(point, $0.frame) }
            ?? NSScreen.screens.first { $0.frame.intersects(rect) }
            ?? NSScreen.main
        return screen?.visibleFrame ?? rect.insetBy(dx: -10_000, dy: -10_000)
    }
}

/// Draws a popup with dynamic system colours, so it follows light and dark mode and the
/// increased-contrast setting, with the accent colour as the frame like the ASUS reading box.
private final class HintView: NSView {
    enum Content {
        case line(String)
        case list(CandidatePage, fontSize: CGFloat)
    }

    private let lineFont: NSFont
    private var content: Content = .line("")
    private var choose: ((Int) -> Void)?
    /// The row the button went down on; a click chooses it only if released there.
    private var pressedRow: Int?

    init(fontSize: CGFloat) {
        lineFont = Self.font(ofSize: fontSize)
        super.init(frame: .zero)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) is not used")
    }

    override var isFlipped: Bool { true }

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    func show(_ content: Content, choose: ((Int) -> Void)?) {
        self.content = content
        self.choose = choose
        pressedRow = nil
        setAccessibilityLabel(accessibilityText)
        needsDisplay = true
    }

    /// The system font has no CJK glyphs of its own; naming PingFang TC keeps the Traditional
    /// Chinese forms whatever the preferred languages are.
    private static func font(ofSize size: CGFloat) -> NSFont {
        NSFont(name: "PingFang TC", size: size) ?? .systemFont(ofSize: size)
    }

    private var accessibilityText: String {
        switch content {
        case let .line(text): text
        case let .list(page, _): page.accessibilityLabel
        }
    }

    private func attributed(_ text: String, font: NSFont, color: NSColor) -> NSAttributedString {
        NSAttributedString(string: text, attributes: [.font: font, .foregroundColor: color])
    }

    private func textSize(_ text: String, font: NSFont) -> CGSize {
        let size = attributed(text, font: font, color: .labelColor).size()
        return CGSize(width: ceil(size.width), height: ceil(size.height))
    }

    private struct ListLayout {
        let font: NSFont
        let frame: HintFrame
        let size: CGSize
        let rows: [String]
        let footer: String?
    }

    private func listLayout(_ page: CandidatePage, fontSize: CGFloat) -> ListLayout {
        let font = Self.font(ofSize: fontSize)
        let rows = page.rows
        let lines = rows + [page.footer].compactMap { $0 }
        let sizes = lines.map { textSize($0, font: font) }
        let frame = HintFrame(textHeight: sizes.map(\.height).max() ?? 0)
        let size = frame.listSize(textWidth: sizes.map(\.width).max() ?? 0, lines: lines.count)
        return ListLayout(font: font, frame: frame, size: size, rows: rows, footer: page.footer)
    }

    func fittingContentSize() -> CGSize {
        switch content {
        case let .line(text):
            HintFrame.lineSize(text: textSize(text, font: lineFont))
        case let .list(page, fontSize):
            listLayout(page, fontSize: fontSize).size
        }
    }

    override func viewDidChangeEffectiveAppearance() {
        super.viewDidChangeEffectiveAppearance()
        needsDisplay = true
    }

    override func draw(_ dirtyRect: NSRect) {
        NSColor.controlAccentColor.setFill()
        bounds.fill()
        NSColor.textBackgroundColor.setFill()
        bounds.insetBy(dx: HintFrame.border, dy: HintFrame.border).fill()
        switch content {
        case let .line(text):
            let size = textSize(text, font: lineFont)
            let origin = NSPoint(x: bounds.midX - size.width / 2, y: bounds.midY - size.height / 2)
            attributed(text, font: lineFont, color: .labelColor).draw(at: origin)
        case let .list(page, fontSize):
            drawList(page, layout: listLayout(page, fontSize: fontSize))
        }
    }

    private func drawList(_ page: CandidatePage, layout: ListLayout) {
        for (index, label) in layout.rows.enumerated() {
            let row = layout.frame.row(index, in: bounds)
            let chosen = index == page.highlighted
            if chosen {
                NSColor.selectedContentBackgroundColor.setFill()
                row.fill()
            }
            let color: NSColor = chosen ? .alternateSelectedControlTextColor : .labelColor
            drawText(attributed(label, font: layout.font, color: color), in: layout.frame.textArea(row))
        }
        if let footer = layout.footer {
            let area = layout.frame.textArea(layout.frame.row(layout.rows.count, in: bounds))
            let text = attributed(footer, font: layout.font, color: .secondaryLabelColor)
            let width = ceil(text.size().width)
            drawText(text, in: NSRect(x: area.maxX - width, y: area.minY, width: width, height: area.height))
        }
    }

    /// Draws `text` at the left of `area`, centred vertically.
    private func drawText(_ text: NSAttributedString, in area: NSRect) {
        let height = ceil(text.size().height)
        text.draw(at: NSPoint(x: area.minX, y: area.minY + (area.height - height) / 2))
    }

    private func candidateRow(at event: NSEvent) -> Int? {
        guard case let .list(page, fontSize) = content else { return nil }
        let point = convert(event.locationInWindow, from: nil)
        let layout = listLayout(page, fontSize: fontSize)
        return layout.frame.row(at: point.y, in: bounds, rows: layout.rows.count)
    }

    override func mouseDown(with event: NSEvent) {
        pressedRow = candidateRow(at: event)
    }

    override func mouseUp(with event: NSEvent) {
        let pressed = pressedRow
        pressedRow = nil
        guard let pressed, candidateRow(at: event) == pressed else { return }
        choose?(pressed)
    }
}
