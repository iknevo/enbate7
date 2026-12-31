// Draws Oolha's icons: the letter qaf of قولها, whose loop is the O of Oolha
// and whose bowl smiles. After a change, from the repository root:
//   swift app/oolha/draw.swift .
// It writes the icons of all three systems: app/oolha/AppIcon.icns,
// assets/icons/oolha-menubar-*@2x.png, resources/windows/ and
// packaging/linux/icons/. They are committed, so building needs neither this file nor Xcode.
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

/// A soft light behind a picture: where it is and how far it reaches, in
/// fractions of the picture from its top left, and how bright it is.
struct Light {
    let x, y, reachX, reachY, strength: Double
}

/// Oolha's gradient: lights shining along a ramp of colours, with film grain.
/// The grain also hides the steps between shades.
func gradient(_ width: Int, _ height: Int, ramp: [UInt32], lights: [Light], grain: Double = 5) -> CGImage {
    let stops = ramp.map { [Double($0 >> 16 & 255), Double($0 >> 8 & 255), Double($0 & 255)] }
    var seed: UInt64 = 1
    var pixels = [UInt8](repeating: 255, count: width * height * 4)
    for row in 0..<height {
        for column in 0..<width {
            let (x, y) = (Double(column) / Double(width), Double(row) / Double(height))
            var light = 0.0
            for l in lights {
                let (dx, dy) = ((x - l.x) / l.reachX, (y - l.y) / l.reachY)
                light += l.strength * exp(-(dx * dx + dy * dy))
            }
            let at = min(max(light, 0), 0.9999) * Double(stops.count - 1)
            let (step, part) = (Int(at), at - Double(Int(at)))
            seed = seed &* 6_364_136_223_846_793_005 &+ 1_442_695_040_888_963_407
            let noise = (Double(seed >> 40) / Double(1 << 24) - 0.5) * 2 * grain
            for channel in 0..<3 {
                let value = stops[step][channel] + (stops[step + 1][channel] - stops[step][channel]) * part + noise
                pixels[(row * width + column) * 4 + channel] = UInt8(min(max(value.rounded(), 0), 255))
            }
        }
    }
    return CGImage(width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: width * 4,
                   space: CGColorSpace(name: CGColorSpace.sRGB)!,
                   bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.noneSkipLast.rawValue),
                   provider: CGDataProvider(data: Data(pixels) as CFData)!, decode: nil, shouldInterpolate: true,
                   intent: .defaultIntent)!
}

/// From ink through navy, cobalt and sky to paper.
let night: [UInt32] = [0x0B0D12, 0x101526, 0x101D52, 0x102776, 0x1D48A4, 0x3F6CBE, 0x759ED8, 0xBCD0EA, 0xEEEFE8]
/// The same light by day: paper, then pale and sky blue.
let day: [UInt32] = [0xEEEFE8, 0xE2E8E9, 0xCBDCE9, 0x9DBAE0, 0x759ED8]

func jpeg(_ image: CGImage, _ quality: Double) -> Data {
    NSBitmapImageRep(cgImage: image).representation(using: .jpeg, properties: [.compressionFactor: quality])!
}

