#if canImport(CoreGraphics)
    import CoreGraphics
#endif
import Foundation
import HintLayout
import XCTest

final class CandidatePageTests: XCTestCase {
    private func page(_ texts: [String], highlighted: Int = 0, page: Int = 0, of count: Int = 1)
        -> CandidatePage
    {
        CandidatePage(texts: texts, highlighted: highlighted, page: page, pageCount: count)
    }

    func testRowsStartWithTheirSelectKey() {
        XCTAssertEqual(CandidatePage.rowLabel("1", "的"), "1. 的")
        XCTAssertEqual(page(["的", "地"]).label(1), "2")
        XCTAssertEqual(page(["的", "地"]).rows, ["1. 的", "2. 地"])
        let letters = CandidatePage(
            texts: ["的", "地"], labels: ["a", "s"], highlighted: 0, page: 0, pageCount: 1)
        XCTAssertEqual(letters.rows, ["a. 的", "s. 地"])
        XCTAssertEqual(letters.label(2), "")
        let typing = CandidatePage(
            texts: ["app", "apple"], labels: ["", ""], highlighted: 0, page: 0, pageCount: 1)
        XCTAssertEqual(typing.rows, ["app", "apple"])
    }

    func testAccessibilityLabelListsTheRows() {
        XCTAssertEqual(page(["的", "地", "得"], highlighted: 1).accessibilityLabel, "1. 的 2. 地 3. 得")
    }
}

final class TextPositionTests: XCTestCase {
    func testUTF8OffsetBecomesUTF16Units() {
        XCTAssertEqual(TextPosition.utf16Count(ofUTF8: "".utf8), 0)
        XCTAssertEqual(TextPosition.utf16Count(ofUTF8: "你好".utf8.prefix(3)), 1)
        XCTAssertEqual(TextPosition.utf16Count(ofUTF8: "a你5k".utf8.prefix(4)), 2)
        XCTAssertEqual(TextPosition.utf16Count(ofUTF8: "😀x".utf8.prefix(4)), 2, "surrogate pair")
        XCTAssertEqual(TextPosition.utf16Count(ofUTF8: "𠮷字".utf8), 3)
    }

    func testCaretAtTheEndIsMeasuredOnTheLastCharacter() {
        XCTAssertEqual(TextPosition.measuredIndex(caret: 0, length: 0), 0)
        XCTAssertEqual(TextPosition.measuredIndex(caret: 0, length: 3), 0)
        XCTAssertEqual(TextPosition.measuredIndex(caret: 1, length: 3), 1)
        XCTAssertEqual(TextPosition.measuredIndex(caret: 3, length: 3), 2)
        XCTAssertEqual(TextPosition.measuredIndex(caret: 5, length: 3), 2)
    }
}

final class PopupLayoutTests: XCTestCase {
    private let screen = CGRect(x: 0, y: 0, width: 1000, height: 800)
    private let size = CGSize(width: 100, height: 50)

    private func origin(_ line: CGRect, _ placement: Placement) -> CGPoint {
        PopupLayout.origin(near: line, size: size, gap: 2, placement: placement, visible: screen)
    }

    func testGoesOnThePreferredSideWhenItFits() {
        let line = CGRect(x: 300, y: 400, width: 1, height: 20)
        XCTAssertEqual(origin(line, .below), CGPoint(x: 300, y: 348))
        XCTAssertEqual(origin(line, .above), CGPoint(x: 300, y: 422))
    }

    func testTakesTheOtherSideAtTheScreenEdge() {
        let nearBottom = CGRect(x: 300, y: 30, width: 1, height: 20)
        XCTAssertEqual(origin(nearBottom, .below), CGPoint(x: 300, y: 52))
        let nearTop = CGRect(x: 300, y: 760, width: 1, height: 20)
        XCTAssertEqual(origin(nearTop, .above), CGPoint(x: 300, y: 708))
    }

    func testStaysOnScreenHorizontally() {
        let nearRight = CGRect(x: 980, y: 400, width: 1, height: 20)
        XCTAssertEqual(origin(nearRight, .below).x, 900)
        let offLeft = CGRect(x: -40, y: 400, width: 1, height: 20)
        XCTAssertEqual(origin(offLeft, .below).x, 0)
    }

    func testClampKeepsTheTopLeftOfAnOversizedPopup() {
        let visible = CGRect(x: 0, y: 0, width: 1000, height: 800)
        XCTAssertEqual(
            PopupLayout.clamp(CGPoint(x: 100, y: 100), size: CGSize(width: 200, height: 300), into: visible),
            CGPoint(x: 100, y: 100))
        XCTAssertEqual(
            PopupLayout.clamp(CGPoint(x: 900, y: 700), size: CGSize(width: 200, height: 300), into: visible),
            CGPoint(x: 800, y: 500))
        XCTAssertEqual(
            PopupLayout.clamp(CGPoint(x: -50, y: -20), size: CGSize(width: 200, height: 300), into: visible),
            CGPoint(x: 0, y: 0))
        XCTAssertEqual(
            PopupLayout.clamp(CGPoint(x: 100, y: 100), size: CGSize(width: 2000, height: 1600), into: visible),
            CGPoint(x: 0, y: -800))
    }
}

