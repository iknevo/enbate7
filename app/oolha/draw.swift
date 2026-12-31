// Draws Oolha's logo, a bald man with glasses and a short beard, and the
// gradient behind him. After a change, from the repository root:
//   swift app/oolha/draw.swift .
// It writes the icons of all three systems and of the site, and the pictures of
// the gradient: app/oolha/AppIcon.icns, assets/icons/oolha-menubar-*@2x.png,
// assets/onboarding/backdrop-*.jpg, resources/windows/, resources/linux/,
// packaging/linux/icons/ and site/. They are committed, so building needs
// neither this file nor Xcode. The first-run pages draw the one-colour logo
// themselves, in src/rune_ui/onboarding_kit/logo.rs: change it there too.
import AppKit

// Him, as SVG paths in a 200-unit square, y down. Everything but his ears,
// glasses and brows is drawn whole; those are his right one, mirrored.
let skull = "M100 18C70 18 49 38 48 70C48 82 50 92 51 104C53 128 62 146 76 156C84 161 92 163 100 163C108 163 116 161 124 156C138 146 147 128 149 104C150 92 152 82 152 70C151 38 130 18 100 18Z"
let ear = "M53 88C46 80 37 83 37 95C37 107 43 118 52 117Z"
let beard = "M48.6 94C49 122 56 144 71 155.5C80 162.5 90 165.5 100 165.5C110 165.5 120 162.5 129 155.5C144 144 151 122 151.4 94C149.5 106 148 117 143 125C139 131 133 133 126 131C117 128 108 125 100 125C92 125 83 128 74 131C67 133 61 131 57 125C52 117 50.5 106 48.6 94Z"
let moustache = "M100 121.5C96 115.5 88 115 82 119C76 123 71 126 64 124.5C67 132 78 135.5 88 132.5C94 130.5 98 129 100 127.5Z"
let smile = "M90 137.5C96 140 104 140 110 137.5C107 143.5 104 145 100 145C96 145 93 143.5 90 137.5Z"
let brow = "M60 74C65 66 78 64 90 69C93 71 92 76 88 75C78 72 68 72 61 77C59 77 59 76 60 74Z"
let lens = "M60 83C68 81 82 81 91 83C94 84 95 86 94.5 90C93 101 88 107 77 107C65 107 60 100 58.5 90C58 86 58 84 60 83Z"
let browline = "M52 79C64 76 82 76 93 79C97.5 80.4 102.5 80.4 107 79C118 76 136 76 148 79C149 84 146 87 142 88C132 83.5 117 83.5 107.5 87C103 85.4 97 85.4 92.5 87C83 83.5 68 83.5 58 88C54 87 51 84 52 79Z"
// The one-colour logo's own parts, bolder for the menu bar.
let markLens = "M63 78L88 78C92 78 94 80 93 85C92 96 87 101 77 101C66 101 62 95 60 85C59 80 60 78 63 78Z"
let markBridge = "M90 83L110 83"
let markSmile = "M88 139C95 142.5 105 142.5 112 139C109 147 105 149 100 149C95 149 91 147 88 139Z"

/// An SVG path of M, L, C and Z, as numbers and letters.
func pieces(_ d: String) -> [Substring] {
    d.map { "MLCZ".contains($0) ? " \($0) " : String($0) }.joined().split(separator: " ").map { $0 }
}

func path(_ d: String) -> CGPath {
    let p = CGMutablePath()
    var rest = pieces(d)[...]
    func point() -> CGPoint { CGPoint(x: Double(rest.removeFirst())!, y: Double(rest.removeFirst())!) }
    while let command = rest.popFirst() {
        switch command {
        case "M": p.move(to: point())
        case "L": p.addLine(to: point())
        case "C":
            let (a, b) = (point(), point())
            p.addCurve(to: point(), control1: a, control2: b)
        default: p.closeSubpath()
        }
    }
    return p
}

/// `d` and its mirror image in the middle of his face.
func both(_ d: String) -> String {
    var across = false
    return d + pieces(d).map { piece in
        guard let number = Double(piece) else { across = false; return String(piece) }
        across.toggle()
        return across ? String(format: "%g ", 200 - number) : "\(piece) "
    }.joined()
}

