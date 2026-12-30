// Draws Oolha's icons: the letter qaf of قولها, whose loop is the O of Oolha
// and whose bowl smiles. After a change, from the repository root:
//   swift app/oolha/draw.swift .
// It writes app/oolha/AppIcon.icns and assets/icons/oolha-menubar-*@2x.png,
// which are committed, so building needs neither this file nor Xcode.
import AppKit

/// The mark in a 100-unit square, y up.
func mark(_ c: CGContext, in r: CGRect, line: CGFloat, dot: CGFloat) {
    c.saveGState()
    c.translateBy(x: r.minX, y: r.minY)
    c.scaleBy(x: r.width / 100, y: r.height / 100)
    c.setLineWidth(line)
    c.setLineCap(.round)
    c.setLineJoin(.round)
    c.addEllipse(in: CGRect(x: 47, y: 42, width: 32, height: 32))
    c.move(to: CGPoint(x: 79, y: 58))
    c.addCurve(to: CGPoint(x: 47, y: 13), control1: CGPoint(x: 79, y: 29), control2: CGPoint(x: 67, y: 13))
    c.addCurve(to: CGPoint(x: 17, y: 45), control1: CGPoint(x: 28, y: 13), control2: CGPoint(x: 17, y: 26))
    c.strokePath()
    for x in [CGFloat(51.5), 74.5] {
        c.fillEllipse(in: CGRect(x: x - dot, y: 92 - dot, width: dot * 2, height: dot * 2))
    }
    c.restoreGState()
}

func picture(_ size: Int, _ draw: (CGContext) -> Void) -> Data {
    let c = CGContext(data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: 0,
                      space: CGColorSpace(name: CGColorSpace.sRGB)!,
                      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    c.interpolationQuality = .high
    draw(c)
    return NSBitmapImageRep(cgImage: c.makeImage()!).representation(using: .png, properties: [:])!
}

func rgb(_ hex: UInt32) -> CGColor {
    CGColor(srgbRed: CGFloat(hex >> 16 & 255) / 255, green: CGFloat(hex >> 8 & 255) / 255,
            blue: CGFloat(hex & 255) / 255, alpha: 1)
}

/// The app icon on macOS's grid: an 824-point tile in a 1024-point square.
func appIcon(_ size: Int) -> Data {
    let (top, bottom, ink): (UInt32, UInt32, UInt32) = (0x2BC4A8, 0x0B7A75, 0xFFFFFF)
    return picture(size) { c in
        c.scaleBy(x: CGFloat(size) / 1024, y: CGFloat(size) / 1024)
        let tile = CGRect(x: 100, y: 100, width: 824, height: 824)
        let shape = CGPath(roundedRect: tile, cornerWidth: 186, cornerHeight: 186, transform: nil)
        c.saveGState()
        c.setShadow(offset: CGSize(width: 0, height: -10 * CGFloat(size) / 1024), blur: 24 * CGFloat(size) / 1024,
                    color: CGColor(gray: 0, alpha: 0.3))
        c.addPath(shape)
        c.setFillColor(rgb(bottom))
        c.fillPath()
        c.restoreGState()
        c.saveGState()
        c.addPath(shape)
        c.clip()
        let colors = [rgb(top), rgb(bottom)] as CFArray
        c.drawLinearGradient(CGGradient(colorsSpace: nil, colors: colors, locations: [0, 1])!,
                             start: CGPoint(x: 300, y: 924), end: CGPoint(x: 724, y: 100), options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
        c.restoreGState()
        c.setStrokeColor(rgb(ink))
        c.setFillColor(rgb(ink))
        // Small sizes need a heavier line to stay readable.
        mark(c, in: CGRect(x: 262, y: 235, width: 520, height: 520), line: size <= 64 ? 14 : 12, dot: size <= 64 ? 8.5 : 7.5)
    }
}

/// The menu bar's 18-point template at 2x; recording adds a dot in a gap.
func menuBar(recording: Bool) -> Data {
    picture(36) { c in
        c.setStrokeColor(CGColor(gray: 0, alpha: 1))
        c.setFillColor(CGColor(gray: 0, alpha: 1))
        mark(c, in: CGRect(x: 2.5, y: 1, width: 32, height: 32), line: 11.5, dot: 7)
        if recording {
            c.setBlendMode(.clear)
            c.fillEllipse(in: CGRect(x: 20, y: 0, width: 16, height: 16))
            c.setBlendMode(.normal)
            c.fillEllipse(in: CGRect(x: 23, y: 1, width: 12, height: 12))
        }
    }
}

guard CommandLine.arguments.count == 2 else { fatalError("usage: draw.swift <repository root>") }
let root = URL(fileURLWithPath: CommandLine.arguments[1])
let set = FileManager.default.temporaryDirectory.appendingPathComponent("oolha-\(getpid()).iconset")
try FileManager.default.createDirectory(at: set, withIntermediateDirectories: true)
for points in [16, 32, 128, 256, 512] {
    try appIcon(points).write(to: set.appendingPathComponent("icon_\(points)x\(points).png"))
    try appIcon(points * 2).write(to: set.appendingPathComponent("icon_\(points)x\(points)@2x.png"))
}
let pack = try Process.run(URL(fileURLWithPath: "/usr/bin/iconutil"), arguments: [
    "-c", "icns", set.path, "-o", root.appendingPathComponent("app/oolha/AppIcon.icns").path,
])
pack.waitUntilExit()
try FileManager.default.removeItem(at: set)
guard pack.terminationStatus == 0 else { fatalError("iconutil failed") }
let icons = root.appendingPathComponent("assets/icons")
try menuBar(recording: false).write(to: icons.appendingPathComponent("oolha-menubar-idle@2x.png"))
try menuBar(recording: true).write(to: icons.appendingPathComponent("oolha-menubar-recording@2x.png"))