final class HintFrameTests: XCTestCase {
    func testLinePadsTheText() {
        XCTAssertEqual(HintFrame.lineSize(text: CGSize(width: 30, height: 22)), CGSize(width: 50, height: 28))
    }

    func testLineIsNoLowerThanARowAndGrowsWithALargerFont() {
        let short = HintFrame.lineSize(text: CGSize(width: 30, height: 10))
        XCTAssertEqual(short.height, CandidateListFrame.minimumRowHeight)
        XCTAssertEqual(HintFrame.lineSize(text: CGSize(width: 30, height: 30)).height, 36)
    }

    func testReadingCornersAreSmallerThanTheListsAndTheBadgeIsACapsule() {
        XCTAssertLessThan(HintFrame.lineCornerRadius, HintFrame.listCornerRadius)
        XCTAssertGreaterThan(HintFrame.badgeSize.width, HintFrame.badgeSize.height)
    }
}

final class CandidateListFrameTests: XCTestCase {
    /// Wide enough that the minimum width does not decide.
    private func frame(rows: Int = 3, textWidth: CGFloat = 120, textHeight: CGFloat = 22, pages: Int = 1)
        -> CandidateListFrame
    {
        CandidateListFrame(rows: rows, textWidth: textWidth, textHeight: textHeight, pageCount: pages)
    }

    func testSizeIsTheTextWithItsPaddingAndTheOutline() {
        // 16 before the text, 14 after it, 2 capsule inset and half a point of outline.
        XCTAssertEqual(frame().size, CGSize(width: 153, height: 85))
        XCTAssertEqual(frame(rows: 0).size.height, 2 * HintFrame.border)
    }

    func testShortTextKeepsTheMinimumWidth() {
        XCTAssertEqual(frame(textWidth: 16).size.width, CandidateListFrame.minimumWidth)
        XCTAssertEqual(frame(textWidth: 16, pages: 3).size.width, CandidateListFrame.minimumWidth)
    }

    func testSeveralPagesMakeRoomForTheScroller() {
        XCTAssertFalse(frame().hasScroller)
        XCTAssertTrue(frame(pages: 2).hasScroller)
        XCTAssertEqual(frame(pages: 2).size.width, frame().size.width + 17)
    }

    func testRowsAreStackedInsideTheOutline() {
        let list = frame()
        XCTAssertEqual(list.rowFrame(0), CGRect(x: 0.5, y: 0.5, width: 152, height: 28))
        XCTAssertEqual(list.rowFrame(1), CGRect(x: 0.5, y: 28.5, width: 152, height: 28))
        XCTAssertEqual(list.rowFrame(2).maxY, list.size.height - HintFrame.border)
        XCTAssertEqual(list.capsuleFrame(1), CGRect(x: 2.5, y: 30.5, width: 148, height: 24))
    }

    func testRowsKeepRoomForTheScroller() {
        let list = frame(textWidth: 16, pages: 3)
        XCTAssertEqual(list.size.width, 112)
        XCTAssertEqual(list.rowFrame(0).maxX, 112 - 0.5 - 17)
        XCTAssertEqual(list.capsuleFrame(0).maxX, 92.5)
        XCTAssertEqual(list.scrollerTrack?.minX, 97.5, "5 points right of the capsule")
        XCTAssertEqual(list.scrollerTrack?.maxX, 108.5, "3.5 points from the edge")
    }

    func testTallTextMakesTallerRows() {
        XCTAssertEqual(frame(textHeight: 30).rowFrame(0).height, 36)
        XCTAssertEqual(frame(textHeight: 30).size.height, 3 * 36 + 1)
    }

    func testRowsAreCentredOnTheirContentWithoutTheSeparator() {
        let list = frame()
        XCTAssertEqual(list.contentMidY(0), 14)
        XCTAssertEqual(list.contentMidY(2), 14 + 2 * 28)
    }

    func testSeparatorStopsInsideTheEndsOfTheCapsule() {
        let line = frame().separator(after: 0, highlighted: nil)
        XCTAssertEqual(line, CGRect(x: 8.5, y: 27.5, width: 136, height: 1))
    }

    func testNoSeparatorUnderTheLastRowOrOutsideTheList() {
        let list = frame(rows: 3)
        XCTAssertNotNil(list.separator(after: 1, highlighted: nil))
        XCTAssertNil(list.separator(after: 2, highlighted: nil))
        XCTAssertNil(list.separator(after: 3, highlighted: nil))
        XCTAssertNil(list.separator(after: -1, highlighted: nil))
    }