func fill(_ c: CGContext, _ d: String, _ colour: UInt32) {
    c.addPath(path(d))
    c.setFillColor(rgb(colour))
    c.fillPath()
}

func line(_ c: CGContext, _ d: String, _ width: CGFloat, _ colour: UInt32) {
    c.addPath(path(d))
    c.setStrokeColor(rgb(colour))
    c.setLineWidth(width)
    c.setLineCap(.round)
    c.setLineJoin(.round)
    c.strokePath()
}

let (ink, navy, paper, pale): (UInt32, UInt32, UInt32, UInt32) = (0x101318, 0x14235A, 0xF1F1EA, 0xC9D8EA)

/// His face in colour. `points` is how large the icon is: a small one leaves out
/// what would only blur, and thickens the glasses.
func face(_ c: CGContext, points: CGFloat) {
    fill(c, both(ear), pale)
    fill(c, skull, paper)
    fill(c, beard, navy)
    if points > 32 {
        fill(c, both(moustache), navy)
        fill(c, both(brow), navy)
    } else {
        line(c, "M78 126C88 120 112 120 122 126", 8, navy)
    }
    if points > 64 { fill(c, smile, paper) }
    line(c, both(lens), points > 32 ? 5.2 : 8, ink)
    if points > 32 { fill(c, browline, ink) } else { line(c, "M94 87C97 83.5 103 83.5 106 87", 8, ink) }
}

/// The one-colour logo, in a square `r`.
func mark(_ c: CGContext, in r: CGRect, _ colour: UInt32) {
    c.saveGState()
    c.translateBy(x: r.minX, y: r.maxY)
    c.scaleBy(x: r.width / 200, y: -r.height / 200)
    c.concatenate(markPlace)
    line(c, skull, 11, colour)
    c.addPath(path(beard + markSmile))
    c.setFillColor(rgb(colour))
    c.fillPath(using: .evenOdd)
    fill(c, both(markLens), colour)
    line(c, both(markLens), 5, colour)
    line(c, markBridge, 10, colour)
    c.restoreGState()
}
/// He fills the square, a little more than in the colour icon.
let markPlace = CGAffineTransform(a: 1.18, b: 0, c: 0, d: 1.18, tx: -18, ty: -11)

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
    picture(size) { c in
        let unit = CGFloat(size) / (filling ? 824 : 1024)
        c.scaleBy(x: unit, y: unit)
        if filling { c.translateBy(x: -100, y: -100) }
        let tile = CGRect(x: 100, y: 100, width: 824, height: 824)
        let shape = CGPath(roundedRect: tile, cornerWidth: 186, cornerHeight: 186, transform: nil)
        c.saveGState()
        c.setShadow(offset: CGSize(width: 0, height: -10 * CGFloat(size) / 1024), blur: 24 * CGFloat(size) / 1024,
                    color: CGColor(gray: 0, alpha: 0.3))
        c.addPath(shape)
        c.setFillColor(rgb(night[1]))
        c.fillPath()
        c.restoreGState()
        c.saveGState()
        c.addPath(shape)
        c.clip()
        // Dark above his head and light behind his beard.
        let points = 824 * unit
        let side = Int(points.rounded(.up))
        c.draw(gradient(side, side, ramp: night, lights: [
            Light(x: 0.5, y: 0.5, reachX: 1e6, reachY: 1e6, strength: 0.10),
            Light(x: 0.10, y: 1.14, reachX: 0.62, reachY: 0.56, strength: 0.80),
            Light(x: 0.92, y: 1.12, reachX: 0.60, reachY: 0.46, strength: 0.58),
            Light(x: 1.12, y: 0.05, reachX: 0.42, reachY: 0.42, strength: 0.52),
        ], grain: points >= 128 ? 6.5 : 0), in: tile)
        if points >= 128 {
            c.setShadow(offset: CGSize(width: 0, height: -points * 0.012), blur: points * 0.05,
                        color: CGColor(srgbRed: 0.02, green: 0.04, blue: 0.09, alpha: 0.45))
        }
        c.beginTransparencyLayer(auxiliaryInfo: nil)
        c.translateBy(x: tile.minX, y: tile.maxY)
        c.scaleBy(x: tile.width / 200, y: -tile.height / 200)
        let zoom: CGFloat = points > 32 ? 1.08 : 1.2
        c.translateBy(x: 100, y: 101)
        c.scaleBy(x: zoom, y: zoom)
        c.translateBy(x: -100, y: -95)
        face(c, points: points)
        c.endTransparencyLayer()
        c.restoreGState()
    }
}

