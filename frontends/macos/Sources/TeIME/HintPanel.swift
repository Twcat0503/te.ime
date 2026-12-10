import AppKit
import HintLayout

/// What a popup shows.
enum HintContent {
    case line(String)
    case list(CandidatePage, fontSize: CGFloat)
    case badge(String)

    var isBadge: Bool {
        if case .badge = self { true } else { false }
    }

    var cornerRadius: CGFloat {
        switch self {
        case .line: HintFrame.lineCornerRadius
        case .list: HintFrame.listCornerRadius
        case .badge: HintFrame.badgeSize.height / 2
        }
    }

    var accessibilityText: String {
        switch self {
        case let .line(text), let .badge(text): text
        case let .list(page, _): page.accessibilityLabel
        }
    }
}

/// A popup next to the text: the zhuyin reading while a syllable is typed (ADR-0003), the
/// candidate list, or a badge when the mode changes. The list and the badge look like those of
/// the macOS Zhuyin input method. It never becomes key, so typing stays in the application; only
/// a candidate list takes clicks.
final class HintPanel: NSPanel {
    private static let gap: CGFloat = 2
    private static let badgeGap: CGFloat = 4
    private static let fadeInSeconds: TimeInterval = 0.14
    private static let fadeOutSeconds: TimeInterval = 0.18
    private static let badgeStartScale: CGFloat = 0.8

    private let surface = HintSurface()
    private let hintView: HintView
    /// Bumped by every show and hide, so a delayed hide or the end of a fade-out only acts on
    /// the state it was made for.
    private var generation = 0
    /// Shown and not hidden since; a popup that fades out is not presented any more.
    private(set) var isPresented = false

    /// `fontSize` is for a single line; a candidate list gives its own.
    init(fontSize: CGFloat) {
        hintView = HintView(lineFontSize: fontSize)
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
        // The fades are made here, so they can be left out and cancelled.
        animationBehavior = .none
        hintView.frame = surface.bounds
        hintView.autoresizingMask = [.width, .height]
        surface.addSubview(hintView)
        contentView = surface
    }

    override var canBecomeKey: Bool { false }
    override var canBecomeMain: Bool { false }

    func showLine(_ text: String, near anchor: NSRect?, placement: Placement) {
        present(.line(text), near: anchor, placement: placement, choose: nil)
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
        present(.list(page, fontSize: fontSize), near: anchor, placement: placement, choose: choose)
    }

    /// The mode notice: a badge centred on the caret that goes away by itself.
    func flash(_ text: String, near anchor: NSRect?, placement: Placement, seconds: TimeInterval) {
        present(.badge(text), near: anchor, placement: placement, choose: nil)
        let shown = generation
        DispatchQueue.main.asyncAfter(deadline: .now() + seconds) { [weak self] in
            if let self, self.generation == shown {
                self.hide()
            }
        }
    }

    func hide() {
        guard isPresented else { return }
        isPresented = false
        generation &+= 1
        guard isVisible else { return }
        // What fades out is gone: a click on it must not choose from a list that has closed.
        ignoresMouseEvents = true
        guard !Self.reduceMotion else {
            orderOut(nil)
            return
        }
        let hidden = generation
        fade(to: 0, seconds: Self.fadeOutSeconds, timing: .easeIn) { [self] in
            // A show or another hide in the meantime has taken over.
            if generation == hidden {
                orderOut(nil)
            }
        }
    }

    /// Puts `content` in the popup and returns the size it needs, without moving or showing it.
    func setContent(_ content: HintContent, choose: ((Int) -> Void)?) -> NSSize {
        let size = hintView.show(content, choose: choose)
        surface.apply(content)
        return size
    }

    /// Without an anchor a visible popup keeps its top left, and a hidden one goes to the
    /// pointer.
    private func present(
        _ content: HintContent, near anchor: NSRect?, placement: Placement,
        choose: ((Int) -> Void)?
    ) {
        generation &+= 1
        let size = setContent(content, choose: choose)
        // The badge sits in the middle of the caret, text goes on from its left edge.
        let centring = content.isBadge ? -size.width / 2 : 0
        let gap = content.isBadge ? Self.badgeGap : Self.gap
        let origin: NSPoint
        switch anchor?.offsetBy(dx: centring, dy: 0) {
        case let anchor?:
            origin = PopupLayout.origin(
                near: anchor, size: size, gap: gap, placement: placement,
                visible: Self.visibleFrame(around: anchor))
        case nil where isVisible:
            let topLeft = NSPoint(x: frame.minX, y: frame.maxY - size.height)
            origin = PopupLayout.clamp(topLeft, size: size, into: Self.visibleFrame(around: frame))
        case nil:
            let pointer = NSRect(origin: NSEvent.mouseLocation, size: .zero).offsetBy(dx: centring, dy: 0)
            origin = PopupLayout.origin(
                near: pointer, size: size, gap: gap, placement: placement,
                visible: Self.visibleFrame(around: pointer))
        }
        ignoresMouseEvents = choose == nil
        // The badge is a plain disc on the text, like the one of the system.
        hasShadow = !content.isBadge
        setFrame(NSRect(origin: origin, size: size), display: true)
        // The shadow follows the outline, which changes with the size and the corners.
        invalidateShadow()
        reveal(scalingIn: content.isBadge)
    }

