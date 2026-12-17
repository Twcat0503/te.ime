// Draws the te.ime icons at build time so the repo keeps no binary image files:
// 1. Input-source badge PDF: a rounded rectangle the size of the system's own input-source badges
//    with a lowercase "te" knocked out of it (Info.plist marks it as a template image).
// 2. Optional macOS AppIcon.icns: a dark rounded-square plate with a faint rim and white "te"
//    matching frontends/windows/build/icon.rs and frontends/linux/te-ime.svg, sized to the macOS
//    app icon grid (824/1024 safe area) and packed via system `iconutil`.
// Usage: swift frontends/macos/make-icon.swift <output.pdf> [output.icns]

import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers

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

/// Renders one square PNG of the macOS application icon at `pixels` x `pixels` using the same
/// palette and "te" geometry as `frontends/windows/build/icon.rs` and `frontends/linux/te-ime.svg`.
func writeAppIconPNG(pixels: Int, to url: URL) {
    let size = Double(pixels)
    let colorSpace = CGColorSpaceCreateDeviceRGB()
    let bitmapInfo = CGImageAlphaInfo.premultipliedLast.rawValue
    guard let ctx = CGContext(
        data: nil,
        width: pixels,
        height: pixels,
        bitsPerComponent: 8,
        bytesPerRow: 0,
        space: colorSpace,
        bitmapInfo: bitmapInfo
    ) else {
        fail("cannot create bitmap context for \(pixels)px icon")
    }
    ctx.setAllowsAntialiasing(true)
    ctx.setShouldAntialias(true)
    ctx.clear(CGRect(x: 0, y: 0, width: size, height: size))

    // macOS app icon template uses an 824x824 rounded square centered inside 1024x1024
    // (100px margin on each side), keeping the icon visually balanced with system apps.
    let plateSize = size * (824.0 / 1024.0)
    let inset = (size - plateSize) / 2.0
    let plateRect = CGRect(x: inset, y: inset, width: plateSize, height: plateSize)
    let outerRadius = plateSize * 0.2237
    let rimWidth = max(1.0, plateSize * 0.024)
    let innerRect = plateRect.insetBy(dx: rimWidth, dy: rimWidth)
    let innerRadius = max(0.0, outerRadius - rimWidth)

    // Subtle drop shadow matching macOS icon depth at larger sizes.
    if pixels >= 64 {
        ctx.saveGState()
        ctx.setShadow(
            offset: CGSize(width: 0, height: -size * 0.012),
            blur: size * 0.025,
            color: CGColor(red: 0, green: 0, blue: 0, alpha: 0.28)
        )
        let outerPath = CGPath(
            roundedRect: plateRect, cornerWidth: outerRadius, cornerHeight: outerRadius, transform: nil)
        ctx.setFillColor(red: 70.0 / 255.0, green: 70.0 / 255.0, blue: 78.0 / 255.0, alpha: 1.0)
        ctx.addPath(outerPath)
        ctx.fillPath()
        ctx.restoreGState()
    } else {
        let outerPath = CGPath(
            roundedRect: plateRect, cornerWidth: outerRadius, cornerHeight: outerRadius, transform: nil)
        ctx.setFillColor(red: 70.0 / 255.0, green: 70.0 / 255.0, blue: 78.0 / 255.0, alpha: 1.0)
        ctx.addPath(outerPath)
        ctx.fillPath()
    }

    // Dark plate (#1c1c20 -> subtle vertical lift for macOS surfaces).
    let innerPath = CGPath(
        roundedRect: innerRect, cornerWidth: innerRadius, cornerHeight: innerRadius, transform: nil)
    ctx.saveGState()
    ctx.addPath(innerPath)
    ctx.clip()
    let colors = [
        CGColor(red: 40.0 / 255.0, green: 40.0 / 255.0, blue: 46.0 / 255.0, alpha: 1.0),
        CGColor(red: 26.0 / 255.0, green: 26.0 / 255.0, blue: 30.0 / 255.0, alpha: 1.0),
    ] as CFArray
    if let gradient = CGGradient(colorsSpace: colorSpace, colors: colors, locations: [0.0, 1.0]) {
        ctx.drawLinearGradient(
            gradient,
            start: CGPoint(x: size / 2.0, y: innerRect.maxY),
            end: CGPoint(x: size / 2.0, y: innerRect.minY),
            options: []
        )
    } else {
        ctx.setFillColor(red: 28.0 / 255.0, green: 28.0 / 255.0, blue: 32.0 / 255.0, alpha: 1.0)
        ctx.fill(innerRect)
    }
    ctx.restoreGState()

    // White geometric "te" glyph, centered in the plate, using icon.rs size-adaptive stroke.
    let style = Style(size: plateSize)
    let stroke = style.stroke / style.scale
    let glyph = tee(stroke: stroke).union(ee(stroke: stroke, gapSlope: style.gapSlope))
    let place = CGAffineTransform(
        a: plateSize * style.scale, b: 0, c: 0, d: -plateSize * style.scale,
        tx: size / 2.0 - plateSize * Design.glyphCenter.x * style.scale,
        ty: size / 2.0 + plateSize * Design.glyphCenter.y * style.scale
    )
    let placed = CGMutablePath()
    placed.addPath(glyph, transform: place)
    ctx.setFillColor(red: 1.0, green: 1.0, blue: 1.0, alpha: 1.0)
    ctx.addPath(placed)
    ctx.fillPath()

    guard let image = ctx.makeImage(),
        let dest = CGImageDestinationCreateWithURL(
            url as CFURL, UTType.png.identifier as CFString, 1, nil)
    else {
        fail("cannot encode PNG for \(url.lastPathComponent)")
    }
    CGImageDestinationAddImage(dest, image, nil)
    guard CGImageDestinationFinalize(dest) else {
        fail("cannot write \(url.path)")
    }
}

