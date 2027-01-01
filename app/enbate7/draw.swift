// Writes every icon from Enbate7's pixel art, and the gradient behind the
// first-run pages. After a change, from the repository root:
//   swift app/enbate7/draw.swift .
// The art is two pictures to edit in any pixel editor: app/enbate7/icon.png, a
// orange cat in striped pyjamas asleep on his sofa, and icon-small.png, only his
// head, for icons of 48 pixels and under. The one-colour logo is written below.
// From them come app/enbate7/AppIcon.icns, assets/icons/enbate7-menubar-*@2x.png,
// resources/windows/, resources/linux/, packaging/linux/icons/ and site/icon.svg;
// the gradient is assets/onboarding/backdrop-*.jpg. They are committed, so building
// needs neither this file nor Xcode. The first-run pages draw the one-colour logo
// themselves, in src/rune_ui/onboarding_kit/logo.rs: change it there too.
import AppKit

guard CommandLine.arguments.count == 2 else { fatalError("usage: draw.swift <repository root>") }
let root = URL(fileURLWithPath: CommandLine.arguments[1])

/// The one-colour logo: the cat's head (#), his nose and mouth (b) and his shut eyes (e).
let mark = """
.##..........##.
.###........###.
.####......####.
.#..########..#.
.#............#.
#..............#
#..............#
#..eee....eee..#
#..............#
#......bb......#
#...b..bb..b...#
#....bb..bb....#
.#............#.
.##..........##.
...##########...
................
""".split(separator: "\n").map(Array.init)

func art(_ name: String) -> CGImage {
    let file = root.appendingPathComponent("app/enbate7/\(name).png")
    guard let art = NSBitmapImageRep(data: try! Data(contentsOf: file))?.cgImage else { fatalError("no \(name).png") }
    return art
}
let (scene, small) = (art("icon"), art("icon-small"))

/// `art` with each of its pixels `times` larger, and sharp.
func enlarged(_ art: CGImage, _ times: Int) -> CGImage {
    let c = CGContext(data: nil, width: art.width * times, height: art.height * times, bitsPerComponent: 8, bytesPerRow: 0,
                      space: CGColorSpace(name: CGColorSpace.sRGB)!,
                      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    c.interpolationQuality = .none
    c.draw(art, in: CGRect(x: 0, y: 0, width: c.width, height: c.height))
    return c.makeImage()!
}

/// The one-colour logo, each of its pixels a square of `side`.
func drawMark(_ c: CGContext, side: Int, inset: Int = 0) {
    for (y, row) in mark.enumerated() {
        for (x, pixel) in row.enumerated() where pixel != "." {
            c.fill(CGRect(x: inset + x * side, y: inset + (mark.count - 1 - y) * side, width: side, height: side))
        }
    }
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

/// Enbate7's gradient: lights shining along a ramp of colours, with film grain.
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

/// The room at night: from shade along the green wall into lamplight.
let night: [UInt32] = [0x0A1513, 0x0E1F1B, 0x103530, 0x14504B, 0x2C664F, 0x5C824F, 0x9A9A50, 0xE0AC48, 0xF8DC94]
/// The same light by day: cream paper into pale lamplight.
let day: [UInt32] = [0xF3ECDA, 0xF2E6C6, 0xF3DBA2, 0xF4CC78, 0xF2B445]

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
        c.setFillColor(rgb(0x14504B))
        c.fillPath()
        c.restoreGState()
        c.saveGState()
        c.addPath(shape)
        c.clip()
        // A size the art doesn't divide is scaled down from a large sharp copy,
        // so its pixels stay as even as they can.
        let points = Int((824 * unit).rounded())
        let art = points <= 48 ? small : scene
        c.interpolationQuality = points % art.width == 0 ? .none : .high
        c.draw(points % art.width == 0 ? art : enlarged(art, 1024 / art.width), in: tile)
        c.restoreGState()
    }
}