    func testNoSeparatorTouchesTheChosenRow() {
        let list = frame(rows: 5)
        let drawn = (0..<5).filter { list.separator(after: $0, highlighted: 2) != nil }
        XCTAssertEqual(drawn, [0, 3], "none above or below row 2, and none under the last")
        let first = (0..<5).filter { list.separator(after: $0, highlighted: 0) != nil }
        XCTAssertEqual(first, [1, 2, 3])
        let nothingChosen = (0..<5).filter { list.separator(after: $0, highlighted: nil) != nil }
        XCTAssertEqual(nothingChosen, [0, 1, 2, 3])
        let pastTheEnd = (0..<5).filter { list.separator(after: $0, highlighted: 5) != nil }
        XCTAssertEqual(pastTheEnd, nothingChosen, "how the core says that no row is chosen")
    }

    func testNoScrollerForASinglePage() {
        let list = frame()
        XCTAssertNil(list.scrollerTrack)
        XCTAssertNil(list.scrollerThumb(page: 0))
        XCTAssertNil(frame(pages: 0).scrollerTrack)
    }

    func testThumbIsAPageOfTheTrackAndRunsFromTopToBottom() throws {
        let list = frame(rows: 9, textWidth: 16, pages: 3)
        let track = try XCTUnwrap(list.scrollerTrack)
        XCTAssertEqual(track.minY, 6)
        XCTAssertEqual(track.height, 253 - 12)
        let first = try XCTUnwrap(list.scrollerThumb(page: 0))
        let middle = try XCTUnwrap(list.scrollerThumb(page: 1))
        let last = try XCTUnwrap(list.scrollerThumb(page: 2))
        XCTAssertEqual(first.height, track.height / 3, accuracy: 0.001)
        XCTAssertEqual(first.minY, track.minY, accuracy: 0.001)
        XCTAssertEqual(middle.minY, track.minY + track.height / 3, accuracy: 0.001, "page / pageCount of the track")
        XCTAssertEqual(last.maxY, track.maxY, accuracy: 0.001)
        XCTAssertEqual(first.width, CandidateListFrame.scrollerWidth)
        XCTAssertEqual(first.minX, track.minX)
    }

    func testThumbIsNeverShorterThanWideAndStaysInTheTrack() throws {
        let list = frame(rows: 1, textWidth: 16, pages: 30)
        let track = try XCTUnwrap(list.scrollerTrack)
        let first = try XCTUnwrap(list.scrollerThumb(page: 0))
        let last = try XCTUnwrap(list.scrollerThumb(page: 29))
        XCTAssertEqual(first.height, CandidateListFrame.scrollerWidth)
        XCTAssertEqual(first.minY, track.minY)
        XCTAssertEqual(last.maxY, track.maxY, accuracy: 0.001)
    }

    func testThumbOfAPageOutOfRangeStopsAtTheEnds() throws {
        let list = frame(rows: 9, textWidth: 16, pages: 3)
        let track = try XCTUnwrap(list.scrollerTrack)
        XCTAssertEqual(list.scrollerThumb(page: -4)?.minY, track.minY)
        XCTAssertEqual(try XCTUnwrap(list.scrollerThumb(page: 9)).maxY, track.maxY, accuracy: 0.001)
    }

    func testClicksLandOnCandidateRowsOnly() {
        let list = frame(rows: 2)
        XCTAssertNil(list.row(at: CGPoint(x: 50, y: 0.2)), "the outline")
        XCTAssertEqual(list.row(at: CGPoint(x: 50, y: 0.5)), 0)
        XCTAssertEqual(list.row(at: CGPoint(x: 50, y: 28.4)), 0)
        XCTAssertEqual(list.row(at: CGPoint(x: 50, y: 28.5)), 1)
        XCTAssertEqual(list.row(at: CGPoint(x: 50, y: 56.4)), 1)
        XCTAssertNil(list.row(at: CGPoint(x: 50, y: 56.5)), "under the last row")
        XCTAssertNil(list.row(at: CGPoint(x: 50, y: -5)))
        XCTAssertNil(list.row(at: CGPoint(x: 50, y: 500)))
        XCTAssertNil(list.row(at: CGPoint(x: 0.2, y: 10)), "the outline")
        XCTAssertNil(list.row(at: CGPoint(x: list.size.width, y: 10)))
    }

    func testClicksOnTheScrollerChooseNothing() {
        let list = frame(rows: 2, pages: 3)
        let edge = list.rowFrame(0).maxX
        XCTAssertEqual(list.row(at: CGPoint(x: edge - 1, y: 10)), 0)
        XCTAssertNil(list.row(at: CGPoint(x: edge, y: 10)))
        XCTAssertNil(list.row(at: CGPoint(x: list.size.width - 8, y: 10)))
    }

    func testEmptyListHasNoRows() {
        XCTAssertNil(frame(rows: 0).row(at: CGPoint(x: 10, y: 0.5)))
    }
}