    /// A popup that appears fades in; one that is already there, also while it fades out, takes
    /// the new content at once, as it changes with every key.
    private func reveal(scalingIn: Bool) {
        let wasOnScreen = isVisible
        let wasPresented = isPresented
        isPresented = true
        guard !Self.reduceMotion else {
            alphaValue = 1
            orderFrontRegardless()
            return
        }
        if !wasOnScreen {
            alphaValue = 0
        }
        orderFrontRegardless()
        guard !wasPresented || !wasOnScreen else { return }
        fade(to: 1, seconds: Self.fadeInSeconds, timing: .easeOut)
        if scalingIn && !wasOnScreen {
            surface.scaleIn(from: Self.badgeStartScale, seconds: Self.fadeInSeconds)
        }
    }

    private func fade(
        to alpha: CGFloat, seconds: TimeInterval, timing: CAMediaTimingFunctionName,
        then completion: (() -> Void)? = nil
    ) {
        NSAnimationContext.runAnimationGroup { context in
            context.duration = seconds
            context.timingFunction = CAMediaTimingFunction(name: timing)
            animator().alphaValue = alpha
        } completionHandler: {
            completion?()
        }
    }

    private static var reduceMotion: Bool {
        NSWorkspace.shared.accessibilityDisplayShouldReduceMotion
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

/// The body of a popup: the system material in a rounded shape with a thin outline, under the
/// view that draws the text. The panel never becomes key, which would leave the material in its
/// inactive look, so it is kept active. The badge has no material, only its own colour.
private final class HintSurface: NSView {
    private let material = NSVisualEffectView()

    override init(frame: NSRect) {
        super.init(frame: frame)
        wantsLayer = true
        layer?.masksToBounds = true
        material.material = .popover
        material.blendingMode = .behindWindow
        material.state = .active
        material.frame = bounds
        material.autoresizingMask = [.width, .height]
        addSubview(material)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) is not used")
    }

    func apply(_ content: HintContent) {
        guard let layer else { return }
        // The backing layer must not animate the new shape in; a popup changes with every key.
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        layer.cornerRadius = content.cornerRadius
        // A capsule needs true half circles; the other shapes take the continuous corners of the system.
        layer.cornerCurve = content.isBadge ? .circular : .continuous
        layer.borderWidth = content.isBadge ? 0 : HintFrame.border
        CATransaction.commit()
        material.isHidden = content.isBadge
        updateOutlineColor()
    }

    /// Grows from `scale` to full size around the middle. The layer of a view turns about its
    /// bottom left corner, so the shift brings the middle back.
    func scaleIn(from scale: CGFloat, seconds: TimeInterval) {
        guard let layer else { return }
        let anchor = layer.anchorPoint
        let shiftX = (0.5 - anchor.x) * bounds.width
        let shiftY = (0.5 - anchor.y) * bounds.height
        var start = CATransform3DMakeTranslation(shiftX, shiftY, 0)
        start = CATransform3DScale(start, scale, scale, 1)
        start = CATransform3DTranslate(start, -shiftX, -shiftY, 0)
        let animation = CABasicAnimation(keyPath: "transform")
        animation.fromValue = NSValue(caTransform3D: start)
        animation.toValue = NSValue(caTransform3D: CATransform3DIdentity)
        animation.duration = seconds
        animation.timingFunction = CAMediaTimingFunction(name: .easeOut)
        layer.add(animation, forKey: "scaleIn")
    }

    override func viewDidChangeEffectiveAppearance() {
        super.viewDidChangeEffectiveAppearance()
        updateOutlineColor()
    }

    /// A layer only takes a fixed colour, so the dynamic one is resolved again with the appearance.
    private func updateOutlineColor() {
        effectiveAppearance.performAsCurrentDrawingAppearance {
            layer?.borderColor = NSColor.tertiaryLabelColor.cgColor
        }
    }
}

/// Draws what is on a popup, in dynamic system colours so it follows light and dark mode and
/// the increased-contrast setting. The material below shows through.
private final class HintView: NSView {
    private static let indexFont = NSFont.monospacedDigitSystemFont(ofSize: 8.5, weight: .regular)
    private static let badgeFont = font(ofSize: 11, name: "PingFangTC-Semibold")

