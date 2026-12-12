// Draws the te.ime input-source icon as a one-page vector PDF: a rounded rectangle the size of the system's own
// input-source badges with a lowercase "te" knocked out of it. Info.plist marks the file as a template image
// (TISIconIsTemplate), so only its alpha is used.
// Usage: swift frontends/macos/make-icon.swift <output.pdf>

import CoreGraphics
import Foundation

/// The numbers of frontends/windows/build/icon.rs, copied so that the two icons stay the same design. They lay
/// out the "te" in a unit square with y pointing down.
enum Design {
    static let stroke = 0.085
    static let eCenter = CGPoint(x: 0.6525, y: 0.60)
    static let eRadius = 0.1925
    static let stemX = 0.2775
    static let stemTop = 0.24
    static let baseline = 0.7925
    static let xHeight = 0.4075
    static let crossbarHalf = 0.10
    static let hookRadius = 0.09
    static let hookTail = 0.04
    static let glyphCenter = CGPoint(
        x: (stemX - crossbarHalf + eCenter.x + eRadius) / 2,
        y: (stemTop + baseline) / 2
    )
}

/// The system's own input-source badges, such as the "A" of ABC, as measured on the menu bar of macOS 27.2: the
/// te.ime badge takes their size and corners, while its glyph keeps the size it has in icon.rs's 16-point square.
enum Badge {
    static let width = 22.0
    static let height = 16.0
    static let cornerRadius = 5.1
}

/// `Style::new` of icon.rs: small icons get a bigger glyph, heavier strokes and a wider opening in the "e".
struct Style {
    let scale: Double
    let stroke: Double
    let gapSlope: Double

    init(size: Double) {
        let small = min(max((40 - size) / 24, 0), 1)
        scale = 1 + 0.25 * small
        stroke = Design.stroke + 0.012 * small
        gapSlope = 1 + 0.6 * small
    }
}

func rectangle(minX: Double, minY: Double, maxX: Double, maxY: Double) -> CGPath {
    CGPath(rect: CGRect(x: minX, y: minY, width: maxX - minX, height: maxY - minY), transform: nil)
}

func disc(center: CGPoint, radius: Double) -> CGPath {
    CGPath(
        ellipseIn: CGRect(x: center.x - radius, y: center.y - radius, width: 2 * radius, height: 2 * radius),
        transform: nil)
}

/// The "t" in icon.rs units. The stem, the hook and its tail are one outline so that the union only has to
/// merge the crossbar into it: where two parts meet edge to edge, the boolean operations turn short pieces of
/// an arc into chords.
func tee(stroke: Double) -> CGPath {
    let half = stroke / 2
    let hookCenter = CGPoint(x: Design.stemX + Design.hookRadius, y: Design.baseline - half - Design.hookRadius)
    // Core Graphics counts clockwise as if y pointed up, so the outer edge, which sweeps from 180 to 90 degrees,
    // is `clockwise: true` here and the inner edge on the way back is not.
    let body = CGMutablePath()
    body.move(to: CGPoint(x: Design.stemX - half, y: Design.stemTop))
    body.addLine(to: CGPoint(x: Design.stemX - half, y: hookCenter.y))
    body.addArc(
        center: hookCenter, radius: Design.hookRadius + half, startAngle: .pi, endAngle: .pi / 2, clockwise: true)
    body.addLine(to: CGPoint(x: hookCenter.x + Design.hookTail, y: Design.baseline))
    body.addLine(to: CGPoint(x: hookCenter.x + Design.hookTail, y: Design.baseline - stroke))
    body.addArc(
        center: hookCenter, radius: Design.hookRadius - half, startAngle: .pi / 2, endAngle: .pi, clockwise: false)
    body.addLine(to: CGPoint(x: Design.stemX + half, y: Design.stemTop))
    body.closeSubpath()
    let crossbar = rectangle(
        minX: Design.stemX - Design.crossbarHalf, minY: Design.xHeight,
        maxX: Design.stemX + Design.crossbarHalf, maxY: Design.xHeight + stroke)
    return body.union(crossbar)
}