/// The menu bar's 18-point template at 2x; recording adds a dot in a gap.
func menuBar(recording: Bool) -> Data {
    picture(36) { c in
        c.setFillColor(CGColor(gray: 0, alpha: 1))
        drawMark(c, side: 2, inset: 2)
        if recording {
            c.clear(CGRect(x: 22, y: 0, width: 14, height: 14))
            c.fill(CGRect(x: 26, y: 0, width: 8, height: 12))
            c.fill(CGRect(x: 24, y: 2, width: 12, height: 8))
        }
    }
}

let set = FileManager.default.temporaryDirectory.appendingPathComponent("enbate7-\(getpid()).iconset")
try FileManager.default.createDirectory(at: set, withIntermediateDirectories: true)
for points in [16, 32, 128, 256, 512] {
    try appIcon(points).write(to: set.appendingPathComponent("icon_\(points)x\(points).png"))
    try appIcon(points * 2).write(to: set.appendingPathComponent("icon_\(points)x\(points)@2x.png"))
}
let pack = try Process.run(URL(fileURLWithPath: "/usr/bin/iconutil"), arguments: [
    "-c", "icns", set.path, "-o", root.appendingPathComponent("app/enbate7/AppIcon.icns").path,
])
pack.waitUntilExit()
try FileManager.default.removeItem(at: set)
guard pack.terminationStatus == 0 else { fatalError("iconutil failed") }
let icons = root.appendingPathComponent("assets/icons")
try menuBar(recording: false).write(to: icons.appendingPathComponent("enbate7-menubar-idle@2x.png"))
try menuBar(recording: true).write(to: icons.appendingPathComponent("enbate7-menubar-recording@2x.png"))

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
try (ico + pictures.reduce(Data(), +)).write(to: windows.appendingPathComponent("enbate7.ico"))