    private let lineFont: NSFont
    private var listFont: NSFont
    private var content: HintContent = .line("")
    private var listFrame: CandidateListFrame?
    private var choose: ((Int) -> Void)?
    /// The row the button went down on; a click chooses it only if released there.
    private var pressedRow: Int?

    init(lineFontSize: CGFloat) {
        lineFont = Self.font(ofSize: lineFontSize)
        listFont = lineFont
        super.init(frame: .zero)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("init(coder:) is not used")
    }

    override var isFlipped: Bool { true }

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    /// Takes `content` and returns the size of the popup it needs.
    func show(_ content: HintContent, choose: ((Int) -> Void)?) -> NSSize {
        self.content = content
        self.choose = choose
        pressedRow = nil
        listFrame = nil
        setAccessibilityLabel(content.accessibilityText)
        needsDisplay = true
        switch content {
        case let .line(text):
            return HintFrame.lineSize(text: textSize(text, font: lineFont))
        case let .list(page, fontSize):
            listFont = Self.font(ofSize: fontSize)
            let sizes = page.texts.map { textSize($0, font: listFont) }
            let frame = CandidateListFrame(
                rows: sizes.count, textWidth: sizes.map(\.width).max() ?? 0,
                textHeight: sizes.map(\.height).max() ?? 0, pageCount: page.pageCount)
            listFrame = frame
            return frame.size
        case .badge:
            return HintFrame.badgeSize
        }
    }

    /// The system font has no CJK glyphs of its own; naming PingFang TC keeps the Traditional
    /// Chinese forms whatever the preferred languages are.
    private static func font(ofSize size: CGFloat, name: String = "PingFang TC") -> NSFont {
        NSFont(name: name, size: size) ?? .systemFont(ofSize: size)
    }

    private func attributed(_ text: String, font: NSFont, color: NSColor) -> NSAttributedString {
        NSAttributedString(string: text, attributes: [.font: font, .foregroundColor: color])
    }

    private func textSize(_ text: String, font: NSFont) -> CGSize {
        let size = attributed(text, font: font, color: .labelColor).size()
        return CGSize(width: ceil(size.width), height: ceil(size.height))
    }

    override func viewDidChangeEffectiveAppearance() {
        super.viewDidChangeEffectiveAppearance()
        needsDisplay = true
    }

    override func draw(_ dirtyRect: NSRect) {
        switch content {
        case let .line(text):
            drawText(text, font: lineFont, color: .labelColor, x: nil, midY: bounds.midY)
        case let .list(page, _):
            if let listFrame {
                drawList(page, frame: listFrame)
            }
        case let .badge(text):
            NSColor.controlAccentColor.setFill()
            NSBezierPath.fill(bounds)
            drawText(text, font: Self.badgeFont, color: .alternateSelectedControlTextColor, x: nil, midY: bounds.midY)
        }
    }

    private func drawList(_ page: CandidatePage, frame: CandidateListFrame) {
        if let track = frame.scrollerTrack {
            fillPill(track, with: NSColor.labelColor.withAlphaComponent(0.05))
            if let thumb = frame.scrollerThumb(page: page.page) {
                fillPill(thumb, with: .secondaryLabelColor)
            }
        }
        for (index, text) in page.texts.enumerated() {
            let chosen = index == page.highlighted
            if chosen {
                fillPill(frame.capsuleFrame(index), with: .controlAccentColor)
            }
            let textColor: NSColor = chosen ? .alternateSelectedControlTextColor : .labelColor
            let indexColor: NSColor = chosen ? .alternateSelectedControlTextColor : .secondaryLabelColor
            drawText(
                CandidatePage.indexLabel(index), font: Self.indexFont, color: indexColor,
                x: CandidateListFrame.indexX, midY: frame.contentMidY(index) + CandidateListFrame.indexDrop)
            drawText(
                text, font: listFont, color: textColor, x: CandidateListFrame.textX,
                midY: frame.contentMidY(index))
        }
        NSColor.separatorColor.setFill()
        for index in page.texts.indices {
            if let line = frame.separator(after: index, highlighted: page.highlighted) {
                NSBezierPath.fill(line)
            }
        }
    }

    private func fillPill(_ rect: NSRect, with color: NSColor) {
        color.setFill()
        let radius = min(rect.width, rect.height) / 2
        NSBezierPath(roundedRect: rect, xRadius: radius, yRadius: radius).fill()
    }

    /// Draws `text` with its vertical middle at `midY`, from `x`, or centred when that is nil.
    private func drawText(_ text: String, font: NSFont, color: NSColor, x: CGFloat?, midY: CGFloat) {
        let string = attributed(text, font: font, color: color)
        let size = string.size()
        string.draw(at: NSPoint(x: x ?? bounds.midX - size.width / 2, y: midY - ceil(size.height) / 2))
    }

    private func candidateRow(at event: NSEvent) -> Int? {
        listFrame?.row(at: convert(event.locationInWindow, from: nil))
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