/// The "e" in icon.rs units: a ring and a bar across it, with the ring opened by the wedge between 3 o'clock,
/// where the bar is, and a ray that drops `gapSlope` per unit of run. It is built as the disc minus its two
/// counters, the one above the bar and the one below it that runs out through the wedge, so that no two parts
/// share an arc.
func ee(stroke: Double, gapSlope: Double) -> CGPath {
    let center = Design.eCenter
    let half = stroke / 2
    // Past the disc, so the cuts leave nothing behind.
    let reach = 2 * Design.eRadius
    let inner = disc(center: center, radius: Design.eRadius - stroke)
    let wedge = CGMutablePath()
    wedge.move(to: center)
    wedge.addLine(to: CGPoint(x: center.x + reach, y: center.y))
    wedge.addLine(to: CGPoint(x: center.x + reach, y: center.y + gapSlope * reach))
    wedge.closeSubpath()
    let aboveBar = rectangle(
        minX: center.x - reach, minY: center.y - reach, maxX: center.x + reach, maxY: center.y - half)
    let belowBar = rectangle(
        minX: center.x - reach, minY: center.y + half, maxX: center.x + reach, maxY: center.y + reach)
    return disc(center: center, radius: Design.eRadius)
        .subtracting(inner.intersection(aboveBar))
        .subtracting(inner.union(wedge).intersection(belowBar))
}

/// The plate minus the glyph, in points with y up, on a page the size of the badge.
func iconPath() -> CGPath {
    // The menu bar shows this 16 pt tall icon at 32 px on Retina, so it gets the style icon.rs uses for that size.
    let style = Style(size: 32)
    // The glyph's unit square stays as tall as the badge, as in the 16-point square, so the glyph keeps its size.
    let edge = Badge.height
    // The glyph is scaled below but its strokes must end up `style.stroke` wide, so, as in icon.rs, they are
    // divided by the scale first; positions and radii are not.
    let stroke = style.stroke / style.scale
    let glyph = tee(stroke: stroke).union(ee(stroke: stroke, gapSlope: style.gapSlope))
    // Like icon.rs, scale around the glyph centre, which lands in the middle of the badge; flip y for the PDF.
    let place = CGAffineTransform(
        a: edge * style.scale, b: 0, c: 0, d: -edge * style.scale,
        tx: Badge.width / 2 - edge * Design.glyphCenter.x * style.scale,
        ty: Badge.height / 2 + edge * Design.glyphCenter.y * style.scale)
    let placed = CGMutablePath()
    placed.addPath(glyph, transform: place)
    let plate = CGPath(
        roundedRect: CGRect(x: 0, y: 0, width: Badge.width, height: Badge.height),
        cornerWidth: Badge.cornerRadius, cornerHeight: Badge.cornerRadius, transform: nil)
    return plate.subtracting(placed)
}

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data("make-icon: \(message)\n".utf8))
    exit(1)
}

guard CommandLine.arguments.count == 2 else {
    FileHandle.standardError.write(Data("usage: swift frontends/macos/make-icon.swift <output.pdf>\n".utf8))
    exit(2)
}
let output = URL(fileURLWithPath: CommandLine.arguments[1])

var mediaBox = CGRect(x: 0, y: 0, width: Badge.width, height: Badge.height)
let pdf = NSMutableData()
guard let consumer = CGDataConsumer(data: pdf as CFMutableData),
    let context = CGContext(consumer: consumer, mediaBox: &mediaBox, nil)
else {
    fail("cannot start a PDF")
}
context.beginPDFPage(nil)
context.setFillColor(gray: 0, alpha: 1)
context.addPath(iconPath())
context.fillPath()
context.endPDFPage()
context.closePDF()
do {
    try pdf.write(to: output, options: .atomic)
} catch {
    fail("cannot write \(output.path): \(error.localizedDescription)")
}