/// The app icon on macOS's grid: an 824-point tile in a 1024-point square.
/// Windows and Linux have no such grid, so there the tile fills the square.
func appIcon(_ size: Int, filling: Bool = false) -> Data {
    let (top, bottom, ink): (UInt32, UInt32, UInt32) = (0x262626, 0x0D0D0D, 0xF5F5F5)
    return picture(size) { c in
        let unit = CGFloat(size) / (filling ? 824 : 1024)
        c.scaleBy(x: unit, y: unit)
        if filling { c.translateBy(x: -100, y: -100) }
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

/// `png` with a text chunk, by which the Linux app knows the icons it wrote.
func marked(_ png: Data) -> Data {
    func bytes(_ n: UInt32) -> Data { withUnsafeBytes(of: n.bigEndian) { Data($0) } }
    let body = Data("tEXtX-Oolha-Managed\0X-Oolha-Managed=true".utf8)
    var crc: UInt32 = .max
    for byte in body {
        crc ^= UInt32(byte)
        for _ in 0..<8 { crc = crc >> 1 ^ (crc & 1 == 1 ? 0xEDB8_8320 : 0) }
    }
    // The signature and IHDR take the first 33 bytes.
    return png.prefix(33) + bytes(UInt32(body.count - 4)) + body + bytes(~crc) + png.dropFirst(33)
}
for size in [16, 24, 32, 48, 64, 128, 256, 512] {
    try marked(appIcon(size, filling: true)).write(to: root.appendingPathComponent(
        "packaging/linux/icons/hicolor/\(size)x\(size)/apps/io.github.iknevo.oolha.png"))
}

// Behind the first-run pages, whose words sit in the middle and at the bottom.
let first = root.appendingPathComponent("assets/onboarding")
try jpeg(gradient(980, 760, ramp: night, lights: [
    Light(x: -0.12, y: 1.06, reachX: 0.27, reachY: 0.56, strength: 1.25),
    Light(x: 1.16, y: 0.42, reachX: 0.24, reachY: 0.24, strength: 0.95),
    Light(x: 0.98, y: 1.25, reachX: 0.40, reachY: 0.36, strength: 0.55),
]), 0.72).write(to: first.appendingPathComponent("backdrop-dark.jpg"))
try jpeg(gradient(980, 760, ramp: day, lights: [
    Light(x: -0.10, y: 1.10, reachX: 0.36, reachY: 0.54, strength: 1.15),
    Light(x: 1.16, y: -0.20, reachX: 0.50, reachY: 0.56, strength: 0.85),
], grain: 4), 0.72).write(to: first.appendingPathComponent("backdrop-light.jpg"))

// Behind the top of the web page.
try jpeg(gradient(1600, 940, ramp: night, lights: [
    Light(x: -0.08, y: 0.95, reachX: 0.20, reachY: 0.42, strength: 1.1),
    Light(x: 1.10, y: 0.40, reachX: 0.24, reachY: 0.36, strength: 1.1),
]), 0.7).write(to: root.appendingPathComponent("site/backdrop.jpg"))

// An .ico is a directory of pictures; Windows reads PNG ones.
let windows = root.appendingPathComponent("resources/windows")
let sizes = [256, 64, 48, 40, 32, 24, 20, 16]
let pictures = sizes.map { appIcon($0, filling: true) }
func little<T: FixedWidthInteger>(_ n: T) -> Data { withUnsafeBytes(of: n.littleEndian) { Data($0) } }
var ico = little(UInt16(0)) + little(UInt16(1)) + little(UInt16(sizes.count))
var offset = 6 + 16 * sizes.count
for (size, picture) in zip(sizes, pictures) {
    ico += Data([UInt8(size % 256), UInt8(size % 256), 0, 0]) + little(UInt16(1)) + little(UInt16(32))
    ico += little(UInt32(picture.count)) + little(UInt32(offset))
    offset += picture.count
}
try (ico + pictures.reduce(Data(), +)).write(to: windows.appendingPathComponent("oolha.ico"))

// The tray mark: raw 32x32 RGBA, white, straight alpha.
let tray = CGContext(data: nil, width: 32, height: 32, bitsPerComponent: 8, bytesPerRow: 128,
                     space: CGColorSpace(name: CGColorSpace.sRGB)!,
                     bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
tray.setStrokeColor(rgb(0xFFFFFF))
tray.setFillColor(rgb(0xFFFFFF))
mark(tray, in: CGRect(x: 1, y: 0, width: 30, height: 30), line: 11.5, dot: 7)
var pixels = Data(bytes: tray.data!, count: 32 * 32 * 4)
for i in stride(from: 0, to: pixels.count, by: 4) where pixels[i + 3] > 0 {
    pixels.replaceSubrange(i..<i + 3, with: [255, 255, 255])
}
try pixels.write(to: windows.appendingPathComponent("tray-32.rgba"))
