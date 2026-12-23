// Draws an Icon Composer project without Xcode: swift draw-icon.swift Name.icon icon.icns
// The light appearance only. The glass of the system needs the catalog that
// compile-icon.sh makes with Xcode 26.
import AppKit

struct Project: Decodable {
    struct Fill: Decodable {
        let gradient: [String]
        enum CodingKeys: String, CodingKey { case gradient = "linear-gradient" }
    }
    struct Layer: Decodable {
        let image: String
        enum CodingKeys: String, CodingKey { case image = "image-name" }
    }
    struct Group: Decodable { let layers: [Layer] }
    let fill: Fill
    let groups: [Group]
}

let source = URL(fileURLWithPath: CommandLine.arguments[1])
let output = URL(fileURLWithPath: CommandLine.arguments[2])
let project = try JSONDecoder().decode(
    Project.self, from: Data(contentsOf: source.appendingPathComponent("icon.json")))

func color(_ text: String) -> NSColor {
    let parts = text.split(separator: ":")[1].split(separator: ",").map { CGFloat(Double($0)!) }
    return NSColor(srgbRed: parts[0], green: parts[1], blue: parts[2], alpha: parts[3])
}

let colors = project.fill.gradient.map(color)
// The last group of the project is the one in front.
let layers = project.groups.flatMap(\.layers).map { layer -> NSImage in
    let file = source.appendingPathComponent("Assets").appendingPathComponent(layer.image)
    guard let image = NSImage(contentsOf: file), image.isValid else { fatalError("unreadable \(layer.image)") }
    return image
}

func draw(_ pixels: Int) -> Data {
    let bitmap = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: pixels, pixelsHigh: pixels, bitsPerSample: 8,
        samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
        bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    let context = NSGraphicsContext(bitmapImageRep: bitmap)!
    context.imageInterpolation = .high
    NSGraphicsContext.current = context
    let unit = CGFloat(pixels) / 1024
    func shadow(_ color: NSColor, blur: CGFloat, down: CGFloat) {
        let shadow = NSShadow()
        shadow.shadowColor = color
        shadow.shadowBlurRadius = blur * unit
        shadow.shadowOffset = NSSize(width: 0, height: -down * unit)
        shadow.set()
    }
    // Apple's grid gives the plate 824 of 1024.
    let place = NSRect(x: 100 * unit, y: 100 * unit, width: 824 * unit, height: 824 * unit)
    let plate = NSBezierPath(roundedRect: place, xRadius: 185 * unit, yRadius: 185 * unit)
    NSGraphicsContext.saveGraphicsState()
    shadow(NSColor.black.withAlphaComponent(0.28), blur: 20, down: 10)
    colors[0].setFill()
    plate.fill()
    NSGraphicsContext.restoreGraphicsState()
    NSGraphicsContext.saveGraphicsState()
    plate.addClip()
    NSGradient(colors: colors)!.draw(in: place, angle: -90)
    for layer in layers {
        NSGraphicsContext.saveGraphicsState()
        shadow(NSColor(srgbRed: 0.1, green: 0.15, blue: 0.4, alpha: 0.35), blur: 26, down: 12)
        layer.draw(in: place)
        NSGraphicsContext.restoreGraphicsState()
    }
    NSColor.white.withAlphaComponent(0.8).setStroke()
    plate.lineWidth = 6 * unit
    plate.stroke()
    NSGraphicsContext.restoreGraphicsState()
    NSGraphicsContext.restoreGraphicsState()
    return bitmap.representation(using: .png, properties: [:])!
}

let set = FileManager.default.temporaryDirectory
    .appendingPathComponent("aether-\(ProcessInfo.processInfo.processIdentifier).iconset")
try FileManager.default.createDirectory(at: set, withIntermediateDirectories: true)
for side in [16, 32, 128, 256, 512] {
    for scale in [1, 2] {
        let name = "icon_\(side)x\(side)\(scale == 2 ? "@2x" : "").png"
        try draw(side * scale).write(to: set.appendingPathComponent(name))
    }
}
let pack = Process()
pack.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
pack.arguments = ["-c", "icns", set.path, "-o", output.path]
try pack.run()
pack.waitUntilExit()
try? FileManager.default.removeItem(at: set)
exit(pack.terminationStatus)