// The tray mark: raw 32x32 RGBA, white, straight alpha.
let tray = CGContext(data: nil, width: 32, height: 32, bitsPerComponent: 8, bytesPerRow: 128,
                     space: CGColorSpace(name: CGColorSpace.sRGB)!,
                     bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
tray.setFillColor(rgb(0xFFFFFF))
drawMark(tray, side: 2)
var pixels = Data(bytes: tray.data!, count: 32 * 32 * 4)
for i in stride(from: 0, to: pixels.count, by: 4) where pixels[i + 3] > 0 {
    pixels.replaceSubrange(i..<i + 3, with: [255, 255, 255])
}
try pixels.write(to: windows.appendingPathComponent("tray-32.rgba"))

// The Linux tray's symbolic icon, and the site's icon.
/// Every pixel for which `colour` gives one, as paths a pixel high.
func pixels(_ side: Int, _ colour: (Int, Int) -> String?) -> [(colour: String, d: String)] {
    var runs: [String: String] = [:]
    for y in 0..<side {
        var x = 0
        while x < side {
            let (start, here) = (x, colour(x, y))
            while x < side, colour(x, y) == here { x += 1 }
            if let here { runs[here, default: ""] += "M\(start) \(y)h\(x - start)v1h\(start - x)z" }
        }
    }
    return runs.sorted { $0.key < $1.key }.map { ($0.key, $0.value) }
}
let ink = pixels(16) { x, y in mark[y][x] == "." ? nil : "ink" }[0].d
try """
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32" width="32" height="32">
  <!--
    Enbate7's tray mark as a symbolic icon drawn in the panel's text color.
    app/enbate7/draw.swift writes this file.

    Plasma 6 loads this icon name with the panel's own palette and recolors it
    through KDE's current-color-scheme stylesheet. GNOME's AppIndicator
    extension and Waybar recolor it because its name ends in -symbolic, not
    through that stylesheet. Hosts that do not recolor it show this default,
    chosen like the tray pixmap from the desktop's color-scheme preference.

    X-Oolha-Managed=true
  -->
  <style id="current-color-scheme" type="text/css">.ColorScheme-Text { color:#ffffff; }</style>
  <path class="ColorScheme-Text" fill="currentColor" shape-rendering="crispEdges" transform="scale(2)" d="\(ink)"/>
</svg>

""".write(to: root.appendingPathComponent("resources/linux/tray-symbolic.svg"), atomically: true, encoding: .utf8)
let bits = NSBitmapImageRep(cgImage: scene)
let colours = (0..<scene.height).map { y in
    (0..<scene.width).map { x in
        var p = [0, 0, 0, 0]
        bits.getPixel(&p, atX: x, y: y)
        return String(format: "#%02x%02x%02x", p[0], p[1], p[2])
    }
}
var counts: [String: Int] = [:]
for colour in colours.joined() { counts[colour, default: 0] += 1 }
/// The colours, the most used first. Each is painted over the ones before it,
/// so it may run on under the later ones: the dots between two shades are then
/// one shape with the other shade's dots on top, not two sets of dots.
let order = counts.sorted { ($1.value, $0.key) < ($0.value, $1.key) }.map(\.key)

/// The icon's round corners, as on the macOS grid.
let corner = 14.4
/// Whether the edge of a round corner comes near this pixel. A browser softens
/// that edge for each shape by itself, so two shapes there, one on the other,
/// would be a little too solid. Near is 3 pixels, for an icon drawn smaller.
func atCorner(_ x: Int, _ y: Int) -> Bool {
    let far = [x, y].map { max(corner - Double($0), Double($0 + 1 - colours.count) + corner, 0) }
    return far.min()! > 0 && hypot(far[0], far[1]) > corner - 3
}

/// The pixels to paint for the colour at `layer`: in every row, from its first
/// to its last, as far as only later colours are between them.
func painted(_ layer: Int) -> Set<[Int]> {
    let later = Set(order[layer...])
    var cells: Set<[Int]> = []
    for (y, row) in colours.enumerated() {
        var start: Int?
        for (x, colour) in row.enumerated() {
            if colour == order[layer] {
                for x in (start ?? x)...x { cells.insert([x, y]) }
                start = x
            } else if !later.contains(colour) || atCorner(x, y) {
                start = nil
            }
        }
    }
    return cells
}

/// The edge of `cells` as one path. An SVG of outlines is far smaller than one
/// of single pixels.
func outline(_ cells: Set<[Int]>) -> String {
    // From each corner, where the edge goes next with the cells on its right.
    var edges: [[Int]: [[Int]]] = [:]
    for cell in cells {
        let (x, y) = (cell[0], cell[1])
        for (beside, from, to) in [
            ([x, y - 1], [x, y], [x + 1, y]), ([x + 1, y], [x + 1, y], [x + 1, y + 1]),
            ([x, y + 1], [x + 1, y + 1], [x, y + 1]), ([x - 1, y], [x, y + 1], [x, y]),
        ] where !cells.contains(beside) {
            edges[from, default: []].append(to)
        }
    }
    var (path, pen) = ("", [0, 0])
    for start in edges.keys.sorted(by: { ($0[1], $0[0]) < ($1[1], $1[0]) }) {
        while edges[start]?.isEmpty == false {
            // Two shapes that meet at a corner: which way doesn't matter, but
            // the same way each time writes the same file.
            var (corners, at, step) = ([start], start, [0, 0])
            repeat {
                let next = edges[at]!.sorted { ($0[1], $0[0]) < ($1[1], $1[0]) }[0]
                edges[at]!.removeAll { $0 == next }
                let turn = [next[0] - at[0], next[1] - at[1]]
                if turn == step { corners.removeLast() }
                corners.append(next)
                (at, step) = (next, turn)
            } while at != start
            path += "m\(start[0] - pen[0]) \(start[1] - pen[1])"
            // `z` draws the last side.
            for (from, to) in zip(corners, corners.dropFirst().dropLast()) {
                path += from[1] == to[1] ? "h\(to[0] - from[0])" : "v\(to[1] - from[1])"
            }
            path += "z"
            pen = start
        }
    }
    return path
}
let shapes = order.indices.map { "<path fill=\"\(order[$0])\" d=\"\(outline(painted($0)))\"/>" }.joined()
try """
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><clipPath id="t"><rect width="64" height="64" rx="\(corner)"/></clipPath>\
<g clip-path="url(#t)" shape-rendering="crispEdges">\(shapes)</g></svg>

""".write(to: root.appendingPathComponent("site/icon.svg"), atomically: true, encoding: .utf8)