func buildAppIcon(output: URL) {
    let tempDir = FileManager.default.temporaryDirectory
        .appendingPathComponent("te-ime-icon-\(ProcessInfo.processInfo.processIdentifier).iconset")
    defer { try? FileManager.default.removeItem(at: tempDir) }
    do {
        try? FileManager.default.removeItem(at: tempDir)
        try FileManager.default.createDirectory(at: tempDir, withIntermediateDirectories: true)
    } catch {
        fail("cannot create iconset directory: \(error.localizedDescription)")
    }
    let slots: [(String, Int)] = [
        ("icon_16x16.png", 16),
        ("icon_16x16@2x.png", 32),
        ("icon_32x32.png", 32),
        ("icon_32x32@2x.png", 64),
        ("icon_128x128.png", 128),
        ("icon_128x128@2x.png", 256),
        ("icon_256x256.png", 256),
        ("icon_256x256@2x.png", 512),
        ("icon_512x512.png", 512),
        ("icon_512x512@2x.png", 1024),
    ]
    for (name, pixels) in slots {
        writeAppIconPNG(pixels: pixels, to: tempDir.appendingPathComponent(name))
    }
    let process = Process()
    process.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
    process.arguments = ["-c", "icns", tempDir.path, "-o", output.path]
    let stderr = Pipe()
    process.standardError = stderr
    do {
        try process.run()
        process.waitUntilExit()
    } catch {
        fail("cannot run iconutil: \(error.localizedDescription)")
    }
    if process.terminationStatus != 0 {
        let message = String(data: stderr.fileHandleForReading.readDataToEndOfFile(), encoding: .utf8) ?? ""
        fail("iconutil failed (\(process.terminationStatus)): \(message)")
    }
}

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data("make-icon: \(message)\n".utf8))
    exit(1)
}

guard CommandLine.arguments.count == 2 || CommandLine.arguments.count == 3 else {
    FileHandle.standardError.write(
        Data("usage: swift frontends/macos/make-icon.swift <output.pdf> [output.icns]\n".utf8))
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

if CommandLine.arguments.count == 3 {
    buildAppIcon(output: URL(fileURLWithPath: CommandLine.arguments[2]))
}
