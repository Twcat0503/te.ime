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
    /// The key that chooses each row (the `candidate_select_keys` setting); 1–9 when not given,
    /// empty while those keys still type.
    public var labels: [String]
    /// The row Enter chooses; past the last row while Enter still sends what was typed.
    public var highlighted: Int
    public var page: Int
    public var pageCount: Int

    public init(
        texts: [String], labels: [String]? = nil, highlighted: Int, page: Int, pageCount: Int
    ) {
        self.texts = texts
        self.labels = labels ?? texts.indices.map { "\($0 + 1)" }
        self.highlighted = highlighted
        self.page = page
        self.pageCount = pageCount
    }

    /// The key that chooses row `index`.
    public func label(_ index: Int) -> String {
        labels.indices.contains(index) ? labels[index] : ""
    }

    /// A row as a screen reader gets it: the key, if any, then the text.
    public static func rowLabel(_ label: String, _ text: String) -> String {
        label.isEmpty ? text : "\(label). \(text)"
    }

    public var rows: [String] {
        texts.indices.map { Self.rowLabel(label($0), texts[$0]) }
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

/// What the popups share, in points. The sizes follow the candidate window of the macOS Zhuyin
/// input method; the list itself is `CandidateListFrame`.
public enum HintFrame {
    /// The outline of a popup; half a point is one pixel on a Retina display.
    public static let border: CGFloat = 0.5
    public static let listCornerRadius: CGFloat = 14
    public static let lineCornerRadius: CGFloat = 10
    /// The mode badge, a capsule.
    public static let badgeSize = CGSize(width: 30, height: 23)
    /// The reading is as high as a row of the list, so both start alike when one replaces the other.
    public static let lineMinimumHeight: CGFloat = 28
    /// Between the text of a line and its edge, the outline included.
    public static let linePadding = CGSize(width: 10, height: 3)

    /// A single line, such as the reading, with its padding and border.
    public static func lineSize(text: CGSize) -> CGSize {
        CGSize(
            width: text.width + 2 * linePadding.width,
            height: max(lineMinimumHeight, text.height + 2 * linePadding.height)
        )
    }
}

/// Where everything of the candidate list goes, in the coordinates of a flipped view (the origin
/// at the top left, rows counted from the top). A row has a small digit and the text; the chosen
/// one gets an accent capsule; several pages add a scroll indicator at the right.
public struct CandidateListFrame: Equatable, Sendable {
    /// A row takes at least this much, whatever the font; the capsule is inset from it all around.
    public static let minimumRowHeight: CGFloat = 28
    /// A taller font than the 16 points the minimum is made for gets this much more than its
    /// own height, so its row still has room.
    public static let rowPadding: CGFloat = 6
    public static let capsuleInset: CGFloat = 2
    /// Left edges of the digit and of the text, from the left edge of the popup.
    public static let indexX: CGFloat = 6.5
    public static let textX: CGFloat = 16
    /// The small digit sits this much below the middle of the text, which looks level with it.
    public static let indexDrop: CGFloat = 0.5
    /// Between the end of the longest text and the end of the capsule.
    public static let textTrailing: CGFloat = 14
    /// Separators stop this far inside the ends of the capsule, whose ends are round.
    public static let separatorInset: CGFloat = 6
    public static let separatorHeight: CGFloat = 1
    /// A one-character list stays this wide at least.
    public static let minimumWidth: CGFloat = 112

    public static let scrollerWidth: CGFloat = 11
    /// Between the scroller and the edge of the popup, and between it and the rows.
    public static let scrollerMargin: CGFloat = 3
    public static let scrollerGap: CGFloat = 3
    /// The scroller keeps this clear of the top and bottom of the popup, away from its round corners.
    public static let scrollerInsetY: CGFloat = 6
    /// What the scroller takes at the right of the rows, with its gaps.
    private static let scrollerColumn = scrollerWidth + scrollerMargin + scrollerGap

    public let rows: Int
    public let rowHeight: CGFloat
    public let pageCount: Int
    public let size: CGSize

    /// `textWidth` and `textHeight` are the largest measured text of the page, the digit apart.
    public init(rows: Int, textWidth: CGFloat, textHeight: CGFloat, pageCount: Int) {
        self.rows = max(rows, 0)
        self.pageCount = pageCount
        rowHeight = max(Self.minimumRowHeight, ceil(textHeight) + Self.rowPadding)
        let width =
            Self.textX + textWidth + Self.textTrailing + Self.capsuleInset + HintFrame.border
            + (pageCount > 1 ? Self.scrollerColumn : 0)
        size = CGSize(
            width: max(Self.minimumWidth, ceil(width)),
            height: CGFloat(self.rows) * rowHeight + 2 * HintFrame.border
        )
    }

    /// Several pages: the scroller takes a column at the right.
    public var hasScroller: Bool { pageCount > 1 }

    /// Row `index`: its capsule goes inside, a click anywhere in it chooses it. The scroller
    /// column is not part of it.
    public func rowFrame(_ index: Int) -> CGRect {
        CGRect(
            x: HintFrame.border,
            y: HintFrame.border + CGFloat(index) * rowHeight,
            width: size.width - 2 * HintFrame.border - (hasScroller ? Self.scrollerColumn : 0),
            height: rowHeight
        )
    }

    public func capsuleFrame(_ index: Int) -> CGRect {
        rowFrame(index).insetBy(dx: Self.capsuleInset, dy: Self.capsuleInset)
    }

    /// The middle of what a row shows, its digit and its text. A separator takes the bottom of
    /// the row, so it is the middle of what is left.
    public func contentMidY(_ index: Int) -> CGFloat {
        rowFrame(index).minY + (rowHeight - Self.separatorHeight) / 2
    }

    /// The line under row `index`. Rows next to the chosen one have none, as its capsule would
    /// touch it, and the last row has none.
    public func separator(after index: Int, highlighted: Int?) -> CGRect? {
        guard index >= 0, index < rows - 1 else { return nil }
        if let highlighted, highlighted == index || highlighted == index + 1 {
            return nil
        }
        let capsule = capsuleFrame(index)
        return CGRect(
            x: capsule.minX + Self.separatorInset,
            y: rowFrame(index).maxY - Self.separatorHeight,
            width: capsule.width - 2 * Self.separatorInset,
            height: Self.separatorHeight
        )
    }

    /// The groove the scroller's thumb runs in; none for a single page.
    public var scrollerTrack: CGRect? {
        guard hasScroller else { return nil }
        return CGRect(
            x: size.width - HintFrame.border - Self.scrollerMargin - Self.scrollerWidth,
            y: Self.scrollerInsetY,
            width: Self.scrollerWidth,
            height: max(size.height - 2 * Self.scrollerInsetY, 0)
        )
    }

    /// The thumb of `page`: as long as the track is, divided by the pages, and no shorter than it
    /// is wide, moving from the top of the track to its bottom.
    public func scrollerThumb(page: Int) -> CGRect? {
        guard let track = scrollerTrack else { return nil }
        let length = min(max(track.height / CGFloat(pageCount), Self.scrollerWidth), track.height)
        let fraction = CGFloat(min(max(page, 0), pageCount - 1)) / CGFloat(pageCount - 1)
        return CGRect(
            x: track.minX, y: track.minY + (track.height - length) * fraction, width: track.width,
            height: length)
    }

    /// The row under `point`; the outline, the scroller and what is under the last row are none.
    public func row(at point: CGPoint) -> Int? {
        guard rows > 0, rowHeight > 0 else { return nil }
        let area = rowFrame(0)
        guard point.x >= area.minX, point.x < area.maxX, point.y >= area.minY else { return nil }
        let index = Int((point.y - area.minY) / rowHeight)
        return index < rows ? index : nil
    }
}