/// The menu bar's 18-point template at 2x; recording adds a dot in a gap.
func menuBar(recording: Bool) -> Data {
    picture(36) { c in
        mark(c, in: CGRect(x: 0, y: 0, width: 36, height: 36), 0)
        if recording {
            c.setFillColor(CGColor(gray: 0, alpha: 1))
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
mark(tray, in: CGRect(x: 0, y: 0, width: 32, height: 32), 0xFFFFFF)
var pixels = Data(bytes: tray.data!, count: 32 * 32 * 4)
for i in stride(from: 0, to: pixels.count, by: 4) where pixels[i + 3] > 0 {
    pixels.replaceSubrange(i..<i + 3, with: [255, 255, 255])
}
try pixels.write(to: windows.appendingPathComponent("tray-32.rgba"))

// The Linux tray's symbolic icon, and the site's icon.
func hex(_ colour: UInt32) -> String { String(format: "#%06x", colour) }
let round = "stroke-linecap=\"round\" stroke-linejoin=\"round\""
try """
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32" width="32" height="32">
  <!--
    Oolha's tray mark as a symbolic icon drawn in the panel's text color.
    app/oolha/draw.swift writes this file.

    Plasma 6 loads this icon name with the panel's own palette and recolors it
    through KDE's current-color-scheme stylesheet. GNOME's AppIndicator
    extension and Waybar recolor it because its name ends in -symbolic, not
    through that stylesheet. Hosts that do not recolor it show this default,
    chosen like the tray pixmap from the desktop's color-scheme preference.

    X-Oolha-Managed=true
  -->
  <style id="current-color-scheme" type="text/css">.ColorScheme-Text { color:#ffffff; }</style>
  <g class="ColorScheme-Text" transform="matrix(0.1888 0 0 0.1888 -2.88 -1.76)" \(round)>
    <path fill="none" stroke="currentColor" stroke-width="11" d="\(skull)"/>
    <path fill="currentColor" fill-rule="evenodd" d="\(beard)\(markSmile)"/>
    <path fill="currentColor" stroke="currentColor" stroke-width="5" d="\(both(markLens))"/>
    <path fill="none" stroke="currentColor" stroke-width="10" d="\(markBridge)"/>
  </g>
</svg>

""".write(to: root.appendingPathComponent("resources/linux/tray-symbolic.svg"), atomically: true, encoding: .utf8)
try """
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 200"><defs><linearGradient id="g" x2="0" y2="1">\
<stop stop-color="\(hex(night[1]))"/><stop offset=".35" stop-color="\(hex(night[2]))"/>\
<stop offset=".62" stop-color="\(hex(night[4]))"/><stop offset=".84" stop-color="\(hex(night[6]))"/>\
<stop offset="1" stop-color="\(hex(night[7]))"/></linearGradient></defs>\
<rect width="200" height="200" rx="45" fill="url(#g)"/><g transform="matrix(1.08 0 0 1.08 -8 -1.6)">\
<path fill="\(hex(pale))" d="\(both(ear))"/><path fill="\(hex(paper))" d="\(skull)"/>\
<g fill="\(hex(navy))"><path d="\(beard)"/><path d="\(both(moustache))"/><path d="\(both(brow))"/></g><path fill="\(hex(paper))" d="\(smile)"/>\
<path fill="none" stroke="\(hex(ink))" stroke-width="5.2" d="\(both(lens))"/><path fill="\(hex(ink))" d="\(browline)"/></g></svg>

""".write(to: root.appendingPathComponent("site/icon.svg"), atomically: true, encoding: .utf8)
