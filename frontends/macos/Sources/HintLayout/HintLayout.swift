// The CGRect geometry (minX, insetBy, …) comes with CoreGraphics on macOS and with Foundation
// elsewhere, so the tests also run in a Linux Swift container.
#if canImport(CoreGraphics)
    import CoreGraphics
#endif
import Foundation

/// The side of the text a popup goes on; it takes the other side when the preferred one does
/// not fit on the screen.
public enum Placement: Sendable {
    case below
    case above
}

/// The open page of the candidate list, copied out of the engine so nothing points into it
/// while the popup is drawn.
public struct CandidatePage: Equatable, Sendable {
    public var texts: [String]
    public var highlighted: Int
    public var page: Int
    public var pageCount: Int

    public init(texts: [String], highlighted: Int, page: Int, pageCount: Int) {
        self.texts = texts
        self.highlighted = highlighted
        self.page = page
        self.pageCount = pageCount
    }

    /// A row shows the digit key that chooses it, then the text.
    public static func rowLabel(_ index: Int, _ text: String) -> String {
        "\(index + 1). \(text)"
    }

    public var rows: [String] {
        texts.enumerated().map { Self.rowLabel($0.offset, $0.element) }
    }

    /// The page counter, only for a list of several pages.
    public var footer: String? {
        pageCount > 1 ? "\(page + 1)/\(pageCount)" : nil
    }

    /// What a screen reader gets: the rows in order.
    public var accessibilityLabel: String {
        rows.joined(separator: " ")
    }
}

public enum TextPosition {
    /// The core reports the caret as a UTF-8 byte offset; marked text counts UTF-16 units.
    public static func utf16Count<Bytes: Collection>(ofUTF8 bytes: Bytes) -> Int
    where Bytes.Element == UInt8 {
        String(decoding: bytes, as: UTF8.self).utf16.count
    }

    /// The character of marked text whose rectangle locates a caret: clients report nothing
    /// past the last character, so a caret at the end uses the one before it.
    public static func measuredIndex(caret: Int, length: Int) -> Int {
        max(caret >= length ? length - 1 : caret, 0)
    }
}

/// Popup positions in screen coordinates with the origin at the bottom left, as AppKit uses.
public enum PopupLayout {
    /// The origin of a popup of `size` next to `anchor`, a line of text, inside `visible`.
    public static func origin(
        near anchor: CGRect, size: CGSize, gap: CGFloat, placement: Placement, visible: CGRect
    ) -> CGPoint {
        let below = anchor.minY - gap - size.height
        let above = anchor.maxY + gap
        let fitsBelow = below >= visible.minY
        let fitsAbove = above + size.height <= visible.maxY
        let y: CGFloat
        switch placement {
        case .below where fitsBelow || !fitsAbove: y = below
        case .above where fitsAbove || !fitsBelow: y = above
        case .below: y = above
        case .above: y = below
        }
        return clamp(CGPoint(x: anchor.minX, y: y), size: size, into: visible)
    }

    /// Moves a popup of `size` at `origin` inside `visible`. A popup that changes size in place
    /// could otherwise grow past the edge; one larger than `visible` keeps its top left visible.
    public static func clamp(_ origin: CGPoint, size: CGSize, into visible: CGRect) -> CGPoint {
        CGPoint(
            x: max(min(origin.x, visible.maxX - size.width), visible.minX),
            y: min(max(origin.y, visible.minY), visible.maxY - size.height)
        )
    }
}

/// Sizes of a popup apart from its measured text, in points. In a list every line, the
/// footer included, takes one row; rows are counted from the top.
public struct HintFrame: Equatable, Sendable {
    public static let border: CGFloat = 1
    public static let padX: CGFloat = 8
    public static let lineExtra = CGSize(width: 16, height: 8)

    public var rowHeight: CGFloat

    public init(textHeight: CGFloat) {
        rowHeight = textHeight + 4
    }

    /// A single line, such as the reading, with its padding and border.
    public static func lineSize(text: CGSize) -> CGSize {
        CGSize(width: text.width + lineExtra.width, height: text.height + lineExtra.height)
    }

    public func listSize(textWidth: CGFloat, lines: Int) -> CGSize {
        CGSize(
            width: textWidth + 2 * Self.padX + 2 * Self.border,
            height: CGFloat(lines) * rowHeight + 2 * Self.border
        )
    }

    /// Row `index` in `bounds` of a flipped view; the highlight fills all of it.
    public func row(_ index: Int, in bounds: CGRect) -> CGRect {
        CGRect(
            x: bounds.minX + Self.border,
            y: bounds.minY + Self.border + CGFloat(index) * rowHeight,
            width: bounds.width - 2 * Self.border,
            height: rowHeight
        )
    }

    public func textArea(_ row: CGRect) -> CGRect {
        row.insetBy(dx: Self.padX, dy: 0)
    }

    /// The candidate row at height `y` of a flipped view, of `rows`; the border and footer
    /// are none.
    public func row(at y: CGFloat, in bounds: CGRect, rows: Int) -> Int? {
        let offset = y - bounds.minY - Self.border
        guard offset >= 0, rowHeight > 0 else { return nil }
        let index = Int(offset / rowHeight)
        return index < rows ? index : nil
    }
}
