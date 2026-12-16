// Independent host control. The input is the locked Android reference capture.
import AppKit
import ImageIO

@main
struct HelloControl {
    @MainActor static func main() throws {
        let source = URL(fileURLWithPath: CommandLine.arguments[1])
        guard let input = CGImageSourceCreateWithURL(source as CFURL, nil),
              let screen = CGImageSourceCreateImageAtIndex(input, 0, nil),
              screen.width == 1080, screen.height == 2400,
              // Only this hash-pinned AVD capture contains system decorations.
              // Trim the two empty margins around the centered greeting here.
              let image = screen.cropping(to: CGRect(x: 0, y: 96, width: 1080, height: 2208)) else { fatalError("reference") }
        let width = image.width, height = image.height, stride = width + 4
        var pixels = Data(count: stride * 4 * height)
        pixels.withUnsafeMutableBytes { buffer in
            let ctx = CGContext(data: buffer.baseAddress, width: width, height: height,
                                bitsPerComponent: 8, bytesPerRow: stride * 4,
                                space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
            ctx.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
        }
        let surface = MacSurface()
        defer { surface.revoke() }
        func send(_ data: Data, _ pitch: Int) throws {
            try surface.submit(data, width: width, height: height, stride: pitch,
                               opaque: false, scale: 4, title: "Aether · Hello · Referência AVD")
        }
        for pitch in [width - 1, stride - 1, Int.max] {
            do { try send(pixels, pitch); fatalError("invalid pitch accepted") }
            catch MacSurface.Failure.invalidBuffer {}
        }
        precondition(!surface.visible)
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        app.finishLaunching()
        let previous = app.windows.count
        try send(pixels, stride)
        CATransaction.flush()
        let limit = Date().addingTimeInterval(4)
        while !surface.visible && Date() < limit {
            if let event = app.nextEvent(matching: .any, until: limit, inMode: .default, dequeue: true) {
                app.sendEvent(event)
            }
        }
        precondition(surface.visible && app.windows.count == previous + 1)
        try send(pixels, stride)
        precondition(app.windows.count == previous + 1)
        guard let window = app.windows.first(where: { $0.title.hasPrefix("Aether · Hello") }),
              let layers = window.contentView?.layer?.sublayers, layers.count == 1,
              let contents = layers[0].contents else { fatalError("missing image") }
        let submitted = contents as! CGImage
        precondition(submitted.width == width && submitted.height == height)
        precondition(submitted.bytesPerRow == stride * 4)
        precondition(submitted.dataProvider!.data! as Data == pixels)
        if let seconds = Int(CommandLine.arguments[2]), seconds > 0 {
            window.styleMask.insert(.closable)
            window.title = "Aether · Hello (AVD)"
            window.collectionBehavior = [.moveToActiveSpace, .fullScreenAuxiliary]
            window.level = .floating
            window.makeKeyAndOrderFront(nil)
            window.orderFrontRegardless()
            window.displayIfNeeded()
            app.updateWindows()
            CATransaction.flush()
            print("window=\(window.windowNumber)")
            fflush(stdout)
            let start = ProcessInfo.processInfo.systemUptime
            let limit = Date().addingTimeInterval(TimeInterval(seconds))
            while window.isVisible && Date() < limit {
                guard let event = app.nextEvent(matching: .any, until: limit,
                                                inMode: .default, dequeue: true) else { break }
                if event.type == .keyDown && (event.keyCode == 53 ||
                    (event.modifierFlags.contains(.command) && event.charactersIgnoringModifiers == "w")) {
                    break
                }
                app.sendEvent(event)
            }
            print("hold requested=\(seconds) elapsed=\(ProcessInfo.processInfo.systemUptime - start)")
        }
        surface.revoke()
        surface.revoke()
        precondition(layers[0].superlayer == nil && layers[0].contents == nil)
        do { try send(pixels, stride); fatalError("revoked presentation") }
        catch MacSurface.Failure.revoked {}
        precondition(!surface.visible && !app.windows.contains(where: { $0.isVisible && $0.title.hasPrefix("Aether · Hello") }))
        print("AVD reference content=1080x2208 stride=1084 visible=1 reused=1 revoked=1 stale=denied")
    }
}
