import AppKit

let directory = URL(fileURLWithPath: CommandLine.arguments[1])
for base in [16,32,128,256,512] {
    for scale in [1,2] {
        let side = base * scale
        let pixels = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: side, pixelsHigh: side,
            bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
            colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: pixels)
        let unit = CGFloat(side) / 1024
        NSGraphicsContext.current!.cgContext.scaleBy(x: unit, y: unit)
        let background = NSBezierPath(roundedRect: NSRect(x: 95, y: 95, width: 834, height: 834),
                                      xRadius: 186, yRadius: 186)
        NSGradient(colors: [
            NSColor(srgbRed: 0.04, green: 0.11, blue: 0.22, alpha: 1),
            NSColor(srgbRed: 0.15, green: 0.23, blue: 0.49, alpha: 1)
        ])!.draw(in: background, angle: 63)
        for (x,y,w) in [(210,653,386),(341,536,436),(287,419,213),(527,419,160),(485,302,329)] {
            let bar = NSBezierPath(roundedRect: NSRect(x:x, y:y, width:w, height:70), xRadius:35, yRadius:35)
            let mint = NSColor(srgbRed:0.19, green:0.96, blue:0.84, alpha:1)
            let cyan = NSColor(srgbRed:0.26, green:0.62, blue:1, alpha:1)
            NSGradient(colors: y == 419 ? [.white, mint] : [cyan, mint])!.draw(in:bar, angle:0)
        }
        NSGraphicsContext.restoreGraphicsState()
        let suffix = scale == 2 ? "@2x" : ""
        let file = directory.appendingPathComponent("icon_\(base)x\(base)\(suffix).png")
        try pixels.representation(using: .png, properties: [:])!.write(to:file)
    }
}
