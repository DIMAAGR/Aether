// Draws the app icon from the project mark: swift icon.swift mark.png icon.icns
import AppKit

let source = NSImage(contentsOfFile: CommandLine.arguments[1])!
let output = URL(fileURLWithPath: CommandLine.arguments[2])
let set = FileManager.default.temporaryDirectory
    .appendingPathComponent("aether-\(ProcessInfo.processInfo.processIdentifier).iconset")
try! FileManager.default.createDirectory(at: set, withIntermediateDirectories: true)

func draw(_ pixels: Int) -> Data {
    let bitmap = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: pixels, pixelsHigh: pixels, bitsPerSample: 8,
        samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
        bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)
    NSGraphicsContext.current!.imageInterpolation = .high
    let unit = CGFloat(pixels) / 1024
    let plate = NSRect(x: 100 * unit, y: 100 * unit, width: 824 * unit, height: 824 * unit)
    let shape = NSBezierPath(roundedRect: plate, xRadius: 185 * unit, yRadius: 185 * unit)
    NSGradient(
        starting: NSColor(srgbRed: 0.078, green: 0.122, blue: 0.208, alpha: 1),
        ending: NSColor(srgbRed: 0.035, green: 0.059, blue: 0.114, alpha: 1))!
        .draw(in: shape, angle: -90)
    let height = 500 * unit
    let width = height * source.size.width / source.size.height
    source.draw(in: NSRect(
        x: (CGFloat(pixels) - width) / 2, y: (CGFloat(pixels) - height) / 2,
        width: width, height: height))
    NSGraphicsContext.restoreGraphicsState()
    return bitmap.representation(using: .png, properties: [:])!
}

for side in [16, 32, 128, 256, 512] {
    for scale in [1, 2] {
        let name = "icon_\(side)x\(side)\(scale == 2 ? "@2x" : "").png"
        try! draw(side * scale).write(to: set.appendingPathComponent(name))
    }
}
let pack = Process()
pack.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
pack.arguments = ["-c", "icns", set.path, "-o", output.path]
try! pack.run()
pack.waitUntilExit()
try? FileManager.default.removeItem(at: set)
exit(pack.terminationStatus)
