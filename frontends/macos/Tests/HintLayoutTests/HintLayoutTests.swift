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

    func testRowsAreNumberedFromOne() {
        XCTAssertEqual(CandidatePage.rowLabel(0, "的"), "1. 的")
        XCTAssertEqual(CandidatePage.rowLabel(8, "得到"), "9. 得到")
        XCTAssertEqual(page(["的", "地"]).rows, ["1. 的", "2. 地"])
    }

    func testFooterOnlyForSeveralPages() {
        XCTAssertNil(page([], of: 0).footer)
        XCTAssertNil(page(["的"]).footer)
        XCTAssertEqual(page(["的"], page: 0, of: 3).footer, "1/3")
        XCTAssertEqual(page(["的"], page: 2, of: 3).footer, "3/3")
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
    private let frame = HintFrame(textHeight: 20)
    private let bounds = CGRect(x: 0, y: 0, width: 68, height: 74)

    func testLinePadsTheText() {
        XCTAssertEqual(HintFrame.lineSize(text: CGSize(width: 30, height: 18)), CGSize(width: 46, height: 26))
    }

    func testListStacksRowsInsideTheBorder() {
        XCTAssertEqual(frame.rowHeight, 24)
        XCTAssertEqual(frame.listSize(textWidth: 50, lines: 3), CGSize(width: 68, height: 74))
        let second = frame.row(1, in: bounds)
        XCTAssertEqual(second, CGRect(x: 1, y: 25, width: 66, height: 24))
        XCTAssertEqual(frame.textArea(second), CGRect(x: 9, y: 25, width: 50, height: 24))
        XCTAssertEqual(frame.row(2, in: bounds).maxY, bounds.maxY - HintFrame.border)
    }

    func testClicksLandOnCandidateRowsOnly() {
        XCTAssertNil(frame.row(at: 0, in: bounds, rows: 2))
        XCTAssertEqual(frame.row(at: 1, in: bounds, rows: 2), 0)
        XCTAssertEqual(frame.row(at: 24.9, in: bounds, rows: 2), 0)
        XCTAssertEqual(frame.row(at: 25, in: bounds, rows: 2), 1)
        XCTAssertEqual(frame.row(at: 48.9, in: bounds, rows: 2), 1)
        XCTAssertNil(frame.row(at: 49, in: bounds, rows: 2), "the footer row")
        XCTAssertNil(frame.row(at: -5, in: bounds, rows: 2))
        XCTAssertNil(frame.row(at: 500, in: bounds, rows: 2))
    }
}
