// Fits the supplied artwork to the macOS icon grid: swift icon.swift icon.png icon.icns
import AppKit

let art = NSBitmapImageRep(data: try! Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments[1])))!
let output = URL(fileURLWithPath: CommandLine.arguments[2])
let set = FileManager.default.temporaryDirectory
    .appendingPathComponent("aether-\(ProcessInfo.processInfo.processIdentifier).iconset")
try! FileManager.default.createDirectory(at: set, withIntermediateDirectories: true)

// The plate is what the artwork leaves opaque. Apple's grid gives it 824 of 1024.
var plate = (left: art.pixelsWide, top: art.pixelsHigh, right: 0, bottom: 0)
for y in 0..<art.pixelsHigh {
    for x in 0..<art.pixelsWide where art.colorAt(x: x, y: y)!.alphaComponent > 0.5 {
        plate = (min(plate.left, x), min(plate.top, y), max(plate.right, x + 1), max(plate.bottom, y + 1))
    }
}
let side = CGFloat(max(plate.right - plate.left, plate.bottom - plate.top))
let middle = CGPoint(
    x: CGFloat(plate.left + plate.right) / 2,
    y: CGFloat(art.pixelsHigh) - CGFloat(plate.top + plate.bottom) / 2)

func draw(_ pixels: Int) -> Data {
    let bitmap = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: pixels, pixelsHigh: pixels, bitsPerSample: 8,
        samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
        bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)
    NSGraphicsContext.current!.imageInterpolation = .high
    let scale = CGFloat(pixels) * 824 / 1024 / side
    let center = CGFloat(pixels) / 2
    art.draw(in: NSRect(
        x: center - middle.x * scale, y: center - middle.y * scale,
        width: CGFloat(art.pixelsWide) * scale, height: CGFloat(art.pixelsHigh) * scale))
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
